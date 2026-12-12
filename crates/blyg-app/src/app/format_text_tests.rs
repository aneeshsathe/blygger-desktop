//! --- format row --- The formatting row's text transforms (studio 0.78's
//! *Aa* row): studio's own examples, then laws judged by a model.
//!
//! # The laws
//!
//! Each is a "for every" sentence over generated texts and selections. The
//! expected answers come from [`model`], written from studio's description
//! of each button (`CHANGELOG.md` 0.78.0, the tooltips in `more-tools.tsx`)
//! with plain string building, never by calling the transforms.
//!
//! 1. **One step, undone exactly.** For every text, selection and action,
//!    the edit is one replacement inside the text, on character boundaries,
//!    with its selection inside the new text; replacing it back gives the
//!    text and the selection as they were.
//! 2. **Wrapping.** For every plain word selected (no markers around it),
//!    a mark, bold or italic writes exactly marker + word + marker around
//!    it, and the same word stays selected.
//! 3. **Toggling twice is the identity** where studio's button is a toggle
//!    (bold, italic, strike, superscript, subscript, highlight): from a
//!    plain selection, or from nothing selected, two presses give back the
//!    text and the selection.
//! 4. **Nothing outside the selection changes.** For every text and
//!    selection: an inline mark touches at most its own markers' width
//!    either side of the selection; link, nothing outside it; the task
//!    button, nothing outside the lines it touches; the table, nothing
//!    outside it but the blank lines that make it a block.
//! 5. **The table keeps every cell.** For every grid of cells pasted as
//!    tab-separated lines, the table has one row per line and one column
//!    per widest line, every cell's text (trimmed, `|` escaped) where it
//!    was, and empty cells only as padding.
//! 6. **The image size touches only the suffix.** For every image with the
//!    caret on it, the text after the edit is the text before with only the
//!    size block right after the image replaced by the size's block (none
//!    for full width).
//!
//! Each law runs on fixed seeds and one fresh seed per run. A failure
//! prints the seed; add it to [`FIXED_SEEDS`] to replay it. Two mutants,
//! one that never changes anything and one that always wraps, are shown
//! failing a law each, so a law that passes is one that can fail.

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

use crate::app::format::text::{
    FormatEdit, ImageSize, Mark, TABLE_SKELETON, image_size_edit, link_edit, mark_edit, table_edit,
    task_edit,
};
use crate::app::format::{Emphasis, emphasis};

// ------------------------------------------------------------ examples

fn run(e: Option<FormatEdit>, text: &str) -> String {
    let e = e.expect("an edit");
    let out = e.apply(text);
    format!(
        "{}«{}»{}",
        &out[..e.start],
        &out[e.start..e.end],
        &out[e.end..]
    )
}

/// `test-ui/format-extras.test.ts`: the marks, as studio's tests write them.
#[test]
fn marks_wrap_unwrap_and_refuse_as_studio_does() {
    assert_eq!(
        run(mark_edit("a word b", 2, 6, Mark::Strike), "a word b"),
        "a ~~«word»~~ b"
    );
    let t = "a ~~word~~ b";
    assert_eq!(run(mark_edit(t, 4, 8, Mark::Strike), t), "a «word» b");
    assert_eq!(run(mark_edit(t, 2, 10, Mark::Strike), t), "a «word» b");
    assert_eq!(
        run(mark_edit("x2", 1, 2, Mark::Superscript), "x2"),
        "x^«2»^"
    );
    assert_eq!(
        run(mark_edit("H2O", 1, 2, Mark::Subscript), "H2O"),
        "H~«2»~O"
    );
    assert_eq!(
        run(mark_edit("a b", 2, 2, Mark::Highlight), "a b"),
        "a ==«»==b"
    );
    assert_eq!(mark_edit("a b c", 0, 3, Mark::Superscript), None);
    assert_eq!(
        Mark::Superscript.refused(),
        Some("Superscript cannot hold spaces. Select a word or number.")
    );
    assert_eq!(mark_edit("a\nb", 0, 3, Mark::Subscript), None);
    // A subscript's `~` beside a strike's `~~` is the strike's.
    let t = "a ~~word~~ b";
    assert_eq!(
        run(mark_edit(t, 4, 8, Mark::Subscript), t),
        "a ~~~«word»~~~ b"
    );
}

