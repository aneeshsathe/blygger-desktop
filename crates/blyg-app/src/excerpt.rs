//! --- excerpts as written --- A post's opening words, as the author wrote
//! them (studio 0.80, "views render posts as written"). Plain text struck
//! nothing, read 10^6^ as 106, printed a formula twice and dropped images;
//! here the opening is the post's own Markdown parsed into blyg-render's
//! native blocks, so struck, raised and lowered text, formulas (as their
//! text) and images (as a placeholder) keep their form, and the view clips
//! it by height.
//!
//! Blocks quoted from other items are left out: they are someone else's
//! words (a thread's `![[id]]` and its passage; a baked
//! `blockquote.blyg-transclusion` in a post held only as HTML, through
//! `blyg_render::strip_transclusion_quotes`). A post that is nothing but a
//! quote keeps its quote.
//!
//! Used by the [[ picker's rows, hover cards and "in response to" (and
//! anything else that shows an opening): [`blocks`] decides what shows,
//! [`view`] draws it.

use blyg_core::Kind;
use blyg_render::{Block, Span};
use gpui_kit::*;

use crate::theme::Palette;
use crate::type_scale::{UiText as _, len};

/// The visible characters an opening keeps before it stops taking blocks
/// (the view clips by height as well).
pub const MAX_CHARS: usize = 600;
/// The most blocks an opening keeps.
pub const MAX_BLOCKS: usize = 8;

/// The Markdown parsed for an opening: a long post's tail never shows.
const MD_BUDGET: usize = 4000;

/// A post's opening as blocks: its own words, quotes left out unless it is
/// only a quote, formulas as their text, at most about [`MAX_CHARS`].
/// `md` wins; a post held only as HTML gives its paragraphs.
pub fn blocks(md: &str, html: &str, kind: Kind) -> Vec<Block> {
    let mut all = if md.trim().is_empty() {
        html_blocks(html)
    } else {
        let rk = match kind {
            Kind::Thread => blyg_render::Kind::Thread,
            Kind::Fragment => blyg_render::Kind::Fragment,
        };
        blyg_render::native_blocks(&md_opening(md), rk)
    };
    crate::app::reading::stream::formulas_as_text(&mut all);
    let own: Vec<Block> = all
        .iter()
        .filter(|b| !matches!(b, Block::Transclusion { .. }))
        .filter(|b| !b.plain().trim().is_empty() || matches!(b, Block::Image { .. }))
        .cloned()
        .collect();
    let out = if own.is_empty() {
        // Nothing but a quote: it keeps its quote.
        all.into_iter().filter_map(quote_kept).collect()
    } else {
        own
    };
    clip(out)
}

/// `blocks` after the title a surface shows above them: a first block that
/// reads as the title is dropped.
pub fn after_title(mut b: Vec<Block>, title: &str) -> Vec<Block> {
    let first = b.first().map(|f| f.plain());
    if !title.trim().is_empty() && first.is_some_and(|f| blyg_core::reads_as_title(&f, title)) {
        b.remove(0);
    }
    b
}

/// Whole paragraphs of `md` up to [`MD_BUDGET`] bytes (at least the first).
fn md_opening(md: &str) -> String {
    if md.len() <= MD_BUDGET {
        return md.to_string();
    }
    let mut out = String::new();
    for para in md.split("\n\n") {
        if !out.is_empty() && out.len() + para.len() > MD_BUDGET {
            break;
        }
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(para);
    }
    blyg_core::text::clip(&out, MD_BUDGET).into_owned()
}

/// A post held only as HTML: its paragraphs, the baked quotes left out;
/// a post that is only a quote, the quote's paragraphs as a quote.
fn html_blocks(html: &str) -> Vec<Block> {
    let para = |t: String| {
        Block::Para(vec![Span {
            text: t,
            ..Default::default()
        }])
    };
    let own =
        crate::app::reading::stream::html_paragraphs(&blyg_render::strip_transclusion_quotes(html));
    if own.iter().any(|t| !t.trim().is_empty()) {
        return own.into_iter().map(para).collect();
    }
    let quoted: Vec<Block> = crate::app::reading::stream::html_paragraphs(html)
        .into_iter()
        .filter(|t| !t.trim().is_empty())
        .map(para)
        .collect();
    if quoted.is_empty() {
        Vec::new()
    } else {
        vec![Block::Quote(quoted)]
    }
}

/// A quote-only post's quote, kept as a quote: the passage of a partial
/// quote; a whole quote says what it is.
fn quote_kept(b: Block) -> Option<Block> {
    let para = |t: String| {
        Block::Para(vec![Span {
            text: t,
            ..Default::default()
        }])
    };
    match b {
        Block::Transclusion { excerpt, .. } => Some(Block::Quote(match excerpt {
            Some(e) => e
                .split('\n')
                .filter(|l| !l.trim().is_empty())
                .map(|l| para(l.to_string()))
                .collect(),
            None => vec![para("a quoted post".into())],
        })),
        b if b.plain().trim().is_empty() => None,
        b => Some(b),
    }
}

/// Blocks while their text fits under [`MAX_CHARS`] (at least the first),
/// at most [`MAX_BLOCKS`].
fn clip(b: Vec<Block>) -> Vec<Block> {
    let mut seen = 0usize;
    let mut out = Vec::new();
    for block in b {
        let n = block.plain().chars().count();
        if !out.is_empty() && seen + n > MAX_CHARS {
            break;
        }
        seen += n;
        out.push(block);
        if seen >= MAX_CHARS || out.len() >= MAX_BLOCKS {
            break;
        }
    }
    out
}

