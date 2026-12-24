//! `[[id]]` plain internal links (protocol 0.3 §16.2): the Worker's
//! `transclusion.ts` `resolveInternalLinks` with the preview's unresolved
//! placeholder (`previewInternalLinks`) and `applyInternalLinks` (a link
//! inside code is literal text: never resolved, never an error; studio#4,
//! #13, #14).
//!
//! A link is inline and bakes nothing: no `transclusions[]` entry, no
//! mention, no self or cycle check. It resolves in the same order as a
//! quote (your published item, then an imported blyg item) and becomes an
//! anchor whose text is the author's label (`[[id | text]]`, studio 0.47),
//! else the target's opening heading, else a short excerpt of the target in
//! quotes. The grammar itself is `grammar.rs`.

use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::grammar::{self, Ids};
use crate::linemap::Mapped;
use crate::markdown;
use crate::transclusion::{Found, Resolution, Resolver, Unresolved, UnresolvedReason};
use crate::util::{blyg_item_url, escape_html, is_js_ws, item_document_url, js_trim};

/// The token a link becomes before rendering (the Worker's U+E003).
const SENTINEL: char = '\u{E003}';
/// `encodeURIComponent(SENTINEL)`.
const ENCODED_SENTINEL: &str = "%EE%80%83";
/// The token [`tokenize`] makes for the native block model.
pub(crate) const NATIVE_SENTINEL: char = '\u{4}';
/// Marks each candidate in the "is this code?" probe; never leaves it.
const PROBE: char = '\u{5}';

/// `LINK_INLINE` over `text`: `(start, end)` of each match.
#[cfg(test)]
fn matches(text: &str) -> Vec<(usize, usize)> {
    grammar::link_bodies(text, Ids::Strict)
        .into_iter()
        .map(|(p, b)| (p, b.end))
        .collect()
}

/// `codeMatches`: which matches Markdown puts inside `<code>`, found by
/// rendering a copy with each match swapped for a numbered marker (for
/// `html` input, already rendered, by scanning it as it is).
fn code_matches(text: &str, ms: &[(usize, usize)], html: bool) -> HashSet<usize> {
    static CODE: OnceLock<Regex> = OnceLock::new();
    static MARK: OnceLock<Regex> = OnceLock::new();
    let mut in_code = HashSet::new();
    if ms.is_empty() {
        return in_code;
    }
    let mut probe = String::with_capacity(text.len());
    let mut last = 0;
    for (i, &(a, b)) in ms.iter().enumerate() {
        probe.push_str(&text[last..a]);
        probe.push(PROBE);
        probe.push_str(&i.to_string());
        probe.push(PROBE);
        last = b;
    }
    probe.push_str(&text[last..]);
    let html = if html {
        probe
    } else {
        markdown::render(&probe, None).0
    };
    let code = CODE.get_or_init(|| Regex::new(r"(?s)<code\b[^>]*>.*?</code>").expect("code re"));
    let mark = MARK.get_or_init(|| Regex::new("\u{5}([0-9]+)\u{5}").expect("mark re"));
    for c in code.find_iter(&html) {
        for hit in mark.captures_iter(c.as_str()) {
            if let Ok(i) = hit[1].parse() {
                in_code.insert(i);
            }
        }
    }
    in_code
}

/// An `[[id]]` the native block model draws: its id and the author's label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeLink {
    pub id: String,
    pub label: Option<String>,
}

/// `[[id]]` links in `text` (outside code) swapped for `U+0004 n U+0004`
/// tokens, with the links in token order. For the native block model, which
/// draws the links itself. Ids are read loosely (any case), labels as the
/// grammar reads them.
pub(crate) fn tokenize(text: &str) -> (String, Vec<NativeLink>) {
    if !text.contains("[[") {
        return (text.to_string(), Vec::new());
    }
    let bodies = grammar::link_bodies(text, Ids::Loose);
    let ms: Vec<(usize, usize)> = bodies.iter().map(|(p, b)| (*p, b.end)).collect();
    let in_code = code_matches(text, &ms, false);
    let in_url = url_matches(text, &ms, false);
    let mut links = Vec::new();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (i, (a, body)) in bodies.iter().enumerate() {
        if in_code.contains(&i) || in_url.contains(&i) {
            continue;
        }
        out.push_str(&text[last..*a]);
        out.push(NATIVE_SENTINEL);
        out.push_str(&links.len().to_string());
        out.push(NATIVE_SENTINEL);
        links.push(NativeLink {
            id: text[body.id.clone()].to_string(),
            label: grammar::label(body.raw_label.clone().map(|r| &text[r])).map(str::to_string),
        });
        last = body.end;
    }
    out.push_str(&text[last..]);
    (out, links)
}

/// Split `s` around the tokens [`tokenize`] made: `Err(link)` for a link,
/// `Ok(text)` for the text between.
pub(crate) fn split_tokens<'a>(
    s: &'a str,
    links: &'a [NativeLink],
) -> Vec<Result<&'a str, &'a NativeLink>> {
    let mut out = Vec::new();
    let mut parts = s.split(NATIVE_SENTINEL);
    if let Some(first) = parts.next()
        && !first.is_empty()
    {
        out.push(Ok(first));
    }
    // After the first piece, pieces alternate: token number, then text.
    let mut token = true;
    for p in parts {
        if token {
            match p.parse::<usize>().ok().and_then(|i| links.get(i)) {
                Some(link) => out.push(Err(link)),
                None if !p.is_empty() => out.push(Ok(p)),
                None => {}
            }
        } else if !p.is_empty() {
            out.push(Ok(p));
        }
        token = !token;
    }
    out
}

