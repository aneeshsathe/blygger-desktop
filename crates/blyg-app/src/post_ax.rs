//! A post's words as accessibility nodes (HIG plan 01 R6), for the two
//! places a post is read:
//!
//! - **The Stream** draws a post with GPUI text. A bare text element has no
//!   role, so GPUI leaves it out of the tree (but for a paragraph with
//!   links, which it says whole: [`Unsaid`]): `reading/stream.rs` puts the
//!   nodes made here beside each run it draws.
//! - **The Reader** shows the post in a web view. On macOS that view can't
//!   be reached: accesskit_macos (0.27.3, `subclass.rs`) replaces the
//!   window's content view's `accessibilityChildren` with its own nodes,
//!   and the WKWebView is a subview below it. So the Reader says the post
//!   itself, read from the very page it loaded ([`article`]). On Windows
//!   WebView2 is a child window, which UI Automation adds to its parent's
//!   tree by itself, so saying it there would say it twice ([`MIRRORED`]).
//!
//! # Shape: flat, in reading order
//!
//! VoiceOver walks a native window element by element, and has to be told
//! to go into every group. So a post is a flat run of siblings (heading,
//! text, link, text, …) rather than lists inside lists, and what a web
//! page says with structure is said in words: "• Rope", "2. …",
//! "Quote: …" … "End of quote". A paragraph with links in it is its text
//! and links in turn, as WebKit gives it; its links are never inside
//! another control.
//!
//! # What is untrusted
//!
//! The text and the links come from other people's blygs. The Reader's are
//! read after the sanitizer, and a link is kept only as the
//! [`SurfaceEvent`] a click on it would send ([`webview::navigation`],
//! [`webview::parse_ipc`]), so a press goes through `reader_event` like a
//! click. A link a click would refuse is plain text here.

use std::collections::HashMap;

use gpui_kit::{
    App, Bounds, Div, Element, ElementId, GlobalElementId, InspectorElementId, InteractiveElement,
    LayoutId, Pixels, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
    div,
};

use crate::app::studio::webview::{self, Nav, SurfaceEvent};

/// The Reader says its post through GPUI (see the module docs).
pub const MIRRORED: bool = cfg!(target_os = "macos");

/// A heading's role. accesskit_macos gives [`Role::Heading`] the AX role
/// `Heading`, which isn't one; VoiceOver's headings are `AXHeading`, which
/// it gives only [`Role::DocSubtitle`] (0.27.3, `node.rs`).
pub const HEADING: Role = if cfg!(target_os = "macos") {
    Role::DocSubtitle
} else {
    Role::Heading
};

/// What a picture with no description says.
pub const NO_ALT: &str = "Image without a description";

/// A run of a paragraph's text, inside a link or not.
#[derive(Debug, Clone, PartialEq)]
pub struct Run<T> {
    pub text: String,
    pub to: Option<T>,
}

/// One thing a screen reader stops at. `T` is where a link goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Node<T> {
    Text(SharedString),
    Heading(usize, SharedString),
    Link(SharedString, T),
    Image(SharedString),
    /// A `<details>`' summary: which of the page's, and whether it's open.
    Details(SharedString, usize, bool),
}

/// What a run of text is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum As {
    Text,
    /// Its level in the post (1 to 6), or 0 for the post's title. It is
    /// said one below: the title is the first level.
    Heading(usize),
    /// Code keeps its lines and its indentation.
    Code,
}

/// The most nodes one post makes. Each is an element of every frame, and
/// the post is someone else's.
pub const MAX_SAID: usize = 2000;

/// Said after the last of them.
pub const REST: &str = "The rest isn't read here";

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Only what separates two links. Any other mark may mean something.
fn only_stops(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_whitespace() || matches!(c, ',' | '.' | ';' | '·'))
}

