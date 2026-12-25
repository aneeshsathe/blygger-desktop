//! The reading stream (issue #1), the reading screen's default mode: one
//! native timeline, newest first, drawn from each post's Markdown with GPUI
//! text (no WebView per post) in a virtualized `list`.
//!
//! - Fragments show in full; threads show their title, about four lines and
//!   "Read more". A quote (`![[id]]`) is a grey box with the quoted text when
//!   it's held here. Images and embeds are compact placeholders.
//! - j/k (↑/↓) select; ⏎ / Space / "Read more" open the post in a side pane
//!   (the sanitized WebView reader, with its version pill and actions); esc
//!   closes it. The stream keeps its place.
//! - A post counts as read as the blyg's "Count an entry as read" says
//!   (`count_read`): on screen for a second (`stream_vm::ReadTracker`), or
//!   when opened in the pane, or only by hand. Unread posts get a dot, never
//!   a count.
//! - The search (⌘F, `/`) filters the stream like the list.

use crate::a11y::GrowHit as _;
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _, len};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use blyg_core::{Kind, ReadingItem};
use blyg_render::{Block, Span};
use gpui_kit::accesskit::Action;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::stream_vm::{self, ReadMode, ReadTracker};
use super::vm::{self, Key};
use super::{on_ax, on_view};
use crate::a11y::A11y as _;
use crate::app::MainView;
use crate::ax_reveal;
use crate::post_ax::{self, Node, Run};
use crate::theme::Rule;
use crate::theme_ext::Selected; // --- themes --- dividers

gpui_kit::actions!(blygger, [StreamMode, ReaderMode]);

/// How often the stream checks what's on screen.
const TICK: Duration = Duration::from_millis(250);

/// A card's date: what a click on it does (studio 0.70).
pub const OPEN_ENTRY: &str = "Open this post";

/// A drag over a post in the stream: the toast once it's open in the pane.
pub const SELECT_HERE: &str = "Select the passage in the post here";
pub const SELECT_HOW: crate::platform_text::Text =
    crate::platform_text::ui_text("Then ⇧⌘D, or the pill by the selection, quotes it");

/// A post's click as a `stream_vm::PostClick` (keyboard clicks select).
fn post_click_of(ev: &ClickEvent) -> stream_vm::PostClick {
    match ev {
        ClickEvent::Mouse(m) => {
            let (d, u) = (m.down.position, m.up.position);
            stream_vm::post_click(f32::from(u.x - d.x), f32::from(u.y - d.y), m.up.click_count)
        }
        _ => stream_vm::PostClick::Select,
    }
}

/// Parsed posts by (row, version, withdrawn).
type BlockCache = HashMap<(Key, u32, bool), Rc<Vec<Block>>>;

/// The stream's own state (inside `reading::State`).
pub struct Stream {
    pub list: ListState,
    pub tracker: ReadTracker,
    /// Parsed Markdown per post version, so a frame doesn't re-parse.
    blocks: RefCell<BlockCache>,
    timer: Option<Task<()>>,
    /// The rows (key, version) the list was last sized for.
    synced: Vec<(Key, u32)>,
    /// --- in response to --- what each drawn reply answers.
    pub(crate) irt: super::in_response::Cache,
}

impl Stream {
    pub fn new() -> Stream {
        Stream {
            list: ListState::new(0, ListAlignment::Top, px(600.)),
            tracker: ReadTracker::default(),
            blocks: RefCell::default(),
            timer: None,
            synced: Vec::new(),
            irt: Default::default(),
        }
    }

    /// Keep the list's item count (and measurements) in step with the shown
    /// rows, keeping the scroll position when posts only arrive on top.
    pub fn sync(&mut self, rows: &[ReadingItem], shown: &[usize]) {
        let now: Vec<(Key, u32)> = shown
            .iter()
            .filter_map(|&i| rows.get(i))
            .map(|r| (vm::key(r), r.version))
            .collect();
        if now == self.synced {
            return;
        }
        // --- in response to --- a target may be held now: ask again.
        self.irt.clear();
        let old = std::mem::take(&mut self.synced);
        let same_keys = now.len() == old.len() && now.iter().zip(&old).all(|(a, b)| a.0 == b.0);
        if same_keys {
            // Edited in place: those posts are unread again, and may be taller.
            for (ix, (a, b)) in now.iter().zip(&old).enumerate() {
                if a.1 != b.1 {
                    self.tracker.forget(&a.0);
                    self.list.remeasure_items(ix..ix + 1);
                }
            }
        } else if now.len() > old.len()
            && now[now.len() - old.len()..]
                .iter()
                .zip(&old)
                .all(|(a, b)| a.0 == b.0)
        {
            // New posts on top.
            self.list.splice(0..0, now.len() - old.len());
        } else {
            self.list.reset(now.len());
        }
        self.synced = now;
    }

    pub(crate) fn blocks_of(&self, r: &ReadingItem) -> Rc<Vec<Block>> {
        // --- split --- (pub)
        let tomb = r.state == "tombstone";
        let key = (vm::key(r), r.version, tomb);
        if let Some(b) = self.blocks.borrow().get(&key) {
            return b.clone();
        }
        let b = Rc::new(post_blocks(r));
        self.blocks.borrow_mut().insert(key, b.clone());
        b
    }
}

/// A post's blocks from its Markdown; an item held only as HTML (some
/// feeds) shows its text as paragraphs. A formula reads as text
/// ([`formulas_as_text`]).
pub(crate) fn post_blocks(r: &ReadingItem) -> Vec<Block> {
    let kind = match r.kind {
        Kind::Thread => blyg_render::Kind::Thread,
        Kind::Fragment => blyg_render::Kind::Fragment,
    };
    if !r.content_md.trim().is_empty() {
        let mut blocks = blyg_render::native_blocks(&r.content_md, kind);
        formulas_as_text(&mut blocks);
        return blocks;
    }
    html_paragraphs(&r.content_html)
        .into_iter()
        .map(|t| {
            Block::Para(vec![Span {
                text: t,
                ..Default::default()
            }])
        })
        .collect()
}

/// --- ux 0.28 --- The native blocks give a formula as its TeX in code
/// (`$e^{i\pi}$`, `$$…$$`, `blyg_render::math::written`): in a card that
/// reads as markup. Each becomes its text (`maths_text::tex_text`), in
/// italics as a formula is set; a code span the author wrote stays code.
pub(crate) fn formulas_as_text(blocks: &mut [Block]) {
    fn spans(s: &mut [Span]) {
        for s in s.iter_mut().filter(|s| s.code) {
            let t = s.text.as_str();
            let tex = t
                .strip_prefix("$$")
                .and_then(|t| t.strip_suffix("$$"))
                .or_else(|| t.strip_prefix('$').and_then(|t| t.strip_suffix('$')))
                .filter(|tex| !tex.trim().is_empty());
            if let Some(tex) = tex {
                s.text = super::maths_text::tex_text(tex);
                s.code = false;
                s.em = true;
            }
        }
    }
    for b in blocks {
        match b {
            Block::Para(s) | Block::Heading(_, s) => spans(s),
            Block::Quote(inner) => formulas_as_text(inner),
            Block::List { items, .. } => items.iter_mut().for_each(|i| formulas_as_text(i)),
            _ => {}
        }
    }
}

/// Paragraph texts of an HTML fragment (block tags split, the rest dropped).
pub(crate) fn html_paragraphs(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut tag = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let name = tag
                    .trim_start_matches('/')
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(
                    name.as_str(),
                    "p" | "br" | "div" | "li" | "h1" | "h2" | "h3" | "h4" | "blockquote" | "pre"
                ) {
                    let t = cur.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !t.is_empty() {
                        out.push(t);
                    }
                    cur.clear();
                }
            }
            c if in_tag => tag.push(c),
            c => cur.push(c),
        }
    }
    let t = cur.split_whitespace().collect::<Vec<_>>().join(" ");
    if !t.is_empty() {
        out.push(t);
    }
    out.into_iter()
        .map(|t| {
            t.replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&#39;", "'")
                .replace("&nbsp;", " ")
                .replace("&amp;", "&")
        })
        .collect()
}

