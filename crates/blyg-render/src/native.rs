//! Markdown → a small block model for native (non-HTML) rendering: the
//! reading stream draws posts with GPUI text, no WebView per post.
//!
//! The same markdown-it engine as the HTML renderer parses the text, so the
//! structure agrees with what a blyg publishes: paragraphs, headings, block
//! quotes, lists, code, rules, and inline emphasis, code and links. What
//! can't be drawn as text becomes a placeholder block: an image, a YouTube
//! embed, a table. In a thread, a `![[id]]` line (outside code) is a
//! [`Block::Transclusion`] for the caller to fill from what it holds, and an
//! inline `[[id]]` link (outside code) is a [`Span`] with `item` set, for
//! the caller to label. TK scopes are shown as their output (what the
//! published page shows). Studio 0.78's `^sup^`, `~sub~` and `==mark==` are
//! span styles, a task item's box is its own span ([`Span::task`],
//! [`split_task`]) and a sized image keeps its `width`/`height`.
//!
//! This never feeds the HTML renderer, so it can't change published output.

use markdown_it::Node;
use markdown_it::parser::inline::{Text, TextSpecial};
use markdown_it::plugins::cmark::block::blockquote::Blockquote;
use markdown_it::plugins::cmark::block::code::CodeBlock;
use markdown_it::plugins::cmark::block::fence::CodeFence;
use markdown_it::plugins::cmark::block::heading::ATXHeading;
use markdown_it::plugins::cmark::block::hr::ThematicBreak;
use markdown_it::plugins::cmark::block::lheading::SetextHeader;
use markdown_it::plugins::cmark::block::list::{BulletList, OrderedList};
use markdown_it::plugins::cmark::block::paragraph::Paragraph;
use markdown_it::plugins::cmark::block::reference::Definition;
use markdown_it::plugins::cmark::inline::autolink::Autolink;
use markdown_it::plugins::cmark::inline::backticks::CodeInline;
use markdown_it::plugins::cmark::inline::emphasis::{Em, Strong};
use markdown_it::plugins::cmark::inline::image::Image;
use markdown_it::plugins::cmark::inline::link::Link;
use markdown_it::plugins::cmark::inline::newline::{Hardbreak, Softbreak};
use markdown_it::plugins::extra::strikethrough::Strikethrough;
use markdown_it::plugins::extra::tables::Table;

use crate::Kind;
use crate::links::NativeLink;
use crate::markdown::{Linkified, Mark, Sub, Sup, TaskBox, YtFacade};

/// A run of inline text with one style.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub em: bool,
    pub strong: bool,
    pub code: bool,
    pub strike: bool,
    /// `^sup^`, `~sub~`, `==mark==` (studio 0.78).
    pub sup: bool,
    pub sub: bool,
    pub mark: bool,
    /// A task item's box, `☐ ` or `☑ ` as the published page shows it:
    /// `Some(done)`. Always the first span of the item's first paragraph.
    pub task: Option<bool>,
    /// The link target, when this run is (inside) a link.
    pub link: Option<String>,
    /// An `[[id]]` internal link: the target's id. `text` is the author's
    /// label when the link has one (`[[id | text]]`, [`Span::label`]), else
    /// a neutral label ([`LINK_LABEL`]) for the caller to replace with the
    /// target's excerpt when it holds the target.
    pub item: Option<String>,
    /// The author's label of an `[[id | text]]` link (decision #70), which
    /// the published anchor shows instead of the target's text. A caller
    /// that labels links itself keeps this one when it is set.
    pub label: Option<String>,
}

/// The text of an `[[id]]` span before the caller labels it.
pub const LINK_LABEL: &str = "linked post";

/// One block of a post.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Para(Vec<Span>),
    /// Level 1–6.
    Heading(u8, Vec<Span>),
    Quote(Vec<Block>),
    List {
        /// `Some(start)` for a numbered list.
        ordered: Option<u32>,
        items: Vec<Vec<Block>>,
    },
    Code(String),
    Rule,
    /// An image, shown as a compact placeholder. `width`/`height` are the
    /// author's size (`{width=33%}`, spec §16.10): bare pixels or a
    /// percentage, as written.
    Image {
        alt: String,
        src: String,
        width: Option<String>,
        height: Option<String>,
    },
    /// A YouTube link on its own line (the published page's facade).
    Embed {
        url: String,
    },
    /// A table, shown as a placeholder.
    Table,
    /// `![[id]]` on its own line in a thread. `excerpt` is the passage of a
    /// partial quote (the `>` run attached with no blank line, spec §16.4),
    /// as plain text with paragraphs split by `\n`.
    Transclusion {
        id: String,
        excerpt: Option<String>,
    },
}

