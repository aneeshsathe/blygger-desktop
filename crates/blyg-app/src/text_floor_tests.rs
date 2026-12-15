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
//! in the same file used the same way. A lowercase name used as the whole
//! size (`px(body)`) is followed one step to the nearest `let body = …` in
//! the same function, whose expression is read the same way (`settings_page.rs`
//! floored its specimen's sizes at 9 with `.max(9.)`). One below 10 is a
//! violation. So is a size computed by shrinking another (a literal factor
//! below 1, `* 0.8`, or any division, `* 15.0 / 19.0`) with no `.max(…)`
//! floor in the expression, in the call or in the `let` it follows: the
//! switcher's initial at `size * 0.55` was 9 pt on a 16 pt avatar, and a
//! quoted post at `font_size * 15 / 19` was 9 pt at the smallest font size.
//! Today's violations are the reviewed baseline
//! `fixtures/text-floor-allow.txt`, keyed by the size (`hig_scan_tests`
//! explains the keys, `hig_ratchet_tests` the ratchet).
//!
//! What it does not see: a size shrunk by a name or an offset rather than a
//! literal factor or a division (`px(10.5 * k)` with a `k` below 1,
//! `px(size - 1.)`), whether a `.max(…)` floor is at least 10 when it floors a
//! name rather than a number, a `let` that is itself a name (one step only), a
//! parameter, a constant from another file, text drawn
//! by `shape_line` or a text run, and the editor's own sizes (the writing
//! text is the user's choice, 12–32 pt).
//!
//! The law's second half, that every interface size comes from one type
//! scale (`type_scale.rs`, `01:A17`), is the second scan here: no
//! `.text_size(…)` (nor GPUI's `.text_sm()` and the like) outside that file.
//! Today's are baselines that only shrink, one for each group of files that
//! migrates together (`COHORTS`, `fixtures/type-scale/<cohort>.txt`), keyed
//! by the size as written, so a fixed size and a new one in the same
//! function don't pass as a swap. `scripts/type-scale-codemod.py` migrates
//! the literal ones. It doesn't see a size set without the method
//! (`Styled::text_size(d, …)`, a `TextStyle` built by hand). When the
//! baselines are empty a clippy ban replaces this whole file.

use crate::hig_ratchet_tests::{Baseline, Measure};
use crate::hig_scan_tests::{
    Found, Hit, call_open, close_of, findings, hits_in, method_calls, scan_crate,
};
use crate::key_handlers_tests::is_ident;
use crate::type_scale::TextSize;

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

/// A size value in `code[a..b]`: a whole value (see `starts_value`), as
/// `(position, token, value)`. Numbers and same-file SCREAMING_CASE
/// constants have a value; a lowercase name has none (`let` resolves it).
fn values(
    code: &[char],
    a: usize,
    b: usize,
    named: &[(String, f32)],
) -> Vec<(usize, String, Option<f32>)> {
    let mut out = Vec::new();
    let mut i = a;
    while i < b {
        let c = code[i];
        if !(c.is_ascii_digit() || c.is_alphabetic() || c == '_')
            || (i > 0 && is_ident(code[i - 1]))
        {
            i += 1;
            continue;
        }
        // A token: a number (`8.5`, `9.`) or a name.
        let mut e = i;
        while e < b && (is_ident(code[e]) || (code[e] == '.' && c.is_ascii_digit())) {
            // `9.max(…)` is not a number: stop at a `.` before a letter.
            if code[e] == '.' && code.get(e + 1).is_some_and(|n| n.is_alphabetic()) {
                break;
            }
            e += 1;
        }
        let token: String = code[i..e].iter().collect();
        if starts_value(code, i) && ends_value(code, e) {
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
            out.push((i, token, value));
        }
        i = e.max(i + 1);
    }
    out
}

/// The expression of the nearest `let name =` (or `let mut name =`) before
/// `at` in the same function, as a range of `code`.
fn let_binding(code: &[char], at: usize, name: &str) -> Option<(usize, usize)> {
    let text: String = code[..at].iter().collect();
    let fn_start = text
        .match_indices("fn ")
        .filter(|(i, _)| text[..*i].chars().next_back().is_none_or(|c| !is_ident(c)))
        .map(|(i, _)| i)
        .last()
        .unwrap_or(0);
    let body = &text[fn_start..];
    let mut best = None;
    for pat in [format!("let {name} ="), format!("let mut {name} =")] {
        for (i, _) in body.match_indices(&pat) {
            if body[..i].chars().next_back().is_none_or(|c| !is_ident(c)) {
                let start = body[..i + pat.len()].chars().count();
                best = best.max(Some(start));
            }
        }
    }
    let a = text[..fn_start].chars().count() + best?;
    let mut depth = 0i32;
    let mut e = a;
    while e < code.len() {
        match code[e] {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ';' if depth == 0 => break,
            _ => {}
        }
        e += 1;
    }
    Some((a, e))
}