/// --- a11y --- A card's name: a thread's title; a fragment by how it
/// starts, since its words are what is said next.
pub(crate) fn card_name(r: &ReadingItem) -> String {
    const WORDS: usize = 8;
    let title = vm::post_title(r);
    let mut words = title.split_whitespace();
    let start: Vec<&str> = words.by_ref().take(WORDS).collect();
    if r.kind == Kind::Thread || words.next().is_none() {
        return title;
    }
    format!("{}…", start.join(" "))
}

/// How far a post's body is drawn (`render_blocks`).
pub(crate) struct Drawn {
    /// Counts the runs and quote boxes, for their element ids.
    n: usize,
    // --- a11y --- (`MainView::with_said`)
    /// A screen reader is on: without one nothing below is worked out.
    on: bool,
    /// Where the post is drawn and which it is: starts its nodes' ids.
    pub(crate) root: String,
    /// Counts the nodes.
    said: usize,
    /// What the next text starts with: "• ", "Quote: ".
    lead: String,
    /// The list's row it is in, which its text scrolls. `None`: the pane
    /// beside the editor, which isn't a list.
    pub(crate) row: Option<ax_reveal::Row>,
}

impl Drawn {
    /// Plain text as a node, after what leads it.
    fn text(&mut self, text: &str) -> Vec<Node<Target>> {
        self.plain(text, post_ax::As::Text)
    }

    fn add_lead(&mut self, what: &str) {
        if self.on {
            post_ax::add_lead(&mut self.lead, what);
        }
    }

    /// A list item starts, with `marker`.
    fn item(&mut self, marker: &str) {
        if self.on {
            let marker = format!("{} ", marker.trim_end());
            self.lead = post_ax::item_lead(&self.lead, &marker);
        }
    }

    fn plain(&mut self, text: &str, how: post_ax::As) -> Vec<Node<Target>> {
        if !self.on {
            return Vec::new();
        }
        let run = Run {
            text: text.to_string(),
            to: None,
        };
        post_ax::nodes(&mut self.lead, vec![run], how)
    }
}

/// What a clickable run opens.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Target {
    Url(String),
    /// An `[[id]]` link: (origin, id).
    Post(String, String),
}

/// A link target as the stream opens it: absolute http(s)/mailto, or
/// resolved against the post's origin.
fn link_target(href: &str, origin: &str) -> Option<String> {
    let h = href.trim();
    let lower = h.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
    {
        return Some(h.to_string());
    }
    if lower.contains(':') && !lower.starts_with('/') {
        return None; // javascript:, data:, …
    }
    blyg_core::origin_url(origin, h.trim_start_matches('/'))
}

impl MainView {
    // ------------------------------------------------------------ mode

    /// ⌥⌘1 / ⌥⌘2 or the toggle: switch mode (and to the reading screen).
    pub(crate) fn set_read_mode(
        &mut self,
        mode: ReadMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.reading.mode != mode {
            self.reading.mode = mode;
            stream_vm::save_mode(self.reading_data_dir(cx).as_deref(), mode);
            // --- reader folders --- the Reader lists its source only; the
            // post open in the stream stays listed there.
            if let Some(k) = self.reading.sel.clone() {
                self.reading.sticky.insert(k);
            }
            self.reading.refilter();
        }
        if self.reading.view != super::View::Reading {
            self.show_view(super::View::Reading, window, cx);
        }
        if mode == ReadMode::Stream {
            self.ensure_stream_timer(window, cx);
            if let Some(ix) = self
                .reading
                .sel
                .as_ref()
                .and_then(|k| self.reading.shown_pos(k))
            {
                self.reading.stream.list.scroll_to_reveal_item(ix);
            }
        } else if let Some(ix) = self
            .reading
            .sel
            .as_ref()
            .and_then(|k| self.reading.shown_pos(k))
        {
            self.reading
                .list_scroll
                .scroll_to_item(ix, ScrollStrategy::Nearest);
        }
        window.focus(&self.reading.focus, cx);
        cx.notify();
    }

    fn reading_data_dir(&self, cx: &App) -> Option<std::path::PathBuf> {
        cx.try_global::<crate::connection::Connection>()
            .map(|c| c.data_dir.clone())
    }

