//! Markdown → HTML with the reference Worker's markdown-it semantics:
//! `new MarkdownIt({ html: false, linkify: true, typographer: false })`.
//! Since studio 0.40 embeds are presentation only (embeds.ts): nothing is
//! baked into the HTML, and a page script upgrades a bare YouTube link on
//! screen ([`crate::preview_script`] here).
//!
//! Built on `markdown-it` (the Rust port of markdown-it.js), with these pieces
//! replaced to match the JS library exactly:
//! - link normalisation (`normalizeLink` / `normalizeLinkText`: mdurl parse,
//!   punycode hosts, mdurl encode/decode), which the port simplifies;
//! - linkify: both of markdown-it 15's rules (the inline `scheme://` rule and
//!   the core fuzzy rule, gated per block on `linkify.test`) over a port of
//!   linkify-it 6.1, where the port uses a different detector (the
//!   `linkify` crate);
//! - markdown-it 15's escapes (`escape.rs`), code spans (`code_span.rs`),
//!   links and images (`full_link.rs`) and reference definitions
//!   (`references.rs`), where the port follows an older markdown-it;
//! - image `alt` text (`renderInlineAsText`, with escapes and entities kept);
//! - emphasis delimiter classification (`emph.rs`: Unicode symbols count as
//!   punctuation, as in markdown-it 15 / CommonMark 0.31, by uc.micro 3's
//!   tables);
//! - line breaks around code blocks, list items and empty blockquotes, where
//!   the port's renderer differs from markdown-it's `renderToken`.
//!
//! And the studio's plugins (studio 0.78, `markdown.ts`): `^sup^` and
//! `~sub~` (markdown-it-sup 2.0.0, markdown-it-sub 2.0.0), `==mark==`
//! (markdown-it-mark 4.0.0, the strikethrough algorithm on `=`), task-list
//! boxes (`task-lists.ts`) and author-sized images (`image-size.ts`, spec
//! §16.10).
//!
//! The result is byte-identical to the Worker on the parity corpus, all 652
//! CommonMark spec examples and the linkify test vectors (see docs/RENDER.md).

use std::sync::OnceLock;

use markdown_it::parser::inline::{InlineRule, InlineState, Text, TextSpecial};
use markdown_it::parser::linkfmt::LinkFormatter;
use markdown_it::plugins::cmark::block::blockquote::Blockquote;
use markdown_it::plugins::cmark::block::code::CodeBlock;
use markdown_it::plugins::cmark::block::fence::CodeFence;
use markdown_it::plugins::cmark::block::heading::ATXHeading;
use markdown_it::plugins::cmark::block::hr::ThematicBreak;
use markdown_it::plugins::cmark::block::lheading::SetextHeader;
use markdown_it::plugins::cmark::block::list::{BulletList, ListItem, OrderedList};
use markdown_it::plugins::cmark::block::paragraph::Paragraph;
use markdown_it::plugins::cmark::block::reference::Definition;
use markdown_it::plugins::cmark::inline::autolink::Autolink;
use markdown_it::plugins::cmark::inline::backticks::CodeInline;
use markdown_it::plugins::cmark::inline::image::Image;
use markdown_it::plugins::cmark::inline::link::Link;
use markdown_it::plugins::cmark::inline::newline::{Hardbreak, Softbreak};
use markdown_it::plugins::extra::tables::Table;
use markdown_it::{MarkdownIt, Node, NodeValue, Renderer};
use regex::Regex;

use crate::embeds::{youtube_facade_html, youtube_id};
use crate::emph;
use crate::linkify;
use crate::util::js_trim;

/// What one Markdown render produced, besides the HTML.
#[derive(Debug, Default, Clone)]
pub(crate) struct MdStats {
    pub images: usize,
    pub videos: usize,
    /// Source line (as mapped by the caller) of each top-level block, in order.
    pub block_lines: Vec<usize>,
    /// Formulas that don't draw (publish refuses them).
    pub math_errors: Vec<crate::math::MathError>,
}