#[test]
fn links_as_studio_writes_them() {
    assert_eq!(
        run(Some(link_edit("go here", 3, 7)), "go here"),
        "go [here](«»)"
    );
    assert_eq!(run(Some(link_edit("ab", 1, 1)), "ab"), "a[«»]()b");
    let t = "see https://blyg.example.com/x";
    assert_eq!(
        run(Some(link_edit(t, 4, t.len())), t),
        "see [«»](https://blyg.example.com/x)"
    );
}

#[test]
fn tasks_add_tick_and_clear() {
    let t = "buy milk";
    assert_eq!(run(Some(task_edit(t, 4, 4)), t), "- [ ] buy milk«»");
    let t = "- [ ] buy milk";
    assert_eq!(run(Some(task_edit(t, 10, 10)), t), "- [x] buy milk«»");
    let t = "- [x] buy milk";
    assert_eq!(run(Some(task_edit(t, 10, 10)), t), "- buy milk«»");
    let t = "a\nb\n\n- c";
    assert_eq!(
        run(Some(task_edit(t, 0, t.len())), t),
        "- [ ] a\n- [ ] b\n\n- [ ] c«»"
    );
    let t = "1. one\n2) two";
    assert_eq!(
        task_edit(t, 0, t.len()).apply(t),
        "1. [ ] one\n2) [ ] two",
        "an ordered list keeps its numbers"
    );
    // A selection ending just after a line break leaves the next line.
    let t = "a\nb";
    assert_eq!(task_edit(t, 0, 2).apply(t), "- [ ] a\nb");
}

#[test]
fn tables_from_nothing_and_from_a_spreadsheet() {
    let t = "intro\n";
    assert_eq!(
        run(Some(table_edit(t, t.len(), t.len())), t),
        "intro\n\n| «Column» | Column |\n| --- | --- |\n|  |  |"
    );
    let t = "a\nb";
    assert_eq!(
        run(Some(table_edit(t, 1, 1)), t),
        "a\n\n| «Column» | Column |\n| --- | --- |\n|  |  |\n\nb"
    );
    let t = "Name\tAge\nAda\t36\nBo|b\t7";
    assert_eq!(
        table_edit(t, 0, t.len()).apply(t),
        "| Name | Age |\n| --- | --- |\n| Ada | 36 |\n| Bo\\|b | 7 |"
    );
    assert_eq!(table_edit("", 0, 0).apply(""), TABLE_SKELETON);
}

#[test]
fn image_sizes_replace_only_the_size_block() {
    let t = "![a](media/x.png) after";
    let e = image_size_edit(t, 2, ImageSize::Small).unwrap();
    assert_eq!(run(Some(e), t), "![a](media/x.png){width=33%}«» after");
    let t = "![a](x.png){width=66%}";
    assert_eq!(
        image_size_edit(t, 1, ImageSize::Small).unwrap().apply(t),
        "![a](x.png){width=33%}"
    );
    let t = "![a](x.png){width=66% height=10}";
    assert_eq!(
        image_size_edit(t, 1, ImageSize::Full).unwrap().apply(t),
        "![a](x.png)"
    );
    assert_eq!(
        image_size_edit("text ![a](x.png)", 1, ImageSize::Small),
        None,
        "the caret away from an image"
    );
    assert_eq!(ImageSize::Medium.width(), Some("66%"));
    assert_eq!(
        crate::app::format::text::NO_IMAGE,
        "Put the cursor on an image first."
    );
}

// ------------------------------------------------------------ the model

/// The expected answers, built from the buttons' descriptions alone.
mod model {
    /// "Bold: **the selection**", "Strike through: ~~text~~", …: the marker
    /// either side of the words.
    pub fn wrapped(text: &str, from: usize, to: usize, marker: &str) -> (String, usize, usize) {
        let mut out = String::new();
        out.push_str(&text[..from]);
        out.push_str(marker);
        out.push_str(&text[from..to]);
        out.push_str(marker);
        out.push_str(&text[to..]);
        let start = from + marker.len();
        (out, start, start + (to - from))
    }