/// `code[a..b]` (spaces and a `px(…)` around it dropped), when it shrinks
/// a size (a literal factor below 1 after a `*`, or any `/`) and has no
/// `.max(…)` to floor it.
fn unfloored_shrink(code: &[char], a: usize, b: usize) -> Option<String> {
    let e: String = code[a..b].iter().filter(|c| !c.is_whitespace()).collect();
    if e.contains(".max(") {
        return None;
    }
    // `px(…)` is the unit, not the size: drop it from the key.
    let e = match e.strip_prefix("px(").and_then(|r| r.strip_suffix(')')) {
        Some(inner) => inner.to_string(),
        None => e,
    };
    let factor_below_one = e.match_indices('*').any(|(i, _)| {
        let n: String = e[i + 1..]
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        n.trim_end_matches('.')
            .parse::<f32>()
            .is_ok_and(|v| v < 1.0)
    });
    (factor_below_one || e.contains('/')).then_some(e)
}

/// The sizes below the floor written in `.text_size(…)` calls, and in the
/// `let` a lowercase name used as the whole size was bound by (one step).
fn small_text(_orig: &[char], code: &[char]) -> Vec<Found> {
    let named = consts(code);
    let mut out = Vec::new();
    for dot in method_calls(code, "text_size") {
        let open = call_open(code, dot);
        let close = close_of(code, open);
        let unfloored = |e: String, key: String| Found {
            pos: dot,
            key,
            what: format!("text at `{e}`, a shrunk size with no `.max({FLOOR}.)` floor"),
        };
        if let Some(e) = unfloored_shrink(code, open + 1, close) {
            out.push(unfloored(e.clone(), e));
        }
        for (_, token, value) in values(code, open + 1, close, &named) {
            let small = |v: f32, key: String, shown: String| {
                (v < FLOOR).then(|| Found {
                    pos: dot,
                    key,
                    what: format!("text at {shown}, below the {FLOOR} pt floor"),
                })
            };
            match value {
                Some(v) if token.starts_with(|c: char| c.is_ascii_digit()) => {
                    out.extend(small(v, format!("{v}"), format!("{v} pt")));
                }
                Some(v) => out.extend(small(
                    v,
                    format!("{token}={v}"),
                    format!("{token} = {v} pt"),
                )),
                None => {
                    let Some((a, b)) = let_binding(code, dot, &token) else {
                        continue;
                    };
                    if let Some(e) = unfloored_shrink(code, a, b) {
                        out.push(unfloored(format!("{token} = {e}"), format!("{token}={e}")));
                    }
                    for (_, inner, v) in values(code, a, b, &named) {
                        let Some(v) = v else { continue };
                        let shown = if inner.starts_with(|c: char| c.is_ascii_digit()) {
                            format!("{token} = {v} pt (its `let`)")
                        } else {
                            format!("{token} = {inner} = {v} pt (its `let`)")
                        };
                        out.extend(small(v, format!("{token}={v}"), shown));
                    }
                }
            }
        }
    }
    out
}

/// Interface text is at least 10 pt.
#[test]
fn interface_text_is_at_least_ten_points() {
    let hits = scan_crate(small_text);
    Baseline {
        oracle: "the text-floor oracle (01 O4)",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: Measure::Count,
    }
    .assert(
        &findings(&hits),
        &format!(
            "Interface text is at least {FLOOR} pt (HIG accessibility § Vision; \
             typography § Ensuring legibility). Raise the size (and give it room), and \
             lower the line's count in {BASELINE_PATH} (keyed by the size)."
        ),
    );
}

// ------------------------------------------------- every size is on the scale

/// The file the type scale lives in, the one place `.text_size(…)` belongs.
const SCALE: &str = "type_scale.rs";

/// The files that migrate to the type scale together, with the raw sizes
/// left in them. Which file is whose: `cohort_of`.
const COHORTS: [(&str, &str); 6] = [
    (
        "reading-a",
        include_str!("../fixtures/type-scale/reading-a.txt"),
    ),
    (
        "reading-b",
        include_str!("../fixtures/type-scale/reading-b.txt"),
    ),
    ("top", include_str!("../fixtures/type-scale/top.txt")),
    (
        "features-a",
        include_str!("../fixtures/type-scale/features-a.txt"),
    ),
    (
        "features-b",
        include_str!("../fixtures/type-scale/features-b.txt"),
    ),
    (
        "settings",
        include_str!("../fixtures/type-scale/settings.txt"),
    ),
];