impl Block {
    /// The block's plain text (spans joined), for line estimates and tests.
    pub fn plain(&self) -> String {
        fn spans(s: &[Span]) -> String {
            s.iter().map(|s| s.text.as_str()).collect()
        }
        match self {
            Block::Para(s) | Block::Heading(_, s) => spans(s),
            Block::Quote(b) => b.iter().map(Block::plain).collect::<Vec<_>>().join("\n"),
            Block::List { items, .. } => items
                .iter()
                .map(|i| i.iter().map(Block::plain).collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join("\n"),
            Block::Code(c) => c.clone(),
            Block::Rule | Block::Table | Block::Embed { .. } => String::new(),
            Block::Image { alt, .. } => alt.clone(),
            Block::Transclusion { id, .. } => format!("![[{id}]]"),
        }
    }
}

/// Parse `md` into blocks. `kind` decides whether `![[id]]` lines are quotes
/// (threads) or literal text (fragments), as publishing does.
pub fn native_blocks(md: &str, kind: Kind) -> Vec<Block> {
    let (text, ids) = crate::links::tokenize(&tk_output(md));
    let out = blocks_of(&text, kind);
    if ids.is_empty() {
        out
    } else {
        out.into_iter().map(|b| untoken_block(b, &ids)).collect()
    }
}

/// Turn link tokens back into `[[id]]` spans (or, where only plain text
/// fits, the label).
fn untoken_block(b: Block, ids: &[NativeLink]) -> Block {
    let spans = |v: Vec<Span>| merge(v.into_iter().flat_map(|s| untoken_span(s, ids)).collect());
    let text = |t: String| {
        crate::links::split_tokens(&t, ids)
            .into_iter()
            .map(|p| p.unwrap_or_else(|l| l.label.as_deref().unwrap_or(LINK_LABEL)))
            .collect::<String>()
    };
    match b {
        Block::Para(s) => Block::Para(spans(s)),
        Block::Heading(l, s) => Block::Heading(l, spans(s)),
        Block::Quote(bs) => Block::Quote(bs.into_iter().map(|b| untoken_block(b, ids)).collect()),
        Block::List { ordered, items } => Block::List {
            ordered,
            items: items
                .into_iter()
                .map(|i| i.into_iter().map(|b| untoken_block(b, ids)).collect())
                .collect(),
        },
        Block::Image {
            alt,
            src,
            width,
            height,
        } => Block::Image {
            alt: text(alt),
            src: text(src),
            width,
            height,
        },
        Block::Code(c) => Block::Code(text(c)),
        Block::Embed { url } => Block::Embed { url: text(url) },
        b @ (Block::Rule | Block::Table | Block::Transclusion { .. }) => b,
    }
}

fn untoken_span(s: Span, ids: &[NativeLink]) -> Vec<Span> {
    if !s.text.contains(crate::links::NATIVE_SENTINEL) {
        return vec![s];
    }
    crate::links::split_tokens(&s.text, ids)
        .into_iter()
        .map(|p| match p {
            Ok(t) => Span {
                text: t.to_string(),
                ..s.clone()
            },
            Err(link) => Span {
                text: link.label.as_deref().unwrap_or(LINK_LABEL).to_string(),
                item: Some(link.id.clone()),
                label: link.label.clone(),
                ..s.clone()
            },
        })
        .collect()
}

fn blocks_of(text: &str, kind: Kind) -> Vec<Block> {
    let mut out = Vec::new();
    if kind == Kind::Thread && text.contains("![[") {
        let lines: Vec<&str> = text.split('\n').collect();
        let code = crate::markdown::code_lines(text);
        let mut prose: Vec<&str> = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i];
            let directive = (!code.get(i).copied().unwrap_or(false))
                .then(|| directive_id(line))
                .flatten();
            i += 1;
            match directive {
                Some(id) => {
                    parse_into(&prose.join("\n"), &mut out);
                    prose.clear();
                    // The attached quote is part of the directive, not the
                    // author's own blockquote.
                    let mut run = Vec::new();
                    while let Some(q) = lines.get(i).filter(|l| l.trim_start().starts_with('>')) {
                        let q = q.trim_start()[1..].to_string();
                        run.push(q.strip_prefix([' ', '\t']).map(str::to_string).unwrap_or(q));
                        i += 1;
                    }
                    let excerpt = (!run.is_empty())
                        .then(|| crate::selection_from_quote(&run.join("\n")))
                        .filter(|e| !e.is_empty());
                    out.push(Block::Transclusion { id, excerpt });
                }
                None => prose.push(line),
            }
        }
        parse_into(&prose.join("\n"), &mut out);
    } else {
        parse_into(text, &mut out);
    }
    out
}

