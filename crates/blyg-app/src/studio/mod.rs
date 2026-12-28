//! The full editor (SPEC § Full editor): a live preview of the working copy,
//! rendered by `blyg-render` exactly as the blyg publishes it and shown in a
//! WKWebView beside the editor.
//!
//! - Modes: ⌘1 write (list + editor), ⌘2 list + editor + preview, ⌘3 full
//!   editor (editor + preview). ⌃⌘E toggles the preview in place (so from ⌘3
//!   it leaves the editor alone on screen). The last mode is remembered in
//!   app state (`state.json`), not the config.
//! - Rendering: ~100 ms after typing pauses, on a background thread; the page
//!   is loaded once through `page_shell` and then patched in place.
//! - Source ↔ preview: clicking a block puts the caret on its line; moving
//!   the caret scrolls the preview to the block (`line_map`).
//!
//! This module is a child of `app` (declared there), so it works on
//! `MainView` directly; `app.rs` only calls the hooks at the bottom.

// --- follow-ups --- scratch-note images in the previews.
pub mod local_media;
pub mod reader;
pub mod resolver;
pub mod sanitize;
pub mod style_cache;
pub mod webview;

#[cfg(test)]
#[path = "ui_tests.rs"]
mod ui_tests;

#[cfg(test)]
#[path = "clip_tests.rs"]
mod clip_tests;
#[cfg(test)]
#[path = "reader_room_tests.rs"]
mod reader_room_tests;
#[cfg(test)]
#[path = "reader_tests.rs"]
mod reader_tests;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use blyg_core::{Backend, Item, LocalId};
use blyg_render::{RenderOpts, Rendered, ShellOpts, Stats};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{MainView, Mode};
use crate::theme::Palette;
use crate::theme::Rule;
use crate::type_scale::{TextSize, UiText as _};
use resolver::{StoreResolver, render_kind};
use style_cache::Theme;
use webview::{Factory, FactoryGlobal, PreviewSurface, SurfaceEvent}; // --- themes --- dividers

gpui_kit::actions!(blygger, [ViewWrite, ViewSplit, ViewStudio]);

/// Typing pause before the preview re-renders.
pub const DEBOUNCE: Duration = Duration::from_millis(100);

/// Which panes are on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    /// ⌘1: list + editor.
    #[default]
    Write,
    /// ⌘2: list + editor + preview.
    Split,
    /// ⌘3: editor + preview (the full editor).
    Studio,
    /// ⌃⌘E from the full editor: the editor alone.
    Focus,
}

impl ViewMode {
    pub fn list_visible(self) -> bool {
        matches!(self, ViewMode::Write | ViewMode::Split)
    }

    pub fn preview_visible(self) -> bool {
        matches!(self, ViewMode::Split | ViewMode::Studio)
    }

    /// ⌃⌘E: the preview on or off, leaving the list as it is.
    pub fn toggle_preview(self) -> ViewMode {
        match self {
            ViewMode::Write => ViewMode::Split,
            ViewMode::Split => ViewMode::Write,
            ViewMode::Studio => ViewMode::Focus,
            ViewMode::Focus => ViewMode::Studio,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ViewMode::Write => "write",
            ViewMode::Split => "split",
            ViewMode::Studio => "studio",
            ViewMode::Focus => "focus",
        }
    }

    pub fn parse(s: &str) -> Option<ViewMode> {
        Some(match s {
            "write" => ViewMode::Write,
            "split" => ViewMode::Split,
            "studio" => ViewMode::Studio,
            "focus" => ViewMode::Focus,
            _ => return None,
        })
    }
}

/// The remembered mode (per viewer, in `state.json`).
pub fn load_view(data_dir: Option<&std::path::Path>) -> ViewMode {
    data_dir
        .map(blyg_core::state::AppState::load)
        .and_then(|s| s.view.as_deref().and_then(ViewMode::parse))
        .unwrap_or_default()
}

fn save_view(data_dir: Option<&std::path::Path>, view: ViewMode) {
    if let Some(d) = data_dir {
        let _ = blyg_core::state::AppState::update(d, |s| s.view = Some(view.as_str().into()));
    }
}

/// The document a render is for: a full page load happens when this changes
/// (another item, fragment ⇄ thread, a new theme); otherwise it's a patch.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PageKey {
    item: Option<LocalId>,
    kind: blyg_render::Kind,
    theme_gen: u64,
    /// The post's `<article>` class for highlighting generated text (studio
    /// 0.27): `Some(true)` = `gen-on`, `Some(false)` = `gen-off`.
    highlight: Option<bool>,
}

/// The native view and where it was last put, shared with the pane's canvas.
#[derive(Default)]
struct Slot {
    surface: Option<Box<dyn PreviewSurface>>,
    frame: Option<Bounds<Pixels>>,
    visible: bool,
    /// A sheet is open: stay hidden even though the pane is laid out.
    suppressed: bool,
    /// --- browser --- The browser pane's left edge, while it's open: the
    /// view is cut off there (hidden if nothing is left), since a native
    /// view would cover the pane's GPUI chrome.
    clip_right: Option<Pixels>,
    /// How much of its pane is scrolled away above it.
    cut_top: Pixels,
}

impl Slot {
    /// `shown`: what the window clips its pane to.
    fn place(&mut self, bounds: Bounds<Pixels>, shown: Bounds<Pixels>) {
        let Some(s) = self.surface.as_mut() else {
            return;
        };
        let top = bounds.origin.y;
        let Some(bounds) = webview::room(bounds, shown, self.clip_right) else {
            if self.visible {
                s.set_visible(false);
                self.visible = false;
            }
            return;
        };
        self.cut_top = bounds.origin.y - top;
        if self.frame != Some(bounds) {
            s.set_frame(bounds);
            self.frame = Some(bounds);
        }
        if !self.visible && !self.suppressed {
            s.set_visible(true);
            self.visible = true;
        }
    }

    fn hide(&mut self) {
        if let (Some(s), true) = (self.surface.as_mut(), self.visible) {
            s.set_visible(false);
            self.visible = false;
        }
    }