    /// The whole lines `from..to` touches (a selection ending right after
    /// a line break doesn't touch the next line).
    pub fn lines_touched(text: &str, from: usize, to: usize) -> (usize, usize) {
        let to = if to > from && text.as_bytes()[to - 1] == b'\n' {
            to - 1
        } else {
            to
        };
        let mut a = from;
        while a > 0 && text.as_bytes()[a - 1] != b'\n' {
            a -= 1;
        }
        let mut b = to.max(a);
        while b < text.len() && text.as_bytes()[b] != b'\n' {
            b += 1;
        }
        (a, b)
    }

    /// A markdown table's cells, read back: rows split on line breaks, the
    /// outer pipes dropped, cells split on ` | ` that isn't `\|`, the
    /// delimiter row left out, `\|` read as `|`.
    pub fn table_cells(table: &str) -> Vec<Vec<String>> {
        table
            .split('\n')
            .filter(|l| !l.trim().is_empty())
            .filter(|l| !l.chars().all(|c| matches!(c, '|' | '-' | ' ')))
            .map(|l| {
                let inner = l.strip_prefix("| ").unwrap_or(l);
                let inner = inner.strip_suffix(" |").unwrap_or(inner);
                let mut cells = vec![String::new()];
                let chars: Vec<char> = inner.chars().collect();
                let mut i = 0;
                while i < chars.len() {
                    if chars[i] == '\\' && chars.get(i + 1) == Some(&'|') {
                        cells.last_mut().unwrap().push('|');
                        i += 2;
                    } else if chars[i] == ' '
                        && chars.get(i + 1) == Some(&'|')
                        && chars.get(i + 2) == Some(&' ')
                    {
                        cells.push(String::new());
                        i += 3;
                    } else {
                        cells.last_mut().unwrap().push(chars[i]);
                        i += 1;
                    }
                }
                cells.into_iter().map(|c| c.trim().to_string()).collect()
            })
            .collect()
    }
}

// ------------------------------------------------------------ the harness

/// Seeds every run replays. Add a failing run's seed here.
const FIXED_SEEDS: &[u64] = &[1, 2, 3, 0x0078_0000];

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
            cases: 300,
            failure_persistence: None,
            ..Config::default()
        },
        TestRng::from_seed(RngAlgorithm::ChaCha, &bytes),
    )
}

/// Run `law` over `strategy` with `seed`: `Err` names the smallest case
/// that broke it.
fn check<S: Strategy>(
    seed: u64,
    strategy: S,
    law: impl Fn(S::Value) -> Result<(), String>,
) -> Result<(), String>
where
    S::Value: std::fmt::Debug + Clone,
{
    let mut r = runner(seed);
    r.run(&strategy, |v| law(v).map_err(TestCaseError::fail))
        .map_err(|e| format!("{e}"))
}

/// Every seed, fixed and fresh; a failure panics with the replay line.
fn holds<S: Strategy + Clone>(name: &str, strategy: S, law: impl Fn(S::Value) -> Result<(), String>)
where
    S::Value: std::fmt::Debug + Clone,
{
    let fresh = fresh_seed();
    for &seed in FIXED_SEEDS.iter().chain([fresh].iter()) {
        if let Err(e) = check(seed, strategy.clone(), &law) {
            panic!(
                "law “{name}” broke with seed {seed:#x}: {e}\nreplay: add {seed:#x} to FIXED_SEEDS in crates/blyg-app/src/app/format_text_tests.rs"
            );
        }
    }
}

/// Texts with the characters the transforms care about, and one that
/// takes more than a byte.
fn any_text() -> impl Strategy<Value = String> + Clone {
    proptest::collection::vec(
        prop_oneof![
            8 => proptest::sample::select(vec!['a', 'b', 'c', 'x', '2']),
            3 => Just(' '),
            2 => Just('\n'),
            1 => Just('\t'),
            1 => proptest::sample::select(vec!['*', '~', '^', '=', '|', '-', '[', ']', '!', '(', ')', '{', '}', '%']),
            1 => Just('é'),
        ],
        0..40,
    )
    .prop_map(|c| c.into_iter().collect())
}

