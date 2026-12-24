//! The Reading screen's body: someone else's post shown the way their blyg
//! published it, in a WKWebView (the studio's `PreviewSurface` machinery).
//!
//! - The source of truth is the HTML the author's server published
//!   (`ReadingItem::content_html`, or a pin's `content_html`), with its
//!   transclusion snapshots already baked in (SPEC § Protocol philosophy 3).
//!   Only when there is no HTML (an item that carries only Markdown) is
//!   `content_md` rendered here, with `blyg-render` and a resolver over what's
//!   held locally for that origin.
//! - Attached images (the item document's `media[]`) follow the text, as the
//!   author's permalink page shows them.
//! - Everything is sanitized ([`super::sanitize`]) and shown under the strict
//!   reader CSP, with `<base href>` at the author's origin: relative
//!   `media/…` URLs are origin-relative in the protocol (§5.4).
//! - The header, notes, diff and actions around it stay native GPUI; only the
//!   body is the WebView. It also shows the current version in your own
//!   post's history (⌘Y).
//! - One WebView on screen at a time: this one only shows on the Reading
//!   screen and in ⌘Y, where the studio preview is suppressed; both hide
//!   under sheets, overlays and the version dropdown.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::OnceLock;

use blyg_core::{Backend, LocalId, RemoteMedia, SubId, SubscriptionKind};
use blyg_render::{RenderOpts, ShellOpts};
use gpui_kit::*;

use crate::fonts::Bundle;
use crate::post_ax::{self, Article, Places};
use crate::prefs::FontChoice;
use crate::type_scale::{TextSize, UiText as _};

use super::super::reading::{View, on_ax};
use super::resolver::{StoreResolver, render_kind};
use super::sanitize::sanitize;
use super::style_cache::BUILTIN_CSS;
use super::webview::{self, Factory, FactoryGlobal, SurfaceEvent};
use super::{MainView, Slot};
use crate::theme::Palette;

/// What the body shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    /// Published HTML (someone else's post or pin): shown as published.
    Html(String),
    /// Markdown only: rendered here with `blyg-render`.
    Markdown(String),
}

/// Where a Markdown body's quotes resolve from.
#[derive(Debug, Clone, PartialEq)]
pub enum Scope {
    /// Someone else's item: held reading items from its origin (and your own
    /// items, when the origin is your blyg).
    Remote { origin: String, id: String },
    /// Your own item's working copy (as the studio preview renders it).
    Own(LocalId),
}

/// One document for the reader, before sanitizing and rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct Doc {
    pub body: Body,
    pub kind: blyg_render::Kind,
    /// `<base href>`: the author's origin (with a trailing slash).
    pub base: Option<String>,
    pub media: Vec<RemoteMedia>,
    pub scope: Scope,
    /// --- studio 0.71 --- what its generated text read, as the publisher
    /// disclosed it: one slot per gap (`None`: that gap disclosed nothing),
    /// listed under the post.
    pub generation: Vec<Option<blyg_core::ScopeProvenance>>,
}

/// What the loaded page was made from (a new page when this changes).
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    doc: Doc,
    font_px: u32,
    /// --- themes --- the colours and font the page was made with
    /// (`theme::reader_look`).
    look: u64,
}

/// --- a11y --- The post for a screen reader (HIG 01 R6, `post_ax`).
#[derive(Default)]
pub(crate) struct ReaderAx {
    /// One is on (the window's tree is being built). The Stream's bodies
    /// ask this too.
    pub(crate) on: bool,
    /// What the page on screen says, read once one is on. `None` where the
    /// web view says it itself (`post_ax::MIRRORED`).
    pub(crate) article: Option<Rc<Article>>,
    /// The post in the page and the page's `<base href>`, to read it from.
    source: Option<(post_ax::Content, Option<String>)>,
    /// The post: its nodes keep their ids when its page is loaded again.
    post: String,
    /// Counts the pages (`post_ax::numbered`).
    pub(crate) page: usize,
    /// Where its blocks are, as the page last said.
    pub(crate) places: Option<Places>,
    /// The page is there to be asked, and has been.
    ready: bool,
    asked: bool,
}

impl ReaderAx {
    /// Read the page, its `<details>` as `open` says.
    fn read(&mut self, open: &[bool]) {
        self.article = self
            .source
            .as_ref()
            .map(|(post, base)| Rc::new(post_ax::article(post, base.as_deref(), open)));
    }
}

pub struct Reader {
    slot: Rc<RefCell<Slot>>,
    pub(super) events: async_channel::Sender<SurfaceEvent>,
    pub(super) events_rx: Option<async_channel::Receiver<SurfaceEvent>>,
    failed: Option<String>,
    shown: Option<Shown>,
    /// The body is on screen this frame (set before layout).
    active: bool,
    dark: Option<bool>,
    viewport_w: Pixels,
    /// --- selection --- The page has a text selection (it says so).
    selected: bool,
    /// --- a11y --- What a screen reader is told of it.
    pub(crate) ax: ReaderAx,
    /// The height of its pane as last drawn ([`MainView::reader_pane_probe`]).
    pane_h: Rc<Cell<Option<Pixels>>>,
    /// And of the post's actions, under it.
    actions_h: Rc<Cell<Option<Pixels>>>,
    /// Pages loaded (tests).
    #[cfg(test)]
    pub(crate) pages: Vec<String>,
}

impl Reader {
    /// --- esc --- See `Studio::hand_back_keyboard`.
    pub(crate) fn hand_back_keyboard(&self) {
        self.slot.borrow_mut().with(|s| s.focus_parent());
    }

    pub(super) fn reclaim_keyboard(&self) {
        self.slot.borrow_mut().with(|s| s.reclaim_keyboard());
    }

    /// --- notes --- Ask the web view for its selected text (`false`: there's
    /// no web view to ask).
    pub fn selection(&self, reply: async_channel::Sender<String>) -> bool {
        match self.slot.borrow_mut().surface.as_mut() {
            Some(s) => {
                s.selection(reply);
                true
            }
            None => false,
        }
    }

    /// --- browser --- (`Studio::clip_webviews`)
    pub(super) fn set_clip(&self, edge: Option<Pixels>) {
        self.slot.borrow_mut().set_clip(edge);
    }

    pub fn new() -> Reader {
        let (tx, rx) = async_channel::unbounded();
        Reader {
            slot: Rc::default(),
            events: tx,
            events_rx: Some(rx),
            failed: None,
            shown: None,
            active: false,
            dark: None,
            viewport_w: px(0.),
            selected: false,
            ax: ReaderAx::default(),
            pane_h: Rc::default(),
            actions_h: Rc::default(),
            #[cfg(test)]
            pages: Vec::new(),
        }
    }

    pub fn active(&self) -> bool {
        self.active
    }

    /// --- selection --- The post on screen has text selected in it.
    pub fn has_selection(&self) -> bool {
        self.active && self.selected
    }

