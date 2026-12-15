//! The type scale (`type_scale.rs`, HIG `01:A17`): at 100% it draws what
//! `.text_size(px(N))` drew, to the bit; at any scale nothing is below 10 pt;
//! and two source scans that outlive the migration:
//!
//! - an interface size that isn't a token (`ui_text_pt`) and text that
//!   doesn't follow the setting (`content_text`) are a reviewed list,
//!   `fixtures/type-scale-computed.txt`;
//! - `.line_height(px(…))` doesn't grow with its text, so today's are a
//!   baseline that only shrinks, `fixtures/type-scale-line-height.txt`.
//!
//! `text_floor_tests` holds the migration itself (no raw `.text_size(…)`).

use std::collections::BTreeMap;

use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, Pixels, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};

use crate::hig_ratchet_tests::{Baseline, Measure};
use crate::hig_scan_tests::{
    Found, Hit, call_open, close_of, findings, hits_in, method_calls, scan_crate,
};
use crate::prefs::Prefs;
use crate::type_scale::{FLOOR_PT, TextSize, UiScale, UiText as _, apply, grown, len};

/// GPUI's rem until something sets it.
const REM: Pixels = px(16.);

fn percent(p: f32) -> UiScale {
    UiScale::from_percent(p)
}

// ---------------------------------------------------------------- the scale

#[test]
fn every_token_is_its_point_size_at_100_percent() {
    for &t in TextSize::ALL {
        assert_eq!(t.rems().to_pixels(REM), px(t.pt()), "{t:?}");
        assert_eq!(t.px(UiScale::DEFAULT), px(t.pt()), "{t:?}");
    }
}

/// pt → rem → px loses nothing, for any size an expression can give and not
/// only the tokens' half points: 16 is a power of two, so dividing by it and
/// multiplying back only moves the exponent.
#[test]
fn any_size_survives_the_round_trip_at_100_percent() {
    let (from, to) = (1.0f32.to_bits(), 1024.0f32.to_bits());
    for bits in (from..=to).step_by(1009) {
        let pt = f32::from_bits(bits);
        assert_eq!(len(pt).to_pixels(REM), px(pt), "{pt}");
    }
}

#[test]
fn the_tokens_climb_from_the_floor_one_per_size() {
    assert_eq!(FLOOR_PT, 10.);
    assert!(TextSize::ALL[0].pt() >= FLOOR_PT);
    for w in TextSize::ALL.windows(2) {
        assert!(w[0].pt() < w[1].pt(), "{:?} then {:?}", w[0], w[1]);
    }
}

#[test]
fn a_scale_is_between_100_and_200_percent() {
    assert_eq!(UiScale::DEFAULT.get(), 1.);
    assert_eq!(percent(100.), UiScale::DEFAULT);
    for (given, kept) in [
        (f32::NAN, 100),
        (f32::NEG_INFINITY, 100),
        (0., 100),
        (99.9, 100),
        (112.4, 112),
        (125., 125),
        (200., 200),
        (1000., 200),
        (f32::INFINITY, 200),
    ] {
        assert_eq!(percent(given).percent(), kept, "{given}");
    }
}

#[test]
fn a_step_goes_to_the_next_size_up_or_down_and_stops_at_the_ends() {
    let walk = |from: f32, up: bool| {
        let mut at = percent(from);
        let mut seen = vec![at.percent()];
        while at.step(up) != at {
            at = at.step(up);
            seen.push(at.percent());
        }
        seen
    };
    assert_eq!(walk(100., true), UiScale::STEPS);
    let mut down = UiScale::STEPS.to_vec();
    down.reverse();
    assert_eq!(walk(200., false), down);
    // A size the config gives between two steps.
    assert_eq!(percent(130.).step(true).percent(), 150);
    assert_eq!(percent(130.).step(false).percent(), 125);
}