/// A block's nodes. `lead` ("• ", "Quote: ") starts the first text said,
/// and is kept for the next block when this one says nothing. A heading is
/// one node with all its words, its links after it.
pub fn nodes<T: Clone + PartialEq>(lead: &mut String, runs: Vec<Run<T>>, how: As) -> Vec<Node<T>> {
    #[cfg(test)]
    RUNS_READ.set(RUNS_READ.get() + runs.len());
    let mut joined: Vec<Run<T>> = Vec::new();
    for r in runs {
        match joined.last_mut() {
            Some(l) if l.to == r.to => l.text.push_str(&r.text),
            _ => joined.push(r),
        }
    }
    let linked = joined.iter().any(|r| r.to.is_some());
    if !linked && joined.iter().all(|r| r.text.trim().is_empty()) {
        return Vec::new();
    }
    let lead = std::mem::take(lead);
    let mut out: Vec<Node<T>> = Vec::new();
    let whole = match how {
        As::Heading(_) => squash(&joined.iter().map(|r| r.text.as_str()).collect::<String>()),
        As::Text | As::Code => String::new(),
    };
    if let As::Heading(level) = how
        && !whole.is_empty()
    {
        let level = (level + 1).min(6);
        out.push(Node::Heading(level, format!("{lead}{whole}").into()));
        joined.retain(|r| r.to.is_some());
    } else if !lead.is_empty() {
        match joined.iter_mut().find(|r| !r.text.trim().is_empty()) {
            Some(r) if r.to.is_none() => r.text.insert_str(0, &lead),
            // A link keeps its own name: "2." is said before it, "•" isn't.
            _ if lead.contains(char::is_alphanumeric) => out.push(Node::Text(squash(&lead).into())),
            _ => {}
        }
    }
    // "· v2 ·" between two links is no stop of its own: the next says it.
    for i in 1..joined.len().saturating_sub(1) {
        if joined[i].to.is_none()
            && let Some(between) = joined[i].text.trim().strip_prefix('·')
            && let Some(between) = between.strip_suffix('·')
        {
            let between = squash(between);
            joined[i].text.clear();
            if !between.is_empty() && !joined[i + 1].text.trim().is_empty() {
                let name = squash(&joined[i + 1].text);
                joined[i + 1].text = format!("{name}, {between}");
            }
        }
    }
    for r in joined {
        let text = match how {
            As::Code => r.text.trim_matches('\n').trim_end().to_string(),
            As::Text | As::Heading(_) => squash(&r.text),
        };
        match r.to {
            Some(to) if text.trim().is_empty() => out.push(Node::Link("Link".into(), to)),
            Some(to) => out.push(Node::Link(text.into(), to)),
            None if text.is_empty() || (linked && only_stops(&text)) => {}
            None => out.push(Node::Text(text.into())),
        }
    }
    out
}

#[cfg(test)]
thread_local! {
    /// Bytes of leads read and written: a post nested ever deeper must cost
    /// its length, not its square.
    pub static LEAD_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Runs [`nodes`] was given: none while no screen reader is on.
    pub static RUNS_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What starts a list item's text, after the `lead` before it. An item
/// that opens with a list says only the inner marker; a quote that opens
/// with one still says it's a quote.
pub fn item_lead(lead: &str, marker: &str) -> String {
    #[cfg(test)]
    LEAD_WORK.set(LEAD_WORK.get() + lead.len() + marker.len());
    let quote = if lead.contains(QUOTE) { QUOTE } else { "" };
    format!("{quote}{marker}")
}

/// Add `what` ([`QUOTE`], [`CODE`]) to a block's lead, once: a quote that
/// opens with a quote, however deep, says so once, so a lead stays short.
pub fn add_lead(lead: &mut String, what: &str) {
    #[cfg(test)]
    LEAD_WORK.set(LEAD_WORK.get() + lead.len() + what.len());
    if !lead.contains(what) {
        lead.push_str(what);
    }
}

/// What starts a quote, and code.
pub const QUOTE: &str = "Quote: ";
pub const CODE: &str = "Code: ";

/// A picture's node: its description, or that it has none.
pub fn image<T>(alt: &str) -> Node<T> {
    let alt = squash(alt);
    Node::Image(if alt.is_empty() {
        NO_ALT.into()
    } else {
        alt.into()
    })
}

/// The element that puts `node` in the tree: it draws nothing and takes no
/// mouse. The caller places it over what it says, and gives a link its
/// press.
pub fn element<T>(id: ElementId, node: &Node<T>) -> Stateful<Div> {
    let ax_id = id.to_string();
    let el = div().id(id).accessibility_id(ax_id).absolute();
    match node {
        // AccessKit reads a label's text from its value.
        Node::Text(t) => el.role(Role::Label).aria_value(t.clone()),
        Node::Heading(level, t) => {
            let el = el.role(HEADING).aria_label(t.clone()).aria_level(*level);
            // An AXHeading's value is its level.
            if cfg!(target_os = "macos") {
                el.aria_numeric_value(*level as f64)
            } else {
                el
            }
        }
        Node::Link(t, _) => el.role(Role::Link).aria_label(t.clone()),
        Node::Image(t) => el.role(Role::Image).aria_label(t.clone()),
        Node::Details(t, _, open) => el
            .role(Role::DisclosureTriangle)
            .aria_label(t.clone())
            .aria_expanded(*open)
            .aria_description(if *open { "expanded" } else { "collapsed" }),
    }
}

/// An element that keeps its own node out of the tree. GPUI's
/// `InteractiveText` (a paragraph with links) says its whole text by
/// itself, beside the runs and links said here.
pub struct Unsaid<E>(pub E);

impl<E: Element> Element for Unsaid<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.0.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.0.source_location()
    }

    // `a11y_role` stays `None`: that is what leaves it out.

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.0.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.0.prepaint(id, inspector, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0
            .paint(id, inspector, bounds, layout, prepaint, window, cx)
    }
}