/// Patch 12 `urlMatches`: which matches are part of a URL the author wrote
/// as a link destination, a CommonMark autolink `<https://x.test/[[id]]>`,
/// and so stay literal. In `html` input (a rendered block), a match inside
/// an `<a>` whose `href` carries the same `[[id]]` percent-encoded.
fn url_matches(text: &str, ms: &[(usize, usize)], html: bool) -> HashSet<usize> {
    static AUTOLINK: OnceLock<Regex> = OnceLock::new();
    static ANCHOR: OnceLock<Regex> = OnceLock::new();
    let mut in_url = HashSet::new();
    if ms.is_empty() {
        return in_url;
    }
    let mut spans: Vec<(usize, usize, &str)> = Vec::new();
    if html {
        let re = ANCHOR.get_or_init(|| {
            Regex::new(r#"(?s)<a\b[^>]*\bhref="([^"]*)"[^>]*>.*?</a>"#).expect("anchor re")
        });
        for c in re.captures_iter(text) {
            let m = c.get(0).expect("match");
            spans.push((m.start(), m.end(), c.get(1).map_or("", |h| h.as_str())));
        }
    } else {
        let re = AUTOLINK.get_or_init(|| {
            Regex::new(r"<[A-Za-z][A-Za-z0-9+.-]{1,31}:[^<>\x00-\x20]*>").expect("autolink re")
        });
        let mut at = 0;
        while let Some(m) = re.find_at(text, at) {
            // `(?<!\\)`: an escaped `<` starts no autolink.
            if text[..m.start()].ends_with('\\') {
                at = m.start() + 1;
                continue;
            }
            spans.push((m.start(), m.end(), ""));
            at = m.end();
        }
    }
    for (i, &(a, b)) in ms.iter().enumerate() {
        let encoded = encode_uri(&text[a..b]);
        if spans
            .iter()
            .any(|&(s, e, href)| a > s && b < e && (!html || href.contains(&encoded)))
        {
            in_url.insert(i);
        }
    }
    in_url
}

/// `normalizedOrigin(siteOrigin)`: the base for links to your own items.
fn our_origin(mount: &str) -> String {
    if mount.is_empty() || mount.ends_with('/') {
        mount.to_string()
    } else {
        format!("{mount}/")
    }
}

/// transclusion.ts `anchorText`: the target's opening heading as plain text,
/// else its excerpt in curly quotes, else "a thread" or "a fragment".
fn anchor_text(f: &Found) -> String {
    link_label(&f.content_html, f.kind)
}

/// link-label.ts `linkLabel` (studio 0.47): the text an unlabelled `[[id]]`
/// shows, and the label the picker and *copy [[id]]* write into the long
/// form ([`link_source`](crate::link_source)): [`anchor_label`], else
/// "a thread" or "a fragment". Not HTML-escaped.
pub fn link_label(content_html: &str, kind: crate::ItemKind) -> String {
    anchor_label(content_html).unwrap_or_else(|| format!("a {}", kind.as_str()))
}

/// The label an `[[id]]` anchor takes from its target's `content_html`
/// (transclusion.ts `anchorText`, studio 0.36): when the HTML opens with an
/// `<h1>`–`<h6>`, that heading's text (80 UTF-16 units, no quotes);
/// otherwise the first 60 units in curly quotes. `None` when the target has
/// no text. Not HTML-escaped.
pub fn anchor_label(content_html: &str) -> Option<String> {
    if let Some(heading) = leading_heading(content_html) {
        let title = excerpt_from_html(heading, 80);
        if !title.is_empty() {
            return Some(title);
        }
    }
    let excerpt = excerpt_from_html(content_html, 60);
    (!excerpt.is_empty()).then(|| format!("“{excerpt}”"))
}

/// preview.ts `LEADING_HEADING`,
/// `/^\s*(?:<div class="blyg-tk-gen">\s*)?<h[1-6]\b[^>]*>([\s\S]*?)<\/h[1-6]>/i`:
/// the inner HTML of a heading that opens the document, also as the first
/// thing in a generated block, so an AI-disclosed post keeps its title
/// (studio 0.78).
fn leading_heading(html: &str) -> Option<&str> {
    const GENERATED: &str = "<div class=\"blyg-tk-gen\">";
    let mut s = html.trim_start_matches(is_js_ws);
    if s.get(..GENERATED.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(GENERATED))
    {
        s = s[GENERATED.len()..].trim_start_matches(is_js_ws);
    }
    let b = s.as_bytes();
    let opens = b.len() >= 3
        && b[0] == b'<'
        && b[1].eq_ignore_ascii_case(&b'h')
        && (b'1'..=b'6').contains(&b[2])
        // `\b` after the digit: the next character is not an ASCII word one.
        && b.get(3).is_some_and(|c| !c.is_ascii_alphanumeric() && *c != b'_');
    if !opens {
        return None;
    }
    let inner = &s[s[3..].find('>')? + 4..];
    let lower = inner.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("</h") {
        let at = from + i;
        let t = &lower.as_bytes()[at + 3..];
        if t.len() >= 2 && (b'1'..=b'6').contains(&t[0]) && t[1] == b'>' {
            return Some(&inner[..at]);
        }
        from = at + 3;
    }
    None
}

fn reason(r: Resolution) -> Result<Found, UnresolvedReason> {
    match r {
        Resolution::Found(f) => Ok(f),
        Resolution::NotFound => Err(UnresolvedReason::UnknownItem),
        Resolution::Ambiguous => Err(UnresolvedReason::Ambiguous),
        Resolution::RssNotQuotable => Err(UnresolvedReason::RssNotQuotable),
        Resolution::ReservedVersion => Err(UnresolvedReason::ReservedVersion),
        Resolution::Unavailable(r) => Err(r),
    }
}

/// `previewInternalLinks` over the document `doc` (Markdown). `mount` is the
/// blyg's mount, the base of links to your own items. `seq` numbers tokens
/// across every text of one render, so their maps can be merged.
pub(crate) fn resolve(
    doc: &Mapped,
    resolver: &dyn Resolver,
    mount: &str,
    seq: &mut usize,
) -> (Mapped, Links) {
    let (text, links) = substitute(&doc.text, &|at| doc.line_at(at), resolver, mount, seq);
    // Links are single-line, so every line keeps its source line.
    let doc = match text {
        Some(t) => doc.with_text(t),
        None => doc.clone(),
    };
    (doc, links)
}

/// `resolveBlockLinks`' resolver: `previewInternalLinks` over a generated
/// block's own Markdown (studio#14: the preview resolves these as publish
/// does). Since studio 0.48 the block is resolved over its Markdown, never
/// its rendered HTML, so a label is escaped once, as in the body; the caller
/// renders the block again from the new text. Every unresolved link reports
/// the block's source `line`.
pub(crate) fn resolve_block(
    md: &str,
    line: usize,
    resolver: &dyn Resolver,
    mount: &str,
    seq: &mut usize,
) -> (Option<String>, Links) {
    substitute(md, &|_| line, resolver, mount, seq)
}

/// `resolveInternalLinks`: the new text (`None` when nothing matched). A
/// link inside code is inert (`codeRanges`); every other one becomes a
/// token, resolved or not. A label is text, not Markdown, so once a live
/// link's label holds a backtick it is blanked (same length) and code found
/// again, left to right: a backtick in a label never opens a code span that
/// swallows a later link, but a span opened before a link still wins
/// (studio 0.48, #54).
fn substitute(
    text: &str,
    line_of: &dyn Fn(usize) -> usize,
    resolver: &dyn Resolver,
    mount: &str,
    seq: &mut usize,
) -> (Option<String>, Links) {
    let mut links = Links::default();
    let ms = if text.contains("[[") {
        grammar::link_bodies(text, Ids::Strict)
    } else {
        Vec::new()
    };
    if ms.is_empty() {
        return (None, links);
    }
    let mut scanned: Option<String> = None;
    let mut code = markdown::code_ranges(text);
    let origin = our_origin(mount);
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (a, body) in &ms {
        let (a, b) = (*a, body.end);
        if markdown::in_ranges(&code, a) {
            continue;
        }
        if let Some(r) = body
            .raw_label
            .clone()
            .filter(|r| text[r.clone()].contains('`'))
        {
            let blanked = scanned.get_or_insert_with(|| text.to_string());
            blanked.replace_range(r.clone(), &" ".repeat(r.len()));
            code = markdown::code_ranges(blanked);
        }
        out.push_str(&text[last..a]);
        last = b;
        let n = *seq;
        *seq += 1;
        let literal = &text[a..b];
        let id = &text[body.id.clone()];
        let author = grammar::label(body.raw_label.clone().map(|r| &text[r]));
        let (html, label) = match reason(resolver.resolve_link(id)) {
            Ok(f) => {
                let href = match &f.origin {
                    // No `page` held: the item document, never the
                    // permalink convention (§10.1, decision #102).
                    Some(o) if f.page.as_deref().is_none_or(str::is_empty) => {
                        item_document_url(o, &f.id)
                    }
                    Some(o) => blyg_item_url(o, f.kind, &f.id, f.page.as_deref()),
                    None => blyg_item_url(&origin, f.kind, &f.id, None),
                };
                links.resolved += 1;
                // The author's label is the anchor text when there is one
                // (§10.1, #70); otherwise the target's own text.
                let label = escape_html(&author.map_or_else(|| anchor_text(&f), str::to_string));
                (
                    format!("<a href=\"{}\">{label}</a>", escape_html(&href)),
                    label,
                )
            }
            Err(r) => {
                let html = format!(
                    "<span class=\"blyg-link-unresolved\" style=\"color:#b3412b\">⚠ {}</span>",
                    escape_html(&r.to_string())
                );
                links.unresolved.push(Unresolved {
                    line: line_of(a),
                    directive: literal.to_string(),
                    reason: r,
                });
                (html, escape_html(literal))
            }
        };
        out.push(SENTINEL);
        out.push_str(&n.to_string());
        out.push(SENTINEL);
        links.tokens.insert(
            n,
            Token {
                html,
                label,
                literal: literal.to_string(),
            },
        );
    }
    out.push_str(&text[last..]);
    (Some(out), links)
}

/// What one token becomes: `html` where an anchor can go, `label` (the
/// anchor's text, escaped) inside another link's text, `literal` (the
/// author's `[[id]]`) inside a tag, a URL or code.
struct Token {
    html: String,
    label: String,
    literal: String,
}

/// A text's links swapped for tokens: what replaces them, and what failed.
#[derive(Default)]
pub(crate) struct Links {
    tokens: HashMap<usize, Token>,
    pub resolved: usize,
    pub unresolved: Vec<Unresolved>,
}

/// JavaScript's `encodeURI`: UTF-8 percent-encoding of everything but
/// ASCII letters, digits and `;,/?:@&=+$-_.!~*'()#`.
fn encode_uri(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || b";,/?:@&=+$-_.!~*'()#".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `escapeHtml(encodeURI(literal))`: a token's literal inside an `href`.
fn in_href(literal: &str) -> String {
    escape_html(&encode_uri(literal))
}

impl Links {
    /// --- contacts --- `addLinkToken`: every `literal` in `text` becomes
    /// one token that splices in as `html` (a mention's h-card).
    pub(crate) fn add_literal(
        &mut self,
        text: &mut String,
        literal: &str,
        html: &str,
        seq: &mut usize,
    ) {
        if literal.is_empty() || !text.contains(literal) {
            return;
        }
        let n = *seq;
        *seq += 1;
        *text = text.replace(literal, &format!("{SENTINEL}{n}{SENTINEL}"));
        self.tokens.insert(
            n,
            Token {
                html: html.to_string(),
                label: escape_html(literal),
                literal: literal.to_string(),
            },
        );
    }

    fn token(&self, seq: &str) -> Option<&Token> {
        seq.parse().ok().and_then(|n: usize| self.tokens.get(&n))
    }

    /// Replace each `SENTINEL n SENTINEL` (or, with `encoded`, its
    /// percent-encoded form) in `s` with `f(token)`; unknown ones stay.
    fn replace_tokens(&self, s: &str, open: &str, f: &dyn Fn(&Token) -> String) -> String {
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some(at) = rest.find(open) {
            let after = &rest[at + open.len()..];
            let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let (seq, tail) = after.split_at(digits);
            if digits > 0 && tail.starts_with(open) {
                let end = rest.len() - tail.len() + open.len();
                match self.token(seq) {
                    Some(t) => {
                        out.push_str(&rest[..at]);
                        out.push_str(&f(t));
                    }
                    None => out.push_str(&rest[..end]),
                }
                rest = &rest[end..];
            } else {
                out.push_str(&rest[..at + open.len()]);
                rest = after;
            }
        }
        out.push_str(rest);
        out
    }

    /// `applyInternalLinks`: splice the anchors into rendered HTML, but only
    /// where an anchor is valid (studio#13). A token percent-encoded into an
    /// attribute becomes the author's literal, encoded; in a tag or in
    /// `<code>` it is the literal; in another link's text it is the anchor's
    /// label (or, in an autolink whose URL carries it, the literal).
    pub fn apply(&self, html: String) -> String {
        if self.tokens.is_empty() {
            return html;
        }
        // The literal, encoded the way the URL around it was, and escaped
        // like any attribute value: `encodeURI` keeps `&` (studio 0.48).
        let out = self.replace_tokens(&html, ENCODED_SENTINEL, &|t| in_href(&t.literal));
        if !out.contains(SENTINEL) {
            return out;
        }
        let sentinel = SENTINEL.to_string();
        let mut result = String::with_capacity(out.len() + 64);
        let (mut in_anchor, mut in_code) = (0usize, 0usize);
        let mut anchor_tag = String::new();
        let lower_starts =
            |part: &str, p: &str| part.len() >= p.len() && part[..p.len()].eq_ignore_ascii_case(p);
        let opens = |part: &str, name: &str| {
            lower_starts(part, name)
                && part[name.len()..]
                    .chars()
                    .next()
                    .is_some_and(|c| c == '>' || is_js_ws(c))
        };
        let mut handle = |part: &str, is_tag: bool, result: &mut String| {
            if !part.contains(SENTINEL) {
                if is_tag {
                    if opens(part, "<a") {
                        in_anchor += 1;
                        anchor_tag = part.to_string();
                    } else if lower_starts(part, "</a>") {
                        in_anchor = in_anchor.saturating_sub(1);
                    } else if opens(part, "<code") {
                        in_code += 1;
                    } else if lower_starts(part, "</code>") {
                        in_code = in_code.saturating_sub(1);
                    }
                }
                result.push_str(part);
                return;
            }
            let replaced = self.replace_tokens(part, &sentinel, &|t| {
                if is_tag || in_code > 0 {
                    escape_html(&t.literal)
                } else if in_anchor > 0 {
                    if anchor_tag.contains(&in_href(&t.literal)) {
                        escape_html(&t.literal)
                    } else {
                        t.label.clone()
                    }
                } else {
                    t.html.clone()
                }
            });
            if is_tag && opens(part, "<a") {
                in_anchor += 1;
                anchor_tag = replaced.clone();
            }
            result.push_str(&replaced);
        };
        // `/(<[^>]*>)/`: tags and the text between them.
        let mut rest = out.as_str();
        while let Some(lt) = rest.find('<') {
            let Some(gt) = rest[lt..].find('>').map(|g| g + lt) else {
                break;
            };
            if lt > 0 {
                handle(&rest[..lt], false, &mut result);
            }
            handle(&rest[lt..=gt], true, &mut result);
            rest = &rest[gt + 1..];
        }
        if !rest.is_empty() {
            handle(rest, rest.starts_with('<'), &mut result);
        }
        result
    }
}

/// markdown.ts `decodeEntities`, in its order (`&amp;` last).
fn decode_entities(s: &str) -> String {
    [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&apos;", "'"),
        ("&nbsp;", " "),
        ("&hellip;", "…"),
        ("&mdash;", "—"),
        ("&ndash;", "–"),
        ("&ldquo;", "\""),
        ("&rdquo;", "\""),
        ("&lsquo;", "'"),
        ("&rsquo;", "'"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(s.to_string(), |acc, (from, to)| acc.replace(from, to))
}

fn script_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?is)<script[^>]*>.*?</script>|<style[^>]*>.*?</style>").expect("script re")
    })
}