fn engine() -> &'static MarkdownIt {
    static MD: OnceLock<MarkdownIt> = OnceLock::new();
    MD.get_or_init(|| {
        use markdown_it::plugins::cmark::inline::emphasis::{Em, Strong};
        use markdown_it::plugins::cmark::{block, inline};
        use markdown_it::plugins::extra::strikethrough::Strikethrough;
        let mut md = MarkdownIt::new();
        // cmark::add, with emphasis (and strikethrough) from our emph.rs.
        inline::newline::add(&mut md);
        // markdown-it 15's escapes (a backslash before a space).
        crate::escape::add(&mut md);
        // markdown-it 15's code spans (#1201).
        crate::code_span::add(&mut md);
        emph::add_with::<'~', 2, true>(&mut md, || Node::new(Strikethrough { marker: '~' }));
        // markdown-it-mark: strikethrough's rule on `==`.
        emph::add_with::<'=', 2, true>(&mut md, || Node::new(Mark));
        emph::add_with::<'*', 1, true>(&mut md, || Node::new(Em { marker: '*' }));
        emph::add_with::<'_', 1, false>(&mut md, || Node::new(Em { marker: '_' }));
        emph::add_with::<'*', 2, true>(&mut md, || Node::new(Strong { marker: '*' }));
        emph::add_with::<'_', 2, false>(&mut md, || Node::new(Strong { marker: '_' }));
        // markdown-it 15's destinations (full_link.rs).
        crate::full_link::add(&mut md);
        inline::autolink::add(&mut md);
        inline::entity::add(&mut md);
        block::code::add(&mut md);
        block::fence::add(&mut md);
        // markdown-it 15.2's quotes (blockquote.rs).
        crate::blockquote::add(&mut md);
        block::hr::add(&mut md);
        block::list::add(&mut md);
        // markdown-it 15's destinations and label limit (references.rs).
        crate::references::add(&mut md);
        block::heading::add(&mut md);
        block::lheading::add(&mut md);
        block::paragraph::add(&mut md);
        markdown_it::plugins::extra::tables::add(&mut md);
        md.link_formatter = Box::new(JsLinkFormatter);
        md.inline.add_rule::<LinkifyInline>();
        // `$…$` / `$$…$$` (studio 0.62, decision #105).
        md.inline.add_rule::<crate::math::MathInline>();
        // `~sub~` before the `~` pair rule: markdown-it's strikethrough
        // passes on a lone `~` (a run of two or more is its own), and the
        // pair rule here would otherwise take it as text.
        md.inline
            .add_rule::<ScriptScanner<'~'>>()
            .before::<emph::EmphPairScanner<'~', true>>();
        md.inline.add_rule::<ScriptScanner<'^'>>();
        md.add_rule::<LinkifyGateRule>()
            .after::<markdown_it::parser::block::builtin::BlockParserRule>()
            .before::<markdown_it::parser::inline::builtin::InlineParserRule>();
        md
    })
}

/// Whether `linkify.test` passed over a block's inline source (markdown-it
/// 15's core linkify rule skips the block's text when it didn't). Kept on
/// the block, which the inline pass leaves in place of its `InlineRoot`.
#[derive(Debug)]
struct LinkifyGate(bool);
impl markdown_it::parser::extset::NodeExt for LinkifyGate {}

/// Records each block's [`LinkifyGate`] while its inline source is still
/// there: after the block parser, before the inline parser takes it.
struct LinkifyGateRule;
impl markdown_it::parser::core::CoreRule for LinkifyGateRule {
    fn run(root: &mut Node, _: &MarkdownIt) {
        use markdown_it::parser::inline::InlineRoot;
        fn walk(node: &mut Node) {
            let gate = node
                .children
                .iter()
                .find_map(|c| c.cast::<InlineRoot>())
                .map(|r| linkify::test(&r.content));
            if let Some(gate) = gate {
                node.ext.insert(LinkifyGate(gate));
            }
            for child in node.children.iter_mut() {
                walk(child);
            }
        }
        walk(root);
    }
}

/// The engine's parse plus the studio's core rules that run after the
/// inline pass and before linkify (`image_size`, `task_lists`).
fn parse(src: &str) -> Node {
    let mut root = engine().parse(src);
    size_images(&mut root);
    task_lists(&mut root);
    root
}

/// Render Markdown exactly as the Worker's `renderMarkdown` does.
///
/// With `line_of` set, every top-level block gets a `data-line` attribute:
/// `line_of(n)` maps line `n` of `src` (0-based) to the line to report.
pub(crate) fn render(src: &str, line_of: Option<&dyn Fn(usize) -> usize>) -> (String, MdStats) {
    let mut root = parse(src);
    let mut stats = MdStats::default();
    linkify_core(&mut root);
    stats.videos = count_videos(&root);
    stats.math_errors = crate::math::math_errors(&root);
    rewrite_images(&mut root, &mut stats);
    rewrite_code(&mut root, src);
    rewrite_containers(&mut root);
    if let Some(line_of) = line_of {
        let starts = line_starts(src);
        for node in root.children.iter_mut() {
            if !is_block(node) {
                continue;
            }
            let Some(map) = node.srcmap else { continue };
            let (start, _) = map.get_byte_offsets();
            let line = line_of(line_index(&starts, start));
            node.attrs.push(("data-line", line.to_string()));
            stats.block_lines.push(line);
        }
    }
    (root.render(), stats)
}

/// The parsed tree before any HTML rewriting (links linkified, bare YouTube
/// links turned into [`YtFacade`]s), for `native.rs`. Rendering never uses
/// this, so it can't change the published HTML.
pub(crate) fn parse_tree(src: &str) -> Node {
    let mut root = parse(src);
    linkify_core(&mut root);
    youtube_facades(&mut root);
    root
}

/// The engine's block rules alone: block structure never depends on inline
/// parsing, so this finds the same code blocks as [`engine`] without paying
/// for emphasis and linkify.
fn block_engine() -> &'static MarkdownIt {
    static MD: OnceLock<MarkdownIt> = OnceLock::new();
    MD.get_or_init(|| {
        use markdown_it::plugins::cmark::block;
        let mut md = MarkdownIt::new();
        block::code::add(&mut md);
        block::fence::add(&mut md);
        // markdown-it 15.2's quotes (blockquote.rs).
        crate::blockquote::add(&mut md);
        block::hr::add(&mut md);
        block::list::add(&mut md);
        // markdown-it 15's destinations and label limit (references.rs).
        crate::references::add(&mut md);
        block::heading::add(&mut md);
        block::lheading::add(&mut md);
        block::paragraph::add(&mut md);
        markdown_it::plugins::extra::tables::add(&mut md);
        md
    })
}