/// The size for arithmetic (`px`) and the size the window resolves (`rems`)
/// are one size at every step.
#[test]
fn the_two_ways_to_a_size_agree_at_every_step() {
    for &s in UiScale::STEPS {
        let s = percent(f32::from(s));
        for &t in TextSize::ALL {
            assert_eq!(t.px(s), t.rems().to_pixels(REM * s.get()), "{t:?} at {s:?}");
        }
    }
}

#[test]
fn a_grown_box_keeps_its_padding() {
    // GPUI's default line is φ × the size, rounded.
    let line = |pt: f32| (pt * std::f32::consts::GOLDEN_RATIO).round();
    for &t in TextSize::ALL {
        assert_eq!(grown(34., t, UiScale::DEFAULT), px(34.), "{t:?}");
        for s in [150., 200.] {
            let s = percent(s);
            let pad = f32::from(grown(34., t, s)) - line(t.pt() * s.get());
            assert_eq!(pad, 34. - line(t.pt()), "{t:?} at {s:?}");
        }
    }
}

#[test]
fn the_config_doesnt_set_the_scale_yet() {
    assert_eq!(Prefs::default().ui_scale, UiScale::DEFAULT);
}

// --------------------------------------------------------------- the window

/// Every way to size text, a line each, named for `debug_bounds`.
struct Specimen;

fn line(name: String, sized: impl FnOnce(gpui_kit::Div) -> gpui_kit::Div) -> AnyElement {
    use gpui_kit::InteractiveElement as _;
    // In a row, so the box is as wide as its words.
    div()
        .flex()
        .child(
            sized(div())
                .debug_selector(move || name)
                .font_weight(FontWeight::SEMIBOLD)
                .child("The tide came in early"),
        )
        .into_any_element()
}

/// Sizes no token has, as expressions give them.
const COMPUTED: &[f32] = &[4., 13.75, 15.625, 16.25, 17.5];

impl Render for Specimen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut all = Vec::new();
        for &t in TextSize::ALL {
            all.push(line(format!("token-{}", t.pt()), |d| d.ui_text(t)));
        }
        for &pt in COMPUTED {
            all.push(line(format!("pt-{pt}"), |d| d.ui_text_pt(pt)));
            all.push(line(format!("content-{pt}"), |d| d.content_text(pt)));
        }
        let pts = TextSize::ALL.iter().map(|t| t.pt()).chain([10.]);
        for pt in pts.chain(COMPUTED.iter().copied()) {
            all.push(line(format!("plain-{pt}"), |d| d.text_size(px(pt))));
            all.push(line(format!("doubled-{pt}"), |d| d.text_size(px(pt * 2.))));
        }
        div().children(all)
    }
}

fn box_of(name: String, cx: &mut VisualTestContext) -> gpui_kit::Size<Pixels> {
    let at = cx.debug_bounds(Box::leak(name.clone().into_boxed_str()));
    at.unwrap_or_else(|| panic!("{name} isn't drawn")).size
}

/// `with` draws `pt` the size `.text_size(px(…))` (`plain`) draws it.
fn same(with: &str, raw: &str, pts: &[(f32, f32)], cx: &mut VisualTestContext) {
    for (pt, raw_pt) in pts {
        assert_eq!(
            box_of(format!("{with}-{pt}"), cx),
            box_of(format!("{raw}-{raw_pt}"), cx),
            "{with} {pt} against {raw} {raw_pt}"
        );
    }
}