/// The id of a `![[id]]` or `![[id | note]]` line. Looser than the
/// publishing grammar (any case, any letters): this only decides where a
/// quote box goes on screen.
fn directive_id(line: &str) -> Option<String> {
    crate::grammar::directive_line(line, crate::grammar::Ids::Loose).map(|b| line[b.id].to_string())
}

/// `[TK]instruction[=]output[/TK]` → `output` (an ungenerated scope shows
/// nothing), the Worker's linear scan: no nesting, and an unterminated
/// scope ends the scan.
fn tk_output(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let mut rest = md;
    while let Some(open) = rest.find("[TK]") {
        let after = &rest[open + 4..];
        let Some(close) = after.find("[/TK]") else {
            break;
        };
        out.push_str(&rest[..open]);
        let body = &after[..close];
        if let Some(eq) = body.find("[=]") {
            out.push_str(&body[eq + 3..]);
        }
        rest = &after[close + 5..];
    }
    out.push_str(rest);
    out
}

fn parse_into(src: &str, out: &mut Vec<Block>) {
    if src.trim().is_empty() {
        return;
    }
    let root = crate::markdown::parse_tree(src);
    blocks(&root.children, out);
}

fn blocks(nodes: &[Node], out: &mut Vec<Block>) {
    for n in nodes {
        if n.is::<Paragraph>() {
            para(&n.children, out);
        } else if let Some(h) = n.cast::<ATXHeading>() {
            out.push(Block::Heading(h.level, inline(&n.children)));
        } else if let Some(h) = n.cast::<SetextHeader>() {
            out.push(Block::Heading(h.level, inline(&n.children)));
        } else if n.is::<Blockquote>() {
            let mut inner = Vec::new();
            blocks(&n.children, &mut inner);
            out.push(Block::Quote(inner));
        } else if n.is::<BulletList>() || n.is::<OrderedList>() {
            let ordered = n.cast::<OrderedList>().map(|o| o.start);
            let items = n
                .children
                .iter()
                .map(|li| item_blocks(&li.children))
                .collect();
            out.push(Block::List { ordered, items });
        } else if let Some(c) = n.cast::<CodeFence>() {
            out.push(Block::Code(c.content.trim_end_matches('\n').to_string()));
        } else if let Some(c) = n.cast::<CodeBlock>() {
            out.push(Block::Code(c.content.trim_end_matches('\n').to_string()));
        } else if n.is::<ThematicBreak>() {
            out.push(Block::Rule);
        } else if let Some(y) = n.cast::<YtFacade>() {
            out.push(Block::Embed {
                url: y.href.clone(),
            });
        } else if n.is::<Table>() {
            out.push(Block::Table);
        } else if !n.children.is_empty() {
            // Anything else with content (a tight list item's inline, a
            // reference definition's leftovers): keep its blocks or text.
            let before = out.len();
            blocks(&n.children, out);
            if out.len() == before {
                let spans = inline(&n.children);
                if spans.iter().any(|s| !s.text.trim().is_empty()) {
                    out.push(Block::Para(spans));
                }
            }
        } else if let Some(t) = n.cast::<Text>() {
            // Tight list items hold their inline text directly.
            if !t.content.trim().is_empty() {
                out.push(Block::Para(vec![Span {
                    text: t.content.clone(),
                    ..Default::default()
                }]));
            }
        }
    }
}