/// The Worker's `codeLines`: for each line of `src` (split on `\n`), whether
/// Markdown renders it as code (fenced or indented, at any nesting depth).
pub(crate) fn code_lines(src: &str) -> Vec<bool> {
    let starts = line_starts(src);
    let mut flags = vec![false; starts.len()];
    block_engine().parse(src).walk(|n, _| {
        if !(n.is::<CodeFence>() || n.is::<CodeBlock>()) {
            return;
        }
        if let Some(map) = n.srcmap {
            let (start, end) = map.get_byte_offsets();
            let (a, b) = (line_index(&starts, start), line_index(&starts, end));
            flags[a..=b].iter_mut().for_each(|f| *f = true);
        }
    });
    flags
}

/// The Worker's `codeRanges` (code-ranges.ts): `[start, end)` byte offsets
/// of `text` where `![[id]]`, `[[id]]` and `[TK]` are inert. Code blocks
/// (fenced or indented, at any depth) cover whole lines, as markdown-it's
/// block parser maps them; code spans pair a run of N backticks with the
/// next run of exactly N, never across a blank line.
pub(crate) fn code_ranges(text: &str) -> Vec<(usize, usize)> {
    let starts = line_starts(text);
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for (i, code) in code_lines(text).into_iter().enumerate() {
        if !code {
            continue;
        }
        let a = starts[i];
        let b = starts.get(i + 1).copied().unwrap_or(text.len());
        match ranges.last_mut() {
            Some(last) if last.1 == a => last.1 = b,
            _ => ranges.push((a, b)),
        }
    }
    let blocks = ranges.len();
    let in_block = |pos: usize| ranges[..blocks].iter().any(|&(s, e)| pos >= s && pos < e);
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let s = i;
            while i < bytes.len() && bytes[i] == b'`' {
                i += 1;
            }
            if !in_block(s) {
                runs.push((s, i - s));
            }
        } else {
            i += 1;
        }
    }
    let mut spans = Vec::new();
    let mut i = 0;
    while i < runs.len() {
        let (open, n) = runs[i];
        for (j, &(at, len)) in runs.iter().enumerate().skip(i + 1) {
            if has_blank_line(&text[open + n..at]) {
                break;
            }
            if len == n {
                spans.push((open, at + n));
                i = j;
                break;
            }
        }
        i += 1;
    }
    ranges.extend(spans);
    ranges
}

/// `/\n[ \t]*\n/`
fn has_blank_line(s: &str) -> bool {
    let mut rest = s;
    while let Some(nl) = rest.find('\n') {
        let after = rest[nl + 1..].trim_start_matches([' ', '\t']);
        if after.starts_with('\n') {
            return true;
        }
        rest = &rest[nl + 1..];
    }
    false
}

pub(crate) fn in_ranges(ranges: &[(usize, usize)], pos: usize) -> bool {
    ranges.iter().any(|&(s, e)| pos >= s && pos < e)
}

fn is_block(node: &Node) -> bool {
    node.is::<Paragraph>()
        || node.is::<ATXHeading>()
        || node.is::<SetextHeader>()
        || node.is::<BulletList>()
        || node.is::<OrderedList>()
        || node.is::<Blockquote>()
        || node.is::<Quote>()
        || node.is::<Code>()
        || node.is::<ThematicBreak>()
        || node.is::<Table>()
        || node.is::<YtFacade>()
}

pub(crate) fn line_starts(s: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(s.match_indices('\n').map(|(i, _)| i + 1))
        .collect()
}

pub(crate) fn line_index(starts: &[usize], offset: usize) -> usize {
    match starts.binary_search(&offset) {
        Ok(i) => i,
        Err(i) => i.saturating_sub(1),
    }
}

// ---------------------------------------------------------------------------
// Link normalisation (markdown-it lib/index.mjs)

#[derive(Debug)]
struct JsLinkFormatter;

/// mdurl `parse`, then the hostname through `f` (punycode) when the
/// protocol is one markdown-it recodes.
fn parse_recoded(url: &str, f: fn(&str) -> Option<String>) -> mdurl::Url {
    let mut parsed = mdurl::parse_url(url);
    if let Some(host) = parsed.hostname.as_ref() {
        let recode = match parsed.protocol.as_deref() {
            None => true,
            Some(p) => matches!(p, "http:" | "https:" | "mailto:"),
        };
        if recode && let Some(h) = f(host) {
            parsed.hostname = Some(h);
        }
    }
    parsed
}

impl LinkFormatter for JsLinkFormatter {
    fn validate_link(&self, url: &str) -> Option<()> {
        static BAD: OnceLock<Regex> = OnceLock::new();
        static GOOD: OnceLock<Regex> = OnceLock::new();
        let bad = BAD.get_or_init(|| Regex::new(r"^(vbscript|javascript|file|data):").expect("re"));
        let good =
            GOOD.get_or_init(|| Regex::new(r"^data:image/(gif|png|jpeg|webp);").expect("re"));
        let s = js_trim(url).to_lowercase();
        if bad.is_match(&s) && !good.is_match(&s) {
            None
        } else {
            Some(())
        }
    }