    pub(super) fn stream_actions(&self, d: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &StreamMode, window, cx| {
            this.set_read_mode(ReadMode::Stream, window, cx)
        }))
        .on_action(cx.listener(|this, _: &ReaderMode, window, cx| {
            this.set_read_mode(ReadMode::Reader, window, cx)
        }))
    }

    /// The Stream | Reader segmented toggle in the reading header.
    pub(super) fn render_mode_toggle(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let seg = |m: ReadMode| {
            let on = self.reading.mode == m;
            // --- a11y --- a radio with its key (HIG 01:A2).
            crate::a11y::radio(
                SharedString::from(format!("reading.mode-{}", m.as_str())),
                m.label(),
                on,
            )
            .shortcut_of(match m {
                ReadMode::Stream => "StreamMode",
                ReadMode::Reader => "ReaderMode",
            })
            .debug_selector(move || format!("mode-{}", m.as_str()))
            .px(px(10.))
            .py(px(2.))
            .corner(self.theme.radii().button)
            .cursor_pointer()
            .when(on, |d| d.bg(p.bg).text_color(p.ink).shadow_sm())
            .when(!on, |d| {
                d.text_color(p.muted).hover(|s| s.text_color(p.ink))
            })
            .child(m.label())
            .tooltip(move |_, cx| {
                cx.new(|_| super::Tip(format!("{} · {}", m.label(), m.key())))
                    .into()
            })
            .on_click(cx.listener(move |this, _, window, cx| this.set_read_mode(m, window, cx)))
        };
        let toggle = crate::a11y::radio_group("reading.mode", "Read as")
            .debug_selector(|| "mode-toggle".into())
            .flex()
            .p(px(2.))
            .gap(px(2.))
            .corner(self.theme.radii().control)
            .bg(p.well())
            .font_family(self.chrome())
            .ui_text(TextSize::Label)
            .font_weight(FontWeight::MEDIUM)
            .children(ReadMode::ALL.map(seg))
            .into_any_element();
        self.tour_marked_toggle(toggle, cx) // --- onboarding --- the tour's ring
    }

    // ------------------------------------------------------------ keys

    /// Stream-mode keys; `true` when handled.
    pub(super) fn stream_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match key {
            "down" | "j" => self.stream_move(1, window, cx),
            "up" | "k" => self.stream_move(-1, window, cx),
            "enter" | "space" => self.stream_open_selected(window, cx),
            "escape" if self.reading.opened.is_some() => self.close_stream_pane(window, cx),
            _ => return false,
        }
        true
    }

    /// Move the selection. With the side pane open, it follows.
    pub(crate) fn stream_move(
        &mut self,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let n = self.reading.shown.len();
        if n == 0 {
            return;
        }
        let cur = self
            .reading
            .sel
            .as_ref()
            .and_then(|k| self.reading.shown_pos(k));
        let next = match cur {
            None => 0,
            Some(i) => (i as isize + delta).clamp(0, n as isize - 1) as usize,
        };
        if Some(next) == cur {
            return;
        }
        self.stream_select(next, window, cx);
        if self.reading.opened.is_some()
            && let Some(key) = self.reading.sel.clone()
        {
            self.open_reading(key, window, cx);
        }
    }

    pub(crate) fn stream_select(
        &mut self,
        ix: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let old = self
            .reading
            .sel
            .as_ref()
            .and_then(|k| self.reading.shown_pos(k));
        let Some(key) = self.reading.shown_rows().nth(ix).map(vm::key) else {
            return;
        };
        self.reading.sel = Some(key);
        let list = &self.reading.stream.list;
        // The action row comes and goes with the selection.
        if let Some(o) = old {
            list.remeasure_items(o..o + 1);
        }
        list.remeasure_items(ix..ix + 1);
        self.reveal_stream_item(ix);
        cx.notify();
    }

    /// Scroll so the post is in view: its top at the top when it isn't
    /// wholly visible already.
    fn reveal_stream_item(&self, ix: usize) {
        let list = &self.reading.stream.list;
        let vp = list.viewport_bounds();
        let fully = list
            .bounds_for_item(ix)
            .is_some_and(|b| b.top() >= vp.top() && b.bottom() <= vp.bottom());
        if !fully {
            list.scroll_to(ListOffset {
                item_ix: ix,
                offset_in_item: px(0.),
            });
        }
    }

    /// ⏎ / Space / "Read more": the selected post in the side pane.
    pub(crate) fn stream_open_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reading.sel.is_none() {
            self.stream_move(1, window, cx);
        }
        if let Some(key) = self.reading.sel.clone() {
            self.open_reading(key, window, cx);
        }
    }

    pub(crate) fn close_stream_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reading.opened = None;
        window.focus(&self.reading.focus, cx);
        cx.notify();
    }

    fn stream_click(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.reading.focus, cx);
        let Some(ix) = self.reading.shown_pos(&key) else {
            return;
        };
        if self.reading.sel.as_ref() != Some(&key) {
            self.stream_select(ix, window, cx);
        }
    }

    /// A click on a post (`stream_vm::post_click`): select it, or open it
    /// in the side pane, where its text can be selected and quoted.
    pub(crate) fn stream_post_click(
        &mut self,
        key: Key,
        click: stream_vm::PostClick,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match click {
            stream_vm::PostClick::Select => self.stream_click(key, window, cx),
            stream_vm::PostClick::Open => self.stream_read_more(key, window, cx),
            stream_vm::PostClick::OpenToSelect => {
                self.stream_read_more(key, window, cx);
                self.show_toast(SELECT_HERE, Some(SELECT_HOW.get().into()), cx);
            }
        }
    }

    pub(crate) fn stream_read_more(
        &mut self,
        key: Key,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stream_click(key.clone(), window, cx);
        self.open_reading(key, window, cx);
    }

    // ------------------------------------------------------------ read tracking

    /// Start the tick that marks on-screen posts read (once, lazily).
    pub(super) fn ensure_stream_timer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reading.stream.timer.is_some() {
            return;
        }
        let task = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let alive = this.update_in(cx, |v, window, cx| {
                    v.stream_tick(Instant::now(), window.is_window_active(), cx)
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        self.reading.stream.timer = Some(task);
    }

    /// One look at the screen: unread posts on screen enough for a second
    /// are marked read, by the rule `count_read` says (the blyg's "Count an
    /// entry as read", else Burrow's earlier half-on-screen rule). Nothing
    /// counts while the window is in the background or something covers
    /// the stream; the seen marks waiting then go at once.
    pub(crate) fn stream_tick(&mut self, now: Instant, active: bool, cx: &mut Context<Self>) {
        let r = &self.reading;
        let watching = active
            && r.view == super::View::Reading
            && r.mode == ReadMode::Stream
            && r.available
            && r.sheet.is_none()
            && !self.sheet.is_open()
            && !self.profile_sheet_open();
        let rule = r.count_read.seen_rule();
        let mut on_screen = Vec::new();
        if watching && let Some(rule) = rule {
            let list = &r.stream.list;
            let vp = list.viewport_bounds();
            let first = list.logical_scroll_top().item_ix;
            for (ix, row) in r.shown_rows().enumerate().skip(first) {
                let Some(b) = list.bounds_for_item(ix) else {
                    break;
                };
                if b.top() >= vp.bottom() {
                    break;
                }
                let unread = row.is_unread() || row.edited_since_read();
                if unread
                    && row.state != "tombstone"
                    && rule.counts(
                        f32::from(b.top()),
                        f32::from(b.bottom()),
                        f32::from(vp.top()),
                        f32::from(vp.bottom()),
                    )
                {
                    on_screen.push(vm::key(row));
                }
            }
        }
        let due = self.reading.stream.tracker.observe(&on_screen, now);
        // --- studio 0.71 --- the studio's seen marks go in batches.
        if rule.is_some_and(super::count_read::SeenRule::batched) {
            self.add_seen(due, now, cx);
            self.flush_seen(now, !watching, cx);
        } else {
            self.flush_seen(now, true, cx);
            // --- own posts --- never unread, and never marked.
            self.send_marks(due, cx);
        }
    }

    // ------------------------------------------------------------ render

    pub(super) fn render_stream_body(
        &self,
        body_font: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let held = self.reading.rows.len();
        let count = self.reading.shown.len();
        let font = body_font.clone();
        let on = self.studio.reader.ax.on; // --- a11y ---
        let tall = if on {
            ax_reveal::tall(&self.reading.stream.list)
        } else {
            Vec::new()
        };
        let check =
            on.then(|| ax_reveal::check(&self.reading.stream.list, tall.clone(), cx.entity_id()));
        let column = div()
            .id("stream-column")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .when(held > 0, |d| d.child(self.render_reading_search(cx)))
            .when(held == 0, |d| {
                d.child(self.empty_note(crate::keymap::hint(
                    "Nothing to read yet. Subscribe to a blyg or a feed (⌃⇧⌘S).",
                )))
            })
            .when(
                held > 0 && count == 0 && !self.reading.feed_waiting(),
                |d| {
                    d.child(
                        div()
                            .id("reading-no-match")
                            .p(px(16.))
                            .ui_text(TextSize::Body)
                            .text_color(p.ink)
                            .child(vm::no_match(&self.reading.query)),
                    )
                },
            )
            .when(count > 0, |d| {
                // --- a11y --- a list box of the posts (HIG 01:A3).
                d.child(
                    crate::a11y::list("stream.list", "Stream")
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .flex()
                        .flex_col()
                        .child(crate::a11y::in_list(
                            &self.reading.stream.list,
                            list(
                                self.reading.stream.list.clone(),
                                cx.processor(move |this, ix: usize, _, cx| {
                                    let tall = tall.contains(&ix);
                                    this.render_stream_post(ix, count, tall, &font, cx)
                                }),
                            )
                            .flex_1()
                            .min_h_0()
                            .w_full(),
                        ))
                        .children(check),
                )
            });
        let pane = self.reading.opened.as_ref().map(|_| {
            div()
                .id("stream-pane")
                .w(relative(0.54))
                .flex_none()
                .h_full()
                .relative()
                .flex()
                .rule_l(&p)
                .child(self.render_reading_detail(body_font, cx))
                .child(
                    crate::a11y::button("stream.pane-close", "Close the post")
                        .debug_selector(|| "stream-pane-close".into())
                        .absolute()
                        .top(px(3.))
                        .right(px(10.))
                        .px(px(6.))
                        .hit_tall(18.)
                        .corner(self.theme.radii().button)
                        .cursor_pointer()
                        .font_family(self.chrome())
                        .ui_text(TextSize::Small)
                        .text_color(p.muted)
                        .hover(|s| s.text_color(p.ink).bg(p.sel))
                        .child("✕ esc")
                        .tooltip(|_, cx| cx.new(|_| super::Tip("Close · esc".into())).into())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.close_stream_pane(window, cx)),
                        ),
                )
        });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(column)
            .children(pane)
            .into_any_element()
    }

    fn render_stream_post(
        &self,
        ix: usize,
        count: usize,
        tall: bool,
        body_font: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let Some(r) = self.reading.shown_rows().nth(ix) else {
            return div().into_any_element();
        };
        let key = vm::key(r);
        let selected = self.reading.sel.as_ref() == Some(&key);
        let opened = self.reading.opened.as_ref().is_some_and(|o| o.key == key);
        let tombstone = r.state == "tombstone";
        let edited = r.edited_since_read() && !tombstone;
        let unread = (r.is_unread() || edited) && !tombstone;
        let text_px = (self.prefs.font_size * 16.0 / 19.0).round().max(10.);

        let name = r
            .author
            .as_ref()
            .and_then(|a| a.name.clone())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| r.subscription_title.clone());
        let origin = r.origin.clone();
        let meta = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .font_family(self.chrome())
            .ui_text(TextSize::Label)
            .text_color(p.muted)
            .child(
                crate::a11y::link(super::ax_post("stream.author", &key), name.clone())
                    .aria_description("Profile")
                    .cursor_pointer()
                    .hit_slop(3., 18.5)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .hover(|s| s.text_color(p.accent_text()))
                    .tooltip(|_, cx| {
                        cx.new(|_| super::Tip(crate::keymap::hint("Profile · ⌃⌘I").into()))
                            .into()
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.open_profile(origin.clone(), window, cx)
                    }))
                    .child(name),
            )
            .child(vm::host(&r.origin))
            .child("·")
            // --- studio 0.71 --- the date opens the full view (the
            // studio's permalink convention), short posts included.
            .child({
                let k = key.clone();
                let when = vm::when_label(r, self.now);
                // Named with its post: every post has a date like it.
                let name = format!("{when}: {}", crate::a11y::brief(&vm::post_title(r)));
                crate::a11y::link(super::ax_post("stream.date", &key), name)
                    .aria_description(OPEN_ENTRY)
                    .debug_selector(move || format!("stream-date-{ix}"))
                    .cursor_pointer()
                    .hit_slop(5., 18.5)
                    .hover(|s| s.text_color(p.accent_text()).underline())
                    .tooltip(|_, cx| cx.new(|_| super::Tip(OPEN_ENTRY.into())).into())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.stream_read_more(k.clone(), window, cx)
                    }))
                    .child(when)
            })
            .child("·")
            .child(stream_vm::kind_word(r.kind))
            // --- lineage --- which kinds of relation, and how many.
            .children(self.render_lineage_glyph(r, cx))
            .when(edited, |d| {
                d.child(badge(
                    p,
                    self.theme.radii().chip,
                    format!("edited · v{}", r.version),
                ))
            })
            .when(tombstone, |d| {
                d.child(badge(p, self.theme.radii().chip, "withdrawn".into()))
            })
            // --- private items --- only you can see this one.
            .children(self.render_private_badge(&key))
            .children(self.slots_byline(r, cx)); // --- reading slots ---

        let lineage = self.render_stream_lineage(r, cx);

        let blocks = self.reading.stream.blocks_of(r);
        let mut drawn = self.drawn("stream", r);
        let ax_row = drawn
            .on
            .then(|| ax_reveal::Row::new(&self.reading.stream.list, ix));
        drawn.row = ax_row.clone();
        let body: Vec<AnyElement> = if tombstone && r.pinned_version_retained.is_none() {
            const GONE: &str = "Withdrawn by the author";
            let el = div().italic().text_color(p.muted).child(GONE);
            let said = drawn.text(GONE);
            vec![self.with_said(el, said, &mut drawn, cx)]
        } else if r.kind == Kind::Thread {
            // --- title marks --- the heading as the row draws it: struck,
            // raised and highlighted words, formulas as their text.
            let title = crate::title_marks::row(r);
            let words: String = title.iter().map(|s| s.text.as_str()).collect();
            let rest = stream_vm::without_title(&blocks, &words);
            let (shown, _more) = stream_vm::preview(&rest);
            let k2 = key.clone();
            // --- stream search --- the matches marked, as in the Reader.
            let heading = crate::excerpt::styled(
                &title,
                &crate::excerpt::Look {
                    marks: Some((self.reading.query.clone(), self.search_mark())),
                    ..crate::excerpt::look(p, text_px + 3., 1., p.ink)
                },
            );
            let el = div()
                .content_text(text_px + 3.)
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(relative(1.3))
                .child(heading);
            // --- a11y --- a heading, so the rotor goes from post to post.
            let said = if !drawn.on || words.trim().is_empty() {
                Vec::new()
            } else {
                vec![Node::Heading(1, words.clone().into())]
            };
            let mut v = vec![self.with_said(el, said, &mut drawn, cx)];
            v.extend(self.render_blocks(&shown, r, &mut drawn, cx));
            // Selected, the action row has "Read more ⏎" instead.
            v.extend((!selected).then(|| {
                let name = format!("Read more: {}", crate::a11y::brief(&words));
                crate::a11y::button(super::ax_post("stream.read-more", &key), name)
                    .debug_selector(move || format!("stream-read-more-{ix}"))
                    .hit_tall(18.)
                    .mt(px(1.)) // 2, less what it grew
                    .font_family(self.chrome())
                    .ui_text(TextSize::Callout)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.accent_text())
                    .cursor_pointer()
                    .hover(|s| s.underline())
                    .child("Read more →")
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            super::Tip(crate::keymap::hint("Open the whole thread · ⏎").into())
                        })
                        .into()
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.stream_read_more(k2.clone(), window, cx)
                    }))
                    .into_any_element()
            }));
            v
        } else {
            self.render_blocks(&blocks, r, &mut drawn, cx)
        };

        let k_click = key.clone();
        let end = ax_row.clone().filter(|_| tall);
        // --- a11y --- a row named by its post, where it is; the selected
        // one is the keyboard's (HIG 01:A3).
        // --- a11y images --- the unread dot's meaning starts the name (A8).
        let k = key.clone();
        let answers = crate::a11y::Answers::default()
            // A press selects the post, as a click does: its own, for its
            // body can be links and quotes all over.
            .press(on_view(cx, move |this, window, cx| {
                this.stream_post_click(k.clone(), stream_vm::PostClick::Select, window, cx)
            }))
            // A screen reader's way on: the next row comes in too.
            .show(on_view(cx, move |this, _, cx| {
                this.reveal_stream_post(ix, cx)
            }));
        crate::a11y::row_answering(
            super::ax_post("stream.post", &key),
            card_name(r),
            crate::ax_marks::read_state(unread, edited, tombstone),
            selected,
            answers,
        )
        // A list box's option is static text to AppKit, with nothing in it
        // to walk; a post holds its body, links and buttons (HIG 01 R6).
        .role(Role::ListItem)
        .in_set(ix, count)
        .keyboard_cursor(selected)
        .relative()
        .w_full()
        .px(px(28.))
        .py(px(14.))
        .rule_b(&p)
        // --- themes --- the divider band along the post's foot.
        .children(
            crate::ornament::divider(&self.theme)
                .map(|band| div().absolute().bottom_0().left_0().w_full().child(band)),
        )
        .when(selected, |d| d.selected_on(&p, p.sel))
        // --- themes --- the selected post takes the theme's row shape.
        .map(|d| crate::ornament::page_row(&self.theme, d, selected))
        .when(opened && !selected, |d| d.bg(p.sel.opacity(0.5)))
        // --- tray --- picked up, it's a quote to drop in a post.
        .when_some(self.row_quote_drag(r, vm::post_title(r)), |d, q| {
            crate::app::tray::draggable(d, q)
        })
        .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
            this.stream_post_click(k_click.clone(), post_click_of(ev), window, cx)
        }))
        .when(unread, |d| {
            // Unread: a small dot, never a count (the theme's
            // `marker.new` when it has one).
            d.child(
                div()
                    .absolute()
                    // Its box ends 8 short of the name, at every text size.
                    .debug_selector(|| "stream-unread".into())
                    .left(px(20. - 10. * self.prefs.ui_scale.get()))
                    .top(px(15.))
                    .w(len(10.))
                    .h(len(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .ui_text(TextSize::Callout)
                    .child(self.read_marker(&p, edited)),
            )
        })
        .child(
            div()
                .max_w(px(680.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(meta)
                .children(self.render_stream_copies(r)) // --- syndication ---
                .children(self.render_in_response(r, false, cx)) // --- in response to ---
                .children(lineage)
                // --- background --- a revised post's "V3: …" first.
                .children(self.render_change_lead(r, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .font_family(body_font.clone())
                        .content_text(text_px)
                        .line_height(relative(1.5))
                        .text_color(p.ink)
                        .children(body),
                )
                // --- background --- "+N parts", folded (studio 0.64).
                .children(self.render_burst_parts(r, false, cx))
                .when(selected, |d| d.child(self.render_stream_actions(r, cx))),
        )
        .children(ax_row.map(|row| row.mark()))
        .map(|row| self.with_end(row, end, &drawn.root, cx))
    }

    /// "↳ stub of …" / "⑂ forked from …" under the byline.
    fn render_stream_lineage(&self, r: &ReadingItem, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut parts = crate::app::profiles::vm::lineage(&r.lineage(), &self.reading.rows);
        // --- in response to --- the card leads with what it answers.
        if self.has_in_response(r) {
            parts.retain(|l| l.id != "pf-lineage-stub");
        }
        if parts.is_empty() {
            return None;
        }
        let p = self.palette.on_page();
        let key = vm::key(r);
        let large = self.prefs.ui_scale.is_large();
        Some(
            div()
                .flex()
                .flex_wrap()
                .gap(px(12.))
                .font_family(self.chrome())
                .ui_text(TextSize::Label)
                .text_color(p.muted)
                .children(parts.into_iter().map(|l| {
                    let url = l.url.clone();
                    // --- a11y --- (HIG 01:A6) the lead and the rest open
                    // the post when there's one to open, as links; the
                    // name opens the profile.
                    let part = |which: &str, text: SharedString| -> AnyElement {
                        let id = crate::a11y::keyed(
                            "stream.lineage",
                            format_args!("{}-{}-{}-{which}", key.0, key.1, l.id),
                        );
                        match l.target.clone() {
                            Some((o, i, v)) => {
                                crate::a11y::link(id, super::lineage_vm::lineage_said(&text))
                                    .when(large, |d| d.max_w_full())
                                    .when(which == "rest" && !large, |d| d.ml(px(-4.)))
                                    .cursor_pointer()
                                    .hit_tall(19.5)
                                    .hover(|s| s.text_color(p.accent_text()))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.open_original(o.clone(), i.clone(), v, window, cx)
                                    }))
                                    .child(text)
                                    .into_any_element()
                            }
                            None => div()
                                .when(large, |d| d.max_w_full())
                                .when(which == "rest" && !large, |d| d.ml(px(-4.)))
                                .child(text)
                                .into_any_element(),
                        }
                    };
                    div()
                        .flex()
                        .when(large, |d| d.flex_wrap().max_w_full())
                        .gap(px(4.))
                        .child(part("lead", l.lead.into()))
                        .child(
                            crate::a11y::link(
                                crate::a11y::keyed(
                                    "stream.lineage",
                                    format_args!("{}-{}-{}", key.0, key.1, l.id),
                                ),
                                l.name.clone(),
                            )
                            .aria_description("Profile")
                            .cursor_pointer()
                            // Up only, so the dashed rule stays under the name.
                            .min_h(px(crate::a11y::MIN_HIT))
                            .pt(px(0.5))
                            .mt(px(-0.5))
                            .text_color(p.ink)
                            .border_b_1()
                            .border_dashed()
                            .border_color(p.muted.opacity(0.6))
                            .hover(|s| s.text_color(p.accent_text()))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.open_profile(url.clone(), window, cx)
                            }))
                            .child(l.name.clone()),
                        )
                        .when(!l.rest.is_empty(), |d| {
                            d.child(part("rest", l.rest.clone().into()))
                        })
                }))
                .into_any_element(),
        )
    }

    /// The selected post's actions, as in the reader: each names what it
    /// makes.
    fn render_stream_actions(&self, r: &ReadingItem, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let key = vm::key(r);
        let k_more = key.clone();
        let large = self.prefs.ui_scale.is_large();
        let (shown, _) = vm::split_chips(self.stream_chips(r));
        let mut row: Vec<AnyElement> = vec![
            crate::a11y::button("stream.act-open", "Read more")
                .map(|d| self.chip_on(d, crate::keymap::hint("Read more ⏎")))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.stream_read_more(k_more.clone(), window, cx)
                }))
                .into_any_element(),
        ];
        if r.state != "tombstone" {
            // The common ones; the rest behind ⋯ More (as under an open post).
            for chip in shown {
                let id = chip.id;
                let tip = chip.tip.clone();
                let k = key.clone();
                row.push(
                    crate::a11y::button(format!("stream.act-{id}"), chip.label.clone())
                        .map(|d| self.chip_on(d, chip.label))
                        .debug_selector(move || format!("stream-act-{id}")) // --- notes ---
                        .tooltip(move |_, cx| cx.new(|_| super::Tip(tip.clone())).into())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.stream_action(k.clone(), id, window, cx)
                        }))
                        .into_any_element(),
                );
            }
            let k_menu = key.clone();
            row.push(
                crate::a11y::button("stream.act-more", "More")
                    .map(|d| self.chip_on(d, "⋯ More"))
                    .debug_selector(|| "stream-act-more".into())
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            super::Tip(
                                "More for this post: AI reply, Link post, Open Public Permalink, \
                                 → Notes, + Save, ⤳ Add to trail…"
                                    .into(),
                            )
                        })
                        .into()
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.open_source_menu(
                                super::sources::MenuTarget::StreamMore(k_menu.clone()),
                                e.position,
                                false,
                                cx,
                            )
                        }),
                    )
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .into_any_element(),
            );
        }
        row.extend(self.slots_more_chip(r, cx)); // --- reading slots ---
        let thumb = r.thumb;
        let t = |id: &'static str, glyph: &'static str, want: i8| {
            let k = key.clone();
            let on = thumb == Some(want);
            // Studio 0.81's words: a private reading signal, not a like.
            let name = blyg_core::upkeep::signal_label(want);
            crate::a11y::toggle(id, name, on)
                .tooltip(move |_, cx| cx.new(|_| super::Tip(name.into())).into())
                .px(px(6.))
                .py(px(1.))
                .corner(self.theme.radii().chip)
                .border_1()
                .cursor_pointer()
                .border_color(if on { p.accent } else { p.line })
                .when(!on, |d| d.opacity(0.6))
                .hover(|s| s.opacity(1.0))
                .child(glyph)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_thumb_for(k.clone(), thumb, want == 1, cx)
                }))
                .into_any_element()
        };
        // The chips wrap among themselves; the thumbs keep the right end of
        // the row (a narrow column, with the side pane open, used to push
        // them onto a line of their own).
        // --- own posts --- no thumbs on yours (no signals about them).
        let thumbs = (!super::own::is_own(&key)).then(|| {
            div()
                .id("stream-thumbs")
                .debug_selector(|| "stream-thumbs".into())
                .flex_none()
                .flex()
                .gap(px(6.))
                .child(t("stream.thumb-up", "👍", 1))
                .child(t("stream.thumb-down", "👎", -1))
        });
        div()
            .id("stream-actions")
            .debug_selector(|| "stream-actions".into())
            .mt(px(4.))
            .flex()
            .when(large, |d| d.flex_wrap())
            .items_start()
            .gap(px(6.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    // Larger text: the thumbs go under the chips.
                    .when(large, |d| d.flex_basis(len(320.)))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .children(row),
            )
            .children(thumbs)
            .into_any_element()
    }

    #[cfg(test)]
    pub(crate) fn stream_action_for_test(
        &mut self,
        key: Key,
        action: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stream_action(key, action, window, cx)
    }

    /// The stream post's actions, as chips (the row shows the common ones,
    /// ⋯ More the rest: `vm::split_chips`).
    fn stream_chips(&self, r: &ReadingItem) -> Vec<vm::ActionChip> {
        let key = vm::key(r);
        let blyg = self
            .reading
            .subs
            .iter()
            .find(|s| s.id == r.subscription_id)
            .is_none_or(|s| s.kind == blyg_core::SubscriptionKind::Blyg);
        let ctx = vm::ActionCtx {
            blyg,
            version: r.version,
            current: r.version,
            pins: vec![],
            current_pinned: false,
            shelved: self.on_reading_shelf(r), // --- shelf sync ---
        };
        let ids: Vec<&'static str> = [
            "Quote",
            "Reply",
            "AI reply",
            "Link post",
            "Open on web",
            "Notes",
            "Shelf",    // --- shelf sync ---
            "Catch up", // --- catch up ---
        ]
        .into_iter()
        .filter(|id| *id != "Catch up" || self.has_ancestors(&r.origin, &r.remote_id))
        // A feed post has no id to link.
        .filter(|id| *id != "Link post" || blyg)
        // --- own posts --- no AI reply to yourself.
        .filter(|id| *id != "AI reply" || !super::own::is_own(&key))
        .collect();
        // --- private items --- no public link, no directive naming it.
        let ids = if self.is_private_row(&key) {
            super::private::action_ids(ids)
        } else {
            ids
        };
        ids.into_iter()
            .map(|id| vm::action_chip(id, &ctx))
            .collect()
    }

    /// The stream post's ⋯ More menu: the less common actions, then
    /// ⤳ Add to trail for a blyg post (`t`, on the selected post).
    pub(crate) fn stream_more_items(
        &self,
        key: &Key,
    ) -> Vec<(String, Option<super::sources::MenuCmd>, bool)> {
        use super::sources::MenuCmd;
        let Some(r) = self.reading.rows.iter().find(|r| vm::key(r) == *key) else {
            return vec![];
        };
        let (_, more) = vm::split_chips(self.stream_chips(r));
        let mut v: Vec<_> = more
            .into_iter()
            .map(|c| {
                (
                    c.label,
                    Some(MenuCmd::StreamAction(key.clone(), c.id)),
                    false,
                )
            })
            .collect();
        let blyg = self
            .reading
            .subs
            .iter()
            .find(|s| s.id == r.subscription_id)
            .is_none_or(|s| s.kind == blyg_core::SubscriptionKind::Blyg);
        if blyg {
            v.push((
                format!("{} Add to trail", crate::app::trails::GLYPH),
                Some(MenuCmd::StreamTrail(key.clone())),
                false,
            ));
        }
        v
    }

    pub(crate) fn stream_action(
        &mut self,
        key: Key,
        action: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self
            .reading
            .rows
            .iter()
            .find(|r| vm::key(r) == key)
            .cloned()
        else {
            return;
        };
        // --- private items --- the notebook's own action, asked first.
        if action == super::private::RAISE {
            let Some(id) = self.own_local_id(&item.remote_id) else {
                return;
            };
            self.raise_private(id, vm::row_title(&item), window, cx);
            return;
        }
        self.item_action(item, action, window, cx);
    }

    // ------------------------------------------------------------ blocks

    pub(crate) fn render_blocks(
        // --- split --- (pub)
        &self,
        blocks: &[Block],
        post: &ReadingItem,
        drawn: &mut Drawn,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        blocks
            .iter()
            .map(|b| self.render_block(b, post, drawn, cx))
            .collect()
    }

    fn render_block(
        &self,
        b: &Block,
        post: &ReadingItem,
        drawn: &mut Drawn,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let large = self.prefs.ui_scale.is_large();
        match b {
            Block::Para(spans) => self.render_spans(spans, post, drawn, None, cx),
            Block::Heading(level, spans) => div()
                .font_weight(FontWeight::SEMIBOLD)
                .content_text(match level {
                    1 => 21.,
                    2 => 18.5,
                    _ => 16.5,
                })
                .line_height(relative(1.3))
                .child(self.render_spans(spans, post, drawn, Some(*level as usize), cx))
                .into_any_element(),
            Block::Quote(inner) => div()
                .pl(px(12.))
                .border_l_2()
                .border_color(p.quote_rule)
                .text_color(p.muted)
                .flex()
                .flex_col()
                .gap(px(6.))
                .children({
                    // --- a11y --- where a quote starts, and a longer one ends.
                    drawn.add_lead(post_ax::QUOTE);
                    let before = drawn.said;
                    let mut quoted = self.render_blocks(inner, post, drawn, cx);
                    drawn.lead.clear();
                    if drawn.said > before + 1 {
                        let end = vec![Node::Text(post_ax::END_OF_QUOTE.into())];
                        quoted.extend(self.said(end, drawn, cx));
                    }
                    quoted
                })
                .into_any_element(),
            Block::List { ordered, items } => div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .children(items.iter().enumerate().map(|(i, item)| {
                    // A task item's ☐/☑ hangs where the bullet goes (the
                    // published page's `li.task`).
                    let task = blyg_render::split_task(item);
                    let marker = match (&task, ordered) {
                        (Some((done, _)), _) => if *done { "☑" } else { "☐" }.into(),
                        (None, Some(start)) => format!("{}.", *start as usize + i),
                        (None, None) => "•".to_string(),
                    };
                    drawn.item(match &task {
                        Some((true, _)) => "• Done: ",
                        Some((false, _)) => "• To do: ",
                        None => &marker,
                    });
                    let item = task.map_or_else(|| item.clone(), |(_, rest)| rest);
                    let said = self.render_blocks(&item, post, drawn, cx);
                    drawn.lead.clear();
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_none()
                                .min_w(px(16.))
                                .text_color(p.muted)
                                .child(marker),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .children(said),
                        )
                }))
                .into_any_element(),
            Block::Code(code) => {
                drawn.add_lead(post_ax::CODE);
                let said = drawn.plain(code, post_ax::As::Code);
                drawn.lead.clear();
                let el = div()
                    .px(px(10.))
                    .py(px(7.))
                    .corner(self.theme.radii().control)
                    .bg(p.sel)
                    .font_family("Menlo")
                    .ui_text(TextSize::CalloutLarge)
                    .line_height(relative(1.45))
                    .child(code.clone());
                self.with_said(el, said, drawn, cx)
            }
            Block::Rule => div().h(px(1.)).my(px(4.)).bg(p.line).into_any_element(),
            Block::Image {
                alt, width, height, ..
            } => {
                let mut label = "▣ image".to_string();
                if !alt.trim().is_empty() {
                    label.push_str(&format!(" · {}", alt.trim()));
                }
                // The author's size (spec §16.10), as written.
                match (width, height) {
                    (Some(w), Some(h)) => label.push_str(&format!(" · {w} × {h}")),
                    (Some(w), None) => label.push_str(&format!(" · {w} wide")),
                    (None, Some(h)) => label.push_str(&format!(" · {h} high")),
                    (None, None) => {}
                }
                let said = vec![post_ax::image(alt)];
                self.with_said(
                    placeholder(p, self.theme.radii().button, large, label),
                    said,
                    drawn,
                    cx,
                )
            }
            Block::Embed { url } => {
                let said = drawn.text(&format!("Video on {}", vm::host(url)));
                let el = placeholder(
                    p,
                    self.theme.radii().button,
                    large,
                    format!("▶ video · {}", vm::host(url)),
                );
                self.with_said(el, said, drawn, cx)
            }
            Block::Table => {
                let said = drawn.text("A table: open the post to read it");
                let el = placeholder(
                    p,
                    self.theme.radii().button,
                    large,
                    "▦ table · open the post to see it".into(),
                );
                self.with_said(el, said, drawn, cx)
            }
            Block::Transclusion { id, excerpt } => {
                self.render_quote_box(post, id, excerpt.as_deref(), drawn, cx)
            }
        }
    }

    /// `post`'s body is to be drawn in `pane`: one post may be in two.
    pub(crate) fn drawn(&self, pane: impl std::fmt::Display, post: &ReadingItem) -> Drawn {
        Drawn {
            n: 0,
            on: self.studio.reader.ax.on,
            root: format!("{pane}-{}-{}", post.origin, post.remote_id),
            said: 0,
            lead: String::new(),
            row: None,
        }
    }

    /// --- a11y --- `nodes` as elements over what they say: in the tree
    /// only while a screen reader is on, and never drawn.
    fn said(
        &self,
        nodes: Vec<Node<Target>>,
        drawn: &mut Drawn,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let first = drawn.said;
        if nodes.is_empty() || !drawn.on || first >= post_ax::MAX_SAID {
            return Vec::new();
        }
        let mut nodes = nodes;
        if first + nodes.len() >= post_ax::MAX_SAID {
            nodes.truncate(post_ax::MAX_SAID - first - 1);
            nodes.push(Node::Text(post_ax::REST.into()));
        }
        drawn.said += nodes.len();
        let root = drawn.root.as_str();
        let of = nodes.len();
        let block = drawn.row.as_ref().map(ax_reveal::Text::new);
        let mark = block.as_ref().map(|b| b.mark().into_any_element());
        let nodes = nodes.into_iter().enumerate().map(|(i, node)| {
            let id = crate::a11y::keyed("reading.text", format_args!("{root}-{}", first + i));
            let el = post_ax::element(id, &node).inset_0();
            let el = match block.clone() {
                Some(block) => on_ax(el, Action::ScrollIntoView, cx, move |_, _, cx| {
                    block.show(i, of);
                    cx.notify();
                }),
                None => el,
            };
            match node {
                // Plain: the keys a screen reader is driven with (⌃⌥)
                // aren't a click's modifiers.
                Node::Link(_, to) => on_ax(el, Action::Click, cx, move |this, window, cx| {
                    this.stream_follow(to.clone(), false, window, cx)
                })
                .into_any_element(),
                _ => el.into_any_element(),
            }
        });
        mark.into_iter().chain(nodes).collect()
    }

    /// --- a11y --- `row`, and after it, when it is `tall`, the stop that
    /// shows its foot and the next row (`ax_reveal`).
    pub(super) fn with_end(
        &self,
        row: impl IntoElement,
        tall: Option<ax_reveal::Row>,
        root: &str,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(at) = tall else {
            return row.into_any_element();
        };
        let id = crate::a11y::keyed("reading.text", format_args!("{root}-end"));
        let end = post_ax::element(id, &Node::<()>::Text(ax_reveal::END.into()))
            .bottom_0()
            .left_0()
            .w_full()
            .h(px(ax_reveal::PEEK));
        div()
            .relative()
            .w_full()
            .child(row)
            .child(on_ax(end, Action::ScrollIntoView, cx, move |_, _, cx| {
                at.end();
                cx.notify();
            }))
            .into_any_element()
    }

    /// --- a11y --- `el`, which draws what `nodes` say.
    fn with_said(
        &self,
        el: Div,
        nodes: Vec<Node<Target>>,
        drawn: &mut Drawn,
        cx: &Context<Self>,
    ) -> AnyElement {
        el.relative()
            .children(self.said(nodes, drawn, cx))
            .into_any_element()
    }

    /// --- a11y --- A screen reader asked for post `ix` (`ax_reveal`).
    pub(crate) fn reveal_stream_post(&mut self, ix: usize, cx: &mut Context<Self>) {
        crate::ax_reveal::in_list(&self.reading.stream.list, ix);
        cx.notify();
    }

    /// A link in a post's text was clicked, or pressed by a screen reader.
    /// It goes where the reader's do: the browser pane, or the default
    /// browser (click modifiers and `open-links` decide). An `[[id]]` link
    /// opens the post like a quote box does.
    pub(crate) fn stream_follow(
        &mut self,
        to: Target,
        modified: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match to {
            // --- browse --- a link that names a blyg item opens in the
            // reader; ⌘/⌥ (Ctrl/Alt on Windows) keep it a link.
            Target::Url(u) => self.browse_link(u, modified, false, window, cx),
            Target::Post(o, id) => self.open_original(o, id, None, window, cx),
        }
    }

    /// --- stream search --- how a match is marked: the accent, washed.
    fn search_mark(&self) -> HighlightStyle {
        let p = self.palette.on_page();
        HighlightStyle {
            background_color: Some(p.accent.opacity(0.2)),
            ..Default::default()
        }
    }

    /// A run of styled text; links are clickable (resolved against the
    /// post's origin, opened in the browser).
    fn render_spans(
        &self,
        spans: &[Span],
        post: &ReadingItem,
        drawn: &mut Drawn,
        heading: Option<usize>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let mut text = String::new();
        let mut hl: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
        let mut links: Vec<(std::ops::Range<usize>, Target)> = Vec::new();
        let mut runs: Vec<Run<Target>> = Vec::new(); // --- a11y ---
        // --- hover cards --- each `[[id]]` link's card, by its text range.
        let mut cards: Vec<(std::ops::Range<usize>, crate::app::hover_card::Card)> = Vec::new();
        for s in spans {
            let start = text.len();
            // An `[[id]]` link reads as its own label, else as the target's
            // excerpt when it's held.
            let label = s.item.as_deref().map(|id| {
                let held = stream_vm::quoted(&self.reading.rows, post, id);
                let (origin, _) = stream_vm::quote_ref(post, id, held);
                (
                    stream_vm::span_link_text(s.label.as_deref(), held),
                    origin,
                    id.to_string(),
                )
            });
            match &label {
                Some((l, ..)) => text.push_str(l),
                // GPUI can't raise or lower a run: x^2^ reads x², and
                // text with no such letters stays as written.
                None if s.sup || s.sub => text.push_str(
                    &blyg_render::scripted(&s.text, s.sup).unwrap_or_else(|| s.text.clone()),
                ),
                None => text.push_str(&s.text),
            }
            let r = start..text.len();
            if r.is_empty() {
                continue;
            }
            let mut st = HighlightStyle::default();
            let mut styled = false;
            if s.em {
                st.font_style = Some(FontStyle::Italic);
                styled = true;
            }
            if s.strong {
                st.font_weight = Some(FontWeight::BOLD);
                styled = true;
            }
            if s.code {
                st.background_color = Some(p.sel);
                styled = true;
            }
            if s.mark {
                st.background_color = Some(p.amber.opacity(0.3));
                styled = true;
            }
            if s.strike {
                st.strikethrough = Some(StrikethroughStyle {
                    thickness: px(1.),
                    color: Some(p.muted),
                });
                styled = true;
            }
            if let Some((_, _, id)) = &label {
                cards.push((r.clone(), self.stream_card(post, id, false))); // --- hover cards ---
            }
            let target = match label {
                Some((_, origin, id)) => Some(Target::Post(origin, id)),
                None => s
                    .link
                    .as_deref()
                    .and_then(|h| link_target(h, &post.origin))
                    .map(Target::Url),
            };
            if drawn.on {
                runs.push(Run {
                    text: text[r.clone()].to_string(),
                    to: target.clone(),
                });
            }
            if let Some(t) = target {
                st.color = Some(p.accent);
                st.underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    color: Some(p.accent.opacity(0.5)),
                    wavy: false,
                });
                styled = true;
                links.push((r.clone(), t));
            }
            if styled {
                hl.push((r, st));
            }
        }
        drawn.n += 1;
        // --- stream search --- the search's matches marked over the styles.
        if !self.reading.query.trim().is_empty() {
            let matches = crate::vm::highlight_ranges(&text, &self.reading.query);
            hl = overlay_highlights(hl, &matches, self.search_mark());
        }
        let styled = StyledText::new(text).with_highlights(hl);
        let el = if links.is_empty() {
            div().child(styled)
        } else {
            let (ranges, targets): (Vec<_>, Vec<_>) = links.into_iter().unzip();
            let view = cx.entity().downgrade();
            let nth = drawn.n;
            // In a quote box, whose click opens the original: a link's
            // click is only the link's.
            let quoted = QUOTE_DEPTH.get() > 0;
            let text = InteractiveText::new(("stream-text", nth), styled)
                .tooltip(self.hover_card_span_tips(cards)) // --- hover cards ---
                .on_click(ranges, move |i, window, cx| {
                    let t = targets.get(i).cloned();
                    let _ = view.update(cx, |this, cx| {
                        let m = window.modifiers();
                        let modified = crate::keymap::secondary_held(&m, cx) || m.alt;
                        if let Some(t) = t {
                            if quoted {
                                cx.stop_propagation();
                            }
                            this.stream_follow(t, modified, window, cx)
                        }
                    });
                });
            div()
                .debug_selector(|| format!("stream-text-{}-{nth}", post.remote_id))
                .child(post_ax::Unsaid(text))
        };
        let how = heading.map_or(post_ax::As::Text, post_ax::As::Heading);
        let said = post_ax::nodes(&mut drawn.lead, runs, how);
        self.with_said(el, said, drawn, cx)
    }

    /// A `![[id]]` quote: a grey box with the quoted text when it's held
    /// here, and a footer naming where it's from. Quotes inside it are
    /// boxes too (`QUOTE_LAYERS`).
    fn render_quote_box(
        &self,
        post: &ReadingItem,
        id: &str,
        excerpt: Option<&str>,
        drawn: &mut Drawn,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let held = stream_vm::quoted(&self.reading.rows, post, id);
        let (origin, version) = stream_vm::quote_ref(post, id, held);
        let cited = stream_vm::cited(post, id);
        drawn.n += 1;
        let box_id = drawn.n;
        let quoted: Vec<AnyElement> = match held {
            // A partial quote (§16.4): only the passage, never the whole post.
            _ if let Some(e) = excerpt => e
                .split('\n')
                .map(|para| {
                    let said = drawn.text(para);
                    self.with_said(div().child(para.to_string()), said, drawn, cx)
                })
                .collect(),
            Some(q) if !q.content_md.trim().is_empty() || !q.content_html.trim().is_empty() => {
                // --- browse --- quotes inside quotes are boxes too, each
                // naming its own blyg and opening its own post, to
                // `QUOTE_LAYERS` deep (the box stays small). A layer with no
                // origin is from the blyg of the post that quoted it (`q`).
                let depth = QUOTE_DEPTH.get();
                let blocks: Vec<Block> = post_blocks(q)
                    .into_iter()
                    .filter(|b| {
                        depth + 1 < QUOTE_LAYERS || !matches!(b, Block::Transclusion { .. })
                    })
                    .collect();
                let (shown, _) = stream_vm::preview(&blocks);
                QUOTE_DEPTH.set(depth + 1);
                let inner = self.render_blocks(&shown, q, drawn, cx);
                QUOTE_DEPTH.set(depth);
                inner
            }
            // Not held: the citation the quoting blyg froze, when it sent one.
            _ => {
                let (el, text) = match cited.and_then(|c| c.excerpt.as_deref()).map(str::trim) {
                    Some(e) if !e.is_empty() => (div(), format!("“{e}”")),
                    _ => (
                        div().italic().text_color(p.muted),
                        crate::keymap::hint("The quoted post isn't held on this Mac.").to_string(),
                    ),
                };
                let said = drawn.text(&text);
                vec![self.with_said(el.child(text), said, drawn, cx)]
            }
        };
        let name = held
            .and_then(|q| q.author.as_ref().and_then(|a| a.name.clone()))
            .filter(|s| !s.trim().is_empty())
            .or_else(|| cited.and_then(|c| c.name()).map(str::to_string))
            .unwrap_or_else(|| vm::host(&origin));
        // Two quotes by one author are told apart by what they quote.
        let words = excerpt
            .map(str::to_string)
            .or_else(|| held.filter(|_| drawn.on).map(vm::post_title))
            .filter(|w| !matches!(w.trim(), "" | "…"))
            .or_else(|| cited.and_then(|c| c.excerpt.clone()))
            .filter(|w| !w.trim().is_empty() && drawn.on)
            .map_or("the original".into(), |w| {
                format!("“{}”", crate::a11y::brief(&w))
            });
        let prof = origin.clone();
        let by = crate::a11y::keyed(
            "stream.quote-origin",
            format_args!("{}-{box_id}", drawn.root),
        );
        let (q_origin, q_id) = (origin.clone(), id.to_string());
        // --- a11y --- the box's link opens the original; the name, the
        // profile. The link lies under the whole box instead of being the
        // box, so the quoted text and its links aren't inside a link.
        // Those can be all over it, so its press is its own.
        let (o, i) = (origin.clone(), id.to_string());
        let press = on_view(cx, move |this, window, cx| {
            this.open_original(o.clone(), i.clone(), version, window, cx)
        });
        let original = crate::a11y::link_answering(
            crate::a11y::keyed("stream.quote", format_args!("{}-{box_id}", drawn.root)),
            format!("Quoted from {name}: open {words}"),
            crate::a11y::Answers::default().press(press),
        )
        .debug_selector(|| format!("stream-quote-{}-{box_id}", post.remote_id))
        .absolute()
        .inset_0()
        .cursor_pointer()
        // --- quote targets --- the quoted text opens the original (at
        // the quoted version); the footer's name, the profile.
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.open_original(q_origin.clone(), q_id.clone(), version, window, cx);
        }))
        // --- hover cards --- what it quotes, before the click.
        .tooltip(self.hover_card_tip(self.stream_card(post, id, true)))
        .tooltip_show_delay(crate::app::hover_card::DELAY);
        div()
            .id(("stream.quote-box", box_id))
            .relative()
            .flex()
            .flex_col()
            .gap(px(6.))
            .content_text((self.prefs.font_size * 15.0 / 19.0).round())
            .child(original)
            .children(quoted)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .font_family(self.chrome())
                    .ui_text(TextSize::Small)
                    .text_color(p.muted)
                    .child("quoted from")
                    .child(
                        crate::a11y::link(by, name.clone())
                            .debug_selector(|| {
                                format!("stream-quote-name-{}-{box_id}", post.remote_id)
                            })
                            .aria_description("Profile")
                            // Up only, so the dashed rule stays under the name.
                            .min_h(px(crate::a11y::MIN_HIT))
                            .pt(px(2.5))
                            .mt(px(-2.5))
                            .text_color(p.ink)
                            .border_b_1()
                            .border_dashed()
                            .border_color(p.muted.opacity(0.6))
                            .hover(|s| s.text_color(p.accent_text()))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.open_profile(prof.clone(), window, cx)
                            }))
                            .child(name),
                    )
                    .when_some(version, |d, v| d.child(format!("· v{v}")))
                    .child("· open original"),
            )
            // --- themes --- the frame (the classic box when unset).
            .map(|d| crate::ornament::quote_frame(&self.theme, d))
    }
}

