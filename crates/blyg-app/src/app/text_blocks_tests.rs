//! --- format row --- The block buttons' text transforms (studio 0.80's
//! blockquote button, studio's code-block button): studio's own examples
//! (`test-ui/format-shortcuts.test.ts`), then laws.
//!
//! # The laws
//!
//! 1. **The fence model is markdown-it's.** For every text of fences,
//!    quotes, list items and prose, and every caret, [`in_fence`] says yes
//!    exactly when markdown-it (blyg-render's parser, the Worker's) reads
//!    the caret's line as part of a fenced code block in the text before
//!    the caret, completed by a blank line: studio's `inFence`.
//! 2. **Refused exactly in a code block.** The blockquote button answers no
//!    edit exactly when the caret is in a fence.
//! 3. **One step, undone exactly.** Both buttons make one replacement on
//!    character boundaries and select inside the new text; putting the
//!    replaced text back gives the text as it was.
//! 4. **Quoting twice gives the text back**, but for the blank lines that
//!    keep the quote a block: quote lines that aren't all quoted, press
//!    again on what it selected, and the text is as it was, with a blank
//!    line added above where the line above had words, and below where the
//!    line below had words. (Whitespace-only lines become `>`, then empty:
//!    the texts here have none inside the quoted lines.)
//! 5. **A quote never attaches to what's around it.** After a press that
//!    quotes, the line above the first `>` line and the line below the last
//!    are blank or the text's edge: a `![[id]]` line above never gets `>`
//!    lines under it (a partial quote of that item), and the next paragraph
//!    never runs into the quote.
//! 6. **The code block holds the selection as code.** Outside a fence, the
//!    selection (less one trailing line break) is written back unchanged
//!    between fences, and markdown-it reads every one of its lines as code;
//!    nothing outside the selection changes but the blank lines added.
//!
//! Each law runs on fixed seeds and one fresh seed per run; a failure
//! prints the seed to add to [`FIXED_SEEDS`]. Mutants show each law can
//! fail.

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

use crate::app::format::blocks::{
    QUOTE_IN_CODE, blockquote_edit, code_block_edit, fence_model, in_fence,
};
use crate::app::format::text::FormatEdit;

// ------------------------------------------------------------ examples

/// `«` `»` mark the selection, `|` the caret; `∅` no edit. Studio's
/// `apply` in `format-shortcuts.test.ts`.
fn apply(marked: &str, f: fn(&str, usize, usize) -> Option<FormatEdit>) -> String {
    let (from, to) = match marked.find('|') {
        Some(c) => (c, c),
        None => {
            let a = marked.find('«').expect("a selection");
            // `»`'s offset in the text without `«` (two bytes).
            (a, marked.find('»').expect("its end") - '«'.len_utf8())
        }
    };
    let text: String = marked.chars().filter(|c| !"|«»".contains(*c)).collect();
    let Some(e) = f(&text, from, to) else {
        return "∅".into();
    };
    let out = e.apply(&text);
    if e.start == e.end {
        format!("{}|{}", &out[..e.start], &out[e.start..])
    } else {
        format!(
            "{}«{}»{}",
            &out[..e.start],
            &out[e.start..e.end],
            &out[e.end..]
        )
    }
}

fn code(t: &str, a: usize, b: usize) -> Option<FormatEdit> {
    Some(code_block_edit(t, a, b))
}

#[test]
fn the_code_block_button_writes_what_studios_does() {
    for (before, after) in [
        ("|", "```\n|\n```"),
        ("text|", "text\n\n```\n|\n```"),
        ("text\n|", "text\n\n```\n|\n```"),
        ("text\n\n|\n\nmore", "text\n\n```\n|\n```\n\nmore"),
        (
            "«let a = 1;\nlet b = 2;»",
            "```\n«let a = 1;\nlet b = 2;»\n```",
        ),
        (
            "before\n«code\n»after",
            "before\n\n```\n«code»\n```\n\nafter",
        ),
        // A fence in the selection stays literal: the block's is longer.
        ("«```\nx\n```»", "````\n«```\nx\n```»\n````"),
        ("«a ````` b»", "``````\n«a ````` b»\n``````"),
    ] {
        assert_eq!(apply(before, code), after, "{before:?}");
    }
}