// ------------------------------------------------------------ the Reader

/// The Reader's page as nodes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Article {
    pub said: Vec<Said>,
    /// How many child elements `.item-content` has.
    pub blocks: usize,
    /// Each `<details>` of the page, in order: whether it was read open.
    pub open: Vec<bool>,
}

/// A node, and which of `.item-content`'s child elements it is in: what
/// the page reports the places of ([`PLACES_JS`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub block: usize,
    /// How far down its block it is (0 to 1), counting nodes.
    pub part: f32,
    pub node: Node<SurfaceEvent>,
}

/// Where a click on an `<a href>` of a page with `base` goes: `None` when
/// the page would refuse it.
fn link(href: &str, base: Option<&url::Url>) -> Option<SurfaceEvent> {
    let url = match base {
        Some(b) => b.join(href.trim()),
        None => url::Url::parse(href.trim()),
    }
    .ok()?;
    match webview::navigation(url.as_str()) {
        Nav::OpenExternally(u) => Some(SurfaceEvent::OpenUrl(u)),
        Nav::Allow | Nav::Deny => None,
    }
}

/// `&amp;` and friends as the characters they are.
fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.bytes().take(12).position(|b| b == b';');
        let c = end.and_then(|e| {
            let name = &rest[1..e];
            Some(match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                _ => {
                    let n = name.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            })
        });
        match (c, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A piece of serialized HTML.
enum Piece<'a> {
    Open(String, HashMap<String, String>, bool),
    Close(String),
    Text(&'a str),
}

/// The next piece of `html` and what follows it. `html` is what our own
/// sanitizer and renderer wrote: tags balanced, values quoted, no scripts.
fn piece(html: &str) -> Option<(Piece<'_>, &str)> {
    if html.is_empty() {
        return None;
    }
    if !html.starts_with('<') {
        let end = html.find('<').unwrap_or(html.len());
        return Some((Piece::Text(&html[..end]), &html[end..]));
    }
    if let Some(c) = html.strip_prefix("<!--") {
        let end = c.find("-->").map_or(c.len(), |i| i + 3);
        return Some((Piece::Text(""), &c[end..]));
    }
    // The tag's end, past any `>` inside a quoted value.
    let mut quote = None;
    let end = html.char_indices().find_map(|(i, c)| {
        match (quote, c) {
            (None, '>') => return Some(i),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            _ => {}
        }
        None
    });
    let Some(end) = end else {
        return Some((Piece::Text(""), ""));
    };
    let (tag, rest) = (&html[1..end], &html[end + 1..]);
    if let Some(name) = tag.strip_prefix('/') {
        return Some((Piece::Close(name.trim().to_ascii_lowercase()), rest));
    }
    let name_end = tag
        .find(|c: char| c.is_whitespace() || c == '/')
        .unwrap_or(tag.len());
    let name = tag[..name_end].to_ascii_lowercase();
    let mut attrs = HashMap::new();
    let mut a = tag[name_end..].trim_start_matches(|c: char| c.is_whitespace() || c == '/');
    while !a.is_empty() {
        let key_end = a
            .find(|c: char| c == '=' || c.is_whitespace() || c == '/')
            .unwrap_or(a.len());
        let key = a[..key_end].to_ascii_lowercase();
        a = a[key_end..].trim_start();
        let mut value = "";
        if let Some(v) = a.strip_prefix('=') {
            let v = v.trim_start();
            (value, a) = match v.chars().next() {
                Some(q @ ('"' | '\'')) => {
                    let v = &v[1..];
                    let e = v.find(q).unwrap_or(v.len());
                    (&v[..e], v.get(e + 1..).unwrap_or(""))
                }
                _ => v.split_at(v.find(char::is_whitespace).unwrap_or(v.len())),
            };
        } else if key.is_empty() {
            a = a.get(1..).unwrap_or(""); // a stray `=` or `/`
        }
        if !key.is_empty() {
            attrs.entry(key).or_insert_with(|| decode(value));
        }
        a = a.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
    }
    let void = matches!(
        name.as_str(),
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "source"
            | "track"
            | "wbr"
    ) || tag.ends_with('/');
    Some((Piece::Open(name, attrs, void), rest))
}

/// A tag that starts and ends a paragraph of its own.
fn is_block(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "caption"
            | "center"
            | "dd"
            | "details"
            | "div"
            | "dl"
            | "dt"
            | "figcaption"
            | "figure"
            | "footer"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "li"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "summary"
            | "table"
            | "tbody"
            | "tfoot"
            | "thead"
            | "tr"
            | "ul"
    )
}