/// A text and a selection on character boundaries.
fn text_and_selection() -> impl Strategy<Value = (String, usize, usize)> + Clone {
    (
        any_text(),
        any::<prop::sample::Index>(),
        any::<prop::sample::Index>(),
    )
        .prop_map(|(t, a, b)| {
            let cuts: Vec<usize> = t.char_indices().map(|(i, _)| i).chain([t.len()]).collect();
            let (a, b) = (a.get(&cuts), b.get(&cuts));
            (t.clone(), *a.min(b), *a.max(b))
        })
}

/// A plain word selected in plain prose: no marker characters anywhere.
fn plain_word() -> impl Strategy<Value = (String, usize, usize)> + Clone {
    ("[a-z ]{0,8}", "[a-z0-9]{1,6}", "[a-z ]{0,8}").prop_map(|(a, w, b)| {
        let a = if a.is_empty() || a.ends_with(' ') {
            a
        } else {
            format!("{a} ")
        };
        let b = if b.is_empty() || b.starts_with(' ') {
            b
        } else {
            format!(" {b}")
        };
        (format!("{a}{w}{b}"), a.len(), a.len() + w.len())
    })
}

/// One of the transforms, as the laws call it.
type Transform = fn(&str, usize, usize) -> Option<FormatEdit>;

/// The toggles, with the marker each writes.
fn toggles() -> Vec<(&'static str, &'static str, Transform)> {
    vec![
        ("bold", "**", |t, a, b| {
            Some(emphasis(t, a, b, Emphasis::Bold))
        }),
        ("italic", "*", |t, a, b| {
            Some(emphasis(t, a, b, Emphasis::Italic))
        }),
        ("strike", "~~", |t, a, b| mark_edit(t, a, b, Mark::Strike)),
        ("superscript", "^", |t, a, b| {
            mark_edit(t, a, b, Mark::Superscript)
        }),
        ("subscript", "~", |t, a, b| {
            mark_edit(t, a, b, Mark::Subscript)
        }),
        ("highlight", "==", |t, a, b| {
            mark_edit(t, a, b, Mark::Highlight)
        }),
    ]
}

/// Every action that edits a selection.
fn all_actions() -> Vec<(&'static str, Transform)> {
    let mut v: Vec<(&'static str, Transform)> =
        toggles().into_iter().map(|(n, _, f)| (n, f)).collect();
    v.push(("link", |t, a, b| Some(link_edit(t, a, b))));
    v.push(("task", |t, a, b| Some(task_edit(t, a, b))));
    v.push(("table", |t, a, b| Some(table_edit(t, a, b))));
    v.push(("image small", |t, a, _| {
        image_size_edit(t, a, ImageSize::Small)
    }));
    v.push(("image full", |t, a, _| {
        image_size_edit(t, a, ImageSize::Full)
    }));
    v
}

// ------------------------------------------------------------ the laws

fn law_one_step(f: Transform, (text, from, to): (String, usize, usize)) -> Result<(), String> {
    let Some(e) = f(&text, from, to) else {
        return Ok(());
    };
    let ok = e.from <= e.to
        && e.to <= text.len()
        && text.is_char_boundary(e.from)
        && text.is_char_boundary(e.to);
    if !ok {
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
    // Undo: the replaced span put back, the selection as it was.
    let back = format!(
        "{}{}{}",
        &out[..e.from],
        &text[e.from..e.to],
        &out[e.from + e.insert.len()..]
    );
    if back != text {
        return Err(format!("undo gives {back:?}, not {text:?}"));
    }
    Ok(())
}

fn law_wraps(
    marker: &str,
    f: Transform,
    (text, from, to): (String, usize, usize),
) -> Result<(), String> {
    let want = model::wrapped(&text, from, to, marker);
    let e = f(&text, from, to).ok_or("refused a plain word")?;
    let got = (e.apply(&text), e.start, e.end);
    (got == want)
        .then_some(())
        .ok_or_else(|| format!("{text:?} {from}..{to}: got {got:?}, the model says {want:?}"))
}

fn law_twice(f: Transform, (text, from, to): (String, usize, usize)) -> Result<(), String> {
    let Some(once) = f(&text, from, to) else {
        return Ok(());
    };
    let mid = once.apply(&text);
    let twice = f(&mid, once.start, once.end).ok_or("refused the second press")?;
    let back = twice.apply(&mid);
    if (back.as_str(), twice.start, twice.end) != (text.as_str(), from, to) {
        return Err(format!(
            "{text:?} {from}..{to} → {mid:?} → {back:?} {}..{}",
            twice.start, twice.end
        ));
    }
    Ok(())
}

/// The span an action may change, by the model: `None` when unbounded.
fn allowed(name: &str, text: &str, from: usize, to: usize) -> (usize, usize) {
    let mark_width = toggles()
        .into_iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, m, _)| m.len());
    match (name, mark_width) {
        (_, Some(w)) => (from.saturating_sub(w), (to + w).min(text.len())),
        ("task", _) => model::lines_touched(text, from, to),
        _ => (from, to),
    }
}