    /// markdown-it 15 `normalizeLink`: each part encoded on its own, so
    /// the brackets `format` puts around an IPv6 host stay brackets
    /// (markdown-it 15.0.1, #1204).
    fn normalize_link(&self, url: &str) -> String {
        let mut parsed = parse_recoded(url, crate::punycode::to_ascii);
        let encode = |part: &mut Option<String>| {
            if let Some(p) = part.as_mut() {
                *p = mdurl::urlencode::encode(p, mdurl::urlencode::ENCODE_DEFAULT_CHARS, true)
                    .into_owned();
            }
        };
        encode(&mut parsed.auth);
        encode(&mut parsed.hostname);
        encode(&mut parsed.pathname);
        encode(&mut parsed.search);
        encode(&mut parsed.hash);
        parsed.to_string()
    }

    fn normalize_link_text(&self, url: &str) -> String {
        let formatted = parse_recoded(url, crate::punycode::to_unicode).to_string();
        mdurl::urlencode::decode(&formatted, mdurl::urlencode::DECODE_DEFAULT_CHARS.add(b'%'))
            .into_owned()
    }
}

// ---------------------------------------------------------------------------
// Linkify (markdown-it lib/rules_inline/linkify.mjs + rules_core/linkify.mjs)

/// A linkified URL (`link_open` with `markup: 'linkify'`).
#[derive(Debug)]
pub struct Linkified {
    pub url: String,
}

impl NodeValue for Linkified {
    fn render(&self, node: &Node, fmt: &mut dyn Renderer) {
        let mut attrs = node.attrs.clone();
        attrs.push(("href", self.url.clone()));
        fmt.open("a", &attrs);
        fmt.contents(&node.children);
        fmt.close("a");
    }
}

/// The scheme before the `://` at `pos` (markdown-it 14.3.3
/// `rules_inline/linkify.mjs`): scheme characters read back from `src`, at
/// most 10 and no more than the pending text holds, starting with a letter.
/// The pending text bounds the scan, not supplies it: when another rule
/// skips tokens (`^sup^` looking for its closing marker) the pending text is
/// the caller's, and a scheme the skip passed over still counts.
fn scheme_before<'s>(src: &'s str, pos: usize, pending: &str) -> Option<&'s str> {
    let is_scheme = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'+' | b'-');
    let bytes = src.as_bytes();
    // Scheme characters are ASCII, so counting them counts UTF-16 units too.
    let min = pos - 10.min(pending.encode_utf16().count()).min(pos);
    let mut start = pos;
    while start > min && is_scheme(bytes[start - 1]) {
        start -= 1;
    }
    (start != pos && bytes[start].is_ascii_alphabetic()).then(|| &src[start..pos])
}

struct LinkifyInline;

impl LinkifyInline {
    /// Returns (proto_len, url) when a `scheme://` link starts at `state.pos - proto_len`.
    fn scan(state: &InlineState) -> Option<(usize, String)> {
        if state.link_level > 0 {
            return None;
        }
        let pos = state.pos;
        let src = &state.src[..state.pos_max];
        if !src.as_bytes()[pos..].starts_with(b"://") {
            return None;
        }
        let proto = scheme_before(&state.src, pos, state.trailing_text_get())?;
        let proto_len = proto.len();
        // markdown-it 15.2: the match reads only up to this inline's end, so
        // a link inside `^…^` stops at the closing `^`.
        let m = linkify::match_at_start(&state.src[pos - proto_len..state.pos_max])?;
        let mut url = m.url;
        if url.len() <= proto_len {
            return None;
        }
        let trimmed = url.trim_end_matches('*').len();
        url.truncate(trimmed);
        Some((proto_len, url))
    }
}

impl InlineRule for LinkifyInline {
    const MARKER: char = ':';

    /// markdown-it 15.2's rule matches nothing in silent mode, so a rule
    /// looking for its closing marker (`^sup^`) doesn't skip a link: the
    /// marker after it closes the span.
    fn check(_: &mut InlineState) -> Option<usize> {
        None
    }

    fn run(state: &mut InlineState) -> Option<(Node, usize)> {
        let (proto_len, url) = Self::scan(state)?;
        let full = state.md.link_formatter.normalize_link(&url);
        state.md.link_formatter.validate_link(&full)?;
        let content = state.md.link_formatter.normalize_link_text(&url);
        let url_start = state.pos - proto_len;
        let mut text = Node::new(Text { content });
        text.srcmap = state.get_map(url_start, url_start + url.len());
        let mut node = Node::new(Linkified { url: full });
        node.children.push(text);
        state.trailing_text_pop(proto_len);
        state.pos -= proto_len;
        Some((node, url.len()))
    }
}

fn is_linkish(node: &Node) -> bool {
    node.is::<Link>() || node.is::<Autolink>() || node.is::<Linkified>()
}