/// An open `<blockquote>`.
struct Quote {
    /// A quoted post's id and version, as the page's click reads them.
    post: Option<(String, String)>,
    /// How much had been said when it opened.
    said: usize,
}

#[derive(Default)]
struct Reading {
    out: Vec<Said>,
    block: usize,
    runs: Vec<Run<SurfaceEvent>>,
    lead: String,
    heading: Option<usize>,
    /// The links open (a link in a link can't be, but a span that acts as
    /// one can be inside a link).
    links: Vec<Option<SurfaceEvent>>,
    quotes: Vec<Quote>,
    /// A list's next number, `None` for a bulleted one.
    lists: Vec<Option<i64>>,
    /// In a `<pre>`.
    code: usize,
    /// How many closed `<details>` this is in the hidden part of.
    hidden: usize,
    /// The summary being read: which `<details>`, and whether it's open.
    summary: Option<(usize, bool)>,
    /// [`MAX_SAID`] is reached.
    full: bool,
}

/// An element the walk is inside.
struct El {
    name: String,
    /// It put a link on `links`.
    linked: bool,
    /// A `<details>`' number, until its summary is met.
    nth: Option<usize>,
    /// Where an open `<details>` was said, until its summary is met.
    at: Option<usize>,
    /// What it adds to `hidden` while it's open: 1 for a closed
    /// `<details>`, -1 for that one's summary.
    hides: isize,
}

impl Reading {
    fn text(&mut self, text: String) {
        if self.hidden > 0 || self.full {
            return;
        }
        let to = self.links.last().cloned().flatten();
        self.runs.push(Run { text, to });
    }

    /// Say what's gathered: a block began or ended.
    fn flush(&mut self) {
        let mut runs = std::mem::take(&mut self.runs);
        if let Some((i, open)) = self.summary
            && runs.iter().any(|r| !r.text.trim().is_empty())
        {
            self.summary = None;
            let text: String = runs.iter().map(|r| r.text.as_str()).collect();
            let text = format!("{}{}", std::mem::take(&mut self.lead), squash(&text));
            self.say(Node::Details(text.into(), i, open));
            runs.retain(|r| r.to.is_some());
        }
        let how = match self.heading {
            _ if self.code > 0 => As::Code,
            Some(level) => As::Heading(level),
            None => As::Text,
        };
        for node in nodes(&mut self.lead, runs, how) {
            self.say(node);
        }
    }

    fn say(&mut self, node: Node<SurfaceEvent>) {
        if self.hidden > 0 || self.full {
            return;
        }
        self.full = self.out.len() + 1 >= MAX_SAID;
        self.out.push(Said {
            block: self.block,
            part: 0.,
            node: if self.full {
                Node::Text(REST.into())
            } else {
                node
            },
        });
    }