#[test]
fn the_quote_button_writes_what_studios_does() {
    for (before, after) in [
        ("|", "> |"),
        ("one «two» three", "«> one two three»"),
        ("a\n«b\nc»\nd", "a\n\n«> b\n> c»\n\nd"),
        ("a\n\n«b»\n\nd", "a\n\n«> b»\n\nd"),
        ("«p1\n\np2»", "«> p1\n>\n> p2»"),
        ("«> a\n> b»", "«a\nb»"),
        ("«> p1\n>\n> p2»", "«p1\n\np2»"),
        ("«> quoted\nplain»", "«> > quoted\n> plain»"),
        ("```\n|x\n```", "∅"),
        // A selection ending at a line's start leaves that line out.
        ("«a\n»b", "«> a»\n\nb"),
        // Up to three spaces before `>` still quote; the indent is kept.
        ("«   > a»", "«   a»"),
        // An empty line in prose: the marker, the caret after it.
        ("a\n|\nb", "a\n\n> |\n\nb"),
    ] {
        assert_eq!(apply(before, blockquote_edit), after, "{before:?}");
    }
}

#[test]
fn a_quote_never_attaches_to_a_transclusion_above_it() {
    let t = "![[0123456789abcdefghjkmnpqrs]]\n«my own words»\nnext line";
    let out: String = apply(t, blockquote_edit)
        .chars()
        .filter(|c| !"|«»".contains(*c))
        .collect();
    assert_eq!(
        out,
        "![[0123456789abcdefghjkmnpqrs]]\n\n> my own words\n\nnext line"
    );
    let html =
        blyg_render::render_markdown(&out.split('\n').skip(2).collect::<Vec<_>>().join("\n"));
    assert_eq!(
        html,
        "<blockquote>\n<p>my own words</p>\n</blockquote>\n<p>next line</p>\n"
    );
}

/// markdown-it agrees: a `>` line ends a list item, so the fence after it
/// is the top level's (seed 0x18f0f0b329a07a18's smallest case).
#[test]
fn a_quote_line_ends_the_list_item_above_it() {
    for (t, at) in [
        ("- item\n>\n  ```\nx", 16),
        ("- ```\n- item\n>\n  ```\n```js", 22),
    ] {
        assert!(markdown_it_in_fence(t, at), "{t:?} at {at}");
        assert!(in_fence(t, at), "{t:?} at {at}");
    }
}

/// A `>` indented to the item's content column doesn't end it (pandoc and
/// markdown-it agree), with words after it or none.
#[test]
fn a_quote_indented_into_a_list_item_stays_in_it() {
    // A `>` indented to the item's content is a quote inside the item: the
    // item goes on, the fence after it is the item's, and `x` ends both.
    for t in [
        "- item\n  >\n  ```\nx",
        "- item\n   >\n  ```\nx",
        "- item\n  > q\n  ```\nx",
        "- item\n\n  > q\n  ```\nx",
    ] {
        assert!(!markdown_it_in_fence(t, t.len()), "{t:?}");
        assert!(!in_fence(t, t.len()), "{t:?}");
    }
}

/// An unindented line continues a list item only while a paragraph is open
/// in it (lazily): after the item's fence closes it ends the item, and an
/// indented fence after it is the top level's (a random seed's case).
#[test]
fn a_line_continues_an_item_lazily_only_after_a_paragraph() {
    let t = "1. ```\n   ```\ntext\n   ```\n>";
    assert!(markdown_it_in_fence(t, t.len()), "{t:?}");
    assert!(in_fence(t, t.len()), "{t:?}");
    // After the item's paragraph, the same line is its lazy continuation.
    let t = "1. item\ntext\n   ```\n>";
    assert!(!markdown_it_in_fence(t, t.len()), "{t:?}");
    assert!(!in_fence(t, t.len()), "{t:?}");
}