/// The core linkify rule: fuzzy links, emails and anything the inline rule
/// did not take, in every text node outside links, images and code.
fn linkify_core(node: &mut Node) {
    if is_linkish(node) || node.is::<Image>() || node.is::<CodeInline>() {
        return;
    }
    // markdown-it 15 tests a block's whole inline source before its text
    // runs: `_example.com_` has no fuzzy link (`_` may not precede a host),
    // though its emphasis holds the text `example.com`.
    if node.ext.get::<LinkifyGate>().is_some_and(|g| !g.0) {
        return;
    }
    let formatter = &engine().link_formatter;
    let mut i = 0;
    while i < node.children.len() {
        let replacement = {
            let child = &node.children[i];
            match child.cast::<Text>() {
                Some(t) if linkify::test(&t.content) => {
                    let prev_special = i > 0 && node.children[i - 1].is::<TextSpecial>();
                    Some(split_links(
                        &t.content,
                        prev_special,
                        formatter.as_ref(),
                        child,
                    ))
                }
                _ => None,
            }
        };
        match replacement {
            Some(nodes) => {
                let n = nodes.len();
                node.children.splice(i..=i, nodes);
                i += n.max(1);
            }
            None => {
                linkify_core(&mut node.children[i]);
                i += 1;
            }
        }
    }
}

fn split_links(
    text: &str,
    prev_special: bool,
    fmt: &dyn LinkFormatter,
    original: &Node,
) -> Vec<Node> {
    let mut links = linkify::match_links(text);
    if prev_special && links.first().is_some_and(|l| l.index == 0) {
        links.remove(0);
    }
    let mut out = Vec::new();
    let mut last = 0;
    let push_text = |out: &mut Vec<Node>, s: &str| {
        let mut n = Node::new(Text {
            content: s.to_string(),
        });
        n.srcmap = original.srcmap;
        out.push(n);
    };
    for l in links {
        let full = fmt.normalize_link(&l.url);
        if fmt.validate_link(&full).is_none() {
            continue;
        }
        let url_text = if l.schema.is_empty() {
            let t = fmt.normalize_link_text(&format!("http://{}", l.text));
            t.strip_prefix("http://").map(str::to_string).unwrap_or(t)
        } else if l.schema == "mailto:" && !l.text.to_ascii_lowercase().starts_with("mailto:") {
            let t = fmt.normalize_link_text(&format!("mailto:{}", l.text));
            t.strip_prefix("mailto:").map(str::to_string).unwrap_or(t)
        } else {
            fmt.normalize_link_text(&l.text)
        };
        if l.index > last {
            push_text(&mut out, &text[last..l.index]);
        }
        let mut link = Node::new(Linkified { url: full });
        link.srcmap = original.srcmap;
        let mut t = Node::new(Text { content: url_text });
        t.srcmap = original.srcmap;
        link.children.push(t);
        out.push(link);
        last = l.last_index;
    }
    if last < text.len() {
        push_text(&mut out, &text[last..]);
    }
    out
}

// ---------------------------------------------------------------------------
// Embeds (the studio's embeds.ts rules, applied on screen, never baked)

/// The YouTube click-to-load facade, replacing a paragraph in the tree
/// `native.rs` reads. The HTML render leaves the paragraph as it is.
#[derive(Debug)]
pub struct YtFacade {
    pub id: String,
    pub href: String,
}

impl NodeValue for YtFacade {
    fn render(&self, node: &Node, fmt: &mut dyn Renderer) {
        fmt.cr();
        let html = youtube_facade_html(&self.id, &self.href);
        match node.attrs.iter().find(|(k, _)| *k == "data-line") {
            Some((_, line)) => {
                // Same markup, with the line attribute on the <figure>.
                let (head, rest) = html.split_at(html.find('>').expect("figure tag"));
                fmt.text_raw(head);
                fmt.text_raw(&format!(" data-line=\"{line}\""));
                fmt.text_raw(rest);
            }
            None => fmt.text_raw(&html),
        }
        fmt.cr();
    }
}

/// Link text and href when `node` is a link whose only child is its text
/// (markdown-it: `link_open`, one `text`, `link_close`).
fn bare_link(node: &Node) -> Option<(&str, String)> {
    if node.children.len() != 1 {
        return None;
    }
    let child = &node.children[0];
    if let Some(l) = node.cast::<Link>() {
        return child
            .cast::<Text>()
            .map(|t| (t.content.as_str(), l.url.clone()));
    }
    let url = if let Some(l) = node.cast::<Autolink>() {
        l.url.clone()
    } else {
        node.cast::<Linkified>()?.url.clone()
    };
    if let Some(t) = child.cast::<Text>() {
        return Some((t.content.as_str(), url));
    }
    child
        .cast::<TextSpecial>()
        .map(|t| (t.content.as_str(), url))
}

/// The video a paragraph shows on screen: its only content is one link whose
/// text is its own URL, pointing at a YouTube video (embeds.ts).
fn facade_of(para: &Node) -> Option<YtFacade> {
    if !para.is::<Paragraph>() {
        return None;
    }
    let kids: Vec<&Node> = para
        .children
        .iter()
        .filter(|k| {
            !k.cast::<Text>()
                .is_some_and(|t| js_trim(&t.content).is_empty())
        })
        .collect();
    if kids.len() != 1 {
        return None;
    }
    let (text, href) = bare_link(kids[0])?;
    if js_trim(text) != js_trim(&href) {
        return None;
    }
    let id = youtube_id(&href)?;
    Some(YtFacade { id, href })
}