/// markdown.ts `BLOCK_BOUNDARY`: spec §2 "Text content" (decision #118,
/// studio 0.71). A boundary at the start tag and the end tag of each listed
/// block element, and at every `br` and `hr`, so text on either side of a
/// block's edge is on different lines (a tight list item and its nested
/// list, two table cells). Names match as JavaScript's `/i` does, ASCII
/// only, and JavaScript's `\b` (ASCII word characters) ends them.
const BOUNDARY: &str = concat!(
    r"</?(?i-u:p|h[1-6]|li|ul|ol|dl|dt|dd|blockquote|pre|div|table|thead|tbody|tfoot|tr|td|th",
    r"|figure|figcaption|section|article|aside|header|footer|details|summary)",
    r"(?:[^A-Za-z0-9_>][^>]*)?>",
    r"|<(?i-u:br|hr)(?:[^A-Za-z0-9_>][^>]*)?>",
);

fn boundary_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(BOUNDARY).expect("boundary re"))
}

/// A whole token that is a boundary (`selectionLines`' anchored test).
fn is_boundary(tag: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(&format!("^(?:{BOUNDARY})$")).expect("anchored boundary re"))
        .is_match(tag)
}

/// `s.replace(/\s+/g, " ").trim()`, with JavaScript's `\s`.
fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut ws = false;
    for c in s.chars() {
        if is_js_ws(c) {
            ws = true;
        } else {
            if ws && !out.is_empty() {
                out.push(' ');
            }
            ws = false;
            out.push(c);
        }
    }
    out
}