/// A list item's blocks. A tight item holds its paragraphs' inline nodes
/// directly (markdown-it hides tight paragraphs): each run of them is one
/// paragraph, as on the published page.
fn item_blocks(nodes: &[Node]) -> Vec<Block> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, n) in nodes.iter().enumerate() {
        if is_block(n) {
            para(&nodes[start..i], &mut out);
            blocks(std::slice::from_ref(n), &mut out);
            start = i + 1;
        }
    }
    para(&nodes[start..], &mut out);
    out
}

fn is_block(n: &Node) -> bool {
    n.is::<Paragraph>()
        || n.is::<ATXHeading>()
        || n.is::<SetextHeader>()
        || n.is::<Blockquote>()
        || n.is::<BulletList>()
        || n.is::<OrderedList>()
        || n.is::<CodeFence>()
        || n.is::<CodeBlock>()
        || n.is::<ThematicBreak>()
        || n.is::<YtFacade>()
        || n.is::<Table>()
        || n.is::<Definition>()
}

/// A paragraph: images standing alone become their own placeholder blocks,
/// so a photo between two lines of text doesn't render as a word.
fn para(children: &[Node], out: &mut Vec<Block>) {
    let mut run: Vec<&Node> = Vec::new();
    let flush = |run: &mut Vec<&Node>, out: &mut Vec<Block>| {
        let mut spans = Vec::new();
        for k in run.iter() {
            walk_inline(k, &Span::default(), &mut spans);
        }
        let spans = merge(trim_spans(spans));
        if spans.iter().any(|s| !s.text.trim().is_empty()) {
            out.push(Block::Para(spans));
        }
        run.clear();
    };
    for k in children {
        if let Some(img) = k.cast::<Image>() {
            flush(&mut run, out);
            let attr = |name: &str| {
                k.attrs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, v)| v.clone())
            };
            out.push(Block::Image {
                alt: inline_text(&k.children),
                src: img.url.clone(),
                width: attr("width"),
                height: attr("height"),
            });
        } else {
            run.push(k);
        }
    }
    flush(&mut run, out);
}

fn inline(nodes: &[Node]) -> Vec<Span> {
    let mut spans = Vec::new();
    for n in nodes {
        walk_inline(n, &Span::default(), &mut spans);
    }
    merge(trim_spans(spans))
}

fn inline_text(nodes: &[Node]) -> String {
    inline(nodes).into_iter().map(|s| s.text).collect()
}

fn walk_inline(n: &Node, style: &Span, out: &mut Vec<Span>) {
    let push = |out: &mut Vec<Span>, text: &str| {
        out.push(Span {
            text: text.to_string(),
            ..style.clone()
        });
    };
    if let Some(t) = n.cast::<Text>() {
        push(out, &t.content);
        return;
    }
    if let Some(t) = n.cast::<TextSpecial>() {
        push(out, &t.content);
        return;
    }
    if n.is::<Softbreak>() {
        push(out, " ");
        return;
    }
    if n.is::<Hardbreak>() {
        push(out, "\n");
        return;
    }
    if let Some(m) = n.cast::<crate::math::MathFormula>() {
        // A formula shows as its TeX, in code (the GPUI stream draws no MathML).
        out.push(Span {
            text: crate::math::written(&m.tex, m.display),
            code: true,
            ..style.clone()
        });
        return;
    }
    if let Some(b) = n.cast::<TaskBox>() {
        out.push(Span {
            text: format!("{} ", b.glyph()),
            task: Some(b.done),
            ..style.clone()
        });
        return;
    }
    if n.is::<Image>() {
        // Inside a link or a heading: a word-sized placeholder.
        let alt = inline_text(&n.children);
        let label = if alt.trim().is_empty() {
            "[image]".to_string()
        } else {
            format!("[image: {}]", alt.trim())
        };
        push(out, &label);
        return;
    }
    let mut s = style.clone();
    if n.is::<Em>() {
        s.em = true;
    } else if n.is::<Strong>() {
        s.strong = true;
    } else if n.is::<Strikethrough>() {
        s.strike = true;
    } else if n.is::<Sup>() {
        s.sup = true;
    } else if n.is::<Sub>() {
        s.sub = true;
    } else if n.is::<Mark>() {
        s.mark = true;
    } else if n.is::<CodeInline>() {
        s.code = true;
    } else if let Some(l) = n.cast::<Link>() {
        s.link = Some(l.url.clone());
    } else if let Some(l) = n.cast::<Autolink>() {
        s.link = Some(l.url.clone());
    } else if let Some(l) = n.cast::<Linkified>() {
        s.link = Some(l.url.clone());
    }
    for k in &n.children {
        walk_inline(k, &s, out);
    }
}

