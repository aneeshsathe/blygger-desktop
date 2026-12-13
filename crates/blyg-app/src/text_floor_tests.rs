//! HIG oracle `01` O4 (= `03:M-B`): interface text is at least 10 pt.
//!
//! The HIG's macOS minimum is 10 pt (*accessibility § Vision*, the text-size
//! table; *typography § Ensuring legibility*). Burrow drew some of its
//! chrome below it: the side tabs' labels at 8.5 pt (`side.rs`), the
//! switcher's and the sources sidebar's small counts at 9, Settings' and
//! the Profile sheet's captions at 9.5.
//!
//! The check reads every `.text_size(…)` in blyg-app's non-test sources and
//! takes the sizes written in it as numbers: a literal that is the whole
//! value or a branch's value (`px(8.5)`, `px(if a { 11.5 } else { 9.5 })`,
//! `match` arms, a `.max(…)`), and a SCREAMING_CASE `const NAME: f32 = …`
//! in the same file used the same way. One below 10 is a violation;
//! today's are the reviewed baseline `fixtures/text-floor-allow.txt`
//! (`hig_scan_tests` explains the ratchet).
//!
//! What it does not see: a size computed at run time (`px(10.5 * k)` with a
//! `k` below 1, `px(size - 1.)`), a constant from another file, text drawn
//! by `shape_line` or a text run, and the editor's own sizes (the writing
//! text is the user's choice, 12–32 pt). The law's second half, that every
//! interface size comes from one type scale (`01:A17`), waits for that
//! scale: until it exists there is nothing to point a new literal at.

use crate::hig_scan_tests::{Hit, call_open, close_of, hits_in, method_calls, ratchet, scan_crate};
use crate::key_handlers_tests::is_ident;

const BASELINE: &str = include_str!("../fixtures/text-floor-allow.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/text-floor-allow.txt";

/// The HIG's smallest macOS text size, in points (GPUI's `px` on a Mac).
const FLOOR: f32 = 10.0;

/// Whether `code[at]` is preceded, past whitespace, by a place a size value
/// starts: `(`, `{`, `,` or a match arm's `=>`.
fn starts_value(code: &[char], at: usize) -> bool {
    let mut i = at;
    while i > 0 && code[i - 1].is_whitespace() {
        i -= 1;
    }
    match i.checked_sub(1).map(|j| code[j]) {
        Some('(' | '{' | ',') => true,
        Some('>') => i >= 2 && code[i - 2] == '=',
        _ => false,
    }
}

/// Whether `code[at]` is followed, past whitespace, by a place a value ends.
fn ends_value(code: &[char], at: usize) -> bool {
    let mut i = at;
    while i < code.len() && code[i].is_whitespace() {
        i += 1;
    }
    matches!(code.get(i), Some(')' | '}' | ','))
}

/// `const NAME: f32 = <number>;` in the file, by name.
fn consts(code: &[char]) -> Vec<(String, f32)> {
    let text: String = code.iter().collect();
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        let line = line
            .strip_prefix("pub(crate) ")
            .or_else(|| line.strip_prefix("pub(super) "))
            .or_else(|| line.strip_prefix("pub "))
            .unwrap_or(line);
        let Some(rest) = line.strip_prefix("const ") else {
            continue;
        };
        let Some((name, rest)) = rest.split_once(':') else {
            continue;
        };
        let Some((ty, value)) = rest.split_once('=') else {
            continue;
        };
        if ty.trim() != "f32" {
            continue;
        }
        if let Ok(v) = value.trim().trim_end_matches(';').trim().parse::<f32>() {
            out.push((name.trim().to_string(), v));
        }
    }
    out
}