fn youtube_facades(node: &mut Node) {
    for child in node.children.iter_mut() {
        if let Some(facade) = facade_of(child) {
            let srcmap = child.srcmap;
            *child = Node::new(facade);
            child.srcmap = srcmap;
        } else if !child.is::<Paragraph>() {
            youtube_facades(child);
        }
    }
}

fn count_videos(node: &Node) -> usize {
    node.children
        .iter()
        .map(|child| {
            if facade_of(child).is_some() {
                1
            } else if child.is::<Paragraph>() {
                0
            } else {
                count_videos(child)
            }
        })
        .sum()
}

// ---------------------------------------------------------------------------
// Images

/// markdown-it's image token, rendered with its default rule (and the
/// Worker's `altText`). Stock studio bakes no `referrerpolicy`.
#[derive(Debug)]
pub struct BlygImage {
    pub url: String,
    pub title: Option<String>,
}

/// The Worker's image `altText` (studio#6): `text`, `text_special` (escapes
/// and entities) and inline code count as text, breaks as `\n`, nested
/// images recurse; so the alt matches what the same text renders as outside
/// an image.
fn inline_as_text(nodes: &[Node], out: &mut String) {
    for n in nodes {
        if let Some(t) = n.cast::<Text>() {
            out.push_str(&t.content);
        } else if let Some(t) = n.cast::<TextSpecial>() {
            out.push_str(&t.content);
        } else if n.is::<Softbreak>() || n.is::<Hardbreak>() {
            out.push('\n');
        } else {
            inline_as_text(&n.children, out);
        }
    }
}

impl NodeValue for BlygImage {
    fn render(&self, node: &Node, fmt: &mut dyn Renderer) {
        let mut alt = String::new();
        inline_as_text(&node.children, &mut alt);
        // A clip (studio 0.81): a player, not an image.
        if crate::clip::is_video_url(&self.url) {
            let attr = |name: &str| {
                node.attrs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.as_str())
            };
            let player = crate::clip::clip_player(&self.url, &alt, attr("width"), attr("height"));
            fmt.text_raw(&player);
            return;
        }
        // markdown-it's own attributes first; `width`/`height` (set on the
        // image by `size_images`) follow, as `attrSet` appends them.
        let mut attrs = vec![("src", self.url.clone()), ("alt", alt)];
        if let Some(title) = &self.title {
            attrs.push(("title", title.clone()));
        }
        attrs.extend(node.attrs.iter().cloned());
        fmt.self_close("img", &attrs);
    }
}