/// A fence opened in a quote inside a list item (the `>` indented to the
/// item's content) is code until the quote or the item ends, as
/// markdown-it reads it (an expert review's case).
#[test]
fn a_fence_in_a_quote_in_a_list_item_is_code() {
    for (t, fenced) in [
        ("- item\n  text\n  > ```", true),
        ("- item\n  > ```", true),
        ("- item\n  > ~~~\n  > code", true),
        ("- item\n  > ```\n  >", true),
        ("- item\n\n  > ```\n  > code", true),
        ("1. item\n   > ```\n   > code", true),
        ("- item\n  > ```\n  > code\n  > ```", true),
        ("- item\n  > ```\n  > code\n  > ```\n  > after", false),
        ("- item\n  > ```\n  code", false),
        ("- item\n  > ```\nx", false),
        ("- item\n  > ```\n> code", false),
    ] {
        assert_eq!(
            markdown_it_in_fence(t, t.len()),
            fenced,
            "markdown-it: {t:?}"
        );
        assert_eq!(in_fence(t, t.len()), fenced, "{t:?}");
    }
}

#[test]
fn the_quote_is_refused_in_code_blocks_and_says_why() {
    assert_eq!(QUOTE_IN_CODE, "A quote cannot go inside a code block.");
    for t in [
        "```\ncode|",
        "~~~\n|",
        "```|",
        "```\ncode\n```|",
        "> ```\n> in a quote|",
        "- item\n\n  ```\n  in a list|",
        "````\n```\nstill code|",
        // An empty line under a list item's fence is still the item's.
        "- ```\n  code\n|",
        // A `>` line ends the list item above it, so the indented fence
        // after it is a top-level one, and `|` is inside it.
        "- item\n>\n  ```\nx|",
        "- ```\n- item\n>\n  ```\n`|``js",
    ] {
        assert_eq!(apply(t, blockquote_edit), "∅", "{t:?}");
    }
    for t in [
        "|```\ncode\n```",
        "```\ncode\n```\n|after",
        "```\ncode\n```\n\n|",
        "``` `x`\n|y",
        "    ```\n|indented code isn't a fence",
        "> ```\n> code\nleft| the quote",
        "- ```\n  code\nleft| the list",
        "- item\n  >\n  ```\nleft| the list",
        "- item\n  > q\n  ```\nleft| the list",
    ] {
        assert_ne!(apply(t, blockquote_edit), "∅", "{t:?}");
    }
}

// ------------------------------------------------------------ the harness

/// Seeds every run replays. Add a failing run's seed here.
const FIXED_SEEDS: &[u64] = &[1, 2, 3, 0x0080_0000, 0x18f0_f0b3_29a0_7a18];

fn fresh_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(7)
}

fn runner(seed: u64) -> TestRunner {
    let mut bytes = [0u8; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    TestRunner::new_with_rng(
        Config {
            cases: 400,
            failure_persistence: None,
            ..Config::default()
        },
        TestRng::from_seed(RngAlgorithm::ChaCha, &bytes),
    )
}

fn check<S: Strategy>(
    seed: u64,
    strategy: S,
    law: impl Fn(S::Value) -> Result<(), String>,
) -> Result<(), String>
where
    S::Value: std::fmt::Debug + Clone,
{
    runner(seed)
        .run(&strategy, |v| law(v).map_err(TestCaseError::fail))
        .map_err(|e| format!("{e}"))
}

fn holds<S: Strategy + Clone>(name: &str, strategy: S, law: impl Fn(S::Value) -> Result<(), String>)
where
    S::Value: std::fmt::Debug + Clone,
{
    let fresh = fresh_seed();
    for &seed in FIXED_SEEDS.iter().chain([fresh].iter()) {
        if let Err(e) = check(seed, strategy.clone(), &law) {
            panic!(
                "law “{name}” broke with seed {seed:#x}: {e}\nreplay: add {seed:#x} to FIXED_SEEDS in crates/blyg-app/src/app/text_blocks_tests.rs"
            );
        }
    }
}

/// Lines joined into a text, and a selection on character boundaries.
fn lines_and_selection(
    lines: &'static [&'static str],
) -> impl Strategy<Value = (String, usize, usize)> + Clone {
    (
        proptest::collection::vec(proptest::sample::select(lines), 0..9),
        any::<prop::sample::Index>(),
        any::<prop::sample::Index>(),
    )
        .prop_map(|(ls, a, b)| {
            let t = ls.join("\n");
            let cuts: Vec<usize> = t.char_indices().map(|(i, _)| i).chain([t.len()]).collect();
            let (a, b) = (*a.get(&cuts), *b.get(&cuts));
            (t, a.min(b), a.max(b))
        })
}