    /// --- browser --- See `clip_right`; hides at once when nothing is left.
    fn set_clip(&mut self, edge: Option<Pixels>) {
        if self.clip_right == edge {
            return;
        }
        self.clip_right = edge;
        self.frame = None;
        if let (Some(e), Some(s)) = (edge, self.surface.as_mut())
            && e <= px(40.)
            && self.visible
        {
            s.set_visible(false);
            self.visible = false;
        }
    }

    fn with(&mut self, f: impl FnOnce(&mut dyn PreviewSurface)) {
        if let Some(s) = self.surface.as_mut() {
            f(s.as_mut());
        }
    }
}

/// What the writer's guards remember for this window.
#[derive(Default)]
pub(crate) struct WriterGuards {
    /// --- tangle --- The post last tangled and the text that was sent: the
    /// same text again would make its new items twice.
    pub(crate) last_tangle: Option<(blyg_core::LocalId, String)>,
    /// The toast that stays until it's clicked (a long publish failure).
    pub(crate) sticky_toast: Option<usize>,
    /// --- ux 0.29 --- The top of the highest bar a toast stays above (the
    /// editor's footer, Reading's compose bar), as last drawn
    /// (`MainView::toast_floor_probe`).
    pub(crate) toast_floor: std::rc::Rc<std::cell::Cell<Option<f32>>>,
    /// --- format row --- The *Aa* row is open (this device's, `format::row`).
    pub(crate) format_row_open: bool,
    /// --- tk position --- The scopes as the blyg keeps their records: the
    /// text the editor was given and which of its scopes are generated.
    pub(crate) tk_baseline: Option<(String, Vec<bool>)>,
}

impl WriterGuards {
    fn load(data_dir: Option<&std::path::Path>) -> WriterGuards {
        WriterGuards {
            format_row_open: crate::app::format::row::remembered(data_dir),
            ..Default::default()
        }
    }
}

pub struct Studio {
    pub view: ViewMode,
    data_dir: Option<PathBuf>,
    slot: Rc<RefCell<Slot>>,
    events: async_channel::Sender<SurfaceEvent>,
    events_rx: Option<async_channel::Receiver<SurfaceEvent>>,
    /// Why there is no WebView (the pane shows this instead).
    failed: Option<String>,
    theme: Theme,
    /// The blyg the theme was fetched for (once per connection).
    theme_for: Option<Option<String>>,
    theme_gen: u64,
    /// What the loaded document shows.
    page: Option<PageKey>,
    /// What the newest render request was for.
    requested: Option<PageKey>,
    ready: bool,
    shown_html: Option<String>,
    /// The newest render (for patches, the status bar and caret sync).
    latest: Option<(PageKey, Rendered)>,
    render_gen: u64,
    render_task: Option<Task<()>>,
    theme_task: Option<Task<()>>,
    scrolled_block: Option<usize>,
    caret_line: usize,
    dark: Option<bool>,
    /// The Reading screen's body (its own WebView, never on screen with
    /// this one).
    pub reader: reader::Reader,
    /// `images::own_media_gen` as of the last render: a private image
    /// landing since means rendering again.
    own_media_gen: u64,
    /// --- stub quotes --- The Markdown the newest render (`latest`) was
    /// made from, and the one the page shows (with `shown_html`).
    latest_src: Option<String>,
    shown_src: Option<String>,
    /// What the page was last told (`webview::stub_js`): whether a stub is
    /// open, and the text it shows, under the number `stub_gen`. A selection
    /// the page reports counts only for that number and that text.
    stub_sent: Option<(bool, Option<String>)>,
    stub_gen: u64,
    /// The writer's guards the user tests asked for (publish and format).
    pub(crate) guards: WriterGuards,
    /// Loads and patches sent (tests).
    #[cfg(test)]
    pub(crate) loads: usize,
}

impl Studio {
    /// --- print --- Whether File › Print… has a page to print: the
    /// preview is on screen with a document in it.
    pub(crate) fn preview_printable(&self) -> bool {
        let slot = self.slot.borrow();
        self.view.preview_visible() && slot.surface.is_some() && slot.visible && self.page.is_some()
    }

    /// --- print --- Print the preview (`false`: nothing to print).
    pub(crate) fn print(&self) -> bool {
        if !self.preview_printable() {
            return false;
        }
        let mut printed = false;
        self.slot.borrow_mut().with(|s| printed = s.print());
        printed
    }

    /// --- esc --- The preview and the reader's post give the keyboard back
    /// to the app (a no-op where they don't have it).
    pub(crate) fn hand_back_keyboard(&self) {
        self.slot.borrow_mut().with(|s| s.focus_parent());
        self.reader.hand_back_keyboard();
    }

    /// The window became active again: if a WebView kept the keyboard (or it
    /// fell to the window itself), give it back to GPUI so typing works.
    pub fn reclaim_keyboard(&self) {
        self.slot.borrow_mut().with(|s| s.reclaim_keyboard());
        self.reader.reclaim_keyboard();
    }

    /// --- browser --- Keep the preview and the reader out from under the
    /// browser pane (`None`: it's closed).
    pub fn clip_webviews(&self, edge: Option<Pixels>) {
        self.slot.borrow_mut().set_clip(edge);
        self.reader.set_clip(edge);
    }

    pub fn new(data_dir: Option<PathBuf>) -> Studio {
        let (tx, rx) = async_channel::unbounded();
        let guards = WriterGuards::load(data_dir.as_deref());
        Studio {
            view: load_view(data_dir.as_deref()),
            data_dir,
            slot: Rc::default(),
            events: tx,
            events_rx: Some(rx),
            failed: None,
            theme: Theme::builtin(),
            theme_for: None,
            theme_gen: 0,
            page: None,
            requested: None,
            ready: false,
            shown_html: None,
            latest: None,
            render_gen: 0,
            render_task: None,
            theme_task: None,
            scrolled_block: None,
            caret_line: 0,
            dark: None,
            reader: reader::Reader::new(),
            own_media_gen: 0,
            latest_src: None,
            shown_src: None,
            stub_sent: None,
            stub_gen: 0,
            guards,
            #[cfg(test)]
            loads: 0,
        }
    }

    pub fn stats(&self) -> Option<&Stats> {
        self.latest.as_ref().map(|(_, r)| &r.stats)
    }