/// --- browse --- How many quote layers a stream post draws (the outer box
/// and the quotes inside it); deeper ones open with the post.
pub const QUOTE_LAYERS: usize = 3;

thread_local! {
    /// The quote layer being drawn (0: the post itself).
    static QUOTE_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// --- stream search --- `base` (sorted, not overlapping, as `StyledText`
/// wants them) with the search's `matches` laid over it: a match keeps the
/// style its text had (a link stays a link) and takes `mark` on top.
pub(crate) fn overlay_highlights(
    base: Vec<(std::ops::Range<usize>, HighlightStyle)>,
    matches: &[std::ops::Range<usize>],
    mark: HighlightStyle,
) -> Vec<(std::ops::Range<usize>, HighlightStyle)> {
    if matches.is_empty() {
        return base;
    }
    let mut cuts: Vec<usize> = base
        .iter()
        .map(|(r, _)| r)
        .chain(matches)
        .flat_map(|r| [r.start, r.end])
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut out: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let under = base
            .iter()
            .find(|(r, _)| r.start <= a && b <= r.end)
            .map(|(_, s)| *s);
        let hit = matches.iter().any(|r| r.start <= a && b <= r.end);
        let style = match (under, hit) {
            (Some(s), true) => s.highlight(mark),
            (Some(s), false) => s,
            (None, true) => mark,
            (None, false) => continue,
        };
        out.push((a..b, style));
    }
    out
}