/// Fences inside and outside quotes and list items, and prose: no tabs,
/// no code spans, no line indented four or more past its container.
const FENCE_LINES: &[&str] = &[
    "```", "````", "~~~", "```js", "text", "", "> ```", "> text", ">", "> > ```", "- ```",
    "- item", "  ```", "  text", "1. ```", "   ```", "  >", "  > text", "  > ```", "  > ~~~",
];

/// List items with quotes inside them, some holding a fence, among
/// top-level fences and prose: a smaller alphabet than [`FENCE_LINES`], so
/// `- item` then `  > ```` ` turns up on every seed.
const ITEM_QUOTE_LINES: &[&str] = &[
    "- item",
    "1. item",
    "  > ```",
    "  > ~~~",
    "  > text",
    "  >",
    "  text",
    "   > ```",
    "  > > ```",
    "text",
    "",
    "> ```",
    "```",
];

/// Prose with quotes, a transclusion, fences, list items and wide
/// characters: what the buttons meet.
const PROSE_LINES: &[&str] = &[
    "a",
    "two words",
    "",
    "> q",
    ">",
    "   > deep",
    "> > nested",
    "![[0123456789abcdefghjkmnpqrs]]",
    "```",
    "~~~",
    "- item",
    "é ü",
    "🐟",
    "    indented",
    "x ``` y",
];

/// The prose without its indented code: markdown-it's code ranges (the
/// judge of laws 1 and 2) count an indented block as code, and the studio's
/// `inFence` doesn't, as it isn't a fence. The examples above cover it.
const PROSE_NO_INDENTED: &[&str] = &[
    "a",
    "two words",
    "",
    "> q",
    ">",
    "   > deep",
    "> > nested",
    "![[0123456789abcdefghjkmnpqrs]]",
    "```",
    "~~~",
    "- item",
    "é ü",
    "🐟",
    "x ``` y",
];

// ------------------------------------------------------------ the laws

/// markdown-it's answer: the caret's line in a fenced code block of the
/// text before the caret, completed by a blank line.
fn markdown_it_in_fence(text: &str, at: usize) -> bool {
    let prefix = &text[..at];
    let src = format!("{prefix}\n\n");
    let line = prefix.matches('\n').count();
    let line_start = prefix.rfind('\n').map_or(0, |i| i + 1);
    debug_assert_eq!(src[..line_start].matches('\n').count(), line);
    // Blocks start at a line's start; a code span (`x ``` y`) doesn't.
    blyg_render::code_ranges(&src)
        .iter()
        .filter(|&&(s, _)| s == 0 || src.as_bytes()[s - 1] == b'\n')
        .any(|&(s, e)| line_start >= s && line_start < e)
}

fn law_fence_model(
    model: fn(&str, usize) -> bool,
    (text, at, _): (String, usize, usize),
) -> Result<(), String> {
    let (got, want) = (model(&text, at), markdown_it_in_fence(&text, at));
    (got == want).then_some(()).ok_or_else(|| {
        format!(
            "{:?}|{:?}: in a fence {got}, markdown-it {want}",
            &text[..at],
            &text[at..]
        )
    })
}