/// Drop leading/trailing whitespace of the whole run.
fn trim_spans(mut spans: Vec<Span>) -> Vec<Span> {
    while let Some(f) = spans.first_mut() {
        let t = f.text.trim_start().to_string();
        if t.is_empty() {
            spans.remove(0);
        } else {
            f.text = t;
            break;
        }
    }
    while let Some(l) = spans.last_mut() {
        let t = l.text.trim_end().to_string();
        if t.is_empty() {
            spans.pop();
        } else {
            l.text = t;
            break;
        }
    }
    spans
}

/// Join neighbouring runs of the same style.
fn merge(spans: Vec<Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::with_capacity(spans.len());
    for s in spans {
        match out.last_mut() {
            Some(l)
                if l.em == s.em
                    && l.strong == s.strong
                    && l.code == s.code
                    && l.strike == s.strike
                    && (l.sup, l.sub, l.mark) == (s.sup, s.sub, s.mark)
                    && l.link == s.link
                    && l.item.is_none()
                    && s.item.is_none()
                    && l.task.is_none()
                    && s.task.is_none() =>
            {
                l.text.push_str(&s.text)
            }
            _ => out.push(s),
        }
    }
    out
}

/// A task item ([`Span::task`]): whether it's done, and its blocks without
/// the box, for a list that hangs the box where the bullet goes (the
/// published page's `li.task`). `None` for any other item.
pub fn split_task(item: &[Block]) -> Option<(bool, Vec<Block>)> {
    let Some(Block::Para(spans)) = item.first() else {
        return None;
    };
    let done = spans.first()?.task?;
    let mut rest = item.to_vec();
    let rest_spans: Vec<Span> = spans[1..].to_vec();
    if rest_spans.iter().all(|s| s.text.trim().is_empty()) {
        rest.remove(0);
    } else {
        rest[0] = Block::Para(rest_spans);
    }
    Some((done, rest))
}