// ------------------------------------------------------------ the view

/// How an opening is drawn.
#[derive(Clone)]
pub struct Look {
    pub p: Palette,
    /// The text size, px.
    pub size: f32,
    /// The most lines it may take before it's clipped.
    pub lines: f32,
    /// The text colour (the palette's ink or muted).
    pub ink: Hsla,
    /// Words to mark (a search's), with how.
    pub marks: Option<(String, HighlightStyle)>,
}

/// The opening, clipped to `look.lines` lines of its text size.
pub fn view(b: &[Block], look: &Look) -> Div {
    let line_h = look.size * 1.4;
    div()
        .max_h(len(line_h * look.lines))
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(look.size * 0.3))
        .ui_text_pt(look.size)
        .line_height(len(line_h))
        .text_color(look.ink)
        .children(b.iter().map(|b| block(b, look)))
}

fn block(b: &Block, look: &Look) -> AnyElement {
    let p = look.p;
    match b {
        Block::Para(s) => div().child(styled(s, look)).into_any_element(),
        Block::Heading(_, s) => div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(styled(s, look))
            .into_any_element(),
        Block::Quote(inner) => div()
            .pl(px(8.))
            .border_l_2()
            .border_color(p.quote_rule)
            .text_color(p.muted)
            .flex()
            .flex_col()
            .children(inner.iter().map(|b| block(b, look)))
            .into_any_element(),
        Block::List { ordered, items } => div()
            .flex()
            .flex_col()
            .children(items.iter().enumerate().map(|(i, item)| {
                let marker = match ordered {
                    Some(start) => format!("{}.", *start as usize + i),
                    None => "•".into(),
                };
                div()
                    .flex()
                    .gap(px(6.))
                    .child(div().flex_none().text_color(p.muted).child(marker))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .children(item.iter().map(|b| block(b, look))),
                    )
            }))
            .into_any_element(),
        Block::Code(code) => div()
            .font_family("Menlo")
            .ui_text_pt(look.size * 0.92)
            .child(code.lines().next().unwrap_or("").to_string())
            .into_any_element(),
        Block::Rule => div().h(px(1.)).bg(p.line).into_any_element(),
        Block::Image { alt, .. } => {
            let alt = alt.trim();
            placeholder(
                p,
                if alt.is_empty() {
                    "▣ image".to_string()
                } else {
                    format!("▣ image · {alt}")
                },
            )
        }
        Block::Embed { url } => placeholder(
            p,
            format!("▶ video · {}", crate::app::reading::vm::host(url)),
        ),
        Block::Table => placeholder(p, "▦ table".into()),
        Block::Transclusion { .. } => div().into_any_element(),
    }
}

fn placeholder(p: Palette, label: String) -> AnyElement {
    div()
        .text_color(p.muted)
        .italic()
        .child(label)
        .into_any_element()
}

/// A run of spans as styled text: struck, emphasis, strong, code, mark,
/// and raised or lowered letters as GPUI can show them (x², H₂O).
pub fn styled(spans: &[Span], look: &Look) -> StyledText {
    let (text, hl) = runs(spans, look);
    StyledText::new(text).with_highlights(hl)
}

/// [`styled`]'s text and the style over each run (sorted, not
/// overlapping), for a caller that draws them itself or a test.
pub fn runs(
    spans: &[Span],
    look: &Look,
) -> (String, Vec<(std::ops::Range<usize>, HighlightStyle)>) {
    let p = look.p;
    let mut text = String::new();
    let mut hl: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    for s in spans {
        let start = text.len();
        if s.sup || s.sub {
            text.push_str(&blyg_render::scripted(&s.text, s.sup).unwrap_or_else(|| s.text.clone()));
        } else if let Some(label) = s.label.as_deref().filter(|_| s.item.is_some()) {
            text.push_str(label);
        } else {
            text.push_str(&s.text);
        }
        let r = start..text.len();
        if r.is_empty() {
            continue;
        }
        let mut st = HighlightStyle::default();
        let mut on = false;
        if s.em {
            st.font_style = Some(FontStyle::Italic);
            on = true;
        }
        if s.strong {
            st.font_weight = Some(FontWeight::BOLD);
            on = true;
        }
        if s.code {
            st.background_color = Some(p.sel);
            on = true;
        }
        if s.mark {
            st.background_color = Some(p.amber.opacity(0.3));
            on = true;
        }
        if s.strike {
            st.strikethrough = Some(StrikethroughStyle {
                thickness: px(1.),
                color: Some(look.ink),
            });
            on = true;
        }
        if s.link.is_some() || s.item.is_some() {
            st.color = Some(p.accent_text());
            on = true;
        }
        if on {
            hl.push((r, st));
        }
    }
    if let Some((q, mark)) = &look.marks
        && !q.trim().is_empty()
    {
        let found = crate::vm::highlight_ranges(&text, q);
        hl = crate::app::reading::stream::overlay_highlights(hl, &found, *mark);
    }
    (text, hl)
}

/// A look with the given text size, line budget and colour, no marks.
pub fn look(p: Palette, size: f32, lines: f32, ink: Hsla) -> Look {
    Look {
        p,
        size,
        lines,
        ink,
        marks: None,
    }
}

/// Convenience for surfaces that may have nothing to show.
pub fn view_if(b: &[Block], look: &Look) -> Option<Div> {
    (!b.is_empty()).then(|| view(b, look))
}