fn law_outside(
    name: &str,
    f: Transform,
    (text, from, to): (String, usize, usize),
) -> Result<(), String> {
    let Some(e) = f(&text, from, to) else {
        return Ok(());
    };
    if name.starts_with("image") {
        return Ok(()); // its own law, below
    }
    let (mut lo, mut hi) = allowed(name, &text, from, to);
    // A marker's width is in bytes; widen to whole characters.
    while !text.is_char_boundary(lo) {
        lo -= 1;
    }
    while !text.is_char_boundary(hi) {
        hi += 1;
    }
    let out = e.apply(&text);
    let kept = out.starts_with(&text[..lo])
        && out.ends_with(&text[hi..])
        && out.len() >= lo + (text.len() - hi);
    kept.then_some(()).ok_or_else(|| {
        format!("{name} on {text:?} {from}..{to} changed outside {lo}..{hi}: {out:?}")
    })
}

/// A grid of cells as tab-separated lines.
fn grid() -> impl Strategy<Value = Vec<Vec<String>>> + Clone {
    proptest::collection::vec(proptest::collection::vec("[a-z|é ]{0,5}", 1..5), 1..5).prop_filter(
        "a table needs a tab somewhere and a cell on each line",
        |g| {
            g.iter().any(|r| r.len() > 1)
                && g.iter().all(|r| r.iter().any(|c| !c.trim().is_empty()))
        },
    )
}

fn law_table_cells(f: Transform, g: Vec<Vec<String>>) -> Result<(), String> {
    let pasted: String = g
        .iter()
        .map(|r| r.join("\t"))
        .collect::<Vec<_>>()
        .join("\n");
    let e = f(&pasted, 0, pasted.len()).ok_or("no table")?;
    let got = model::table_cells(&e.apply(&pasted));
    let width = g.iter().map(Vec::len).max().unwrap_or(0);
    let want: Vec<Vec<String>> = g
        .iter()
        .map(|r| {
            (0..width)
                .map(|i| r.get(i).map(|c| c.trim().to_string()).unwrap_or_default())
                .collect()
        })
        .collect();
    (got == want)
        .then_some(())
        .ok_or_else(|| format!("{pasted:?}: cells {got:?}, want {want:?}"))
}

/// A line with an image, a size block or not, and the caret on the image:
/// the text, the caret, where the image ends and where its block ends.
type ImageCase = (String, usize, usize, usize, ImageSize);

fn image_line() -> impl Strategy<Value = ImageCase> + Clone {
    (
        "[a-z ]{0,6}",
        "[a-z ]{0,4}",
        "[a-z./]{1,8}",
        prop_oneof![
            Just(String::new()),
            Just("{width=66%}".to_string()),
            Just("{width=10 height=20%}".to_string()),
            Just("{ height=5 }".to_string()),
        ],
        "[a-z {}]{0,6}",
        any::<prop::sample::Index>(),
        proptest::sample::select(ImageSize::ALL.to_vec()),
    )
        .prop_map(|(before, alt, url, size, after, at, s)| {
            let image = format!("![{alt}]({url})");
            let text = format!("{before}{image}{size}{after}");
            let image_end = before.len() + image.len();
            let size_end = image_end + size.len();
            // From the image's `!` to the end of its size block.
            let caret = before.len() + at.index(size_end - before.len() + 1);
            (text, caret, image_end, size_end, s)
        })
}