    /// The fallback message, when the WebView couldn't be created.
    pub fn failed(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    fn push(&mut self) {
        let Some((key, out)) = self.latest.clone() else {
            return;
        };
        let mut slot = self.slot.borrow_mut();
        if slot.surface.is_none() {
            return;
        }
        if self.page.as_ref() != Some(&key) {
            let base = self.base_href();
            let body = with_highlight(
                &blyg_render::article_html(key.kind, &out.html, None, None),
                key.highlight,
            );
            let page = blyg_render::page_shell_with(
                &self.theme.css,
                &body,
                &ShellOpts {
                    title: "Preview".into(),
                    base_href: base,
                    lang: Some(crate::prefs::page_lang()), // --- lang ---
                    ..Default::default()
                },
            );
            slot.with(|s| s.load(&page));
            self.page = Some(key);
            self.ready = false;
            self.shown_html = Some(out.html);
            self.shown_src = self.latest_src.clone();
            self.stub_sent = None; // a new document: told again once ready
            self.scrolled_block = None;
            #[cfg(test)]
            {
                self.loads += 1;
            }
        } else if self.ready && self.shown_html.as_deref() != Some(out.html.as_str()) {
            slot.with(|s| s.eval(&webview::patch_js(&out.html)));
            if crate::dev_flags::get().timing {
                slot.with(|s| s.probe());
            }
            self.shown_html = Some(out.html);
            self.shown_src = self.latest_src.clone();
        } else if self.shown_html.as_deref() == Some(out.html.as_str()) {
            // The same page for an edit that changed nothing it shows.
            self.shown_src = self.latest_src.clone();
        }
    }

    /// --- stub quotes --- The page as a stub selection is checked against:
    /// its number, the text it shows and its HTML, when it is loaded and has
    /// been told (see `stub_sent`).
    pub(crate) fn stub_page(&self) -> Option<StubPage<'_>> {
        let (_, src) = self.stub_sent.as_ref().filter(|_| self.ready)?;
        Some(StubPage {
            gen_: self.stub_gen,
            src: src.as_deref()?,
            html: self.shown_html.as_deref()?,
        })
    }

    fn base_href(&self) -> Option<String> {
        self.theme_for
            .clone()
            .flatten()
            .map(|b| format!("{}/", b.trim_end_matches('/')))
    }

    /// The `[data-line]` block for a source line.
    pub fn block_for_line(line_map: &[(usize, usize)], line: usize) -> Option<usize> {
        line_map
            .iter()
            .take_while(|(l, _)| *l <= line)
            .last()
            .or(line_map.first())
            .map(|(_, b)| *b)
    }

    /// The newest render was made from the text on screen (`len` bytes of
    /// it). Until a render catches up with an edit, its line map is stale:
    /// a new line shifts every block after the caret down one, so the map
    /// would name the next block and the preview would scroll there, then
    /// back once the render landed (pressing ⏎ twice to start a paragraph
    /// bounced it down and up). Any edit changes the length, bar a
    /// same-length replacement, which leaves line breaks where they were.
    fn renders(&self, len: usize) -> bool {
        self.latest_src.as_ref().is_some_and(|s| s.len() == len)
    }

    fn sync_scroll(&mut self) {
        if !self.ready {
            return;
        }
        let Some((_, out)) = &self.latest else {
            return;
        };
        let Some(block) = Self::block_for_line(&out.line_map, self.caret_line) else {
            return;
        };
        if self.scrolled_block != Some(block) {
            self.scrolled_block = Some(block);
            self.slot
                .borrow_mut()
                .with(|s| s.eval(&webview::scroll_js(block)));
        }
    }
}

/// --- stub quotes --- The editor preview as it stands, for checking a
/// selection it reported (`reading::stub_bar::pick_passage`).
#[derive(Debug, Clone, Copy)]
pub struct StubPage<'a> {
    /// The number the page was given with this text.
    pub gen_: u64,
    /// The Markdown the page was rendered from.
    pub src: &'a str,
    /// The page's `.item-content`.
    pub html: &'a str,
}