fn law_refused(
    f: fn(&str, usize, usize) -> Option<FormatEdit>,
    (text, from, to): (String, usize, usize),
) -> Result<(), String> {
    let refused = f(&text, from, to).is_none();
    let fenced = markdown_it_in_fence(&text, from);
    (refused == fenced)
        .then_some(())
        .ok_or_else(|| format!("{text:?} {from}..{to}: refused {refused}, in a fence {fenced}"))
}

fn law_one_step(
    f: fn(&str, usize, usize) -> Option<FormatEdit>,
    (text, from, to): (String, usize, usize),
) -> Result<(), String> {
    let Some(e) = f(&text, from, to) else {
        return Ok(());
    };
    if !(e.from <= e.to
        && e.to <= text.len()
        && text.is_char_boundary(e.from)
        && text.is_char_boundary(e.to))
    {
        return Err(format!("not one replacement inside {text:?}: {e:?}"));
    }
    let out = e.apply(&text);
    if !(e.start <= e.end
        && e.end <= out.len()
        && out.is_char_boundary(e.start)
        && out.is_char_boundary(e.end))
    {
        return Err(format!("selection outside {out:?}: {e:?}"));
    }
    let back = format!(
        "{}{}{}",
        &out[..e.from],
        &text[e.from..e.to],
        &out[e.from + e.insert.len()..]
    );
    (back == text)
        .then_some(())
        .ok_or_else(|| format!("undo of {e:?} on {text:?} gave {back:?}"))
}

fn is_quoted(line: &str) -> bool {
    let t = line.trim_start_matches(' ');
    line.len() - t.len() <= 3 && t.starts_with('>')
}

/// The lines a selection touches, studio's way: a selection that ends just
/// after a line break leaves the next line out.
fn touched(text: &str, from: usize, to: usize) -> (usize, usize) {
    let start = text[..from].rfind('\n').map_or(0, |i| i + 1);
    let stop = if to > from && text[..to].ends_with('\n') {
        to - 1
    } else {
        to
    };
    let end = text[stop..].find('\n').map_or(text.len(), |i| stop + i);
    (start, end)
}

fn law_twice(
    f: fn(&str, usize, usize) -> Option<FormatEdit>,
    (text, from, to): (String, usize, usize),
) -> Result<(), String> {
    let (start, end) = touched(&text, from, to);
    let lines: Vec<&str> = text[start..end].split('\n').collect();
    let unquoting = lines.iter().any(|l| !l.trim().is_empty())
        && lines.iter().all(|l| l.trim().is_empty() || is_quoted(l));
    let spaces_only = lines.iter().any(|l| !l.is_empty() && l.trim().is_empty());
    if unquoting || spaces_only {
        return Ok(());
    }
    let Some(once) = f(&text, from, to) else {
        return Ok(());
    };
    let quoted = once.apply(&text);
    let twice = f(&quoted, once.start, once.end)
        .ok_or_else(|| format!("{quoted:?}: the second press was refused"))?;
    let got = twice.apply(&quoted);
    // Above: the line before `start`; below: the line after `end`.
    let above = text[..start.saturating_sub(1)]
        .rsplit('\n')
        .next()
        .filter(|_| start > 0)
        .unwrap_or("");
    let below = text
        .get(end + 1..)
        .and_then(|r| r.split('\n').next())
        .unwrap_or("");
    let lead = if above.trim().is_empty() { "" } else { "\n" };
    let tail = if below.trim().is_empty() { "" } else { "\n" };
    let want = format!(
        "{}{lead}{}{tail}{}",
        &text[..start],
        &text[start..end],
        &text[end..]
    );
    (got == want)
        .then_some(())
        .ok_or_else(|| format!("{text:?} {from}..{to}: twice gave {got:?}, want {want:?}"))
}