/// markdown.ts `mathAsTex`: each `<math>` that has an
/// `application/x-tex` annotation becomes its TeX in dollars (`$$` when the
/// tag says `display="block"`), spaced off. For excerpts and labels only,
/// never for the §2 text content. Elements are found as the studio's
/// `replaceElements` finds them: case-insensitive, the name ended by a
/// non-word character, each to the first `</math>`; once an opener has no
/// closer, no later one has either.
fn math_as_tex(html: &str) -> std::borrow::Cow<'_, str> {
    const ANNOTATION: &str = "<annotation encoding=\"application/x-tex\">";
    if !html.contains("<math") {
        return html.into();
    }
    let lower = html.to_ascii_lowercase();
    let opener = |mut from: usize| loop {
        let i = from + lower[from..].find("<math")?;
        match lower.as_bytes().get(i + 5) {
            Some(b) if b.is_ascii_alphanumeric() || *b == b'_' => from = i + 1,
            _ => return Some(i),
        }
    };
    let mut out = String::with_capacity(html.len());
    let mut from = 0;
    while let Some(at) = opener(from) {
        let Some(open_end) = lower[at..].find('>').map(|g| at + g) else {
            break;
        };
        let Some(close) = lower[open_end + 1..]
            .find("</math>")
            .map(|c| open_end + 1 + c)
        else {
            break;
        };
        let end = close + "</math>".len();
        let inner = &html[open_end + 1..close];
        out.push_str(&html[from..at]);
        let tex = inner.find(ANNOTATION).and_then(|a| {
            let body = a + ANNOTATION.len();
            inner[body..]
                .find("</annotation>")
                .map(|e| &inner[body..body + e])
        });
        match tex {
            Some(tex) => {
                let mark = if html[at..=open_end].contains("display=\"block\"") {
                    "$$"
                } else {
                    "$"
                };
                out.push_str(&format!(" {mark}{}{mark} ", js_trim(tex)));
            }
            None => out.push_str(&html[at..end]),
        }
        from = end;
    }
    out.push_str(&html[from..]);
    out.into()
}

