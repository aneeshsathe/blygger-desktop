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
    Text(String),
    Heading(usize, String),
    Link(String, T),
    Image(String),
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Only punctuation: the comma between two links, the stop after one.
fn only_marks(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_ascii_punctuation() || c.is_whitespace() || "…–—“”‘’·•«»".contains(c))
}

/// A block's nodes. `lead` ("• ", "Quote: ") starts the first text said,
/// and is kept for the next block when this one says nothing. A heading is
/// one node with all its words, its links after it.
pub fn nodes<T: Clone + PartialEq>(
    lead: &mut String,
    runs: Vec<Run<T>>,
    heading: Option<usize>,
) -> Vec<Node<T>> {
    let mut joined: Vec<Run<T>> = Vec::new();
    for r in runs {
        match joined.last_mut() {
            Some(l) if l.to == r.to => l.text.push_str(&r.text),
            _ => joined.push(r),
        }
    }
    let whole: String = joined.iter().map(|r| r.text.as_str()).collect();
    let whole = squash(&whole);
    let linked = joined.iter().any(|r| r.to.is_some());
    if whole.is_empty() && !linked {
        return Vec::new();
    }
    let lead = std::mem::take(lead);
    let mut out: Vec<Node<T>> = Vec::new();
    if let Some(level) = heading
        && !whole.is_empty()
    {
        out.push(Node::Heading(level.clamp(1, 6), format!("{lead}{whole}")));
        joined.retain(|r| r.to.is_some());
    } else if !lead.is_empty() {
        match joined.iter_mut().find(|r| !r.text.trim().is_empty()) {
            Some(r) if r.to.is_none() => r.text.insert_str(0, &lead),
            // A link keeps its own name: "2." is said before it, "•" isn't.
            _ if !only_marks(&lead) => out.push(Node::Text(squash(&lead))),
            _ => {}
        }
    }
    for r in joined {
        let text = squash(&r.text);
        match r.to {
            Some(to) if text.is_empty() => out.push(Node::Link("Link".into(), to)),
            Some(to) => out.push(Node::Link(text, to)),
            None if text.is_empty() || (linked && only_marks(&text)) => {}
            None => out.push(Node::Text(text)),
        }
    }
    out
}

/// What starts a list item's text, after the `lead` before it. An item
/// that opens with a list says only the inner marker; a quote that opens
/// with one still says it's a quote.
pub fn item_lead(lead: &str, marker: &str) -> String {
    match lead.rfind(QUOTE) {
        Some(at) => format!("{}{marker}", &lead[..at + QUOTE.len()]),
        None => marker.to_string(),
    }
}

/// What starts a quote.
pub const QUOTE: &str = "Quote: ";

/// A picture's node: its description, or that it has none.
pub fn image<T>(alt: &str) -> Node<T> {
    let alt = squash(alt);
    Node::Image(if alt.is_empty() { NO_ALT.into() } else { alt })
}