    fn opened(&mut self, name: &str, attrs: &HashMap<String, String>) {
        match name {
            "li" => {
                let marker = match self.lists.last_mut() {
                    Some(Some(n)) => {
                        if let Some(v) = attrs.get("value").and_then(|v| v.parse().ok()) {
                            *n = v;
                        }
                        let said = format!("{n}. ");
                        *n = n.saturating_add(1);
                        said
                    }
                    _ => "• ".into(),
                };
                self.lead = item_lead(&self.lead, &marker);
            }
            "ol" => {
                let start = attrs.get("start").and_then(|v| v.parse().ok());
                self.lists.push(Some(start.unwrap_or(1)));
            }
            "ul" => self.lists.push(None),
            "pre" => {
                self.code += 1;
                add_lead(&mut self.lead, CODE);
            }
            "blockquote" => {
                let post = has_class(attrs, "blyg-transclusion")
                    .then(|| attrs.get("data-blyg-id").cloned())
                    .flatten()
                    .map(|id| {
                        let v = attrs.get("data-blyg-version").cloned();
                        (id, v.unwrap_or_default())
                    });
                add_lead(&mut self.lead, QUOTE);
                self.quotes.push(Quote {
                    post,
                    said: self.out.len(),
                });
            }
            _ => self.heading = heading_level(name).or(self.heading),
        }
    }

    fn closed(&mut self, name: &str) {
        match name {
            "ol" | "ul" => {
                self.lists.pop();
            }
            "li" => self.lead.clear(),
            "pre" => {
                self.code = self.code.saturating_sub(1);
                self.lead.clear();
            }
            "blockquote" => {
                self.lead.clear();
                // A quoted post ends with its footer's links; a longer
                // quote says where it ends.
                if let Some(q) = self.quotes.pop()
                    && q.post.is_none()
                    && self.out.len() > q.said + 1
                {
                    self.say(Node::Text(END_OF_QUOTE.into()));
                }
            }
            "p" if self.heading == Some(0) => self.heading = None,
            _ if heading_level(name).is_some() => self.heading = None,
            _ => {}
        }
    }
}

/// What a browser shows for a `<details>` with no summary.
const NO_SUMMARY: &str = "Details";

/// After a quote of more than one paragraph.
pub const END_OF_QUOTE: &str = "End of quote";

fn heading_level(name: &str) -> Option<usize> {
    let n = name.strip_prefix('h')?.parse().ok()?;
    (1..=6).contains(&n).then_some(n)
}

fn has_class(attrs: &HashMap<String, String>, class: &str) -> bool {
    attrs
        .get("class")
        .is_some_and(|c| c.split_ascii_whitespace().any(|c| c == class))
}

/// The video facade's poster, as `blyg_render` writes it: an `<a>` in its
/// `<figure>` with one picture in it, and no words.
fn own_poster(figure: Option<&El>, attrs: &HashMap<String, String>, inside: &str) -> bool {
    figure.is_some_and(|f| f.name == "figure")
        && has_class(attrs, "blyg-yt-poster")
        && matches!(piece(inside), Some((Piece::Open(n, a, _), rest))
            if n == "img"
                && a.get("src").is_some_and(|s| s.starts_with("https://i.ytimg.com/vi/"))
                && rest.starts_with("</a>"))
}

/// The post in the Reader's page: what [`article`] reads. The rest of the
/// page (its styles and scripts) is many times a short post's size.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    html: String,
    /// Its first paragraph is drawn as its title.
    thread: bool,
}

/// The post in `page`, the Reader's whole document as it is loaded.
pub fn content(page: &str) -> Option<Content> {
    let start = content_at(page)?;
    let article = page[..start].rfind("<article class=\"")?;
    let html = &page[start..];
    Some(Content {
        html: html[..html.rfind("</article>").unwrap_or(html.len())].to_string(),
        thread: page[article..start].contains("\"thread"),
    })
}

