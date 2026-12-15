//! The type scale (`type_scale.rs`, HIG `01:A17`): at 100% it draws what
//! `.text_size(px(N))` drew, to the bit; at any scale nothing is below 10 pt;
//! and three source scans:
//!
//! - an interface size that isn't a token (`ui_text_pt`) and text that
//!   doesn't follow the setting (`content_text`) are a reviewed list,
//!   `fixtures/type-scale-computed.txt`;
//! - `.line_height(px(…))` doesn't grow with its text, so today's are a
//!   baseline that only shrinks, `fixtures/type-scale-line-height.txt`;
//! - an icon, and a box that sets its text's size, isn't a fixed number of
//!   points tall.
//!
//! That text is sized here at all is clippy's to hold (`clippy.toml`).

use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, Pixels, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};

use crate::hig_ratchet_tests::{Baseline, Measure};
use crate::hig_scan_tests::{
    Found, call_open, close_of, findings, hits_in, method_calls, scan_crate,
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
    #[expect(clippy::disallowed_methods, reason = "what the scale is compared with")]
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

/// The escapes from the tokens.
fn computed_sizes(_orig: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for name in ["ui_text_pt", "content_text"] {
        for dot in method_calls(code, name) {
            let open = call_open(code, dot);
            let arg: String = code[open + 1..close_of(code, open)].iter().collect();
            out.push(Found {
                pos: dot,
                key: name.into(),
                what: format!("`.{name}({})`", arg.trim()),
            });
        }
    }
    out
}

/// A size that isn't a token, or doesn't follow the setting, is reviewed.
#[test]
fn computed_text_sizes_are_a_reviewed_list() {
    Baseline {
        oracle: "text sizes that aren't on the type scale (01:A17)",
        path: COMPUTED_PATH,
        text: COMPUTED_LIST,
        measure: Measure::Count,
    }
    .assert(
        &findings(&scan_crate(computed_sizes)),
        "Use `.ui_text(TextSize::…)` (src/type_scale.rs). `ui_text_pt` is for an interface \
         size computed from another, `content_text` for the writing text and what derives \
         from it: only those go on this list, which unlike a baseline may grow, in review.",
    );
}

#[test]
fn an_escape_from_the_tokens_is_caught() {
    let src = "fn f() { a.ui_text(TextSize::Small); b.ui_text_pt(11. * k); e.content_text(size); }";
    let hits = hits_in("a.rs", src, computed_sizes);
    let seen: Vec<_> = hits.iter().map(|h| (h.key.as_str(), &*h.what)).collect();
    assert_eq!(
        seen,
        [
            ("ui_text_pt", "`.ui_text_pt(11. * k)`"),
            ("content_text", "`.content_text(size)`"),
        ]
    );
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

/// Where the call at `at` (its name's first letter) ends, then the methods
/// chained on it: each its name and its argument, without spaces.
fn chain_from(code: &[char], at: usize) -> Vec<(String, String)> {
    let blank = |mut i: usize| {
        while code.get(i).is_some_and(|c| c.is_whitespace()) {
            i += 1;
        }
        i
    };
    let Some(open) = (at..code.len()).find(|&i| code[i] == '(') else {
        return Vec::new();
    };
    let mut i = blank(close_of(code, open) + 1);
    let mut out = Vec::new();
    while code.get(i) == Some(&'.') {
        let start = i + 1;
        let end = (start..code.len())
            .find(|&j| !(code[j].is_alphanumeric() || code[j] == '_'))
            .unwrap_or(code.len());
        if code.get(end) != Some(&'(') {
            break;
        }
        let close = close_of(code, end);
        let arg = code[end + 1..close].iter().filter(|c| !c.is_whitespace());
        out.push((code[start..end].iter().collect(), arg.collect()));
        i = blank(close + 1);
    }
    out
}

/// An icon (`svg()`), or a `div()` that sets its own text's size, given a
/// height written as a number of points (`.size(px(14.))`, `.h(px(22.))`).
fn fixed_boxes(_orig: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for name in ["svg()", "div()"] {
        let word: Vec<char> = name.chars().collect();
        for at in 0..code.len().saturating_sub(word.len()) {
            let whole = at == 0 || !(code[at - 1].is_alphanumeric() || code[at - 1] == '_');
            if !whole || code[at..at + word.len()] != word[..] {
                continue;
            }
            let calls = chain_from(code, at);
            if name == "div()" && !calls.iter().any(|(n, _)| n == "ui_text") {
                continue;
            }
            for (n, arg) in calls {
                let number = arg
                    .strip_prefix("px(")
                    .is_some_and(|a| a.starts_with(|c: char| c.is_ascii_digit()));
                if matches!(&*n, "size" | "h") && number {
                    out.push(Found {
                        pos: at,
                        key: format!("{name}.{n}({arg})"),
                        what: format!("`{name}.{n}({arg})` stays put when the text grows"),
                    });
                }
            }
        }
    }
    out
}

/// A `div()` that says how its words look and is a fixed number of points
/// wide, up to 200: a column of labels. When they outgrow it, a word breaks
/// in two.
fn fixed_columns(_orig: &[char], code: &[char]) -> Vec<Found> {
    let word: Vec<char> = "div()".chars().collect();
    let words = ["ui_text", "text_color", "font_weight"];
    let mut out = Vec::new();
    for at in 0..code.len().saturating_sub(word.len()) {
        let whole = at == 0 || !(code[at - 1].is_alphanumeric() || code[at - 1] == '_');
        if !whole || code[at..at + word.len()] != word[..] {
            continue;
        }
        let calls = chain_from(code, at);
        if !calls.iter().any(|(n, _)| words.contains(&&**n)) {
            continue;
        }
        for (_, arg) in calls.iter().filter(|(n, _)| n == "w") {
            let Some(inner) = arg.strip_prefix("px(").and_then(|a| a.strip_suffix(")")) else {
                continue;
            };
            let narrow = match inner.trim_end_matches('.').parse::<f32>() {
                Ok(n) => n <= 200.,
                Err(_) => inner.contains("LABEL"),
            };
            if narrow {
                out.push(Found {
                    pos: at,
                    key: format!("div().w({arg})"),
                    what: format!("`div().w({arg})` breaks a word the text has outgrown it by"),
                });
            }
        }
    }
    out
}

/// A column of labels is as wide as they need at every text size.
#[test]
fn columns_of_labels_grow_with_the_text() {
    Baseline {
        oracle: "columns of words that keep their width (01:A17)",
        path: "",
        text: "",
        measure: Measure::Count,
    }
    .assert(
        &findings(&scan_crate(fixed_columns)),
        "Size it with `type_scale::len(N)`: N points at 100%.",
    );
}

#[test]
fn settings_label_column_is_caught() {
    let src = "fn f() { div().w(px(LABEL_W)).ui_text(TextSize::Small).child(x); \
               div().w(px(30.)).flex_none().text_color(c).child(v); \
               div().w(len(30.)).text_color(c); div().w(px(8.)); \
               div().w(px(560.)).text_color(c); }";
    let hits = hits_in("a.rs", src, fixed_columns).into_iter();
    let mut seen: Vec<_> = hits.map(|h| h.key).collect();
    seen.sort();
    assert_eq!(seen, ["div().w(px(30.))", "div().w(px(LABEL_W))"]);
}

/// An icon is as big as the words beside it, and a small box is as tall as
/// the words in it, at every text size.
#[test]
fn icons_and_small_boxes_grow_with_the_text() {
    Baseline {
        oracle: "icons and boxes of text that keep their size (01:A17)",
        path: "",
        text: "",
        measure: Measure::Count,
    }
    .assert(
        &findings(&scan_crate(fixed_boxes)),
        "Size it with `type_scale::len(N)`: N points at 100%.",
    );
}

#[test]
fn a_fixed_icon_and_a_fixed_chip_are_caught() {
    let src = "fn f() { svg().data(b).size(px(14.)); svg().size(len(14.)); \
               div().size(px(15.)).ui_text(TextSize::Small).child(x); \
               div().h(px(22.)).child(svg().size_full()); \
               div().h(px(self.h())).ui_text(TextSize::Small); }";
    let mut seen: Vec<_> = hits_in("a.rs", src, fixed_boxes)
        .into_iter()
        .map(|h| h.key)
        .collect();
    seen.sort();
    assert_eq!(seen, ["div().size(px(15.))", "svg().size(px(14.))"]);
}