/// `N thing(s)`.
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The status bar's counts: quotes, AI spans, videos, images (zeros left out).
pub fn stats_label(s: &Stats) -> Option<String> {
    let parts: Vec<String> = [
        (s.quotes, "quote", "quotes"),
        (s.links, "link", "links"),
        (s.ai_spans, "AI span", "AI spans"),
        (s.videos, "video", "videos"),
        (s.images, "image", "images"),
    ]
    .into_iter()
    .filter(|(n, ..)| *n > 0)
    .map(|(n, one, many)| count(n, one, many))
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// "⚠ N quote(s) and M link(s) can't be resolved" (publish would refuse them).
pub fn unresolved_warning(s: &Stats) -> Option<String> {
    // Decision #102: a fragment's `![[id]]` line isn't a quote that failed
    // to resolve; it can't be one at all.
    let in_fragment = |u: &&blyg_render::Unresolved| {
        u.reason == blyg_render::UnresolvedReason::DirectiveInFragment
    };
    let fragment_lines = s.unresolved.iter().filter(in_fragment).count();
    let quotes = s
        .unresolved
        .iter()
        .filter(|u| !in_fragment(u) && u.directive.starts_with('!'))
        .count();
    let links = s.unresolved.len() - quotes - fragment_lines;
    let parts: Vec<String> = [(quotes, "quote", "quotes"), (links, "link", "links")]
        .into_iter()
        .filter(|(n, ..)| *n > 0)
        .map(|(n, one, many)| count(n, one, many))
        .collect();
    let unresolved =
        (!parts.is_empty()).then(|| format!("⚠ {} can't be resolved", parts.join(" and ")));
    let fragment = (fragment_lines > 0)
        .then(|| "⚠ A fragment can't quote: make this a thread, or link it with [[id]]".into());
    match (fragment, unresolved) {
        (Some(a), Some(b)) => Some(format!("{a} · {b}")),
        (a, b) => a.or(b),
    }
}

/// Decision #60: an own-line `![[id]]` left in generated text is a real
/// quote once published, and notifies the quoted blyg. Say so before
/// publishing when the scope's instruction never named it (usually a model
/// echoing a directive).
/// --- tangle --- A new-item span in a fragment (the studio refuses it:
/// "tangling makes a thread; switch this draft to a thread").
pub const TANGLE_IN_FRAGMENT: crate::platform_text::Text = crate::platform_text::ui_text(
    "⚠ ![[+ …]] and [[+ …]] make new items only in a thread. Press ⌃⌘T to switch this draft to a thread.",
);

/// --- maths --- Formulas that don't parse, each with why: publish would
/// refuse them, so the publish step names them and waits.
pub fn math_error_warning(errors: &[blyg_render::math::MathError]) -> Option<String> {
    let lines: Vec<String> = errors
        .iter()
        .map(|e| format!("⚠ This formula doesn't parse: {} ({})", e.formula, e.reason))
        .collect();
    (!lines.is_empty()).then(|| format!("{}\nFix it to publish.", lines.join("\n")))
}

pub fn echoed_quote_warning(md: &str) -> Option<String> {
    let ids = blyg_render::unrequested_output_directives(md);
    let n = ids.len();
    (n > 0).then(|| {
        let list: Vec<String> = ids.iter().map(|id| format!("![[{id}]]")).collect();
        format!(
            "⚠ Generated text has {} on its own line, which its instruction didn't ask for. \
             Publishing quotes {} and notifies the author.",
            list.join(", "),
            if n == 1 { "it" } else { "them" }
        )
    })
}

fn render_opts(base_url: Option<&str>, item: Option<&Item>) -> RenderOpts {
    RenderOpts {
        mount: base_url
            .map(|b| b.trim_end_matches('/').to_string())
            .unwrap_or_else(|| "/blyg".into()),
        self_id: item.and_then(|i| i.server_id.as_ref()).map(|s| s.0.clone()),
        ..RenderOpts::default()
    }
}

/// Everything a render needs besides the text: the options, and a snapshot
/// of the local store as the resolver (only when the text quotes anything).
/// For a render now, on this thread; the preview's renders build theirs
/// on the render thread (`prepare_lazy`).
fn prepare(backend: &dyn Backend, item: Option<&Item>, md: &str) -> (StoreResolver, RenderOpts) {
    let base = backend.base_url();
    let opts = render_opts(base.as_deref(), item);
    let resolver = if md.contains("[[") {
        StoreResolver::snapshot(backend, &opts.mount).publishing(opts.self_id.as_deref())
    } else {
        StoreResolver::empty(&opts.mount)
    };
    (resolver, opts)
}

/// `prepare` for the preview, run on its render thread: the resolver looks
/// up only the ids the render asks for (`StoreResolver::lazy`), so nothing
/// is copied and the UI thread never touches the store for it.
fn prepare_lazy(
    backend: &std::sync::Arc<dyn Backend>,
    item: Option<&Item>,
    md: &str,
) -> (StoreResolver, RenderOpts) {
    let base = backend.base_url();
    let opts = render_opts(base.as_deref(), item);
    let resolver = if md.contains("[[") {
        StoreResolver::lazy(backend.clone(), &opts.mount).publishing(opts.self_id.as_deref())
    } else {
        StoreResolver::empty(&opts.mount)
    };
    (resolver, opts)
}

/// Render a working copy with the local store as the resolver.
pub fn render_doc(backend: &dyn Backend, item: Option<&Item>, md: &str) -> Rendered {
    let (resolver, opts) = prepare(backend, item, md);
    let kind = render_kind(item.map_or(blyg_core::Kind::Fragment, |i| i.kind));
    let mut out = blyg_render::render_preview(md, kind, &resolver, &opts);
    with_local_images(backend, md, &mut out);
    with_clip_stand_ins(&mut out);
    out
}

/// --- video clips --- The preview loads no media (`media-src 'none'`):
/// each clip is drawn as the reader draws one, a link to it with its
/// poster and the word "Video" (`sanitize::clip_stand_ins`).
fn with_clip_stand_ins(out: &mut Rendered) {
    if out.html.contains("<video") {
        out.html = sanitize::clip_stand_ins(&out.html);
    }
}

/// The blyg's own draft media is private (studio 0.28) and the WebView
/// reads images anonymously: inline the ones only the owner can read.
fn with_own_media(backend: &std::sync::Arc<dyn Backend>, out: &mut Rendered) {
    let Some(base) = backend.base_url() else {
        return;
    };
    if !out.html.contains("/media/") {
        return;
    }
    let origin = |u: &str| url::Url::parse(u).ok().map(|u| u.origin());
    let Some(own_origin) = origin(&base) else {
        return;
    };
    let b = backend.clone();
    let fetch: crate::images::OwnFetch =
        std::sync::Arc::new(move |u: &str| b.fetch_own_media(u).map_err(|e| e.to_string()));
    out.html = local_media::inline_srcs(&out.html, |u| {
        if !u.contains("/media/") || origin(u).as_ref() != Some(&own_origin) {
            return None;
        }
        match crate::images::own_media(u, &fetch) {
            crate::images::OwnMedia::Private(p) => Some(p),
            _ => None,
        }
    });
}

/// The post's own highlight class, as pages.ts `highlightClass` gives it:
/// `gen-on` for show, `gen-off` for hide. On `default` the blyg's
/// style.css decides; when that default is on, `gen-on` says the same, so
/// a cached theme from before the default rule still shows it.
fn highlight_class(it: &Item) -> Option<bool> {
    use blyg_core::HighlightMode as M;
    match it.highlight_mode {
        Some(M::Show) => Some(true),
        Some(M::Hide) => Some(false),
        _ => it.highlight.then_some(true),
    }
}

/// The `<article>` with the post's highlight class (see [`highlight_class`]).
fn with_highlight(article: &str, on: Option<bool>) -> String {
    let Some(on) = on else {
        return article.to_string();
    };
    let class = if on { "gen-on" } else { "gen-off" };
    let mut out = article.to_string();
    for kind in ["fragment", "thread"] {
        let from = format!("<article class=\"{kind}\"");
        if out.starts_with(&from) {
            out.replace_range(..from.len(), &format!("<article class=\"{kind} {class}\""));
            break;
        }
    }
    out
}

/// Scratch-note images (`blyg-local:…`) only exist on this Mac: inline them.
fn with_local_images(backend: &dyn Backend, md: &str, out: &mut Rendered) {
    if md.contains(blyg_core::scratch_media::SCHEME) {
        out.html = local_media::inline_images(&out.html, |u| backend.scratch_media_file(u));
    }
}

// ================================================================ MainView hooks

impl MainView {
    /// Wire the preview's events into the view (called once from `new`).
    pub(super) fn studio_init(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(rx) = self.studio.events_rx.take() {
            self._tasks.push(cx.spawn_in(window, async move |this, cx| {
                while let Ok(ev) = rx.recv().await {
                    if this
                        .update_in(cx, |v, window, cx| v.studio_event(ev, window, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            }));
        }
        if let Some(rx) = self.studio.reader.events_rx.take() {
            self._tasks.push(cx.spawn_in(window, async move |this, cx| {
                while let Ok(ev) = rx.recv().await {
                    if this
                        .update_in(cx, |v, window, cx| v.reader_event(ev, window, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            }));
        }
        self._subs
            .push(cx.observe(&self.editor, |this, editor, cx| {
                let ed = editor.read(cx);
                let line = ed.cursor_position().line as usize;
                if line != this.studio.caret_line {
                    this.studio.caret_line = line;
                    // Only with a line map for the text on screen: the render
                    // scrolls the preview itself when it lands.
                    if this.studio.renders(ed.text().len()) {
                        this.studio.sync_scroll();
                    }
                }
            }));
        if self.studio.view.preview_visible() {
            self.studio_refresh(true, cx);
        }
    }

    fn studio_event(&mut self, ev: SurfaceEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            SurfaceEvent::Ready => {
                self.studio.ready = true;
                self.studio.push();
                self.studio.sync_scroll();
                self.studio_stub_sync();
                if crate::dev_flags::get().timing {
                    let frame = self.studio.slot.borrow().frame;
                    println!("preview-ready frame={frame:?}");
                    self.studio.slot.borrow_mut().with(|s| s.probe());
                }
            }
            SurfaceEvent::JumpToLine(line) => {
                self.studio.slot.borrow_mut().with(|s| s.focus_parent());
                if self.current.is_some() {
                    self.studio.caret_line = line;
                    self.studio.scrolled_block = None;
                    self.mode = Mode::Edit;
                    self.editor.update(cx, |s, cx| {
                        let last = s.value().matches('\n').count();
                        let pos = gpui_kit::base::input::Position {
                            line: line.min(last) as u32,
                            character: 0,
                        };
                        s.set_cursor_position(pos, window, cx);
                    });
                    cx.notify();
                }
            }
            SurfaceEvent::Refocus => {
                self.studio.slot.borrow_mut().with(|s| s.focus_parent());
                if self.mode == Mode::Edit {
                    self.editor.update(cx, |s, cx| s.focus(window, cx));
                }
            }
            SurfaceEvent::Escape => self.escape_from_web_view(window, cx), // --- esc ---
            SurfaceEvent::OpenUrl(url) => cx.open_url(&url),
            SurfaceEvent::OpenOrigin(origin) => self.open_profile(origin, window, cx),
            // --- quote targets --- in the studio preview, still the profile.
            SurfaceEvent::OpenQuote { origin, .. } => self.open_profile(origin, window, cx),
            SurfaceEvent::PageEnd => {} // --- reader folders --- (the reader's)
            SurfaceEvent::Places(_) => {} // --- a11y --- (the reader's)
            // --- selection --- the preview shows no pill (it is your own
            // draft, the one a quote would go into).
            SurfaceEvent::Selected(_) | SurfaceEvent::QuoteSelection => {}
            // --- stub quotes --- a passage selected in one of the stub's
            // quotes (studio 0.49): offered by the stub bar.
            SurfaceEvent::StubSelection(pick) => self.stub_selected(pick, cx),
        }
    }

    /// --- stub quotes --- Tell the page the open stub's target and the text
    /// it now shows, when either changed (a new number each time).
    fn studio_stub_sync(&mut self) {
        if !self.studio.ready {
            return;
        }
        let now = (self.stub_target().is_some(), self.studio.shown_src.clone());
        if self.studio.stub_sent.as_ref() == Some(&now) {
            return;
        }
        self.studio.stub_gen += 1;
        let js = webview::stub_js(now.0, self.studio.stub_gen);
        self.studio.stub_sent = Some(now);
        self.studio.slot.borrow_mut().with(|s| s.eval(&js));
    }

    /// --- stub quotes --- `BLYGGER_DEMO=rd-stub-select`: select the first
    /// sentence of the preview's first quote box, as a drag would (inside
    /// the page; no OS input).
    pub(crate) fn studio_demo_select_passage(&mut self) {
        const JS: &str = r#"(function () {
  var p = document.querySelector(".item-content blockquote.blyg-transclusion p:not(.provenance)");
  if (!p) return;
  var w = document.createTreeWalker(p, NodeFilter.SHOW_TEXT), t = w.nextNode();
  if (!t) return;
  var n = t.textContent.indexOf("."), r = document.createRange();
  r.setStart(t, 0);
  r.setEnd(t, n > 0 ? n + 1 : Math.min(40, t.textContent.length));
  var s = window.getSelection();
  s.removeAllRanges();
  s.addRange(r);
})();"#;
        self.studio.slot.borrow_mut().with(|s| s.eval(JS));
    }

    /// `rd-maths-quote`: select the quote box's whole first paragraph,
    /// formula and all.
    pub(crate) fn studio_demo_select_paragraph(&mut self) {
        const JS: &str = r#"(function () {
  var p = document.querySelector(".item-content blockquote.blyg-transclusion p:not(.provenance)");
  if (!p) return;
  var r = document.createRange();
  r.selectNodeContents(p);
  var s = window.getSelection();
  s.removeAllRanges();
  s.addRange(r);
})();"#;
        self.studio.slot.borrow_mut().with(|s| s.eval(JS));
    }

    /// --- stub quotes --- Drop the preview's selection (it was quoted).
    pub(crate) fn studio_stub_clear(&mut self) {
        self.studio
            .slot
            .borrow_mut()
            .with(|s| s.eval(webview::STUB_CLEAR_JS));
    }

    /// Switch modes (⌘1/⌘2/⌘3/⌃⌘E) and remember the choice.
    pub(super) fn studio_set_view(&mut self, view: ViewMode, cx: &mut Context<Self>) {
        if view == self.studio.view {
            return;
        }
        let was = self.studio.view.preview_visible();
        self.studio.view = view;
        save_view(self.studio.data_dir.as_deref(), view);
        if view.preview_visible() && !was {
            self.studio_refresh(true, cx);
        }
        cx.notify();
    }

    /// View › Write, List + Editor + Preview and Full Editor, on the main
    /// window's root (`app.rs`).
    pub(in crate::app) fn studio_view_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(cx.listener(Self::view_write))
            .on_action(cx.listener(Self::view_split))
            .on_action(cx.listener(Self::view_studio))
    }

    pub(super) fn view_write(&mut self, _: &ViewWrite, _: &mut Window, cx: &mut Context<Self>) {
        self.studio_set_view(ViewMode::Write, cx);
    }

    pub(super) fn view_split(&mut self, _: &ViewSplit, _: &mut Window, cx: &mut Context<Self>) {
        self.studio_set_view(ViewMode::Split, cx);
    }

    pub(super) fn view_studio(&mut self, _: &ViewStudio, _: &mut Window, cx: &mut Context<Self>) {
        self.studio_set_view(ViewMode::Studio, cx);
    }

    /// The working copy changed (or another item was selected): re-render,
    /// after a typing pause unless `now`.
    pub(super) fn studio_refresh(&mut self, now: bool, cx: &mut Context<Self>) {
        if !self.studio.view.preview_visible() {
            // Rendered again when the preview comes back.
            self.studio.latest = None;
            self.studio.requested = None;
            self.studio.render_task = None;
            return;
        }
        // A keystroke's refresh doesn't ask after the blyg's theme (that
        // reads the store): the blyg can't change while you type, and the
        // next immediate refresh (another post, a view change) checks.
        if now || self.studio.theme_for.is_none() {
            self.studio_theme(cx);
        }
        let item = self.current.clone();
        let md = if item.is_some() {
            self.editor.read(cx).value().to_string()
        } else {
            String::new()
        };
        let key = self.studio_key();
        self.studio.requested = Some(key.clone());
        let backend = self.backend.clone();
        let live = crate::connection::mode(cx) == Some(crate::connection::Mode::Live);
        self.studio.own_media_gen = crate::images::own_media_gen();
        self.studio.render_gen += 1;
        let gen_ = self.studio.render_gen;
        let delay = if now { None } else { Some(DEBOUNCE) };
        let src = md.clone();
        self.studio.render_task = Some(cx.spawn(async move |this, cx| {
            if let Some(d) = delay {
                cx.background_executor().timer(d).await;
            }
            let out = cx
                .background_spawn(async move {
                    let (resolver, opts) = prepare_lazy(&backend, item.as_ref(), &md);
                    let mut out = blyg_render::render_preview(&md, key.kind, &resolver, &opts);
                    with_local_images(&*backend, &md, &mut out);
                    with_clip_stand_ins(&mut out);
                    if live {
                        with_own_media(&backend, &mut out);
                    }
                    out
                })
                .await;
            let _ = this.update(cx, |v, cx| {
                if v.studio.render_gen == gen_ {
                    v.studio.latest = Some((key, out));
                    v.studio.latest_src = Some(src);
                    v.studio.push();
                    v.studio.sync_scroll();
                    v.studio_stub_sync();
                    cx.notify();
                }
            });
        }));
    }

    /// Load the blyg's theme once per connection: the cache at once, then a
    /// fresh copy in the background (never in fake mode, never with a token).
    fn studio_theme(&mut self, cx: &mut Context<Self>) {
        let base = self.backend.base_url();
        if self.studio.theme_for.as_ref() == Some(&base) {
            return;
        }
        self.studio.theme_for = Some(base.clone());
        let data_dir = self.studio.data_dir.clone();
        let theme = style_cache::initial(data_dir.as_deref(), base.as_deref());
        self.studio_set_theme(theme);
        let fake = matches!(
            crate::connection::mode(cx),
            Some(crate::connection::Mode::Fake) | None
        );
        let Some(base) = base.filter(|_| !fake) else {
            return;
        };
        self.studio.theme_task = Some(cx.spawn(async move |this, cx| {
            let b = base.clone();
            let theme = cx
                .background_spawn(async move {
                    let client = blyg_core::api::public::PublicClient::new();
                    style_cache::refresh(&client, data_dir.as_deref(), &b)
                })
                .await;
            let _ = this.update(cx, |v, cx| {
                if v.studio.theme_for.as_ref() == Some(&Some(base))
                    && v.studio.theme.css != theme.css
                {
                    v.studio_set_theme(theme);
                    v.studio_refresh(true, cx);
                }
            });
        }));
    }

    fn studio_key(&self) -> PageKey {
        PageKey {
            item: self.current.as_ref().map(|i| i.local_id.clone()),
            kind: render_kind(
                self.current
                    .as_ref()
                    .map_or(blyg_core::Kind::Fragment, |i| i.kind),
            ),
            theme_gen: self.studio.theme_gen,
            highlight: self.current.as_ref().and_then(highlight_class),
        }
    }

    fn studio_set_theme(&mut self, theme: Theme) {
        if theme != self.studio.theme {
            self.studio.theme = theme;
            self.studio.theme_gen += 1;
        }
    }

    /// Per frame, before layout: create the WebView the first time it's
    /// needed, and hide it whenever the pane isn't on screen or a sheet is
    /// open (a native view would sit on top of GPUI's sheets).
    pub(super) fn studio_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The Reading screen's body first: where it shows, this one doesn't.
        self.reader_frame(window, cx);
        let wanted = self.studio.view.preview_visible();
        // Another item or kind (⌃⌘T, a sync) without an edit, or a private
        // image just arrived: render it now.
        if wanted
            && (self.studio.requested.as_ref() != Some(&self.studio_key())
                || self.studio.own_media_gen != crate::images::own_media_gen())
        {
            self.studio_refresh(true, cx);
        }
        if wanted && self.studio.failed.is_none() && self.studio.slot.borrow().surface.is_none() {
            let factory: Factory = cx
                .try_global::<FactoryGlobal>()
                .map(|g| g.0.clone())
                .unwrap_or_else(webview::default_factory);
            match factory(window, self.studio.events.clone()) {
                Ok(surface) => {
                    self.studio.slot.borrow_mut().surface = Some(surface);
                    self.studio.page = None;
                    // A new web view follows the OS until told: send it
                    // the theme's light/dark (noted before it existed).
                    self.studio.dark = None;
                    self.studio.push();
                }
                Err(msg) => {
                    eprintln!("blygger: {msg}");
                    self.studio.failed = Some(msg)
                }
            }
        }
        let dark = self.palette.dark;
        if self.studio.dark != Some(dark) {
            self.studio.dark = Some(dark);
            self.studio.slot.borrow_mut().with(|s| s.set_dark(dark));
        }
        let mut slot = self.studio.slot.borrow_mut();
        // Anything drawn over (or instead of) the preview pane: GPUI sheets, AI
        // overlays, the reading screens and their sheets, and your own post's
        // history (⌘Y), whose body is the reader's WebView.
        slot.suppressed = self.sheet.is_open()
            || self.ai.has_overlay()
            || self.ext.has_overlay() // --- extensions ---
            || self.reading.sheet.is_some()
            || self.profile_sheet_open() // --- profiles ---
            || !matches!(self.reading.view, super::reading::View::Posts)
            || self.reading.own.is_some()
            || self.studio.reader.active();
        if !wanted || slot.suppressed {
            slot.hide();
        }
    }

    /// The preview pane: the WebView is placed over this element's bounds.
    pub(super) fn studio_pane(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let base = div()
            .id("preview-pane")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .rule_l(p)
            .bg(p.bg);
        if let Some(msg) = self.studio.failed().map(str::to_string) {
            return base
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.))
                .text_color(p.muted)
                .ui_text(TextSize::Body)
                .font_family(self.theme.chrome_font(&self.prefs))
                .child(crate::app::bars::pane_words(msg, self.prefs.ui_scale))
                .into_any_element();
        }
        let slot = self.studio.slot.clone();
        let page = canvas(
            |bounds, _, _| bounds,
            move |_, bounds, window, _| {
                slot.borrow_mut()
                    .place(bounds, window.content_mask().bounds)
            },
        );
        // --- studio 0.71 --- under the page, what its generated text read
        // (the studio's TK panel lists it; the page itself never shows it).
        match self.render_tk_read(cx) {
            None => base.child(page.size_full()).into_any_element(),
            Some(read) => base
                .flex()
                .flex_col()
                .child(page.w_full().flex_1().min_h_0())
                .child(
                    div()
                        .id("preview-tk-read")
                        .flex_none()
                        // The list scrolls inside itself (`READ_LIST_MAX_H`).
                        .px(px(16.))
                        .pt(px(8.))
                        .rule_t(p)
                        .font_family(self.theme.chrome_font(&self.prefs))
                        .child(read),
                )
                .into_any_element(),
        }
    }

    /// The status bar's preview segment (preview modes only).
    pub(super) fn studio_status(&self, p: &Palette) -> Option<AnyElement> {
        if !self.studio.view.preview_visible() || self.current.is_none() {
            return None;
        }
        let stats = self.studio.stats()?;
        let label = stats_label(stats);
        let warn = unresolved_warning(stats);
        if label.is_none() && warn.is_none() {
            return None;
        }
        Some(
            div()
                .id("studio-stats")
                .map(super::chrome::gives_way)
                .flex()
                .gap(px(10.))
                .children(label.map(|l| div().map(super::chrome::cut_short).child(l)))
                .when_some(warn, |d, w| {
                    d.child(
                        div()
                            .map(super::chrome::cut_short)
                            .text_color(self.palette.on_status_text(p.warn))
                            .child(w),
                    )
                })
                .into_any_element(),
        )
    }

    /// The publish sheet's warning about quotes and links publish would
    /// refuse, and about quotes generated text would add (decision #60).
    /// What [`Self::studio_publish_block`] holds comes first.
    pub(super) fn studio_publish_warning(&self, cx: &App) -> Option<String> {
        let item = self.current.as_ref()?;
        let md = self.editor.read(cx).value();
        let (block, unresolved) = self.publish_checks(item, &md);
        let echoed = (item.kind == blyg_core::Kind::Thread && md.contains("[["))
            .then(|| echoed_quote_warning(&md))
            .flatten();
        let lines: Vec<String> = [block, unresolved, echoed].into_iter().flatten().collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// Why ⏎ in the publish sheet waits (user testing, W2 and W3): a
    /// formula that doesn't parse, or a new-item span in a fragment. The
    /// blyg would refuse either; here it's said before anything is sent.
    pub(crate) fn studio_publish_block(&self, cx: &App) -> Option<String> {
        let item = self.current.as_ref()?;
        let md = self.editor.read(cx).value();
        self.publish_checks(item, &md).0
    }

    /// (what holds publish, the unresolved quotes and links), from the
    /// preview's render when it is of this text, else a render now.
    fn publish_checks(&self, item: &Item, md: &str) -> (Option<String>, Option<String>) {
        let fragment_span = (item.kind == blyg_core::Kind::Fragment
            && !blyg_render::tangle::parse_tangles(md).spans.is_empty())
        .then(|| TANGLE_IN_FRAGMENT.get().to_string());
        if !md.contains("[[") && !md.contains('$') {
            return (fragment_span, None);
        }
        let fresh;
        let stats = match &self.studio.latest {
            Some((_, out)) if self.studio.latest_src.as_deref() == Some(md) => &out.stats,
            _ => {
                fresh = render_doc(&*self.backend, Some(item), md);
                &fresh.stats
            }
        };
        let maths = math_error_warning(&stats.math_errors);
        let block: Vec<String> = [fragment_span, maths].into_iter().flatten().collect();
        let unresolved = md
            .contains("[[")
            .then(|| unresolved_warning(stats))
            .flatten();
        ((!block.is_empty()).then(|| block.join("\n")), unresolved)
    }

    /// `BLYGGER_DEMO=studio`: the sample thread in the full editor.
    pub(super) fn studio_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let md = crate::fake::studio_sample();
        if let Ok(id) = self.backend.create_draft(blyg_core::Kind::Thread, &md) {
            let results = self.backend.search("");
            self.list.refresh(results);
            self.open(&id, window, cx);
            self.editor.update(cx, |s, cx| {
                s.set_cursor_position(
                    gpui_kit::base::input::Position {
                        line: 2,
                        character: 0,
                    },
                    window,
                    cx,
                )
            });
        }
        self.studio_set_view(ViewMode::Studio, cx);
    }

    /// Where a toast goes so the native preview doesn't cover it.
    pub(super) fn studio_toast_right(&self) -> Pixels {
        if let Some(r) = self.studio.reader.toast_right() {
            return r;
        }
        let slot = self.studio.slot.borrow();
        match (slot.visible, slot.frame) {
            // --- ux 0.29 --- from the view's left edge: its width alone
            // left out the drawers and tab bar right of it, and the toast's
            // end went under the view.
            (true, Some(f)) => toast_right_of(self.nearby.window.width, f.origin.x),
            _ => px(14.),
        }
    }
}