/// markdown.ts `plainTextFromHtml`: formulas as TeX ([`math_as_tex`]),
/// scripts and styles gone, a space at every §2 boundary, other tags
/// stripped, entities decoded, whitespace collapsed.
pub fn plain_text_from_html(html: &str) -> String {
    let html = math_as_tex(html);
    let s = script_re().replace_all(&html, " ");
    let s = boundary_re().replace_all(&s, " ");
    collapse_ws(&decode_entities(&strip_nonempty_tags(&s)))
}

/// markdown.ts `BLOCK_SEP`: block boundaries are marked before any
/// whitespace collapses, so only they survive as line breaks.
const BLOCK_SEP: &str = "\u{0}";

/// markdown.ts `normalizeBlocks`: whitespace inside each segment collapses,
/// empty segments drop, and the rest join with `\n`.
fn normalize_blocks<'a>(segments: impl Iterator<Item = &'a str>) -> String {
    segments
        .map(collapse_ws)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// markdown.ts `selectionText` (protocol 0.3 §16.4), the selection
/// normalizer for partial quotes, spec §2's text content. Like
/// [`plain_text_from_html`], except that a block boundary (the start or end
/// tag of a `p`, `li`, `td`, …, or a `br`/`hr`) becomes a line break instead
/// of a space. Whitespace inside a block collapses to single spaces, so an
/// author's soft wraps never matter, and empty blocks drop. A partial quote
/// resolves when the quote's `selection_text` is a substring of the target's.
pub fn selection_text(html: &str) -> String {
    let s = script_re().replace_all(html, " ");
    let s = boundary_re().replace_all(&s, BLOCK_SEP);
    let s = decode_entities(&strip_nonempty_tags(&s));
    normalize_blocks(s.split(BLOCK_SEP))
}

/// Where a line of [`selection_text`] sits in a list (markdown.ts
/// `ListLevel`): one per enclosing list, outermost first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListLevel {
    /// Tells two lists of one document apart (their order of opening).
    pub list: usize,
    /// `"ul"` or `"ol"`.
    pub tag: &'static str,
    /// The item's number as the source shows it: an `ol`'s `start` counted
    /// in, from 1 in a `ul`.
    pub ordinal: i64,
}

/// A line of [`selection_text`] with the lists it starts in (markdown.ts
/// `SelectionLine`); `lists` is empty outside any list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionLine {
    pub text: String,
    pub lists: Vec<ListLevel>,
}