    #[cfg(test)]
    pub fn visible(&self) -> bool {
        self.slot.borrow().visible
    }

    /// The most the notes over the post take of the pane as last drawn.
    pub(crate) fn notes_max(&self) -> Option<Pixels> {
        let rest = self.pane_h.get()? - px(crate::app::reading::ABOVE_POST);
        Some(rest * 0.45)
    }

    /// Where a toast goes so this view doesn't cover it (to its left).
    pub fn toast_right(&self) -> Option<Pixels> {
        let slot = self.slot.borrow();
        match (slot.visible, slot.frame) {
            (true, Some(f)) => Some((self.viewport_w - f.origin.x).max(px(0.)) + px(14.)),
            _ => None,
        }
    }
}

/// The least of an open post's height ([`MainView::post_room`]): of its
/// pane, with larger text, and else in writing sizes.
const LEAST_OF_PANE: f32 = 0.4;
const LEAST_LINES: f32 = 6.5;

/// Notes in `h` how high its parent is, and draws again when that is news.
fn height_probe(h: &Rc<Cell<Option<Pixels>>>, cx: &Context<MainView>) -> AnyElement {
    let (h, view) = (h.clone(), cx.entity_id());
    canvas(
        move |b, _, cx| {
            if h.replace(Some(b.size.height)) != Some(b.size.height) {
                cx.defer(move |cx| cx.notify(view));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// `https://a.example/` for an origin with or without its trailing slash.
pub fn origin_base(origin: &str) -> Option<String> {
    let o = origin.trim();
    if !(o.starts_with("https://") || o.starts_with("http://")) {
        return None;
    }
    Some(format!("{}/", o.trim_end_matches('/')))
}

/// The HTML if there is any, else the Markdown, else nothing.
fn body_of(html: &str, md: &str) -> Option<Body> {
    if !html.trim().is_empty() {
        Some(Body::Html(html.to_string()))
    } else if !md.trim().is_empty() {
        Some(Body::Markdown(md.to_string()))
    } else {
        None
    }
}

/// Attached images as the permalink page lists them (after the text).
/// --- video clips --- `Some` when `url` is a clip (`.mp4`, `.webm`), with
/// its poster's address when it has one: studio 0.82 stores a clip with a
/// poster as `….p.mp4` (or `.p.webm`) beside `….p.jpg`.
fn clip_poster(url: &str) -> Option<Option<String>> {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let lower = path.to_ascii_lowercase();
    let ext = [".mp4", ".webm"].into_iter().find(|e| lower.ends_with(e))?;
    let stem = &path[..path.len() - ext.len()];
    Some(
        stem.to_ascii_lowercase()
            .ends_with(".p")
            .then(|| format!("{stem}.jpg")),
    )
}

pub fn attachments_html(media: &[RemoteMedia]) -> String {
    if media.is_empty() {
        return String::new();
    }
    let imgs: String = media
        .iter()
        .map(|m| {
            let (url, alt) = (
                blyg_render::escape_html(&m.url),
                blyg_render::escape_html(m.alt.as_deref().unwrap_or("")),
            );
            match clip_poster(&m.url) {
                // --- video clips --- as the studio's `attachmentHtml` draws
                // one (the sanitizer then makes it the reader's stand-in).
                Some(poster) => {
                    let poster = poster
                        .map(|p| format!(" poster=\"{}\"", blyg_render::escape_html(&p)))
                        .unwrap_or_default();
                    let label = if alt.is_empty() { "video".into() } else { alt };
                    format!(
                        "<p><video src=\"{url}\"{poster} controls preload=\"metadata\" \
                         playsinline><a href=\"{url}\">{label}</a></video></p>\n"
                    )
                }
                None => format!("<p><img src=\"{url}\" alt=\"{alt}\" loading=\"lazy\"></p>\n"),
            }
        })
        .collect();
    format!("<div class=\"blyg-attachments\">\n{imgs}</div>")
}

/// Literata (regular and italic), inlined: the WebView's own process can't
/// see the fonts the app registers with CoreText, and the CSP allows fonts
/// from `data:` only.
fn font_faces() -> &'static str {
    static CSS: OnceLock<String> = OnceLock::new();
    CSS.get_or_init(|| {
        let files = crate::fonts::LITERATA;
        format!(
            "{}{}",
            face("Literata", "normal", 400, files[0]),
            face("Literata", "italic", 400, files[1])
        )
    })
}

/// One inlined `@font-face`.
fn face(family: &str, style: &str, weight: u16, bytes: &[u8]) -> String {
    format!(
        "@font-face {{ font-family: \"{family}\"; font-style: {style}; font-weight: {weight}; \
         font-display: swap; src: url(data:font/ttf;base64,{}) format(\"truetype\"); }}\n",
        super::local_media::base64(bytes)
    )
}

/// A bundled family's faces (regular, italic, bold), inlined once each.
fn bundle_faces(b: Bundle, family: &str) -> &'static str {
    static CSS: [OnceLock<String>; 5] = [const { OnceLock::new() }; 5];
    let (slot, faces): (usize, &[(&str, u16, usize)]) = match b {
        Bundle::Literata => (
            0,
            &[("normal", 400, 0), ("italic", 400, 1), ("normal", 700, 3)],
        ),
        Bundle::SourceSerif => (
            1,
            &[("normal", 400, 0), ("italic", 400, 1), ("normal", 700, 3)],
        ),
        Bundle::Quattro => (
            2,
            &[("normal", 400, 0), ("italic", 400, 1), ("normal", 700, 2)],
        ),
        Bundle::EtBook => (
            3,
            &[("normal", 400, 0), ("italic", 400, 1), ("normal", 700, 2)],
        ),
        Bundle::Inter => (
            4,
            &[("normal", 400, 0), ("italic", 400, 1), ("normal", 700, 4)],
        ),
    };
    CSS[slot].get_or_init(|| {
        let files = b.files();
        faces
            .iter()
            .filter_map(|&(style, weight, i)| Some(face(family, style, weight, files.get(i)?)))
            .collect()
    })
}

/// The post's text font in the reader: the writing font (a theme's, e.g.
/// Portolan's ET Book, unless the config sets one), bundled fonts inlined,
/// macOS's by name. Literata, the stylesheet's own, adds nothing.
pub fn text_font_css(font: Option<FontChoice>) -> String {
    let Some(f) = font.filter(|f| f.family != "Literata") else {
        return String::new();
    };
    let (faces, stack) = match (f.bundled, f.family) {
        (Some(b), fam) => (bundle_faces(b, fam), format!("\"{fam}\"")),
        (None, ".SystemUIFont") => ("", "-apple-system, system-ui".to_string()),
        (None, crate::prefs::NEW_YORK) => ("", "\"New York\", ui-serif".to_string()),
        (None, fam) => ("", format!("\"{fam}\"")),
    };
    format!(
        "{faces}body {{ font-family: {stack}, Literata, \"Iowan Old Style\", Charter, Georgia, serif; }}\n"
    )
}

/// The reader's additions on top of the app theme (`BUILTIN_CSS`, the Tufte
/// palette in light and dark): the fonts, the text size, a left-aligned
/// column under the native header, and generated spans. Their reset here
/// is overridden by the shell's `studio_css`, which comes later, so the
/// reader shows the studio tint; [`generated_note`] says the mark is the
/// publisher's own. Quote
/// boxes, selection, highlights and diff marks take the theme's colours
/// (`theme::reader_vars`), with the plain look's as fallbacks.
pub fn reader_css(font_px: f32) -> String {
    format!(
        "{faces}{text_font}
body {{ padding: 4px 32px 44px; font-size: {font_px}px; }}
blockquote {{ background: var(--quote-bg, var(--wash)); border-left-color: var(--quote-rule, var(--rule));
  border-radius: 0 var(--radius, 4px) var(--radius, 4px) 0; }}
::selection {{ background: var(--selection, rgba(164, 39, 27, 0.2)); }}
mark {{ background: var(--mark, rgba(224, 161, 0, 0.3)); color: inherit; border-radius: 2px; }}
ins {{ background: var(--ins, rgba(58, 166, 85, 0.18)); text-decoration: none; }}
del {{ background: var(--del, rgba(194, 55, 38, 0.16)); text-decoration-color: var(--over, #c23726); }}
hr {{ border-top-color: var(--rule); }}
article {{ max-width: 38em; margin: 0; }}
/* A thread's first line is its title: a heading here, as the stream shows it. */
article.thread > .item-content > p:first-child {{
  font-size: 1.3em; font-weight: 600; line-height: 1.3; margin-top: 0.2em;
}}
.blyg-tk-gen {{ background: none; box-shadow: none; padding: 0; border-radius: 0; cursor: help; }}
.blyg-gen-note {{
  margin-top: 1.6em; color: var(--muted, #888);
  font: 11.5px Inter, -apple-system, system-ui, sans-serif;
}}
.blyg-gen-read {{ color: var(--muted, #888); font: 11.5px Inter, -apple-system, system-ui, sans-serif; }}
.blyg-gen-read-h {{ margin: 0.4em 0 0.2em; }}
.blyg-gen-read ul {{ margin: 0; padding-left: 1.2em; }}
.blyg-gen-read a {{ color: inherit; word-break: break-all; }}
blockquote.blyg-transclusion {{ font-family: inherit; }}
blockquote.blyg-transclusion[data-blyg-id] {{ cursor: pointer; }}
.blyg-qfoot {{
  display: block; margin-top: .45em; color: var(--muted, #888);
  font: 11.5px Inter, -apple-system, system-ui, sans-serif;
}}
.blyg-qorigin {{ color: inherit; border-bottom: 1px dashed currentColor; }}
.blyg-qorigin:hover, .blyg-qopen:hover {{ color: var(--accent, #a4271b); }}
.blyg-attachments {{ margin-top: 1.2em; }}
.blyg-provenance, figcaption, .stub-cite {{ font-family: Inter, -apple-system, system-ui, sans-serif; }}
",
        faces = font_faces(),
        text_font = text_font_css(crate::theme::reader_font())
    )
}

/// The complete page for the reader: `content` (untrusted) sanitized, the
/// attachments after it, the item's `<article>`, the app theme, and the
/// reader CSP with `<base href>` at the author's origin.
#[cfg(test)]
pub fn reader_page(content: &str, doc: &Doc, font_px: f32) -> String {
    reader_page_named(content, doc, font_px, &|_| None, &|_| None)
}

/// [`reader_page`], naming quote origins with `name_of` (a subscription's
/// title) in the quote boxes' footers; the host otherwise.
pub fn reader_page_named(
    content: &str,
    doc: &Doc,
    font_px: f32,
    name_of: &dyn Fn(&str) -> Option<String>,
    post_name: &dyn Fn(&blyg_core::ProvenanceSource) -> Option<crate::ai::read::Named>,
) -> String {
    let clean = sanitize(&format!("{content}\n{}", attachments_html(&doc.media)));
    let post_origin = match &doc.scope {
        Scope::Remote { origin, .. } => Some(origin.clone()),
        Scope::Own(_) => doc.base.clone(),
    };
    let clean = match post_origin {
        Some(o) => quote_footers(&clean, &o, name_of),
        None => clean,
    };
    let clean = generated_note(&clean);
    let clean = format!(
        "{clean}{}",
        generation_read(
            &doc.generation,
            post_name,
            matches!(doc.scope, Scope::Own(_)),
        )
    );
    let body = blyg_render::article_html(doc.kind, &clean, None, None);
    // --- themes --- the theme's colours over the fallback stylesheet, and
    // its quote-box shape last, so it wins over the reader's defaults.
    let css = format!(
        "{BUILTIN_CSS}\n{}{}",
        reader_css(font_px),
        crate::theme::reader_vars()
    );
    blyg_render::page_shell_with(
        &css,
        &body,
        &ShellOpts {
            title: "Reading".into(),
            base_href: doc.base.clone(),
            reader: true,
            lang: Some(crate::prefs::page_lang()), // --- lang ---
        },
    )
}

/// What the reader says about text a post marks as generated.
pub const GENERATED_NOTE: &str =
    "Some text here is marked as generated. That is the publisher's own disclosure, not verified.";

/// Spec §5.7 (decision #59): `blyg-tk-gen` is the publisher's own claim, and
/// a client that points it out says so. The reader tints marked text (see
/// [`reader_css`]); each marked span or block gets the note as a tooltip,
/// and the post ends with it in the quote footers' small type. `html` is
/// already sanitized, so the class is written exactly this way.
pub fn generated_note(html: &str) -> String {
    const MARK: &str = "class=\"blyg-tk-gen\"";
    if !html.contains(MARK) {
        return html.to_string();
    }
    let titled = html.replace(MARK, &format!("{MARK} title=\"{GENERATED_NOTE}\""));
    format!("{titled}<p class=\"blyg-gen-note\">{GENERATED_NOTE}</p>\n")
}

/// --- studio 0.71 --- Under a post whose generated text the publisher
/// disclosed: what each scope read. The posts it drew on (a post on another
/// blyg was told, by a mention), by title when held here (`name_of`),
/// else by their blyg, never by id; and the web pages its model read, by
/// address (and site, when that isn't the host). Each gap by its number
/// among all of the post's (`generation` holds one slot per gap). The
/// page's own HTML is already sanitized; this is built here, every value
/// escaped, and a link only for an http(s) address. Empty when nothing was
/// read. `yours`: the post is your own.
pub fn generation_read(
    generation: &[Option<blyg_core::ScopeProvenance>],
    name_of: &dyn Fn(&blyg_core::ProvenanceSource) -> Option<crate::ai::read::Named>,
    yours: bool,
) -> String {
    use crate::ai::read::{self, Open};
    use blyg_render::escape_html as esc;
    let web = |u: &str| match url::Url::parse(u) {
        Ok(p) if matches!(p.scheme(), "http" | "https") => Some(p.to_string()),
        _ => None,
    };
    let a = |href: &str, text: &str| format!("<a href=\"{}\">{}</a>", esc(href), esc(text));
    // Another blyg decides how long this is: the first `read::SHOWN`
    // entries, then how many more.
    let (scopes, more) = read::capped(read::scopes(generation, name_of, yours));
    if scopes.is_empty() {
        return String::new();
    }
    let many = generation.len() > 1;
    let mut out = format!(
        "<div class=\"blyg-gen-read\"><p class=\"blyg-gen-read-h\">{}</p>\
         <p class=\"blyg-gen-read-n\">{}</p><ul>",
        esc(GENERATION_READ),
        esc(GENERATION_TOLD_NO_ONE)
    );
    for (n, entries) in scopes {
        let tk = if many {
            format!("{} · ", read::scope_label(n))
        } else {
            String::new()
        };
        for e in entries {
            // The words, the post's title (or "a post") as its link.
            let what = match (
                &e.link,
                e.link.as_ref().and_then(|(_, o)| match o {
                    Open::Web(u) => web(u),
                    Open::Own(_) => None,
                }),
            ) {
                (Some((label, _)), Some(href)) if e.what.contains(label.as_str()) => {
                    let (before, after) = e.what.split_once(label.as_str()).unwrap_or_default();
                    format!("{}{}{}", esc(before), a(&href, label), esc(after))
                }
                _ => esc(&e.what),
            };
            let url = e.url.as_deref().map(|u| match web(u) {
                Some(href) => format!(" · {}", a(&href, u)),
                None => format!(" · {}", esc(u)),
            });
            let mark = if e.tells {
                format!(
                    " <span class=\"blyg-gen-mark\">· {}</span>",
                    esc(GENERATION_TOLD)
                )
            } else {
                String::new()
            };
            out.push_str(&format!(
                "<li>{}{what}{}{mark}</li>",
                esc(&tk),
                url.unwrap_or_default()
            ));
        }
    }
    if more > 0 {
        out.push_str(&format!("<li>{}</li>", esc(&read::more(more))));
    }
    out.push_str("</ul></div>\n");
    out
}

/// The heading over [`generation_read`].
pub const GENERATION_READ: &str = "What its generated text read, as the publisher disclosed it:";
/// Under the heading: what the entries without a mark did.
pub const GENERATION_TOLD_NO_ONE: &str = "Web pages and the blyg's own posts tell no one.";
/// A source on another blyg: its author was told (a mention).
pub const GENERATION_TOLD: &str = "its author was told";

// --- quote targets ---

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let pat = format!(" {name}=\"");
    let at = tag.find(&pat)? + pat.len();
    let end = tag[at..].find('"')?;
    Some(&tag[at..at + end])
}

/// Give each (resolved) quote box a footer: "quoted from <name> · v2 · open
/// original". The name (`.blyg-qorigin`, carrying the origin) opens the
/// profile; a click anywhere else in the box opens the original post (the
/// host script, `webview::HOST_SCRIPT`). `html` is already sanitized; the
/// footer's own text is escaped here. Every layer at any depth gets one
/// (studio 0.49, "browse the thicket"): a quote without `data-blyg-origin`
/// is from the blyg of the layer that baked it, the enclosing quote's, and
/// at the top the post's own (`post_origin`), as upstream's
/// `injectNestedProvenance`.
pub fn quote_footers(
    html: &str,
    post_origin: &str,
    name_of: &dyn Fn(&str) -> Option<String>,
) -> String {
    // Per open blockquote: the footer to put before its end tag, if any, and
    // the origin a layer inside it inherits.
    let mut stack: Vec<(Option<String>, String)> = Vec::new();
    let mut inserts: Vec<(usize, String)> = Vec::new();
    for (start, tag) in blockquote_tags(html) {
        if tag.starts_with("</") {
            if let Some((Some(footer), _)) = stack.pop() {
                inserts.push((start, footer));
            }
            continue;
        }
        let quote = attr(tag, "class").is_some_and(|c| {
            let mut cls = c.split_whitespace();
            cls.clone().any(|x| x == "blyg-transclusion") && !cls.any(|x| x == "unresolved")
        }) && attr(tag, "data-blyg-id").is_some();
        let inherited = stack
            .last()
            .map(|(_, o)| o.clone())
            .unwrap_or_else(|| post_origin.to_string());
        let origin = attr(tag, "data-blyg-origin")
            .map(unescape)
            .filter(|o| o.starts_with("https://") || o.starts_with("http://"))
            .filter(|_| quote)
            .unwrap_or(inherited);
        stack.push((quote.then(|| quote_footer(tag, &origin, name_of)), origin));
    }
    let mut out = html.to_string();
    for (at, footer) in inserts.into_iter().rev() {
        out.insert_str(at, &footer);
    }
    out
}

/// One quote layer's footer: "quoted from <name> · v2 · open original".
fn quote_footer(tag: &str, origin: &str, name_of: &dyn Fn(&str) -> Option<String>) -> String {
    let name = name_of(origin)
        .unwrap_or_else(|| crate::vm::url_host(origin).unwrap_or_else(|| origin.to_string()));
    let version = attr(tag, "data-blyg-version")
        .and_then(|v| v.parse::<u32>().ok())
        .map(|v| format!(" · v{v}"))
        .unwrap_or_default();
    format!(
        "<div class=\"blyg-qfoot\">quoted from <span class=\"blyg-qorigin\" \
         data-blyg-origin=\"{}\">{}</span>{version} · <span class=\"blyg-qopen\">open original</span></div>\n",
        blyg_render::escape_html(origin),
        blyg_render::escape_html(&name),
    )
}

/// Every `<blockquote …>` and `</blockquote>` tag in `html`, with its offset.
fn blockquote_tags(html: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = html[at..].find('<') {
        let start = at + i;
        let rest = &html[start..];
        let lower = rest
            .get(..12)
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        let open = lower.starts_with("<blockquote")
            && rest[11..].starts_with(|c: char| c == '>' || c.is_whitespace());
        let close = lower.starts_with("</blockquote");
        if open || close {
            let Some(end) = rest.find('>') else { break };
            out.push((start, &rest[..=end]));
            at = start + end + 1;
        } else {
            at = start + 1;
        }
    }
    out
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Render a Markdown-only item of someone else's with `blyg-render`,
/// resolving quotes from what's held for its origin: reading items from the
/// same origin, plus your own items when that origin is your blyg.
pub fn render_remote_md(
    backend: &dyn Backend,
    origin: &str,
    id: &str,
    md: &str,
    kind: blyg_render::Kind,
) -> String {
    let mount = origin.trim_end_matches('/').to_string();
    let resolver = if md.contains("![[") {
        let rss: Vec<SubId> = backend
            .subscriptions()
            .into_iter()
            .filter(|s| s.kind == SubscriptionKind::Rss)
            .map(|s| s.id)
            .collect();
        let same = |a: &str| blyg_core::origin::same(a, origin);
        let reading = backend
            .reading()
            .into_iter()
            .filter(|r| same(&r.origin))
            .collect();
        let own = if backend.base_url().is_some_and(|b| same(&b)) {
            backend.items()
        } else {
            Vec::new()
        };
        StoreResolver::new(own, reading, &rss, &mount)
    } else {
        StoreResolver::empty(&mount)
    };
    let opts = RenderOpts {
        data_line: false,
        provenance: true,
        mount,
        self_id: Some(id.to_string()),
    };
    blyg_render::render_preview(md, kind, &resolver, &opts).html
}

// ================================================================ MainView hooks

impl MainView {
    /// What the reader body should show now, if anything.
    pub(crate) fn reader_doc(&self) -> Option<Doc> {
        match self.reading.view {
            View::Reading => {
                // --- reader view --- the author's own page instead.
                if self.site_view_shown() {
                    return None;
                }
                let o = self.reading.opened.as_ref()?;
                let item = &o.item;
                let base = origin_base(&item.origin);
                let kind = render_kind(item.kind);
                let scope = Scope::Remote {
                    origin: item.origin.clone(),
                    id: item.remote_id.to_string(),
                };
                if let Some(v) = o.pinned_on_screen() {
                    if o.diff_vs_now {
                        return None; // the native diff instead
                    }
                    let pin = o.pins.get(&v.version)?.ready()?;
                    return Some(Doc {
                        body: body_of(&pin.content_html, &pin.content_md)?,
                        kind,
                        base,
                        media: Vec::new(), // a pin document has no media[]
                        scope,
                        generation: Vec::new(), // disclosed for the current version
                    });
                }
                let tombstone = item.state == "tombstone";
                if tombstone && item.pinned_version_retained.is_none() {
                    return None;
                }
                let media = if tombstone {
                    Vec::new()
                } else {
                    o.changelog
                        .ready()
                        .and_then(|log| log.iter().find(|v| v.current && v.version == item.version))
                        .map(|v| v.media.clone())
                        .unwrap_or_default()
                };
                Some(Doc {
                    body: body_of(&item.content_html, &item.content_md)?,
                    kind,
                    base,
                    media,
                    scope,
                    generation: if tombstone {
                        Vec::new()
                    } else {
                        item.generated
                            .iter()
                            .flatten()
                            .map(blyg_core::ScopeProvenance::from_served)
                            .collect()
                    },
                })
            }
            View::Posts => {
                let own = self.reading.own.as_ref()?;
                let item = self.backend.item(&own.id)?;
                if own.sel.unwrap_or(item.version) != item.version {
                    return None;
                }
                Some(Doc {
                    body: Body::Markdown(item.content_md.clone()),
                    kind: render_kind(item.kind),
                    base: self.backend.base_url().as_deref().and_then(origin_base),
                    media: Vec::new(),
                    // Your own: what Burrow and your blyg recorded for
                    // this text.
                    generation: self
                        .backend
                        .tracked_tk_provenance(&item.local_id)
                        .filter(|(keyed, _)| *keyed == item.content_md)
                        .map(|(_, s)| s)
                        .unwrap_or_default(),
                    scope: Scope::Own(item.local_id.clone()),
                })
            }
            _ => None,
        }
    }

    /// The content HTML for a document (untrusted until sanitized).
    fn reader_content(&self, doc: &Doc) -> String {
        match (&doc.body, &doc.scope) {
            (Body::Html(h), _) => h.clone(),
            (Body::Markdown(md), Scope::Remote { origin, id }) => {
                render_remote_md(&*self.backend, origin, id, md, doc.kind)
            }
            (Body::Markdown(md), Scope::Own(id)) => {
                let item = self.backend.item(id);
                super::render_doc(&*self.backend, item.as_ref(), md).html
            }
        }
    }

    /// Per frame, before layout (from `studio_frame`): decide what the body
    /// shows, create the WebView the first time, load a new page when the
    /// document changed, and hide it whenever it isn't on screen or something
    /// GPUI draws would be under it.
    pub(super) fn reader_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let want = self.reader_doc();
        // --- a11y ---
        let on = window.is_a11y_active();
        let ax = &mut self.studio.reader.ax;
        ax.asked &= on; // what it said while off was dropped
        ax.on = on;
        self.ask_places();
        self.studio.reader.active = want.is_some();
        self.studio.reader.viewport_w = window.viewport_size().width;
        let r = &mut self.studio.reader;
        if want.is_some() && r.failed.is_none() && r.slot.borrow().surface.is_none() {
            let factory: Factory = cx
                .try_global::<FactoryGlobal>()
                .map(|g| g.0.clone())
                .unwrap_or_else(webview::default_factory);
            match factory(window, r.events.clone()) {
                Ok(surface) => {
                    r.slot.borrow_mut().surface = Some(surface);
                    r.shown = None;
                    // A new web view follows the OS until told otherwise:
                    // the light/dark noted while there was none never
                    // reached it (`theme = light` read dark under dark macOS).
                    r.dark = None;
                }
                Err(msg) => {
                    eprintln!("blygger: {msg}");
                    r.failed = Some(msg);
                }
            }
        }
        let dark = self.palette.dark;
        if self.studio.reader.dark != Some(dark) {
            self.studio.reader.dark = Some(dark);
            self.studio
                .reader
                .slot
                .borrow_mut()
                .with(|s| s.set_dark(dark));
        }
        if let Some(doc) = want {
            let shown = Shown {
                font_px: self.prefs.font_size.round() as u32,
                doc,
                look: crate::theme::reader_look(), // --- themes ---
            };
            let has_surface = self.studio.reader.slot.borrow().surface.is_some();
            if has_surface && self.studio.reader.shown.as_ref() != Some(&shown) {
                let content = self.reader_content(&shown.doc);
                let subs = self.backend.subscriptions();
                let name_of = |o: &str| {
                    subs.iter()
                        .find(|s| blyg_core::profile::same_origin(&s.origin, o))
                        .map(|s| s.title.clone())
                        .filter(|t| !t.trim().is_empty())
                };
                // --- studio 0.71 --- the posts its generated text read,
                // by title when held here; one of yours by its page.
                let home = match &shown.doc.scope {
                    Scope::Remote { origin, .. } => Some(origin.as_str()),
                    Scope::Own(_) => None,
                };
                let names = crate::ai::read::Names::new(&*self.backend, home);
                let backend = self.backend.clone();
                let post_name = |s: &blyg_core::ProvenanceSource| {
                    let mut n = names.get(s)?;
                    if let Some(crate::ai::read::Open::Own(id)) = &n.open {
                        n.open = backend
                            .item(id)
                            .and_then(|i| i.permalink)
                            .map(crate::ai::read::Open::Web);
                    }
                    Some(n)
                };
                let page = reader_page_named(
                    &content,
                    &shown.doc,
                    shown.font_px as f32,
                    &name_of,
                    &post_name,
                );
                // --- a11y --- the page carries its number.
                let n = self.studio.reader.ax.page + 1;
                let page = post_ax::numbered(&page, n);
                self.studio.reader.slot.borrow_mut().with(|s| s.load(&page));
                self.studio.reader.selected = false; // --- selection ---
                #[cfg(test)]
                self.studio.reader.pages.push(page.clone());
                // --- a11y ---
                self.studio.reader.ax = ReaderAx {
                    on,
                    page: n,
                    post: match &shown.doc.scope {
                        Scope::Remote { origin, id } => format!("{origin}-{id}"),
                        Scope::Own(id) => format!("own-{}", id.0),
                    },
                    source: (post_ax::MIRRORED.then(|| post_ax::content(&page)).flatten())
                        .map(|post| (post, shown.doc.base.clone())),
                    ..Default::default()
                };
                self.studio.reader.shown = Some(shown);
            }
        }
        let dropdown = self.reading.opened.as_ref().is_some_and(|o| o.dropdown)
            && self.reading.view == View::Reading;
        let suppressed = self.sheet.is_open()
            || self.ai.has_overlay()
            || self.ext.has_overlay() // --- extensions ---
            || self.reading.sheet.is_some()
            || dropdown
            || self.onboarding.flow.is_some()
            // The tour shows the post only where its card isn't.
            || self.tutorial_hides_reader(window)
            // Every GPUI overlay that can sit over the body belongs here (and
            // in `studio_frame`): a native view draws above all GPUI content.
            || self.profile_sheet_open()
            // --- reader folders --- the sources pane's context menu.
            || self.reading.src_menu.is_some();
        // --- a11y --- read once somebody listens, from the page itself, so
        // the two agree.
        if on && !suppressed && self.studio.reader.ax.article.is_none() {
            let ax = &mut self.studio.reader.ax;
            let open = ax.places.as_ref().map(|p| p.open.clone());
            ax.read(&open.unwrap_or_default());
        }
        let active = self.studio.reader.active;
        let mut slot = self.studio.reader.slot.borrow_mut();
        slot.suppressed = suppressed;
        if !active || suppressed {
            slot.hide();
        }
    }

    pub(crate) fn reader_event(
        &mut self,
        ev: SurfaceEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            SurfaceEvent::Ready => {
                // --- a11y --- a new page: ask it again.
                let ax = &mut self.studio.reader.ax;
                (ax.ready, ax.asked) = (true, false);
                self.ask_places();
                // --- selection --- the pill by a selection, for someone
                // else's post (not your own, shown here from Posts).
                if self.reader_selection_ui() {
                    let js = webview::selection_ui_js();
                    self.studio.reader.slot.borrow_mut().with(|s| s.eval(&js));
                }
                if crate::dev_flags::get().timing {
                    self.studio.reader.slot.borrow_mut().with(|s| s.probe());
                }
            }
            // --- a11y ---
            SurfaceEvent::Places(places) => {
                let ax = &mut self.studio.reader.ax;
                // Nobody listens, or the last page said it.
                if !ax.on || places.page != ax.page {
                    return;
                }
                if ax.places.as_ref() != Some(&places) {
                    // A `<details>` was opened or closed: read it again.
                    // The page counts only so many: the rest don't differ.
                    let changed = |a: &Rc<Article>| {
                        let mut both = a.open.iter().zip(&places.open);
                        both.any(|(was, now)| was != now)
                    };
                    if ax.article.as_ref().is_some_and(changed) {
                        ax.read(&places.open);
                    }
                    ax.places = Some(places);
                    cx.notify();
                }
            }
            // --- selection ---
            SurfaceEvent::Selected(on) => self.studio.reader.selected = on,
            SurfaceEvent::QuoteSelection => {
                self.quote_from(Some(crate::app::notes::QuoteFrom::Reader), window, cx)
            }
            // A click in the page: the keyboard goes back to the list.
            SurfaceEvent::JumpToLine(_) | SurfaceEvent::Refocus => {
                self.studio
                    .reader
                    .slot
                    .borrow_mut()
                    .with(|s| s.focus_parent());
                if self.reading.view == View::Reading {
                    // --- reader folders --- a click in the post: its pane.
                    self.reading.pane = crate::app::reading::sources_vm::Pane::Post;
                    cx.notify();
                    window.focus(&self.reading.focus, cx);
                } else {
                    window.focus(&self.focus, cx);
                }
            }
            // --- browser --- a link: the browser pane, or the default browser
            // (the click's modifiers and `open-links` decide).
            // --- browse --- in the reading pane, a link that names a blyg
            // item opens here (a step of the walk); the rest as before.
            SurfaceEvent::OpenUrl(url) if self.reader_selection_ui() => {
                let modified = webview::peek_click_modifiers().is_some_and(|(c, a)| c || a);
                self.browse_link(url, modified, true, window, cx)
            }
            SurfaceEvent::OpenUrl(url) => self.open_link(url, window, cx),
            SurfaceEvent::OpenOrigin(origin) => self.open_profile(origin, window, cx),
            // --- quote targets --- the quote's original, in the reading pane.
            SurfaceEvent::OpenQuote {
                origin,
                id,
                version,
            } => self.browse_follow(
                blyg_core::browse::BrowseVia::Quote,
                origin,
                id,
                version,
                window,
                cx,
            ),
            // --- reader folders --- Space at the end of the page.
            SurfaceEvent::PageEnd => self.open_next_unread(window, cx),
            // --- stub quotes --- the editor preview's alone.
            SurfaceEvent::StubSelection(_) => {}
            SurfaceEvent::Escape => self.escape_from_web_view(window, cx), // --- esc ---
        }
    }

    /// --- selection --- Whether the page shows the pill by a selection
    /// ("Quote in draft"): for someone else's post in the Reading screen.
    /// Replying with a passage happens in the stub editor now (studio 0.31).
    pub(crate) fn reader_selection_ui(&self) -> bool {
        self.reading.view == View::Reading && self.reading.opened.is_some()
    }

    /// --- reader folders --- Run `js` in the reader's page. False when
    /// there's no page to run it in (not created yet, or failed).
    pub(crate) fn reader_eval(&self, js: &str) -> bool {
        let r = &self.studio.reader;
        if r.failed.is_some() || !r.active {
            return false;
        }
        let mut slot = r.slot.borrow_mut();
        if slot.surface.is_none() {
            return false;
        }
        slot.with(|s| s.eval(js));
        true
    }

    /// Notes how high the pane with the open post is, and draws again when
    /// that is news: the notes above the post take a part of it.
    pub(crate) fn reader_pane_probe(&self, cx: &Context<Self>) -> AnyElement {
        height_probe(&self.studio.reader.pane_h, cx)
    }

    /// The same of the post's actions: they take more rows in a narrow pane.
    pub(crate) fn post_actions_probe(&self, cx: &Context<Self>) -> AnyElement {
        height_probe(&self.studio.reader.actions_h, cx)
    }

    /// Whether the pane as last drawn has room for the post's actions, the
    /// least of the post, and some of what stands over it and (`beside`)
    /// under it. Where it hasn't, they scroll with the last.
    pub(crate) fn actions_have_room(&self, beside: bool) -> bool {
        let r = &self.studio.reader;
        let (Some(pane), Some(actions)) = (r.pane_h.get(), r.actions_h.get()) else {
            return true;
        };
        let scale = self.prefs.ui_scale;
        let post = match scale.is_large() {
            true => pane * LEAST_OF_PANE,
            false => px(LEAST_LINES * self.prefs.font_size),
        };
        let least = if beside { 48. + 40. } else { 48. };
        actions + post + px(least * scale.get()) <= pane
    }

    /// The least height of an open post's text, whatever stands over and
    /// under it: some four lines, or with larger text (which makes all that
    /// taller too) two fifths of the pane.
    pub(crate) fn post_room(&self) -> Length {
        match self.prefs.ui_scale.is_large() {
            true => relative(LEAST_OF_PANE).into(),
            false => px(LEAST_LINES * self.prefs.font_size).into(),
        }
    }

    /// The body: the WebView is placed over this element's bounds.
    pub(crate) fn reader_pane(&self, p: &Palette, cx: &Context<Self>) -> AnyElement {
        let base = div()
            .id("reader-body")
            .relative()
            .flex_1()
            .min_h(self.post_room())
            .min_w_0()
            .w_full()
            .bg(p.bg);
        if let Some(msg) = self.studio.reader.failed.clone() {
            return base
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.))
                .text_color(p.muted)
                .ui_text(TextSize::Body)
                .font_family("Inter")
                .child(crate::app::bars::pane_words(msg, self.prefs.ui_scale))
                .into_any_element();
        }
        let slot = self.studio.reader.slot.clone();
        base.child(
            canvas(
                |bounds, _, _| bounds,
                move |_, bounds, window, _| {
                    slot.borrow_mut()
                        .place(bounds, window.content_mask().bounds)
                },
            )
            .size_full(),
        )
        .children(self.reader_article(cx)) // --- a11y ---
        .into_any_element()
    }

    /// --- a11y --- Have the page say where its blocks are, once a screen
    /// reader is on and the page is there.
    fn ask_places(&mut self) {
        let r = &mut self.studio.reader;
        if post_ax::MIRRORED && r.ax.on && r.ax.ready && !r.ax.asked {
            r.ax.asked = true;
            r.slot.borrow_mut().with(|s| s.eval(post_ax::PLACES_JS));
        }
    }

    /// --- a11y --- The post on screen as accessibility nodes, over the web
    /// view's bounds (nothing is drawn). A link's press is the event its
    /// click sends.
    fn reader_article(&self, cx: &Context<Self>) -> Option<AnyElement> {
        use gpui_kit::accesskit::Action;
        let r = &self.studio.reader;
        let article = r.ax.article.as_ref().filter(|a| !a.said.is_empty())?;
        // Nothing to read while a sheet or a menu hides the web view.
        if !r.ax.on || r.slot.borrow().suppressed {
            return None;
        }
        let size = r.slot.borrow().frame.map(|f| f.size);
        let cut_top = r.slot.borrow().cut_top;
        // A page with other blocks than were read here can't be matched up.
        let places = r.ax.places.as_ref();
        let matched = places.is_none_or(|p| p.blocks == article.blocks);
        let count = article.said.len() as f32;
        let said = article.said.iter().enumerate().map(|(i, s)| {
            let id = crate::a11y::keyed("reading.article-part", format_args!("{}-{i}", r.ax.post));
            let el = post_ax::element(id, &s.node);
            // Until the page has said where, over the whole pane.
            let at = places.filter(|_| matched).and_then(|p| p.at.get(s.block));
            let el = match (at, size) {
                (Some(at), Some(z)) => {
                    let [x, y, w, h] = post_ax::in_view(*at, z.width.into(), z.height.into());
                    el.left(px(x)).top(px(y)).w(px(w)).h(px(h))
                }
                _ => el.inset_0(),
            };
            let (block, part) = if matched {
                (Some(s.block), s.part)
            } else {
                (None, i as f32 / count)
            };
            let el = on_ax(el, Action::ScrollIntoView, cx, move |this, _, _| {
                this.reader_eval(&post_ax::show_js(block, part));
            });
            match &s.node {
                post_ax::Node::Link(..) => {
                    let article = article.clone();
                    on_ax(el, Action::Click, cx, move |this, window, cx| {
                        if let post_ax::Node::Link(_, to) = &article.said[i].node {
                            this.reader_event(to.clone(), window, cx)
                        }
                    })
                }
                post_ax::Node::Details(_, nth, _) => {
                    let nth = *nth;
                    on_ax(el, Action::Click, cx, move |this, _, _| {
                        this.reader_eval(&post_ax::toggle_js(nth));
                    })
                }
                _ => el,
            }
        });
        Some(
            div()
                .id("reading.article")
                .accessibility_id("reading.article")
                .role(Role::Article)
                .aria_label("Post text")
                .absolute()
                .inset_0()
                .top(cut_top)
                .children(said)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Body, Doc, RemoteMedia, Scope, body_of, origin_base, quote_footers, reader_page};

    /// --- video clips --- An attached clip is a clip, as the studio's
    /// `attachmentHtml` draws it, and the reader's stand-in in the end: a
    /// link to it, with its poster when it has one (`….p.mp4` beside
    /// `….p.jpg`).
    #[test]
    fn an_attached_clip_is_a_stand_in_with_its_poster() {
        let media = [
            RemoteMedia {
                url: "https://blyg.example.com/media/01k2/aaaa.p.mp4".into(),
                alt: Some("the harbour".into()),
            },
            RemoteMedia {
                url: "https://blyg.example.com/media/01k2/bbbb.webm".into(),
                alt: None,
            },
        ];
        let html = super::sanitize(&super::attachments_html(&media));
        assert!(
            !html.contains("<img src=\"https://blyg.example.com/media/01k2/aaaa.p.mp4"),
            "{html}"
        );
        assert!(
            html.contains("href=\"https://blyg.example.com/media/01k2/aaaa.p.mp4\""),
            "{html}"
        );
        assert!(
            html.contains("<img src=\"https://blyg.example.com/media/01k2/aaaa.p.jpg\""),
            "{html}"
        );
        assert!(
            html.contains("href=\"https://blyg.example.com/media/01k2/bbbb.webm\""),
            "{html}"
        );
        assert_eq!(html.matches("Video").count(), 2, "{html}");
    }

    /// Issue #3: each resolved quote box gets "quoted from <name> · vN ·
    /// open original"; the name carries the origin (profile), the rest of
    /// the box opens the post. Nested quotes each get their own footer.
    #[test]
    fn quote_boxes_get_a_footer_naming_the_origin() {
        let html = "<p>intro</p>\n<blockquote class=\"blyg-transclusion\" data-blyg-id=\"01aaa\" \
                    data-blyg-version=\"2\" data-blyg-origin=\"https://ada.blyg.example.com/\">\n\
                    <p>outer</p>\n<blockquote class=\"blyg-transclusion\" data-blyg-id=\"01bbb\" \
                    data-blyg-version=\"1\">\n<p>inner</p>\n</blockquote>\n</blockquote>\n\
                    <blockquote><p>plain</p></blockquote>\n\
                    <blockquote class=\"blyg-transclusion unresolved\"><p>⚠</p></blockquote>";
        let names = |o: &str| (o == "https://ada.blyg.example.com/").then(|| "Ada <3".to_string());
        let out = quote_footers(html, "https://lin.blyg.example.com/", &names);
        assert_eq!(out.matches("class=\"blyg-qfoot\"").count(), 2, "{out}");
        // The inner quote closes first. It has no origin, so it is from the
        // blyg of the layer that baked it (studio 0.49's
        // injectNestedProvenance): Ada's, not the post's.
        let inner = out.find("<p>inner</p>").unwrap();
        let inner_foot = out[inner..].find("blyg-qfoot").unwrap() + inner;
        assert!(out[inner_foot..].starts_with(
            "blyg-qfoot\">quoted from <span class=\"blyg-qorigin\" \
             data-blyg-origin=\"https://ada.blyg.example.com/\">Ada &lt;3</span> · v1 · \
             <span class=\"blyg-qopen\">open original</span></div>\n</blockquote>"
        ));
        // At the top, a quote without an origin is from the post's own blyg.
        let top = quote_footers(
            "<blockquote class=\"blyg-transclusion\" data-blyg-id=\"01ccc\"><p>t</p></blockquote>",
            "https://lin.blyg.example.com/",
            &names,
        );
        assert!(
            top.contains(
                "data-blyg-origin=\"https://lin.blyg.example.com/\">lin.blyg.example.com</span>"
            ),
            "{top}"
        );
        assert!(out.contains(
            "data-blyg-origin=\"https://ada.blyg.example.com/\">Ada &lt;3</span> · v2 · "
        ));
        assert!(!out.contains("click for profile"));
        assert!(out.contains("<blockquote><p>plain</p></blockquote>"));
        assert!(out.contains("unresolved\"><p>⚠</p></blockquote>"));
        // Nothing to do: unchanged.
        assert_eq!(
            quote_footers("<p>x</p>", "https://a.example/", &|_| None),
            "<p>x</p>"
        );
    }

    /// Spec §5.7 (#59): marked text says the mark is the publisher's own.
    #[test]
    fn generated_text_says_the_mark_is_unverified() {
        let html = "<p>Mine, <span class=\"blyg-tk-gen\">theirs</span>.</p>\n\
                    <div class=\"blyg-tk-gen\"><p>More.</p></div>";
        let page = reader_page(html, &doc(html, vec![]), 16.);
        assert_eq!(
            page.matches(&format!("title=\"{}\"", super::GENERATED_NOTE))
                .count(),
            2,
            "{page}"
        );
        assert_eq!(page.matches("class=\"blyg-gen-note\"").count(), 1);
        assert!(super::GENERATED_NOTE.contains("not verified"));
        // No marked text: no note.
        let page = reader_page("<p>x</p>", &doc("<p>x</p>", vec![]), 16.);
        assert!(!page.contains("class=\"blyg-gen-note\""));
    }

    fn doc(html: &str, media: Vec<RemoteMedia>) -> Doc {
        Doc {
            body: Body::Html(html.into()),
            kind: blyg_render::Kind::Thread,
            base: origin_base("https://ada.blyg.example.com"),
            media,
            scope: Scope::Remote {
                origin: "https://ada.blyg.example.com/".into(),
                id: "01k2x".into(),
            },
            generation: Vec::new(),
        }
    }

    #[test]
    fn origin_bases() {
        assert_eq!(
            origin_base("https://ada.blyg.example.com").as_deref(),
            Some("https://ada.blyg.example.com/")
        );
        assert_eq!(
            origin_base("https://ada.blyg.example.com/blyg/").as_deref(),
            Some("https://ada.blyg.example.com/blyg/")
        );
        assert_eq!(origin_base("javascript:alert(1)"), None);
        assert_eq!(origin_base(""), None);
    }

    #[test]
    fn the_page_has_the_authors_base_and_the_reader_policy() {
        let d = doc(
            "<p>Hi <img src=\"media/a.png\"></p><script>alert(1)</script>",
            vec![RemoteMedia {
                url: "https://ada.blyg.example.com/media/b.png".into(),
                alt: Some("A \"heron\"".into()),
            }],
        );
        let page = reader_page(
            "<p>Hi <img src=\"media/a.png\"></p><script>alert(1)</script>",
            &d,
            18.,
        );
        assert!(page.contains("<base href=\"https://ada.blyg.example.com/\">"));
        assert!(page.contains("img-src https: data:;"), "reader CSP");
        assert!(page.contains("<article class=\"thread\">"));
        assert!(!page.contains("alert(1)"), "sanitized");
        assert!(
            page.contains("src=\"media/a.png\""),
            "relative, resolved by <base>"
        );
        assert!(page.contains("src=\"https://ada.blyg.example.com/media/b.png\""));
        assert!(page.contains("alt=\"A &quot;heron&quot;\""));
        assert_eq!(page.matches("referrerpolicy=\"no-referrer\"").count(), 2);
        assert!(page.contains("font-size: 18px"));
        assert!(page.contains("@font-face { font-family: \"Literata\""));
        // Exactly one script: ours, with the nonce.
        assert_eq!(page.matches("<script").count(), 1);
        assert!(page.contains("<script nonce="));
    }

    #[test]
    fn empty_bodies_are_nothing_and_markdown_is_the_fallback() {
        assert_eq!(body_of("  ", "\n"), None);
        assert_eq!(body_of("", "text"), Some(Body::Markdown("text".into())));
        assert_eq!(
            body_of("<p>x</p>", "x"),
            Some(Body::Html("<p>x</p>".into()))
        );
    }
}