fn law_apart(
    f: fn(&str, usize, usize) -> Option<FormatEdit>,
    (text, from, to): (String, usize, usize),
) -> Result<(), String> {
    let (start, end) = touched(&text, from, to);
    let lines: Vec<&str> = text[start..end].split('\n').collect();
    let unquoting = lines.iter().any(|l| !l.trim().is_empty())
        && lines.iter().all(|l| l.trim().is_empty() || is_quoted(l));
    if unquoting {
        return Ok(());
    }
    let Some(e) = f(&text, from, to) else {
        return Ok(());
    };
    let out = e.apply(&text);
    // The quote's lines: from the first line the edit wrote to its last.
    let first = e.from + (e.insert.len() - e.insert.trim_start_matches('\n').len());
    let last_end = e.from + e.insert.trim_end_matches('\n').len();
    let quote = &out[first..last_end];
    if !quote.split('\n').all(|l| l.starts_with('>')) {
        return Err(format!(
            "{text:?} {from}..{to}: {quote:?} isn't all quote lines"
        ));
    }
    let above = out[..first]
        .strip_suffix('\n')
        .map(|b| b.rsplit('\n').next().unwrap_or(""));
    let below = out[last_end..]
        .strip_prefix('\n')
        .map(|a| a.split('\n').next().unwrap_or(""));
    for (side, line) in [("above", above), ("below", below)] {
        if line.is_some_and(|l| !l.trim().is_empty()) {
            return Err(format!(
                "{text:?} {from}..{to}: the line {side} the quote has words: {out:?}"
            ));
        }
    }
    Ok(())
}

fn law_code_holds_the_selection(
    f: fn(&str, usize, usize) -> Option<FormatEdit>,
    (text, from, to): (String, usize, usize),
) -> Result<(), String> {
    if markdown_it_in_fence(&text, from) || markdown_it_in_fence(&text, to) {
        return Ok(());
    }
    let e = f(&text, from, to).ok_or("no code block")?;
    let out = e.apply(&text);
    let picked = &text[from..to];
    let body = picked.strip_suffix('\n').unwrap_or(picked);
    if &out[e.start..e.end] != body {
        return Err(format!(
            "{text:?} {from}..{to}: selected {:?}, not {body:?}",
            &out[e.start..e.end]
        ));
    }
    // Outside: only blank lines added.
    if !(out[..e.from] == text[..from] && out[e.from + e.insert.len()..] == text[to..]) {
        return Err(format!("{text:?} {from}..{to}: changed outside: {out:?}"));
    }
    let ranges = blyg_render::code_ranges(&out);
    let mut at = e.start;
    for line in body.split('\n') {
        if !ranges.iter().any(|&(s, x)| at >= s && at < x) {
            return Err(format!("{out:?}: the line {line:?} at {at} isn't code"));
        }
        at += line.len() + 1;
    }
    Ok(())
}

#[test]
fn law_the_fence_model_is_markdown_its() {
    holds("fence model", lines_and_selection(FENCE_LINES), |c| {
        law_fence_model(in_fence, c)
    });
    holds(
        "fence model (quotes in items)",
        lines_and_selection(ITEM_QUOTE_LINES),
        |c| law_fence_model(in_fence, c),
    );
    holds(
        "fence model (prose)",
        lines_and_selection(PROSE_NO_INDENTED),
        |c| law_fence_model(in_fence, c),
    );
}

#[test]
fn law_the_quote_is_refused_exactly_in_a_fence() {
    holds(
        "quote refused",
        lines_and_selection(PROSE_NO_INDENTED),
        |c| law_refused(blockquote_edit, c),
    );
    holds(
        "quote refused (fences)",
        lines_and_selection(FENCE_LINES),
        |c| law_refused(blockquote_edit, c),
    );
}

#[test]
fn law_each_block_button_is_one_step() {
    holds("quote one step", lines_and_selection(PROSE_LINES), |c| {
        law_one_step(blockquote_edit, c)
    });
    holds("code one step", lines_and_selection(PROSE_LINES), |c| {
        law_one_step(code, c)
    });
}