/// The cohort that migrates `file` (a path from `src/`); none for a file in
/// a folder made since, whose text starts on the scale.
fn cohort_of(file: &str) -> Option<&'static str> {
    Some(match file.split_once('/') {
        None => match file {
            "split.rs" => "reading-b",
            "settings_page.rs" | "prefs.rs" | "theme.rs" | "theme_ext.rs" | "theme_inactive.rs"
            | "main.rs" => "settings",
            _ => "top",
        },
        Some(("reading", "stream.rs" | "list.rs" | "catchup.rs" | "versions.rs")) => "reading-b",
        Some(("reading", _)) => "reading-a",
        Some(("extensions" | "upkeep" | "ai" | "composer" | "notes" | "nearby", _)) => "features-a",
        Some((
            "onboarding" | "site" | "profiles" | "app" | "sheet" | "browser" | "contacts" | "about"
            | "studio",
            _,
        )) => "features-b",
        _ => return None,
    })
}

/// Every call that sizes text off the scale, keyed by the call's argument
/// (or by the name, for one that takes none).
fn raw_sizes(_orig: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for name in [
        "text_size",
        "text_xs",
        "text_sm",
        "text_base",
        "text_lg",
        "text_xl",
        "text_2xl",
        "text_3xl",
    ] {
        for dot in method_calls(code, name) {
            let open = call_open(code, dot);
            let arg: String = code[open + 1..close_of(code, open)]
                .iter()
                .filter(|c| !c.is_whitespace())
                .collect();
            out.push(Found {
                pos: dot,
                what: format!("`.{name}({arg})`"),
                key: if arg.is_empty() { name.into() } else { arg },
            });
        }
    }
    out
}

const USE_THE_SCALE: &str = "Use `.ui_text(TextSize::…)` (src/type_scale.rs). The baseline only \
                             shrinks: new text doesn't get a line.";

#[track_caller]
fn only_shrinks(cohort: &str) {
    let hits: Vec<Hit> = scan_crate(raw_sizes)
        .into_iter()
        .filter(|h| h.file != SCALE && cohort_of(&h.file) == Some(cohort))
        .collect();
    let (_, text) = COHORTS
        .iter()
        .find(|(name, _)| *name == cohort)
        .expect("a cohort");
    Baseline {
        oracle: "the type scale (01:A17)",
        path: &format!("crates/blyg-app/fixtures/type-scale/{cohort}.txt"),
        text,
        measure: Measure::Count,
    }
    .assert(&findings(&hits), USE_THE_SCALE);
}

// One test each, so a cohort's run says nothing about another's files.
#[test]
fn raw_sizes_only_shrink_in_reading_a() {
    only_shrinks("reading-a");
}

#[test]
fn raw_sizes_only_shrink_in_reading_b() {
    only_shrinks("reading-b");
}

#[test]
fn raw_sizes_only_shrink_in_top() {
    only_shrinks("top");
}

#[test]
fn raw_sizes_only_shrink_in_features_a() {
    only_shrinks("features-a");
}

#[test]
fn raw_sizes_only_shrink_in_features_b() {
    only_shrinks("features-b");
}

#[test]
fn raw_sizes_only_shrink_in_settings() {
    only_shrinks("settings");
}

/// A file no cohort migrates has no baseline to be on.
#[test]
fn text_in_a_new_folder_starts_on_the_scale() {
    let raw: Vec<String> = scan_crate(raw_sizes)
        .iter()
        .filter(|h| cohort_of(&h.file).is_none())
        .map(|h| format!("{}:{}: {}", h.file, h.line, h.what))
        .collect();
    assert!(raw.is_empty(), "{}\n{USE_THE_SCALE}", raw.join("\n"));
}

/// Every literal size has its token, so no migration has to pick a nearby one.
#[test]
fn every_literal_size_in_use_is_a_token() {
    for h in scan_crate(raw_sizes) {
        let number = h.key.strip_prefix("px(").and_then(|k| k.strip_suffix(')'));
        if let Some(pt) = number.and_then(|n| n.parse::<f32>().ok()) {
            assert!(
                TextSize::ALL.iter().any(|t| t.pt() == pt),
                "{}:{}: {pt} pt has no `TextSize`",
                h.file,
                h.line
            );
        }
    }
}