fn rewrite_images(node: &mut Node, stats: &mut MdStats) {
    for child in node.children.iter_mut() {
        rewrite_images(child, stats);
        if let Some(img) = child.cast::<Image>() {
            let clip = crate::clip::is_video_url(&img.url);
            let value = BlygImage {
                url: img.url.clone(),
                title: img.title.clone(),
            };
            child.replace(value);
            if clip {
                stats.videos += 1;
            } else {
                stats.images += 1;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Code blocks

/// A fenced or indented code block, rendered as markdown-it's `fence` and
/// `code_block` rules do: no line break before `<pre>` (markdown-it.rs adds
/// one, which shows up after a tight list item's text), attributes on `<pre>`.
#[derive(Debug)]
pub struct Code {
    pub lang: Option<String>,
    pub content: String,
}

impl NodeValue for Code {
    fn render(&self, node: &Node, fmt: &mut dyn Renderer) {
        fmt.open("pre", &node.attrs);
        match &self.lang {
            Some(lang) => fmt.open("code", &[("class", format!("language-{lang}"))]),
            None => fmt.open("code", &[]),
        }
        fmt.text(&self.content);
        fmt.close("code");
        fmt.close("pre");
        fmt.cr();
    }
}

/// A fence left open that runs to the end of a document with no final
/// newline: markdown-it's `getLines` slices past the end there, so its last
/// line gets no `\n` (markdown-it.rs always adds one). The fence has no end
/// marker when every line it spans but the opening one is content.
fn unclosed_at_eof(node: &Node, content: &str, src: &str) -> bool {
    if src.ends_with('\n') || !content.ends_with('\n') {
        return false;
    }
    let Some(map) = node.srcmap else { return false };
    let (start, end) = map.get_byte_offsets();
    end == src.len() && content.matches('\n').count() == src[start..end].matches('\n').count()
}

fn rewrite_code(node: &mut Node, src: &str) {
    for child in node.children.iter_mut() {
        if let Some(f) = child.cast::<CodeFence>() {
            // info.split(/(\s+)/g)[0] after unescapeAll + trim
            let info = markdown_it::common::utils::unescape_all(&f.info);
            let lang = js_trim(&info)
                .split(crate::util::is_js_ws)
                .next()
                .unwrap_or("")
                .to_string();
            let mut content = f.content.clone();
            if unclosed_at_eof(child, &content, src) {
                content.pop();
            }
            let value = Code {
                lang: (!lang.is_empty()).then_some(lang),
                content,
            };
            child.replace(value);
        } else if let Some(c) = child.cast::<CodeBlock>() {
            let value = Code {
                lang: None,
                content: c.content.clone(),
            };
            child.replace(value);
        } else {
            rewrite_code(child, src);
        }
    }
}

// ---------------------------------------------------------------------------
// Containers: line breaks exactly where markdown-it's renderToken puts them.

/// A list item. markdown-it breaks the line after `<li>` when the first
/// child is a block (`<li>\n<pre>`), not when it is a tight item's text
/// or the item is empty.
#[derive(Debug)]
pub struct Item;

impl NodeValue for Item {
    fn render(&self, node: &Node, fmt: &mut dyn Renderer) {
        fmt.open("li", &node.attrs);
        if node
            .children
            .first()
            .is_some_and(|c| is_block(c) || c.is::<Code>())
        {
            fmt.cr();
        }
        fmt.contents(&node.children);
        fmt.close("li");
        fmt.cr();
    }
}

/// A blockquote; an empty one renders as `<blockquote></blockquote>`.
#[derive(Debug)]
pub struct Quote;

impl NodeValue for Quote {
    fn render(&self, node: &Node, fmt: &mut dyn Renderer) {
        fmt.cr();
        fmt.open("blockquote", &node.attrs);
        // Reference definitions render nothing (markdown-it emits no token).
        if node.children.iter().any(|c| !c.is::<Definition>()) {
            fmt.cr();
            fmt.contents(&node.children);
            fmt.cr();
        }
        fmt.close("blockquote");
        fmt.cr();
    }
}

fn rewrite_containers(node: &mut Node) {
    for child in node.children.iter_mut() {
        rewrite_containers(child);
        if child.is::<ListItem>() {
            child.replace(Item);
        } else if child.is::<Blockquote>() {
            child.replace(Quote);
        }
    }
}

// ---------------------------------------------------------------------------
// Studio 0.78 formatting: `^sup^`, `~sub~`, `==mark==`, task lists, image sizes

/// `<sup>` (markdown-it-sup): its one child is the text between the markers.
#[derive(Debug)]
pub struct Sup;

/// `<sub>` (markdown-it-sub).
#[derive(Debug)]
pub struct Sub;

/// `<mark>` (markdown-it-mark).
#[derive(Debug)]
pub struct Mark;

fn render_tag(tag: &str, node: &Node, fmt: &mut dyn Renderer) {
    fmt.open(tag, &node.attrs);
    fmt.contents(&node.children);
    fmt.close(tag);
}

impl NodeValue for Sup {
    fn render(&self, node: &Node, fmt: &mut dyn Renderer) {
        render_tag("sup", node, fmt);
    }
}

impl NodeValue for Sub {
    fn render(&self, node: &Node, fmt: &mut dyn Renderer) {
        render_tag("sub", node, fmt);
    }
}

impl NodeValue for Mark {
    fn render(&self, node: &Node, fmt: &mut dyn Renderer) {
        render_tag("mark", node, fmt);
    }
}

/// markdown-it-sup and markdown-it-sub (one rule, the marker apart): from a
/// lone marker to the next one the inline parser doesn't skip as part of a
/// token, holding no unescaped whitespace. What's between is one text node,
/// backslash escapes undone: no markup inside.
struct ScriptScanner<const MARKER: char>;

impl<const MARKER: char> InlineRule for ScriptScanner<MARKER> {
    const MARKER: char = MARKER;

    // "don't run any pairs in validation mode"
    fn check(_: &mut InlineState) -> Option<usize> {
        None
    }

    fn run(state: &mut InlineState) -> Option<(Node, usize)> {
        let start = state.pos;
        let max = state.pos_max;
        let rest = &state.src[start..max];
        if !rest.starts_with(MARKER) || (MARKER == '~' && rest[1..].starts_with('~')) {
            return None;
        }
        if start + 2 >= max {
            return None;
        }
        let md = state.md;
        state.pos = start + 1;
        let mut found = false;
        while state.pos < max {
            if state.src[state.pos..].starts_with(MARKER) {
                found = true;
                break;
            }
            md.inline.skip_token(state);
        }
        let end = state.pos;
        state.pos = start;
        if !found || end == start + 1 {
            return None;
        }
        let content = &state.src[start + 1..end];
        if has_unescaped_space(content) {
            return None;
        }
        let mut text = Node::new(Text {
            content: unescape_script(content),
        });
        text.srcmap = state.get_map(start + 1, end);
        let mut node = if MARKER == '^' {
            Node::new(Sup)
        } else {
            Node::new(Sub)
        };
        node.children.push(text);
        Some((node, end + 1 - start))
    }
}

/// `/(^|[^\\])(\\\\)*\s/`: whitespace after an even run of backslashes.
fn has_unescaped_space(s: &str) -> bool {
    let mut slashes = 0;
    for c in s.chars() {
        if crate::util::is_js_ws(c) && slashes % 2 == 0 {
            return true;
        }
        slashes = if c == '\\' { slashes + 1 } else { 0 };
    }
    false
}

/// `content.replace(/\\([ \\!"#$%&'()*+,./:;<=>?@[\]^_`{|}~-])/g, '$1')`.
fn unescape_script(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            Some(&n) if c == '\\' && (n == ' ' || n.is_ascii_punctuation()) => {
                out.push(n);
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}

/// The task-list box (`task-lists.ts`): a text glyph in a span, never an
/// `<input>`, so it survives every sanitizer and reads as a box in plain
/// text.
#[derive(Debug)]
pub struct TaskBox {
    pub done: bool,
}

impl TaskBox {
    pub fn glyph(&self) -> &'static str {
        if self.done { "☑" } else { "☐" }
    }
}

impl NodeValue for TaskBox {
    fn render(&self, _: &Node, fmt: &mut dyn Renderer) {
        fmt.text_raw(&format!(
            "<span class=\"task-box\">{}</span> ",
            self.glyph()
        ));
    }
}

/// `task-lists.ts`: a list item whose first paragraph opens with `[ ] `,
/// `[x] ` or `[X] ` gets the box in place of the marker and `class="task"`.
fn task_lists(root: &mut Node) {
    root.walk_mut(|node, _| {
        if !node.is::<ListItem>() {
            return;
        }
        // A tight item holds its first paragraph's inline nodes directly.
        let tight = match node.children.first() {
            Some(p) if p.is::<Paragraph>() => false,
            Some(t) if t.is::<Text>() => true,
            _ => return,
        };
        let inline = if tight {
            &mut node.children
        } else {
            &mut node.children[0].children
        };
        let Some(first) = inline.first_mut().and_then(|n| n.cast_mut::<Text>()) else {
            return;
        };
        let done = match first.content.get(..4) {
            Some("[ ] ") => false,
            Some("[x] " | "[X] ") => true,
            _ => return,
        };
        first.content.drain(..4);
        inline.insert(0, Node::new(TaskBox { done }));
        node.attrs.push(("class", "task".to_string()));
    });
}

/// `image-size.ts` (spec §16.10, decision #75): `{width=…}` / `{height=…}`
/// straight after an image, each a bare integer or a percentage, sets the
/// attribute and leaves the text. Anything else in the braces stays text.
fn size_images(node: &mut Node) {
    for i in 1..node.children.len() {
        let (before, after) = node.children.split_at_mut(i);
        let image = &mut before[i - 1];
        if !image.is::<Image>() {
            continue;
        }
        let Some(text) = after[0].cast_mut::<Text>() else {
            continue;
        };
        let Some(size) = image_size(&text.content) else {
            continue;
        };
        if let Some(w) = size.width {
            image.attrs.push(("width", w));
        }
        if let Some(h) = size.height {
            image.attrs.push(("height", h));
        }
        text.content.drain(..size.length);
    }
    for child in node.children.iter_mut() {
        size_images(child);
    }
}

/// What an attribute block after an image sets.
#[derive(Debug, PartialEq, Eq)]
struct ImageSize {
    /// Bytes of the block, braces included.
    length: usize,
    width: Option<String>,
    height: Option<String>,
}

/// `parseImageSize`: `/^\{\s*((?:width|height)=\d+%?(?:\s+(?:width|height)=\d+%?)*)\s*\}/`,
/// with no key twice and no `0` or `0%`.
fn image_size(text: &str) -> Option<ImageSize> {
    let mut rest = text
        .strip_prefix('{')?
        .trim_start_matches(crate::util::is_js_ws);
    let mut size = ImageSize {
        length: 0,
        width: None,
        height: None,
    };
    loop {
        let (slot, after) = if let Some(r) = rest.strip_prefix("width=") {
            (&mut size.width, r)
        } else {
            (&mut size.height, rest.strip_prefix("height=")?)
        };
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let len = digits + usize::from(after[digits..].starts_with('%'));
        let value = &after[..len];
        if slot.is_some() || value == "0" || value == "0%" {
            return None;
        }
        *slot = Some(value.to_string());
        let tail = &after[len..];
        rest = tail.trim_start_matches(crate::util::is_js_ws);
        if let Some(r) = rest.strip_prefix('}') {
            size.length = text.len() - r.len();
            return Some(size);
        }
        if rest.len() == tail.len() {
            return None; // a pair must be followed by whitespace or `}`
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_engine_code_lines(src: &str) -> Vec<bool> {
        let starts = line_starts(src);
        let mut flags = vec![false; starts.len()];
        engine().parse(src).walk(|n, _| {
            if let (true, Some(map)) = (n.is::<CodeFence>() || n.is::<CodeBlock>(), n.srcmap) {
                let (start, end) = map.get_byte_offsets();
                let (a, b) = (line_index(&starts, start), line_index(&starts, end));
                flags[a..=b].iter_mut().for_each(|f| *f = true);
            }
        });
        flags
    }

    #[test]
    fn code_lines_need_no_inline_rules() {
        for src in [
            "```\na\n```\nb",
            "> ```\n> a\n\nb\n\n    c\n    d\n\n  e",
            "- x\n\n      code\n- `y`\n  ~~~\n  z",
            "[r]: /u\n    not code\n\n    code",
            "para *em\n    lazy* continuation\n\n```\nopen to eof",
            "| a |\n|---|\n|    b |\n\n\tcode",
        ] {
            assert_eq!(code_lines(src), full_engine_code_lines(src), "{src:?}");
        }
        assert_eq!(
            code_lines("x\n\n    y\n```\nz\n```"),
            [false, false, true, true, true, true]
        );
    }
}