#[gpui_kit::test]
fn text_draws_as_text_size_did_then_follows_the_window(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| Specimen);
    let tokens: Vec<_> = TextSize::ALL.iter().map(|t| (t.pt(), t.pt())).collect();
    let computed: Vec<_> = COMPUTED.iter().map(|&p| (p, p.max(10.))).collect();

    // Before anything calls `apply`, and after it at 100%.
    for applied in [false, true] {
        if applied {
            cx.update(|window, _| apply(UiScale::DEFAULT, window));
            cx.run_until_parked();
        }
        assert_eq!(cx.update(|window, _| window.rem_size()), REM);
        same("token", "plain", &tokens, cx);
        same("pt", "plain", &computed, cx);
        same("content", "plain", &computed, cx);
    }

    cx.update(|window, _| apply(percent(200.), window));
    cx.run_until_parked();
    assert_eq!(cx.update(|window, _| window.rem_size()), px(32.));
    same("token", "doubled", &tokens, cx);
    same("pt", "doubled", &computed, cx);
    // The writing text doesn't follow.
    same("content", "plain", &computed, cx);
}

// ----------------------------------------------------------------- the scans

const COMPUTED_LIST: &str = include_str!("../fixtures/type-scale-computed.txt");
const COMPUTED_PATH: &str = "crates/blyg-app/fixtures/type-scale-computed.txt";
const ESCAPES: [&str; 2] = ["ui_text_pt", "content_text"];

/// The escapes from the tokens, and the `.text_size(…)` of a computed size
/// still to become one (keyed `unmoved`).
fn computed_sizes(_orig: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for name in ESCAPES.into_iter().chain(["text_size"]) {
        for dot in method_calls(code, name) {
            let open = call_open(code, dot);
            let arg: String = code[open + 1..close_of(code, open)]
                .iter()
                .filter(|c| !c.is_whitespace())
                .collect();
            let literal = arg
                .strip_prefix("px(")
                .and_then(|a| a.strip_suffix(')'))
                .is_some_and(|a| a.parse::<f32>().is_ok());
            if name == "text_size" && literal {
                continue;
            }
            let key = if name == "text_size" { "unmoved" } else { name };
            out.push(Found {
                pos: dot,
                key: key.into(),
                what: format!("`.{name}({arg})`"),
            });
        }
    }
    out
}

/// What's wrong between the reviewed `list` and the sites in `hits`. A line
/// whose site is still a raw `.text_size(…)` in that function holds.
fn check_computed(list: &str, hits: &[Hit]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut listed: BTreeMap<(String, String), BTreeMap<&str, usize>> = BTreeMap::new();
    for (n, l) in list.lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let words: Vec<&str> = l.split_whitespace().collect();
        let line = match words[..] {
            [file, func, escape, "|", count] => ESCAPES
                .into_iter()
                .find(|e| *e == escape)
                .zip(count.parse::<usize>().ok().filter(|c| *c > 0))
                .map(|(e, c)| ((file.to_string(), func.to_string()), e, c)),
            _ => None,
        };
        let Some((at, escape, count)) = line else {
            problems.push(format!(
                "{COMPUTED_PATH}:{}: want `<file> <fn> <ui_text_pt|content_text> | <count>`, got `{l}`",
                n + 1
            ));
            continue;
        };
        if listed
            .entry(at)
            .or_default()
            .insert(escape, count)
            .is_some()
        {
            problems.push(format!("{COMPUTED_PATH}:{}: listed twice: `{l}`", n + 1));
        }
    }
    let mut found: BTreeMap<(String, String), BTreeMap<&str, usize>> = BTreeMap::new();
    for h in hits {
        *found
            .entry((h.file.clone(), h.func.clone()))
            .or_default()
            .entry(&h.key)
            .or_default() += 1;
    }
    let none = BTreeMap::new();
    for ((file, func), now) in &found {
        let was = listed.get(&(file.clone(), func.clone())).unwrap_or(&none);
        for e in ESCAPES {
            let (now, was) = (
                now.get(e).copied().unwrap_or(0),
                was.get(e).copied().unwrap_or(0),
            );
            if now > was {
                problems.push(format!("new: {file} {func} {e} | {now} (listed: {was})"));
            }
        }
    }
    for ((file, func), was) in &listed {
        let now = found.get(&(file.clone(), func.clone())).unwrap_or(&none);
        let raw = now.get("unmoved").copied().unwrap_or(0);
        let missing: usize = was
            .iter()
            .map(|(e, n)| n.saturating_sub(now.get(e).copied().unwrap_or(0)))
            .sum();
        if missing > raw {
            problems.push(format!(
                "stale: {file} {func}: {missing} listed, {raw} `.text_size(…)` left to become them"
            ));
        }
    }
    problems
}