/// A toast's right inset in a window `window_w` wide that keeps it clear of
/// a native view whose left edge is at `left` (the view draws over it).
pub(crate) fn toast_right_of(window_w: Pixels, left: Pixels) -> Pixels {
    (window_w - left).max(px(0.)) + px(14.)
}

#[cfg(test)]
mod tests {
    use super::{Stats, Studio, ViewMode, load_view, save_view, stats_label, unresolved_warning};

    /// --- video clips --- The preview loads no media (its CSP): a clip
    /// is drawn as the stand-in the reader shows, a link to it.
    #[test]
    fn a_clip_in_the_preview_is_a_stand_in() {
        let fake = crate::fake::FakeBackend::with_timing(crate::fake::Timing::instant());
        let out = super::render_doc(
            &fake,
            None,
            "A walk.\n\n![the harbour](https://blyg.example.com/media/01k2/aaaa.mp4)\n",
        );
        assert!(!out.html.contains("<video"), "{}", out.html);
        assert!(
            out.html
                .contains("href=\"https://blyg.example.com/media/01k2/aaaa.mp4\""),
            "{}",
            out.html
        );
        assert!(out.html.contains("Video"), "{}", out.html);
    }

    #[test]
    fn modes() {
        use ViewMode::*;
        assert!(Write.list_visible() && !Write.preview_visible());
        assert!(Split.list_visible() && Split.preview_visible());
        assert!(!Studio.list_visible() && Studio.preview_visible());
        assert!(!Focus.list_visible() && !Focus.preview_visible());
        assert_eq!(Write.toggle_preview(), Split);
        assert_eq!(Split.toggle_preview(), Write);
        assert_eq!(Studio.toggle_preview(), Focus);
        assert_eq!(Focus.toggle_preview(), Studio);
        for m in [Write, Split, Studio, Focus] {
            assert_eq!(ViewMode::parse(m.as_str()), Some(m));
        }
        assert_eq!(ViewMode::parse("zen"), None);
    }