/// markdown.ts `selectionLines` (decision #114): the lines of
/// [`selection_text`], same boundaries, stripping and whitespace rule, each
/// with the list structure where its first character is. Their texts joined
/// with `\n` are `selection_text(html)`. Under §2 (decision #118) a tight
/// list item's own text and its nested list are two lines.
pub fn selection_lines(html: &str) -> Vec<SelectionLine> {
    enum Open {
        List {
            list: usize,
            tag: &'static str,
            next: i64,
        },
        Item(i64),
    }
    let chain = |stack: &[Open]| -> Vec<ListLevel> {
        stack
            .windows(2)
            .filter_map(|w| match w {
                [Open::List { list, tag, .. }, Open::Item(ordinal)] => Some(ListLevel {
                    list: *list,
                    tag,
                    ordinal: *ordinal,
                }),
                _ => None,
            })
            .collect()
    };
    let mut stack: Vec<Open> = Vec::new();
    let mut lists = 0;
    let mut lines = Vec::new();
    let mut raw = String::new();
    let mut at: Option<Vec<ListLevel>> = None;
    let close = |raw: &mut String, at: &mut Option<Vec<ListLevel>>, lines: &mut Vec<_>| {
        let text = collapse_ws(&decode_entities(raw));
        if !text.is_empty() {
            lines.push(SelectionLine {
                text,
                lists: at.take().unwrap_or_default(),
            });
        }
        raw.clear();
        *at = None;
    };
    let html = script_re().replace_all(html, " ");
    // Tags exactly as selection_text strips them (`<[^>]+>`); a lone `<` is text.
    for token in html_tokens(&html) {
        if token.len() > 1 && token.starts_with('<') {
            if let Some((closing, name)) = tag_name(token) {
                match (closing, name.as_str()) {
                    (false, "ul" | "ol") => {
                        let tag = if name == "ul" { "ul" } else { "ol" };
                        let next = if tag == "ol" { ol_start(token) } else { 1 };
                        stack.push(Open::List {
                            list: lists,
                            tag,
                            next,
                        });
                        lists += 1;
                    }
                    (false, "li") => {
                        let list = stack.iter_mut().rev().find_map(|o| match o {
                            Open::List { next, .. } => Some(next),
                            Open::Item(_) => None,
                        });
                        if let Some(next) = list {
                            let ordinal = *next;
                            *next += 1;
                            stack.push(Open::Item(ordinal));
                        }
                    }
                    (true, "li") => {
                        if let Some(i) = stack.iter().rposition(|o| matches!(o, Open::Item(_))) {
                            stack.truncate(i);
                        }
                    }
                    (true, "ul" | "ol") => {
                        if let Some(i) = stack.iter().rposition(|o| matches!(o, Open::List { .. }))
                        {
                            stack.truncate(i);
                        }
                    }
                    _ => {}
                }
            }
            // A line's place was fixed at its first character, so closing
            // it after the tag has changed the stack is safe.
            if is_boundary(token) {
                close(&mut raw, &mut at, &mut lines);
            }
            continue;
        }
        if at.is_none() && !decode_entities(token).chars().all(is_js_ws) {
            at = Some(chain(&stack));
        }
        raw.push_str(token);
    }
    close(&mut raw, &mut at, &mut lines);
    lines
}

/// `/<[^>]+>|<|[^<]+/g`: tags (anything from a `<` to the next `>`, at
/// least one character between), a lone `<`, and the text between.
fn html_tokens(s: &str) -> impl Iterator<Item = &str> {
    let mut rest = s;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let len = if let Some(after) = rest.strip_prefix('<') {
            match after.find('>') {
                Some(gt) if gt > 0 => gt + 2,
                _ => 1,
            }
        } else {
            rest.find('<').unwrap_or(rest.len())
        };
        let (token, tail) = rest.split_at(len);
        rest = tail;
        Some(token)
    })
}

/// `/^<\s*(\/?)\s*([a-z0-9]+)/i`: whether a tag closes, and its name in
/// lowercase.
fn tag_name(token: &str) -> Option<(bool, String)> {
    let s = token[1..].trim_start_matches(is_js_ws);
    let (closing, s) = match s.strip_prefix('/') {
        Some(rest) => (true, rest.trim_start_matches(is_js_ws)),
        None => (false, s),
    };
    let end = s
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(s.len());
    (end > 0).then(|| (closing, s[..end].to_ascii_lowercase()))
}

/// An `ol`'s first number as selectionLines reads it
/// (`/\bstart\s*=\s*["']?(-?\d+)/i`, kept when a safe integer), else 1.
fn ol_start(token: &str) -> i64 {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        let ws = crate::embeds::JS_WS;
        Regex::new(&format!(
            r#"(?:^|[^A-Za-z0-9_])(?i-u:start)[{ws}]*=[{ws}]*["']?(-?[0-9]+)"#
        ))
        .expect("start re")
    });
    const SAFE: i64 = (1 << 53) - 1;
    re.captures(token)
        .and_then(|c| c[1].parse::<i64>().ok())
        .filter(|n| n.abs() <= SAFE)
        .unwrap_or(1)
}

/// markdown.ts `normalizeSelection`: [`selection_text`]'s rule for text that
/// is already text, such as a selection whose block boundaries are newlines.
pub fn normalize_selection(text: &str) -> String {
    normalize_blocks(text.split('\n'))
}