#[test]
fn a_size_off_the_scale_is_caught_and_a_swap_is_two_keys() {
    let keys = |src: &str| -> Vec<String> {
        hits_in("side.rs", src, raw_sizes)
            .into_iter()
            .map(|h| format!("{} {}", h.func, h.key))
            .collect()
    };
    // The side tab: its glyph's size and its label's, not the line height.
    let tab = ["render_side_tabs px(14.)", "render_side_tabs px(8.5)"];
    assert_eq!(keys(OLD_SIDE_TAB), tab);
    // One size made a token and another added: the old line is stale and the
    // new size has none, though the function still holds two.
    let swapped = OLD_SIDE_TAB
        .replace("text_size(px(14.))", "ui_text(TextSize::Emphasis)")
        .replace(".id(id)", ".id(id).text_size(px(11.))");
    assert_eq!(
        keys(&swapped),
        ["render_side_tabs px(11.)", "render_side_tabs px(8.5)"]
    );
    assert_eq!(
        keys("fn f() { a.text_sm(); b.text_color(c); }"),
        ["f text_sm"]
    );
}

// --------------------------------------------------- the floor's own self-tests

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
    assert_eq!(hits[0].key, "8.5");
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
    a.text_size(px(lsize * 1.2));
    a.text_size(px((body * 0.9).round().max(10.)));
    a.text_size(px(10.5 * k));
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

/// `settings_page.rs`'s specimen as it was on 2026-12-13: its sizes are
/// floored at 9 in a `let`, then drawn as the whole size.
#[test]
fn a_let_bound_size_floored_at_nine_is_caught() {
    let src = r#"
impl MainView {
    fn render_specimen(&self, cx: &mut Context<Self>) -> AnyElement {
        // The editor's size, at three quarters: a model of the window.
        let body = (self.prefs.font_size * 0.75).round().max(9.);
        let list = (self.prefs.list_size() * 0.8).round().max(9.);
        let row = div().text_size(px(list));
        let quote = div().text_size(px((body * 0.9).round()));
        div().text_size(px(body))
    }
    fn other(&self) {
        div().text_size(px(body))
    }
}
"#;
    let hits = scan("settings_page.rs", src);
    let got: Vec<(&str, &str, &str)> = hits
        .iter()
        .map(|h| (h.func.as_str(), h.key.as_str(), h.what.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (
                "render_specimen",
                "list=9",
                "text at list = 9 pt (its `let`), below the 10 pt floor"
            ),
            (
                "render_specimen",
                "(body*0.9).round()",
                "text at `(body*0.9).round()`, a shrunk size with no `.max(10.)` floor"
            ),
            (
                "render_specimen",
                "body=9",
                "text at body = 9 pt (its `let`), below the 10 pt floor"
            ),
        ],
        "only the whole-size uses in the function that binds them, and the \
         quote's shrink of `body`, which no floor holds"
    );
    let fixed = src
        .replace(".max(9.)", ".max(10.)")
        .replace("(body * 0.9).round()", "(body * 0.9).round().max(10.)");
    assert_eq!(scan("settings_page.rs", &fixed), vec![]);
}

/// Three sizes as they were on 2026-12-13, each a shrink with no floor:
/// the switcher's avatar initial (9 pt on its 16 pt avatar), the Saved
/// glyph (8.8 pt at list size 11), a quoted post (9 pt at font size 12).
const OLD_SHRINKS: &str = r#"
fn avatar(size: f32) -> AnyElement {
    div().size(px(size)).text_size(px((size * 0.55).round()))
}
impl MainView {
    fn render_row(&self) {
        let lsize = self.prefs.list_size();
        d.child(div().text_size(px(lsize * 0.8)))
    }
    fn render_quote(&self) {
        div().text_size(px((self.prefs.font_size * 15.0 / 19.0).round()))
    }
    fn render_let(&self) {
        let small = self.prefs.font_size / 2.;
        div().text_size(px(small))
    }
}
"#;

#[test]
fn a_shrunk_size_without_a_floor_is_caught() {
    let hits = scan("x.rs", OLD_SHRINKS);
    let got: Vec<(&str, &str)> = hits
        .iter()
        .map(|h| (h.func.as_str(), h.key.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("avatar", "(size*0.55).round()"),
            ("render_row", "lsize*0.8"),
            ("render_quote", "(self.prefs.font_size*15.0/19.0).round()"),
            ("render_let", "small=self.prefs.font_size/2."),
        ],
        "{hits:?}"
    );
    assert!(hits[0].what.contains("no `.max(10.)` floor"), "{hits:?}");
    // Floored at 10, each passes.
    let fixed = OLD_SHRINKS
        .replace("(size * 0.55).round()", "(size * 0.55).round().max(10.)")
        .replace("lsize * 0.8", "(lsize * 0.8).max(10.)")
        .replace("15.0 / 19.0).round()", "15.0 / 19.0).round().max(10.)")
        .replace("/ 2.;", "/ 2.).max(10.);")
        .replace("let small = self", "let small = (self");
    assert_eq!(scan("x.rs", &fixed), vec![]);
}