/// What `post` says, with each link as the event a click on it sends.
/// `base`: the page's `<base href>`. `open_now`: which `<details>` are
/// open now, in order; those past its end are as the page was written.
pub fn article(post: &Content, base: Option<&str>, open_now: &[bool]) -> Article {
    let (page, thread) = (post.html.as_str(), post.thread);
    let mut html = page;
    let base = base.and_then(|b| url::Url::parse(b).ok());
    let mut r = Reading::default();
    let mut blocks = 0usize;
    let mut details: Vec<bool> = Vec::new();
    let mut open: Vec<El> = Vec::new();
    // Raised or lowered text (`x<sup>2</sup>` reads x²).
    let mut script: Vec<bool> = Vec::new();
    while let Some((p, rest)) = piece(html) {
        html = rest;
        match p {
            Piece::Text(t) => {
                let t = decode(t);
                let t = match script.last() {
                    Some(up) => blyg_render::scripted(&t, *up).unwrap_or(t),
                    None => t,
                };
                // Text between the blocks is not a paragraph.
                if !(open.is_empty() && t.trim().is_empty()) {
                    r.text(t);
                }
            }
            Piece::Open(name, attrs, void) => {
                if open.is_empty() {
                    r.flush();
                    r.block = blocks;
                    blocks += 1;
                }
                if is_block(&name) {
                    r.flush();
                }
                // Read whole: a formula as its text, a video by its title,
                // its poster not at all (the caption under it is the link).
                let whole = match name.as_str() {
                    "math" => Some(formula(html).unwrap_or_default()),
                    "iframe" => Some(format!(
                        "Video: {}",
                        attrs.get("title").map_or("untitled", String::as_str)
                    )),
                    // A post may use these classes for words of its own.
                    "a" if own_poster(open.last(), &attrs, html) => Some("Video".into()),
                    "span" if has_class(&attrs, "task-box") => {
                        if html.starts_with("☑</span>") {
                            Some("Done: ".into())
                        } else if html.starts_with("☐</span>") {
                            Some("To do: ".into())
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(text) = whole.filter(|_| !void) {
                    r.text(text);
                    html = after_close(html, &name);
                    continue;
                }
                match name.as_str() {
                    "br" => r.text(if r.code > 0 { "\n" } else { " " }.into()),
                    // An empty description says the picture adds nothing.
                    "img" if attrs.get("alt").is_some_and(|a| a.trim().is_empty()) => {}
                    "img" => {
                        let alt = attrs.get("alt").map_or("", String::as_str);
                        // In a link, the picture's words are the link's.
                        match (image(alt), r.links.last()) {
                            (Node::Image(t), Some(Some(_))) => r.text(t.to_string()),
                            (alt, _) => {
                                r.flush();
                                r.say(alt);
                            }
                        }
                    }
                    "sup" | "sub" => script.push(name == "sup"),
                    "td" | "th" if !r.runs.is_empty() => r.text(", ".into()),
                    _ => {}
                }
                if void {
                    continue;
                }
                let to = match name.as_str() {
                    "a" => attrs.get("href").map(|h| link(h, base.as_ref())),
                    "span" if has_class(&attrs, "blyg-qorigin") => attrs
                        .get("data-blyg-origin")
                        .map(|o| webview::parse_ipc(&format!("origin:{o}"))),
                    "span" if has_class(&attrs, "blyg-qopen") => {
                        Some(footer_origin(page, html).and_then(|o| {
                            let (id, version) = r.quotes.last()?.post.clone()?;
                            webview::parse_ipc(&format!("quote:{o}\u{1f}{id}\u{1f}{version}"))
                        }))
                    }
                    _ => None,
                };
                let linked = to.is_some();
                if let Some(to) = to {
                    r.links.push(to);
                }
                r.opened(&name, &attrs);
                // The page draws a thread's first paragraph as its title.
                if thread && name == "p" && blocks == 1 && open.is_empty() {
                    r.heading = Some(0);
                }
                let mut el = El {
                    name,
                    linked,
                    nth: None,
                    at: None,
                    hides: 0,
                };
                match el.name.as_str() {
                    "details" => {
                        let i = details.len();
                        let now = open_now.get(i).copied();
                        let shown = now.unwrap_or_else(|| attrs.contains_key("open"));
                        details.push(shown);
                        el.nth = Some(i);
                        el.hides = isize::from(!shown);
                        // Said first, as it's drawn; a summary says it better.
                        if shown {
                            el.at = Some(r.out.len());
                            r.say(Node::Details(NO_SUMMARY.into(), i, true));
                        }
                    }
                    // Only a `<details>`' first is its summary.
                    "summary" => {
                        if let Some(d) = open.last_mut()
                            && let Some(i) = d.nth.take()
                        {
                            el.hides = -d.hides;
                            if let Some(at) = d.at.take()
                                && matches!(r.out.get(at), Some(s)
                                    if matches!(s.node, Node::Details(_, n, _) if n == i))
                            {
                                r.out.remove(at);
                            }
                            r.summary = Some((i, d.hides == 0));
                        }
                    }
                    _ => {}
                }
                r.hidden = r.hidden.saturating_add_signed(el.hides);
                open.push(el);
            }
            Piece::Close(name) => {
                let Some(at) = open.iter().rposition(|el| el.name == name) else {
                    if open.is_empty() && name == "div" {
                        break; // `.item-content` itself
                    }
                    continue;
                };
                if is_block(&name) {
                    r.flush();
                }
                for el in open.drain(at..).rev() {
                    if el.linked {
                        r.links.pop();
                    }
                    if let Some((i, now)) = r.summary.filter(|_| el.name == "summary") {
                        r.summary = None;
                        r.say(Node::Details(NO_SUMMARY.into(), i, now));
                    }
                    r.hidden = r.hidden.saturating_add_signed(-el.hides);
                    if let Some(i) = el.nth.filter(|_| el.hides == 1) {
                        r.say(Node::Details(NO_SUMMARY.into(), i, false));
                    }
                }
                if name == "sup" || name == "sub" {
                    script.pop();
                }
                r.closed(&name);
            }
        }
    }
    r.flush();
    let mut said = r.out;
    let mut count: HashMap<usize, usize> = HashMap::new();
    for s in &said {
        *count.entry(s.block).or_default() += 1;
    }
    let mut nth: HashMap<usize, usize> = HashMap::new();
    for s in &mut said {
        let n = nth.entry(s.block).or_default();
        s.part = *n as f32 / count[&s.block] as f32;
        *n += 1;
    }
    Article {
        said,
        blocks,
        open: details,
    }
}

/// The origin in the quote footer that ends where `rest` begins: the last
/// one the page had before it.
fn footer_origin(page: &str, rest: &str) -> Option<String> {
    const AT: &str = "class=\"blyg-qorigin\" data-blyg-origin=\"";
    let before = &page[..page.len() - rest.len()];
    let o = &before[before.rfind(AT)? + AT.len()..];
    Some(decode(&o[..o.find('"')?]))
}

/// `html` after the end of the `name` element it is inside.
fn after_close<'a>(mut html: &'a str, name: &str) -> &'a str {
    let mut depth = 1;
    while let Some((p, rest)) = piece(html) {
        html = rest;
        match p {
            Piece::Open(n, _, false) if n == name => depth += 1,
            Piece::Close(n) if n == name => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
    }
    html
}

/// The formula `html` is inside, as text: from its TeX annotation.
fn formula(html: &str) -> Option<String> {
    let html = &html[..html.find("</math>")?];
    let at = html.find("<annotation")?;
    let tex = &html[at..];
    let tex = &tex[tex.find('>')? + 1..];
    let tex = &tex[..tex.find('<')?];
    Some(blyg_core::maths_text::tex_text(&decode(tex)))
}

/// Where the post's own HTML starts in the Reader's page.
fn content_at(page: &str) -> Option<usize> {
    const START: &str = "<div class=\"item-content\"";
    let at = page.find("<article class=\"")?;
    let at = at + page[at..].find(START)? + START.len();
    Some(at + page[at..].find('>')? + 1)
}

/// `page` with its number on `.item-content`, which [`PLACES_JS`] sends
/// back: a message the last page sent late isn't taken for this one's.
pub fn numbered(page: &str, n: usize) -> String {
    match content_at(page) {
        Some(at) => format!("{} data-page=\"{n}\">{}", &page[..at - 1], &page[at..]),
        None => page.to_string(),
    }
}

/// Run in the Reader's page once a screen reader is on: it reports where
/// each of `.item-content`'s child elements is in the view and which
/// `<details>` are open ([`Places`]), now and whenever that changes
/// (scrolling, a new size, a picture or a late style, a `<details>`
/// toggled), and adds `__blyg.axShow(i, part)`, which brings a part of one
/// into view (`-1`: of the whole post), and `__blyg.axToggle(i)`. The
/// page's own script swaps such an element one for one, so the count holds.
pub const PLACES_JS: &str = r#"(function () {
  var b = window.__blyg; if (!b) return;
  if (!b.axSend) {
    var wait = 0;
    var root = function () { return document.querySelector(".item-content"); };
    var send = function () {
      wait = 0;
      var r = root(); if (!r) return;
      var k = r.children, out = [], open = "";
      for (var i = 0; i < k.length && i < 20000; i++) {
        var q = k[i].getBoundingClientRect();
        out.push([q.left, q.top, q.width, q.height].map(Math.round).join(","));
      }
      var d = r.querySelectorAll("details");
      for (var j = 0; j < d.length && j < 20000; j++) open += d[j].open ? "1" : "0";
      var m = [r.getAttribute("data-page"), k.length, open, out.join(";")];
      try { window.ipc.postMessage("places:" + m.join(":")); } catch (e) {}
    };
    b.axSend = function () { if (!wait) wait = requestAnimationFrame(send); };
    b.axShow = function (i, part) {
      var r = root(), el = i < 0 ? r : r && r.children[i]; if (!el) return;
      var q = el.getBoundingClientRect(), y = q.top + q.height * part;
      if (y < 0 || y > window.innerHeight - 40) window.scrollBy({ top: y - window.innerHeight / 3 });
    };
    b.axToggle = function (i) {
      var r = root(), d = r && r.querySelectorAll("details")[i];
      if (d) d.open = !d.open;
    };
    window.addEventListener("scroll", b.axSend, { passive: true });
    window.addEventListener("resize", b.axSend);
    document.addEventListener("load", b.axSend, true);
    document.addEventListener("toggle", b.axSend, true);
    if (window.ResizeObserver && root()) new ResizeObserver(b.axSend).observe(root());
  }
  b.axSend();
})();"#;