/// The element that puts `node` in the tree: it draws nothing and takes no
/// mouse. The caller places it over what it says, and gives a link its
/// press.
pub fn element<T>(id: ElementId, node: &Node<T>) -> Stateful<Div> {
    let ax_id = id.to_string();
    let el = div().id(id).accessibility_id(ax_id).absolute();
    match node {
        // AccessKit reads a label's text from its value.
        Node::Text(t) => el
            .role(Role::Label)
            .aria_value(SharedString::from(t.clone())),
        Node::Heading(level, t) => {
            let el = el
                .role(HEADING)
                .aria_label(SharedString::from(t.clone()))
                .aria_level(*level);
            // An AXHeading's value is its level.
            if cfg!(target_os = "macos") {
                el.aria_numeric_value(*level as f64)
            } else {
                el
            }
        }
        Node::Link(t, _) => el
            .role(Role::Link)
            .aria_label(SharedString::from(t.clone())),
        Node::Image(t) => el
            .role(Role::Image)
            .aria_label(SharedString::from(t.clone())),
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
}

impl Reading {
    fn text(&mut self, text: String) {
        let to = self.links.last().cloned().flatten();
        self.runs.push(Run { text, to });
    }

    /// Say what's gathered: a block began or ended.
    fn flush(&mut self) {
        let runs = std::mem::take(&mut self.runs);
        for node in nodes(&mut self.lead, runs, self.heading) {
            self.say(node);
        }
    }

    fn say(&mut self, node: Node<SurfaceEvent>) {
        self.out.push(Said {
            block: self.block,
            part: 0.,
            node,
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
            "pre" => self.lead.push_str("Code: "),
            "blockquote" => {
                let post = has_class(attrs, "blyg-transclusion")
                    .then(|| attrs.get("data-blyg-id").cloned())
                    .flatten()
                    .map(|id| {
                        let v = attrs.get("data-blyg-version").cloned();
                        (id, v.unwrap_or_default())
                    });
                self.lead.push_str(QUOTE);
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
            "li" | "pre" => self.lead.clear(),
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
            _ if heading_level(name).is_some() => self.heading = None,
            _ => {}
        }
    }
}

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

/// What `page` (the Reader's whole document, as it is loaded) says, with
/// each link as the event a click on it sends. `base`: the page's
/// `<base href>`.
pub fn article(page: &str, base: Option<&str>) -> Article {
    const START: &str = "<div class=\"item-content\">";
    let Some(mut html) = page.find("<article class=\"").and_then(|at| {
        page[at..]
            .find(START)
            .map(|i| &page[at + i + START.len()..])
    }) else {
        return Article::default();
    };
    let base = base.and_then(|b| url::Url::parse(b).ok());
    let mut r = Reading::default();
    let mut blocks = 0usize;
    // The elements open, and whether each put a link on `links`.
    let mut open: Vec<(String, bool)> = Vec::new();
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
                    "a" if has_class(&attrs, "blyg-yt-poster") => Some("Video".into()),
                    "span" if has_class(&attrs, "task-box") => {
                        let done = html.starts_with('☑');
                        Some(if done { "Done: " } else { "To do: " }.into())
                    }
                    _ => None,
                };
                if let Some(text) = whole.filter(|_| !void) {
                    r.text(text);
                    html = after_close(html, &name);
                    continue;
                }
                match name.as_str() {
                    "br" => r.text(" ".into()),
                    "img" => {
                        let alt = attrs.get("alt").map_or("", String::as_str);
                        // In a link, the picture's words are the link's.
                        match (image(alt), r.links.last()) {
                            (Node::Image(t), Some(Some(_))) => r.text(t),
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
                open.push((name, linked));
            }
            Piece::Close(name) => {
                let Some(at) = open.iter().rposition(|(n, _)| *n == name) else {
                    if open.is_empty() && name == "div" {
                        break; // `.item-content` itself
                    }
                    continue;
                };
                if is_block(&name) {
                    r.flush();
                }
                for (_, linked) in open.drain(at..).rev() {
                    if linked {
                        r.links.pop();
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
    Article { said }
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

/// Run in the Reader's page once a screen reader is on: it reports where
/// each of `.item-content`'s child elements is in the view (`places:`), now
/// and as it scrolls, resizes or its pictures load, and adds
/// `__blyg.axShow(i, part)`, which brings a part of one into view. The
/// page's own script swaps such an element one for one, so the count holds.
pub const PLACES_JS: &str = r#"(function () {
  var b = window.__blyg; if (!b) return;
  if (!b.axSend) {
    var wait = 0;
    var kids = function () {
      var r = document.querySelector(".item-content");
      return r ? r.children : [];
    };
    var send = function () {
      wait = 0;
      var k = kids(), out = [];
      for (var i = 0; i < k.length; i++) {
        var q = k[i].getBoundingClientRect();
        out.push([q.left, q.top, q.width, q.height].map(Math.round).join(","));
      }
      try { window.ipc.postMessage("places:" + out.join(";")); } catch (e) {}
    };
    b.axSend = function () { if (!wait) wait = requestAnimationFrame(send); };
    b.axShow = function (i, part) {
      var el = kids()[i]; if (!el) return;
      var q = el.getBoundingClientRect(), y = q.top + q.height * part;
      if (y < 0 || y > window.innerHeight - 40) window.scrollBy({ top: y - window.innerHeight / 3 });
    };
    window.addEventListener("scroll", b.axSend, { passive: true });
    window.addEventListener("resize", b.axSend);
    document.addEventListener("load", b.axSend, true);
  }
  b.axSend();
})();"#;

/// Bring what `s` says into view.
pub fn show_js(s: &Said) -> String {
    format!(
        "window.__blyg && window.__blyg.axShow && window.__blyg.axShow({}, {:.4});",
        s.block, s.part
    )
}

/// A block's place in the view: left, top, width, height.
pub type Place = [i32; 4];

/// The most blocks a page may report.
const MAX_PLACES: usize = 20_000;

/// Decode `places:`' list. `None`: not one.
pub fn parse_places(m: &str) -> Option<Vec<Place>> {
    if m.is_empty() {
        return Some(Vec::new());
    }
    if m.split(';').count() > MAX_PLACES {
        return None;
    }
    m.split(';')
        .map(|p| {
            let mut n = p.split(',').map(|n| n.parse::<i32>());
            let place = [
                n.next()?.ok()?,
                n.next()?.ok()?,
                n.next()?.ok()?,
                n.next()?.ok()?,
            ];
            n.next().is_none().then_some(place)
        })
        .collect()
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