/// A size that isn't a token, or doesn't follow the setting, is reviewed.
#[test]
fn computed_text_sizes_are_a_reviewed_list() {
    let problems = check_computed(COMPUTED_LIST, &scan_crate(computed_sizes));
    assert!(
        problems.is_empty(),
        "text sizes that aren't on the type scale differ from {COMPUTED_PATH}:\n  {}\n\
         Use `.ui_text(TextSize::…)` (src/type_scale.rs). `ui_text_pt` is for an interface \
         size computed from another, `content_text` for the writing text and what derives \
         from it: those go on the list.",
        problems.join("\n  ")
    );
}

#[test]
fn an_escape_not_on_the_list_is_caught_and_a_spent_line_is_stale() {
    let scan = |src: &str| hits_in("a.rs", src, computed_sizes);
    let list = "a.rs f ui_text_pt | 2\n";
    // Not migrated yet, half way, and done.
    for src in [
        "fn f() { a.text_size(px(11. * k)); a.text_size(px(size)); a.text_size(px(11.)); }",
        "fn f() { a.ui_text_pt(11. * k); a.text_size(px(size)); }",
        "fn f() { a.ui_text_pt(11. * k); a.ui_text_pt(size); a.ui_text(TextSize::Small); }",
    ] {
        assert_eq!(
            check_computed(list, &scan(src)),
            Vec::<String>::new(),
            "{src}"
        );
    }
    let wrong = |list: &str, src: &str| check_computed(list, &scan(src)).join("\n");
    assert_eq!(
        wrong("", "fn f() { a.content_text(size); }"),
        "new: a.rs f content_text | 1 (listed: 0)"
    );
    // The other escape than the one reviewed.
    assert!(
        wrong(list, "fn f() { a.content_text(x); a.ui_text_pt(y); }")
            .starts_with("new: a.rs f content_text | 1 (listed: 0)\nstale: a.rs f: 1 listed, 0")
    );
    assert!(wrong(list, "fn f() { a.ui_text_pt(x); }").starts_with("stale: a.rs f: 1 listed"));
    assert!(wrong("a.rs f ui_text | 1\n", "").contains(":1: want"));
}

const LINE_HEIGHT: &str = include_str!("../fixtures/type-scale-line-height.txt");
const LINE_HEIGHT_PATH: &str = "crates/blyg-app/fixtures/type-scale-line-height.txt";

/// `.line_height(px(…))`.
fn fixed_line_heights(_orig: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for dot in method_calls(code, "line_height") {
        let open = call_open(code, dot);
        let arg: String = code[open + 1..close_of(code, open)]
            .iter()
            .filter(|c| !c.is_whitespace())
            .collect();
        if arg.starts_with("px(") {
            out.push(Found {
                pos: dot,
                what: format!("`.line_height({arg})` stays put when its text grows"),
                key: arg,
            });
        }
    }
    out
}

#[test]
fn a_line_height_grows_with_its_text() {
    Baseline {
        oracle: "the type scale's line heights (01:A17)",
        path: LINE_HEIGHT_PATH,
        text: LINE_HEIGHT,
        measure: Measure::Count,
    }
    .assert(
        &findings(&scan_crate(fixed_line_heights)),
        "Use `.line_height(relative(…))`, or `type_scale::len(N)` for a box of text.",
    );
}

#[test]
fn a_fixed_line_height_is_caught() {
    let src = "fn f() { a.line_height(px(16.)); b.line_height(relative(1.4)); e.line_height(); }";
    let hits = hits_in("a.rs", src, fixed_line_heights);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].key, "px(16.)");
}