fn law_image_suffix(
    f: fn(&str, usize, ImageSize) -> Option<FormatEdit>,
    (text, caret, image_end, size_end, size): ImageCase,
) -> Result<(), String> {
    let suffix = size
        .width()
        .map(|w| format!("{{width={w}}}"))
        .unwrap_or_default();
    let want = format!("{}{}{}", &text[..image_end], suffix, &text[size_end..]);
    let e =
        f(&text, caret, size).ok_or_else(|| format!("no image found at {caret} in {text:?}"))?;
    let got = e.apply(&text);
    (got == want)
        .then_some(())
        .ok_or_else(|| format!("{text:?} at {caret}: got {got:?}, want {want:?}"))
}

#[test]
fn law_every_edit_is_one_step_and_undoes_exactly() {
    for (name, f) in all_actions() {
        holds(name, text_and_selection(), |c| law_one_step(f, c));
    }
}

#[test]
fn law_a_plain_word_is_wrapped_in_its_markers() {
    for (name, marker, f) in toggles() {
        holds(name, plain_word(), |c| law_wraps(marker, f, c));
    }
}

#[test]
fn law_toggling_twice_is_the_identity() {
    for (name, _, f) in toggles() {
        holds(name, plain_word(), |c| law_twice(f, c));
        // Nothing selected: an empty pair, then gone again.
        holds(name, plain_word(), |(t, a, _)| law_twice(f, (t, a, a)));
    }
}

#[test]
fn law_nothing_outside_the_selection_changes() {
    for (name, f) in all_actions() {
        holds(name, text_and_selection(), |c| law_outside(name, f, c));
    }
}

#[test]
fn law_the_table_keeps_every_cell() {
    holds("table", grid(), |g| {
        law_table_cells(|t, a, b| Some(table_edit(t, a, b)), g)
    });
}

#[test]
fn law_the_image_size_touches_only_the_suffix() {
    holds("image size", image_line(), |c| {
        law_image_suffix(image_size_edit, c)
    });
}

// ------------------------------------------------------------ the mutants

/// A transform that never changes anything (and keeps the selection).
fn no_op(_: &str, from: usize, to: usize) -> Option<FormatEdit> {
    Some(FormatEdit {
        from,
        to: from,
        insert: String::new(),
        start: from,
        end: to,
    })
}

/// A transform that always wraps, whatever is there.
fn always_wrap(text: &str, from: usize, to: usize) -> Option<FormatEdit> {
    let picked = &text[from..to];
    Some(FormatEdit {
        from,
        to,
        insert: format!("~~{picked}~~"),
        start: from + 2,
        end: from + 2 + picked.len(),
    })
}

#[test]
fn a_transform_that_does_nothing_breaks_the_wrapping_law() {
    let broke = FIXED_SEEDS
        .iter()
        .any(|&s| check(s, plain_word(), |c| law_wraps("~~", no_op, c)).is_err());
    assert!(broke, "the wrapping law can't tell a no-op from strike");
    let broke = FIXED_SEEDS
        .iter()
        .any(|&s| check(s, grid(), |g| law_table_cells(no_op, g)).is_err());
    assert!(broke, "the table law can't tell a no-op from a table");
    // And it does satisfy the other laws: those alone wouldn't catch it.
    assert!(check(1, plain_word(), |c| law_twice(no_op, c)).is_ok());
}

#[test]
fn a_transform_that_always_wraps_breaks_the_toggle_law() {
    let broke = FIXED_SEEDS
        .iter()
        .any(|&s| check(s, plain_word(), |c| law_twice(always_wrap, c)).is_err());
    assert!(broke, "the toggle law can't tell always-wrap from strike");
    assert!(
        check(1, plain_word(), |c| law_wraps("~~", always_wrap, c)).is_ok(),
        "always-wrap wraps a plain word right: only the toggle law sees it"
    );
    let broke = FIXED_SEEDS.iter().any(|&s| {
        check(s, image_line(), |c| {
            law_image_suffix(|t, a, _| always_wrap(t, a, a), c)
        })
        .is_err()
    });
    assert!(broke, "the image law can't tell a wrap from a size");
}

/// The harness itself: a law that breaks on some input reports it.
#[test]
fn a_broken_law_reports_its_case() {
    let e = check(1, plain_word(), |(t, _, _)| {
        if t.len() > 3 {
            Err("long".into())
        } else {
            Ok(())
        }
    });
    assert!(e.is_err_and(|e| e.contains("long")));
}