/// Bring a `part` (0 to 1) of block `i` into view, or of the whole post.
pub fn show_js(i: Option<usize>, part: f32) -> String {
    let i = i.map_or(-1, |i| i as i64);
    format!("window.__blyg && window.__blyg.axShow && window.__blyg.axShow({i}, {part:.4});")
}

/// Open or close the page's `i`th `<details>`, as a click on it does.
pub fn toggle_js(i: usize) -> String {
    format!("window.__blyg && window.__blyg.axToggle && window.__blyg.axToggle({i});")
}

/// A block's place in the view: left, top, width, height.
pub type Place = [i32; 4];

/// What the Reader's page says of itself ([`PLACES_JS`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    /// Which page ([`numbered`]).
    pub page: usize,
    /// `.item-content`'s child elements.
    pub blocks: usize,
    /// Its `<details>`, open or not.
    pub open: Vec<bool>,
    pub at: Vec<Place>,
}

/// The most blocks, and `<details>`, taken from a page.
const MAX_PLACES: usize = 20_000;

/// Decode `places:`' `<page>:<blocks>:<open>:<x,y,w,h;…>`. A number out
/// of range is brought into it. `None`: not one.
pub fn parse_places(m: &str) -> Option<Places> {
    let mut parts = m.splitn(4, ':');
    let page = parts.next()?.parse().ok()?;
    let blocks = parts.next()?.parse().ok()?;
    let open = parts.next()?.chars().take(MAX_PLACES);
    let at = parts.next()?;
    Some(Places {
        page,
        blocks,
        open: open.map(|c| c == '1').collect(),
        at: at
            .split(';')
            .filter(|p| !p.is_empty())
            .take(MAX_PLACES)
            .map(|p| {
                let mut n = p.split(',').map(|n| n.parse::<f64>().ok());
                let mut next = || Some(n.next()??.clamp(-1e9, 1e9) as i32);
                let place = [next()?, next()?, next()?, next()?];
                n.next().is_none().then_some(place)
            })
            .collect::<Option<_>>()?,
    })
}

/// `place` as far as a view `w`×`h` shows it. One scrolled out is a line
/// at the edge it left by: a node over the controls above the post would
/// be what the pointer finds there.
pub fn in_view(place: Place, w: f32, h: f32) -> [f32; 4] {
    let [x, y, pw, ph] = place.map(|n| n as f32);
    let (top, bottom) = (y.clamp(0., (h - 1.).max(0.)), (y + ph).clamp(1., h.max(1.)));
    let (left, right) = (x.clamp(0., (w - 1.).max(0.)), (x + pw).clamp(1., w.max(1.)));
    [left, top, (right - left).max(1.), (bottom - top).max(1.)]
}