    #[test]
    fn the_mode_is_remembered_in_app_state() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_view(Some(dir.path())), ViewMode::Write);
        save_view(Some(dir.path()), ViewMode::Studio);
        assert_eq!(load_view(Some(dir.path())), ViewMode::Studio);
        let state = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
        assert!(state.contains("\"studio\""), "{state}");
        assert_eq!(load_view(None), ViewMode::Write);
    }

    #[test]
    fn blocks_for_lines() {
        let map = [(0, 0), (2, 1), (5, 2)];
        assert_eq!(Studio::block_for_line(&map, 0), Some(0));
        assert_eq!(Studio::block_for_line(&map, 1), Some(0));
        assert_eq!(Studio::block_for_line(&map, 2), Some(1));
        assert_eq!(Studio::block_for_line(&map, 99), Some(2));
        assert_eq!(Studio::block_for_line(&[(3, 0)], 1), Some(0));
        assert_eq!(Studio::block_for_line(&[], 1), None);
    }

    #[test]
    fn status_labels() {
        let mut s = Stats::default();
        assert_eq!(stats_label(&s), None);
        assert_eq!(unresolved_warning(&s), None);
        s.quotes = 2;
        s.ai_spans = 1;
        s.images = 3;
        assert_eq!(
            stats_label(&s).as_deref(),
            Some("2 quotes · 1 AI span · 3 images")
        );
        s.unresolved.push(blyg_render::Unresolved {
            line: 4,
            directive: "![[x]]".into(),
            reason: blyg_render::UnresolvedReason::UnknownItem,
        });
        assert_eq!(
            unresolved_warning(&s).as_deref(),
            Some("⚠ 1 quote can't be resolved")
        );
        s.unresolved.push(s.unresolved[0].clone());
        assert_eq!(
            unresolved_warning(&s).as_deref(),
            Some("⚠ 2 quotes can't be resolved")
        );
        s.unresolved.push(blyg_render::Unresolved {
            line: 5,
            directive: "[[x]]".into(),
            reason: blyg_render::UnresolvedReason::UnknownItem,
        });
        assert_eq!(
            unresolved_warning(&s).as_deref(),
            Some("⚠ 2 quotes and 1 link can't be resolved")
        );
        // Decision #102: a fragment's directive line is said as what it is.
        s.unresolved.push(blyg_render::Unresolved {
            line: 7,
            directive: "![[x]]".into(),
            reason: blyg_render::UnresolvedReason::DirectiveInFragment,
        });
        assert_eq!(
            unresolved_warning(&s).as_deref(),
            Some(
                "⚠ A fragment can't quote: make this a thread, or link it with [[id]] · \
                 ⚠ 2 quotes and 1 link can't be resolved"
            )
        );
        s.links = 1;
        assert!(stats_label(&s).unwrap().contains("1 link"));
    }
}