/// `/<[^>]+>/g` → "" (unlike [`strip_tags`], `<>` stays).
fn strip_nonempty_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(lt) = rest.find('<') {
        match rest[lt..].find('>').map(|g| g + lt) {
            Some(gt) if gt > lt + 1 => {
                out.push_str(&rest[..lt]);
                rest = &rest[gt + 1..];
            }
            Some(_) => {
                out.push_str(&rest[..=lt]);
                rest = &rest[lt + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// preview.ts `stripTransclusionQuotes`: every baked quote
/// (`blockquote.blyg-transclusion…`, with whatever it nests) replaced by a
/// space, by depth so a quote holding an ordinary blockquote goes whole.
pub fn strip_transclusion_quotes(html: &str) -> String {
    static OPEN: OnceLock<Regex> = OnceLock::new();
    static ANY: OnceLock<Regex> = OnceLock::new();
    let open = OPEN.get_or_init(|| {
        Regex::new(r#"(?i)<blockquote\s+class="blyg-transclusion[^"]*"[^>]*>"#).expect("re")
    });
    let any =
        ANY.get_or_init(|| Regex::new(r"(?i)<blockquote\b[^>]*>|</blockquote\s*>").expect("re"));
    let mut out = String::with_capacity(html.len());
    let mut cursor = 0;
    while let Some(m) = open.find_at(html, cursor) {
        out.push_str(&html[cursor..m.start()]);
        out.push(' ');
        let mut depth = 1;
        let mut end = html.len();
        for tag in any.find_iter(&html[m.end()..]) {
            depth += if tag.as_str().starts_with("</") {
                -1
            } else {
                1
            };
            if depth == 0 {
                end = m.end() + tag.end();
                break;
            }
        }
        cursor = end;
    }
    out.push_str(&html[cursor..]);
    out
}

/// markdown.ts `markPlain` (studio 0.80.0): formatting that carries meaning
/// kept visible in plain text, as Markdown spells it: struck text
/// `~~…~~`, superscript `^…^`, subscript `~…~`, and an image
/// `[image: alt]` (`[image]` with no alt). A mark around nothing visible is
/// dropped and its content kept. Emphasis is dropped as before. Since
/// studio 0.81 a clip is `[video]` / `[video: label]`, not its fallback
/// link's words (`clipsAsText`, [`crate::clip::clips_as_text`]).
fn mark_plain(html: &str) -> String {
    static STRUCK: OnceLock<fancy_regex::Regex> = OnceLock::new();
    static SUP: OnceLock<Regex> = OnceLock::new();
    static SUB: OnceLock<Regex> = OnceLock::new();
    static IMG: OnceLock<Regex> = OnceLock::new();
    static ALT: OnceLock<Regex> = OnceLock::new();
    static TAG: OnceLock<Regex> = OnceLock::new();
    // `/<(s|del|strike)\b[^>]*>([\s\S]*?)<\/\1>/gi` (a back-reference).
    let struck = STRUCK.get_or_init(|| {
        fancy_regex::Regex::new(r"(?i)<(s|del|strike)\b[^>]*>([\s\S]*?)</\1>").expect("re")
    });
    let sup = SUP.get_or_init(|| Regex::new(r"(?i)<(sup)\b[^>]*>([\s\S]*?)</sup>").expect("re"));
    let sub = SUB.get_or_init(|| Regex::new(r"(?i)<(sub)\b[^>]*>([\s\S]*?)</sub>").expect("re"));
    let img = IMG.get_or_init(|| Regex::new(r"(?i)<img\b[^>]*>").expect("re"));
    let alt = ALT.get_or_init(|| Regex::new(r#"(?i)\balt="([^"]*)""#).expect("re"));
    let tag = TAG.get_or_init(|| Regex::new(r"<[^>]+>").expect("re"));
    let wrap = |mark: &str, inner: &str| {
        if is_js_ws_only(&tag.replace_all(inner, "")) {
            inner.to_string()
        } else {
            format!("{mark}{inner}{mark}")
        }
    };
    let html = &*crate::clip::clips_as_text(html, true);
    let mut out = String::with_capacity(html.len());
    let mut last = 0;
    for c in struck.captures_iter(html).flatten() {
        let m = c.get(0).expect("group 0");
        out.push_str(&html[last..m.start()]);
        out.push_str(&wrap("~~", c.get(2).map_or("", |g| g.as_str())));
        last = m.end();
    }
    out.push_str(&html[last..]);
    let out = sup.replace_all(&out, |c: &regex::Captures<'_>| wrap("^", &c[2]));
    let out = sub.replace_all(&out, |c: &regex::Captures<'_>| wrap("~", &c[2]));
    img.replace_all(&out, |c: &regex::Captures<'_>| {
        match alt.captures(&c[0]).map(|a| js_trim(&a[1]).to_string()) {
            Some(a) if !a.is_empty() => format!(" [image: {a}] "),
            _ => " [image] ".to_string(),
        }
    })
    .into_owned()
}

/// `!s.trim()`, JavaScript's trim.
fn is_js_ws_only(s: &str) -> bool {
    s.chars().all(is_js_ws)
}

/// markdown.ts `excerptFromHtml`: the first `n` UTF-16 units, ellipsized.
/// Since studio 0.80.0 the text is the author's own: a block quoted from
/// another item is left out, unless the post is only that (then the quote
/// is kept), and struck, raised and lowered text and images stay visible
/// (`mark_plain`).
pub fn excerpt_from_html(html: &str, n: usize) -> String {
    let own = plain_text_from_html(&mark_plain(&strip_transclusion_quotes(html)));
    let text = if own.is_empty() {
        plain_text_from_html(&mark_plain(html))
    } else {
        own
    };
    if text.encode_utf16().count() <= n {
        return text;
    }
    let mut units = 0;
    let mut end = 0;
    for (i, c) in text.char_indices() {
        units += c.len_utf16();
        if units > n {
            break;
        }
        end = i + c.len_utf8();
    }
    let cut = text[..end].trim_end_matches(is_js_ws);
    format!("{cut}…")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ItemKind;

    const A: &str = "01j9zq3k4m5n6p7q8r9s0t1v2w";

    #[test]
    fn grammar_skips_directives() {
        let t = format!("![[{A}]] [[{A}]] [[[{A}]]]");
        let m = matches(&t);
        assert_eq!(m.len(), 2);
        assert_eq!(&t[m[0].0..m[0].1], format!("[[{A}]]"));
    }

    #[test]
    fn code_is_literal() {
        let t = format!("`[[{A}]]` and [[{A}]]");
        let m = matches(&t);
        assert_eq!(code_matches(&t, &m, false), HashSet::from([0]));
    }

    #[test]
    fn excerpt_counts_utf16_units() {
        let html = format!("<p>{}</p>", "😀".repeat(40));
        let e = excerpt_from_html(&html, 60);
        assert_eq!(e, format!("{}…", "😀".repeat(30)));
        assert_eq!(
            plain_text_from_html("<p>a &amp;lt; b</p><p>c<br>d</p>"),
            "a &lt; b c d"
        );
    }

    #[test]
    fn anchor_label_prefers_an_opening_heading() {
        assert_eq!(
            anchor_label("<h2 id=\"x\">Tide <em>tables</em></h2>\n<p>Body.</p>").as_deref(),
            Some("Tide tables")
        );
        assert_eq!(anchor_label("\n<H1>Up</H1>").as_deref(), Some("Up"));
        let long = format!("<h1>{}</h1>", "a".repeat(90));
        assert_eq!(anchor_label(&long), Some(format!("{}…", "a".repeat(80))));
        // Not at the start, an empty heading, or `<header>`: the quoted excerpt.
        assert_eq!(
            anchor_label("<p>Lead.</p><h1>Late</h1>").as_deref(),
            Some("“Lead. Late”")
        );
        assert_eq!(
            anchor_label("<h1></h1><p>Body.</p>").as_deref(),
            Some("“Body.”")
        );
        assert_eq!(
            anchor_label("<header>Mast</header>").as_deref(),
            Some("“Mast”")
        );
        assert_eq!(anchor_label("<p></p>"), None);
    }

    #[test]
    fn item_url_keeps_an_absolute_page() {
        let o = "https://blyg.example.com/blyg/";
        assert_eq!(
            blyg_item_url(
                o,
                ItemKind::Thread,
                "x",
                Some("HTTPS://cms.example.com/2026/a/")
            ),
            "HTTPS://cms.example.com/2026/a/"
        );
        assert_eq!(
            blyg_item_url(o, ItemKind::Thread, "x", Some("/t/x/")),
            "https://blyg.example.com/blyg/t/x/"
        );
        assert_eq!(
            blyg_item_url(o, ItemKind::Fragment, "x", Some("")),
            "https://blyg.example.com/blyg/f/x/"
        );
    }

    #[test]
    fn code_ranges_make_links_inert() {
        let t = format!("`[[{A}]]` and [[{A}]]");
        let code = markdown::code_ranges(&t);
        let m = matches(&t);
        assert!(markdown::in_ranges(&code, m[0].0));
        assert!(!markdown::in_ranges(&code, m[1].0));
    }

    // Ported from studio v0.8.3 test/selection.test.ts: the selection
    // normalizer's rule, independent of any call site.
    mod selection {
        use super::super::{normalize_selection, selection_text};
        use crate::markdown;

        fn md(s: &str) -> String {
            markdown::render(s, None).0
        }

        #[test]
        fn blocks_become_line_breaks() {
            assert_eq!(
                selection_text("<p>first</p>\n<p>second</p>"),
                "first\nsecond"
            );
            // Soft wraps inside a paragraph collapse; they are not breaks.
            assert_eq!(selection_text("<p>one\ntwo\nthree</p>"), "one two three");
            assert_eq!(selection_text("<p>a   b\t\tc</p>"), "a b c");
            assert_eq!(selection_text("<p>a</p><p></p><p>  </p><p>b</p>"), "a\nb");
            assert_eq!(selection_text("<p>a<br>b</p>"), "a\nb");
            assert_eq!(selection_text("<p>a<br />b</p>"), "a\nb");
            assert_eq!(
                selection_text("<ul><li>one</li><li>two</li></ul>"),
                "one\ntwo"
            );
            assert!(!selection_text("<p>evil.</p><p>Next</p>").contains("evil.Next"));
        }

        #[test]
        fn markup_and_entities() {
            assert_eq!(
                selection_text("<p>the <em>thin</em> layer</p>"),
                "the thin layer"
            );
            assert_eq!(
                selection_text("<p>a &amp; b &lt;c&gt; &quot;d&quot;</p>"),
                "a & b <c> \"d\""
            );
            assert_eq!(
                selection_text("<blockquote><p>inner</p></blockquote><p>after</p>"),
                "inner\nafter"
            );
            assert_eq!(
                selection_text("<p>a</p><script>var x = 1;</script><p>b</p>"),
                "a\nb"
            );
            assert_eq!(selection_text("<p></p>"), "");
            assert_eq!(selection_text(""), "");
        }

        #[test]
        fn normalize_selection_agrees() {
            assert_eq!(normalize_selection("  a  b \n\n c\t"), "a b\nc");
            assert_eq!(
                normalize_selection("first\nsecond"),
                selection_text("<p>first</p><p>second</p>")
            );
        }

        #[test]
        fn both_sides_converge() {
            let contains = |target: &str, quote: &str| {
                selection_text(&md(target)).contains(&selection_text(&md(quote)))
            };
            let s = "Stigmergy is what a protocol looks like from inside.";
            assert!(contains(&format!("{s}\n\nAnd the rest."), s));
            assert!(contains(
                s,
                "Stigmergy is what a protocol\nlooks like from inside."
            ));
            assert!(contains(
                "First paragraph here.\n\nSecond paragraph here.\n\nThird.",
                "First paragraph here.\n\nSecond paragraph here."
            ));
            assert!(!contains(
                "First paragraph here.\n\nSecond paragraph here.",
                "First paragraph here. Second paragraph here."
            ));
            assert!(contains(
                "the *thin* layer where coordination happens",
                "the thin layer where coordination happens"
            ));
        }
    }
}