/// The sizes below the floor written in `.text_size(…)` calls.
fn small_text(_orig: &[char], code: &[char]) -> Vec<(usize, String)> {
    let named = consts(code);
    let mut out = Vec::new();
    for dot in method_calls(code, "text_size") {
        let open = call_open(code, dot);
        let close = close_of(code, open);
        let mut i = open + 1;
        while i < close {
            let c = code[i];
            if !(c.is_ascii_digit() || c.is_alphabetic() || c == '_') || is_ident(code[i - 1]) {
                i += 1;
                continue;
            }
            // A token: a number (`8.5`, `9.`) or a name.
            let mut e = i;
            while e < close && (is_ident(code[e]) || (code[e] == '.' && c.is_ascii_digit())) {
                // `9.max(…)` is not a number: stop at a `.` before a letter.
                if code[e] == '.' && code.get(e + 1).is_some_and(|n| n.is_alphabetic()) {
                    break;
                }
                e += 1;
            }
            let token: String = code[i..e].iter().collect();
            let value = if c.is_ascii_digit() {
                token.trim_end_matches("f32").parse::<f32>().ok()
            } else if token
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            {
                named.iter().find(|(n, _)| *n == token).map(|(_, v)| *v)
            } else {
                None
            };
            if let Some(v) = value
                && v < FLOOR
                && starts_value(code, i)
                && ends_value(code, e)
            {
                let shown = if c.is_ascii_digit() {
                    format!("{v} pt")
                } else {
                    format!("{token} = {v} pt")
                };
                out.push((dot, format!("text at {shown}, below the {FLOOR} pt floor")));
            }
            i = e.max(i + 1);
        }
    }
    out
}

/// Interface text is at least 10 pt.
#[test]
fn interface_text_is_at_least_ten_points() {
    let hits = scan_crate(small_text);
    if let Err(e) = ratchet(&hits, BASELINE, BASELINE_PATH) {
        panic!(
            "{e}\nInterface text is at least {FLOOR} pt (HIG accessibility § Vision; \
             typography § Ensuring legibility). Raise the size (and give it room), and \
             lower the function's count in {BASELINE_PATH}."
        );
    }
}

fn scan(file: &str, src: &str) -> Vec<Hit> {
    hits_in(file, src, small_text)
}

/// `side.rs`'s side tab, as it was on 2026-12-13: its label at 8.5 pt.
const OLD_SIDE_TAB: &str = r#"
impl MainView {
    fn render_side_tabs(&self) -> Option<AnyElement> {
        let tab =
            |id: &'static str, glyph: &'static str, label: &'static str, tip: String, on: bool| {
                div()
                    .id(id)
                    .tooltip(move |_, cx| cx.new(|_| crate::app::reading::Tip(tip.clone())).into())
                    .child(div().text_size(px(14.)).line_height(px(16.)).child(glyph))
                    .child(div().text_size(px(8.5)).child(label))
            };
    }
}
"#;

#[test]
fn the_side_tab_label_at_eight_and_a_half_is_caught() {
    let hits = scan("side.rs", OLD_SIDE_TAB);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].func, "render_side_tabs");
    assert!(hits[0].what.contains("8.5 pt"), "{hits:?}");
    // The same tab at the floor passes.
    let fixed = OLD_SIDE_TAB.replace("px(8.5)", "px(10.)");
    assert_eq!(scan("side.rs", &fixed), vec![]);
}

#[test]
fn branches_arms_floors_and_constants_are_sizes() {
    let src = r#"
const SMALL: f32 = 9.5;
const BIG: f32 = 12.0;
fn f() {
    a.text_size(px(if i == 0 { 11.5 } else { 9.5 }));
    a.text_size(px(match level { 1 => 21., _ => 9. }));
    a.text_size(px((size - 2.).max(8.)));
    a.text_size(px(SMALL));
    a.text_size(px(BIG));
}
"#;
    let hits = scan("x.rs", src);
    let what: Vec<&str> = hits.iter().map(|h| h.what.as_str()).collect();
    assert_eq!(
        what,
        [
            "text at 9.5 pt, below the 10 pt floor",
            "text at 9 pt, below the 10 pt floor",
            "text at 8 pt, below the 10 pt floor",
            "text at SMALL = 9.5 pt, below the 10 pt floor",
        ]
    );
}

#[test]
fn factors_offsets_comparisons_and_comments_are_not_sizes() {
    let src = r#"
fn f() {
    a.text_size(px(lsize * 0.8));
    a.text_size(px((body * 0.9).round()));
    a.text_size(px(size - 1.));
    a.text_size(px(if i == 0 { 11.5 } else { 10.5 }));
    a.text_size(px(10.));
    // a.text_size(px(8.));
    let s = "text_size(px(8.))";
    a.line_height(px(8.));
}
"#;
    assert_eq!(scan("x.rs", src), vec![]);
}