#[test]
fn law_quoting_twice_gives_the_text_back_but_the_padding() {
    holds("quote twice", lines_and_selection(PROSE_LINES), |c| {
        law_twice(blockquote_edit, c)
    });
}

#[test]
fn law_a_quote_is_its_own_block() {
    holds("quote apart", lines_and_selection(PROSE_LINES), |c| {
        law_apart(blockquote_edit, c)
    });
}

#[test]
fn law_the_code_block_holds_the_selection_as_code() {
    holds("code block", lines_and_selection(PROSE_LINES), |c| {
        law_code_holds_the_selection(code, c)
    });
}

// ------------------------------------------------------------ the mutants

/// A fence model that knows only top-level backtick fences.
fn top_level_only(text: &str, at: usize) -> bool {
    let mut open: Option<usize> = None;
    let prefix = &text[..at];
    let mut last = false;
    for line in prefix.split('\n') {
        last = false;
        let run = line.bytes().take_while(|b| *b == b'`').count();
        match open {
            None if run >= 3 => open = Some(run),
            Some(r) if run >= r && line[run..].trim().is_empty() => {
                open = None;
                last = true;
            }
            _ => {}
        }
    }
    open.is_some() || last
}

/// The fence model as it was before it saw a fence in a quote inside a
/// list item (`- item` then `` > ``` ``).
fn in_fence_without_quotes_in_items(text: &str, at: usize) -> bool {
    fence_model(text, at, false)
}

/// A quote that never pads and never unquotes.
fn bare_quote(text: &str, from: usize, to: usize) -> Option<FormatEdit> {
    let (start, end) = touched(text, from, to);
    let insert = text[start..end]
        .split('\n')
        .map(|l| format!("> {l}"))
        .collect::<Vec<_>>()
        .join("\n");
    let n = insert.len();
    Some(FormatEdit {
        from: start,
        to: end,
        insert,
        start,
        end: start + n,
    })
}

/// A code block with a fixed three-backtick fence and no padding.
fn plain_fence(text: &str, from: usize, to: usize) -> Option<FormatEdit> {
    let body = text[from..to]
        .strip_suffix('\n')
        .unwrap_or(&text[from..to])
        .to_string();
    let n = body.len();
    Some(FormatEdit {
        from,
        to,
        insert: format!("```\n{body}\n```"),
        start: from + 4,
        end: from + 4 + n,
    })
}

fn breaks(
    strategy: impl Strategy<Value = (String, usize, usize)> + Clone,
    law: impl Fn((String, usize, usize)) -> Result<(), String>,
) -> bool {
    FIXED_SEEDS
        .iter()
        .any(|&s| check(s, strategy.clone(), &law).is_err())
}

#[test]
fn the_laws_catch_their_mutants() {
    assert!(
        breaks(lines_and_selection(FENCE_LINES), |c| law_fence_model(
            top_level_only,
            c
        )),
        "the fence law can't tell a top-level-only model"
    );
    assert!(
        breaks(lines_and_selection(ITEM_QUOTE_LINES), |c| law_fence_model(
            in_fence_without_quotes_in_items,
            c
        )),
        "the fence law can't tell a model blind to a fence in a quote in a list item"
    );
    assert!(
        breaks(lines_and_selection(PROSE_NO_INDENTED), |c| law_refused(
            bare_quote, c
        )),
        "the refusal law can't tell a quote that quotes code"
    );
    assert!(
        breaks(lines_and_selection(PROSE_LINES), |c| law_apart(
            bare_quote, c
        )),
        "the block law can't tell a quote with no blank lines"
    );
    assert!(
        breaks(lines_and_selection(PROSE_LINES), |c| law_twice(
            bare_quote, c
        )),
        "the twice law can't tell a quote that never unquotes"
    );
    assert!(
        breaks(lines_and_selection(PROSE_LINES), |c| {
            law_code_holds_the_selection(plain_fence, c)
        }),
        "the code law can't tell a fence that a selected fence closes"
    );
}