fn badge(p: crate::theme::Palette, chip: crate::theme::Radius, s: String) -> Div {
    let (fg, bg) = p.quiet_badge();
    div()
        .px(px(6.))
        .corner(chip)
        .ui_text(TextSize::CaptionLarge)
        .text_color(fg)
        .bg(bg)
        .child(s)
}

fn placeholder(
    p: crate::theme::Palette,
    corner: crate::theme::Radius,
    large: bool,
    label: String,
) -> Div {
    div().flex().child(
        div()
            .when(large, |d| d.max_w_full())
            .px(px(8.))
            .py(px(3.))
            .corner(corner)
            .border_1()
            .border_color(p.line)
            .font_family("Inter")
            .ui_text(TextSize::Label)
            .text_color(p.muted)
            .child(label),
    )
}

#[cfg(test)]
mod tests {
    use super::{html_paragraphs, link_target};

    #[test]
    fn search_marks_lay_over_the_text_styles() {
        use gpui_kit::{FontWeight, HighlightStyle};
        let bold = HighlightStyle {
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        };
        let mark = HighlightStyle {
            background_color: Some(gpui_kit::black()),
            ..Default::default()
        };
        // No matches: the styles as they were.
        assert_eq!(
            super::overlay_highlights(vec![(0..4, bold)], &[], mark).len(),
            1
        );
        // "tide tables at": bold 0..4, matches over 2..8 and 12..14.
        let out = super::overlay_highlights(vec![(0..4, bold)], &[2..8, 12..14], mark);
        let ranges: Vec<_> = out.iter().map(|(r, _)| r.clone()).collect();
        assert_eq!(ranges, vec![0..2, 2..4, 4..8, 12..14]);
        assert_eq!(out[0].1, bold);
        assert_eq!(out[1].1, bold.highlight(mark), "bold and marked");
        assert_eq!(out[2].1, mark);
        // Sorted and never overlapping, as StyledText needs.
        assert!(out.windows(2).all(|w| w[0].0.end <= w[1].0.start));
    }

    #[test]
    fn html_only_items_become_paragraphs() {
        let p = html_paragraphs("<h1>On kites</h1><p class=\"x\">Wind &amp; string.</p>tail");
        assert_eq!(p, ["On kites", "Wind & string.", "tail"]);
    }

    #[test]
    fn links_resolve_against_the_origin_and_refuse_scripts() {
        let o = "https://ada.blyg.example.com/";
        assert_eq!(
            link_target("t/01ABC", o).as_deref(),
            Some("https://ada.blyg.example.com/t/01ABC")
        );
        assert_eq!(
            link_target("/f/x", o).as_deref(),
            Some("https://ada.blyg.example.com/f/x")
        );
        assert_eq!(
            link_target("https://b.example/", o).as_deref(),
            Some("https://b.example/")
        );
        assert_eq!(link_target("javascript:alert(1)", o), None);
        assert_eq!(
            link_target("mailto:a@b.example", o).as_deref(),
            Some("mailto:a@b.example")
        );
    }
}