/// `text` in Unicode superscript (`sup`) or subscript letters, when every
/// character has one: the GPUI stream can't raise or lower a run, so `x^2^`
/// reads `x²` and `H~2~O` reads `H₂O`. `None` when any character has no
/// such form (the caller shows the text as written).
pub fn scripted(text: &str, sup: bool) -> Option<String> {
    const SUP: &[(char, char)] = &[
        ('0', '⁰'),
        ('1', '¹'),
        ('2', '²'),
        ('3', '³'),
        ('4', '⁴'),
        ('5', '⁵'),
        ('6', '⁶'),
        ('7', '⁷'),
        ('8', '⁸'),
        ('9', '⁹'),
        ('+', '⁺'),
        ('-', '⁻'),
        ('−', '⁻'),
        ('=', '⁼'),
        ('(', '⁽'),
        (')', '⁾'),
        ('a', 'ᵃ'),
        ('b', 'ᵇ'),
        ('c', 'ᶜ'),
        ('d', 'ᵈ'),
        ('e', 'ᵉ'),
        ('f', 'ᶠ'),
        ('g', 'ᵍ'),
        ('h', 'ʰ'),
        ('i', 'ⁱ'),
        ('j', 'ʲ'),
        ('k', 'ᵏ'),
        ('l', 'ˡ'),
        ('m', 'ᵐ'),
        ('n', 'ⁿ'),
        ('o', 'ᵒ'),
        ('p', 'ᵖ'),
        ('r', 'ʳ'),
        ('s', 'ˢ'),
        ('t', 'ᵗ'),
        ('u', 'ᵘ'),
        ('v', 'ᵛ'),
        ('w', 'ʷ'),
        ('x', 'ˣ'),
        ('y', 'ʸ'),
        ('z', 'ᶻ'),
    ];
    const SUB: &[(char, char)] = &[
        ('0', '₀'),
        ('1', '₁'),
        ('2', '₂'),
        ('3', '₃'),
        ('4', '₄'),
        ('5', '₅'),
        ('6', '₆'),
        ('7', '₇'),
        ('8', '₈'),
        ('9', '₉'),
        ('+', '₊'),
        ('-', '₋'),
        ('−', '₋'),
        ('=', '₌'),
        ('(', '₍'),
        (')', '₎'),
        ('a', 'ₐ'),
        ('e', 'ₑ'),
        ('h', 'ₕ'),
        ('i', 'ᵢ'),
        ('j', 'ⱼ'),
        ('k', 'ₖ'),
        ('l', 'ₗ'),
        ('m', 'ₘ'),
        ('n', 'ₙ'),
        ('o', 'ₒ'),
        ('p', 'ₚ'),
        ('r', 'ᵣ'),
        ('s', 'ₛ'),
        ('t', 'ₜ'),
        ('u', 'ᵤ'),
        ('v', 'ᵥ'),
        ('x', 'ₓ'),
    ];
    let table = if sup { SUP } else { SUB };
    if text.is_empty() {
        return None;
    }
    text.chars()
        .map(|c| table.iter().find(|(from, _)| *from == c).map(|(_, to)| *to))
        .collect()
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod native_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(s: &str) -> Span {
        Span {
            text: s.into(),
            ..Default::default()
        }
    }

    #[test]
    fn paragraphs_emphasis_links_and_code() {
        let b = native_blocks(
            "Hello *soft* **loud** `x` [there](https://a.example/)\nnext line",
            Kind::Fragment,
        );
        assert_eq!(b.len(), 1);
        let Block::Para(s) = &b[0] else { panic!() };
        assert_eq!(s[0], plain("Hello "));
        assert!(s[1].em && s[1].text == "soft");
        assert!(s[3].strong && s[3].text == "loud");
        assert!(s[5].code && s[5].text == "x");
        let link = s.iter().find(|s| s.link.is_some()).unwrap();
        assert_eq!(link.text, "there");
        assert_eq!(link.link.as_deref(), Some("https://a.example/"));
        assert!(b[0].plain().ends_with("there next line"));
    }

    #[test]
    fn bare_urls_are_links() {
        let b = native_blocks("see https://a.example/x for more", Kind::Fragment);
        let Block::Para(s) = &b[0] else { panic!() };
        assert!(
            s.iter()
                .any(|s| s.link.as_deref() == Some("https://a.example/x"))
        );
    }

    #[test]
    fn structure() {
        let md = "# Title\n\nPara.\n\n> quoted\n> more\n\n- one\n- two\n\n3. three\n4. four\n\n```\ncode\n```\n\n---\n\n![A heron](media/h.png)\n\nhttps://www.youtube.com/watch?v=dQw4w9WgXcQ\n\n| a | b |\n|---|---|\n| 1 | 2 |";
        let b = native_blocks(md, Kind::Thread);
        assert!(matches!(&b[0], Block::Heading(1, s) if s[0].text == "Title"));
        assert_eq!(b[1].plain(), "Para.");
        assert!(matches!(&b[2], Block::Quote(q) if q[0].plain() == "quoted more"));
        assert!(
            matches!(&b[3], Block::List { ordered: None, items } if items.len() == 2 && items[1][0].plain() == "two")
        );
        assert!(matches!(
            &b[4],
            Block::List {
                ordered: Some(3),
                ..
            }
        ));
        assert_eq!(b[5], Block::Code("code".into()));
        assert_eq!(b[6], Block::Rule);
        assert_eq!(
            b[7],
            Block::Image {
                alt: "A heron".into(),
                src: "media/h.png".into(),
                width: None,
                height: None,
            }
        );
        assert!(matches!(&b[8], Block::Embed { url } if url.contains("youtube")));
        assert_eq!(b[9], Block::Table);
    }

    #[test]
    fn transclusions_only_in_threads_and_never_in_code() {
        let id = "01k2ada0tides0000000000001";
        let md = format!("Before\n![[{id}]]\nAfter\n\n```\n![[{id}]]\n```");
        let t = native_blocks(&md, Kind::Thread);
        assert_eq!(t[0].plain(), "Before");
        assert_eq!(
            t[1],
            Block::Transclusion {
                id: id.into(),
                excerpt: None
            }
        );
        assert_eq!(t[2].plain(), "After");
        assert!(matches!(&t[3], Block::Code(c) if c.contains("![[")));
        let f = native_blocks(&md, Kind::Fragment);
        assert!(!f.iter().any(|b| matches!(b, Block::Transclusion { .. })));
    }

    #[test]
    fn an_attached_quote_is_the_excerpt_and_a_blank_line_detaches() {
        let id = "01k2ada0tides0000000000001";
        let md = format!("![[{id}]]\n> One *line*\n>\n> two\nMine");
        let t = native_blocks(&md, Kind::Thread);
        assert_eq!(
            t[0],
            Block::Transclusion {
                id: id.into(),
                excerpt: Some("One line\ntwo".into())
            }
        );
        assert_eq!(t[1].plain(), "Mine");
        assert_eq!(t.len(), 2);

        let md = format!("![[{id}]]\n\n> my own quote");
        let t = native_blocks(&md, Kind::Thread);
        assert!(matches!(&t[0], Block::Transclusion { excerpt: None, .. }));
        assert!(matches!(&t[1], Block::Quote(_)));

        // An empty run is consumed, and shows the whole post.
        let t = native_blocks(&format!("![[{id}]]\n> \nAfter"), Kind::Thread);
        assert!(matches!(&t[0], Block::Transclusion { excerpt: None, .. }));
        assert_eq!(t[1].plain(), "After");
    }

    #[test]
    fn tk_scopes_show_their_output() {
        let b = native_blocks("A [TK]say hi[=]friendly hello[/TK] to all", Kind::Fragment);
        assert_eq!(b[0].plain(), "A friendly hello to all");
    }

    #[test]
    fn inline_images_are_words() {
        let b = native_blocks("text ![a pic](x.png) more", Kind::Fragment);
        assert_eq!(b.len(), 3);
        assert_eq!(b[0].plain(), "text");
        assert!(matches!(&b[1], Block::Image { alt, .. } if alt == "a pic"));
        let b = native_blocks("[![logo](x.png)](https://a.example/)", Kind::Fragment);
        assert_eq!(b[0].plain(), "[image: logo]");
    }

    #[test]
    fn empty_is_empty() {
        assert!(native_blocks("", Kind::Thread).is_empty());
        assert!(native_blocks("\n\n  \n", Kind::Fragment).is_empty());
    }

    #[test]
    fn internal_links_are_item_spans() {
        let id = "01j9zq3k4m5n6p7q8r9s0t1v2w";
        let md = format!("See [[{id}]] and *[[{id}]]*, not `[[{id}]]` or ![[{id}]].");
        let b = native_blocks(&md, Kind::Fragment);
        let Block::Para(s) = &b[0] else {
            panic!("{b:?}")
        };
        let items: Vec<_> = s.iter().filter(|s| s.item.is_some()).collect();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].text, LINK_LABEL);
        assert!(items[1].em);
        assert_eq!(items[0].item.as_deref(), Some(id));
        let plain = b[0].plain();
        assert!(plain.contains(&format!("`[[{id}]]`")) || plain.contains(&format!("[[{id}]]")));
        assert!(plain.contains(&format!("![[{id}]]")));
        assert!(!plain.contains('\u{4}'));
        // Part of an autolink's URL: not a link of its own.
        let b = native_blocks(&format!("<https://x.test/[[{id}]]>"), Kind::Fragment);
        let Block::Para(s) = &b[0] else {
            panic!("{b:?}")
        };
        assert!(s.iter().all(|s| s.item.is_none()), "{s:?}");
    }

    #[test]
    fn labelled_links_and_quotes() {
        let id = "01j9zq3k4m5n6p7q8r9s0t1v2w";
        let md = format!("See [[{id} | my name for it]] and [[{id} |  ]].\n\n![[{id} | a note]]");
        let b = native_blocks(&md, Kind::Thread);
        let Block::Para(s) = &b[0] else {
            panic!("{b:?}")
        };
        let items: Vec<_> = s.iter().filter(|s| s.item.is_some()).collect();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].text, "my name for it");
        assert_eq!(items[0].label.as_deref(), Some("my name for it"));
        assert_eq!(items[1].text, LINK_LABEL);
        assert_eq!(items[1].label, None);
        // The directive's label is the author's note: the quote ignores it.
        assert_eq!(
            b[1],
            Block::Transclusion {
                id: id.to_string(),
                excerpt: None
            }
        );
    }
}
