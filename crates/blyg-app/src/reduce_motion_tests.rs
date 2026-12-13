//! HIG oracle `01` O3: with Reduce Motion on, every movement and every
//! repeat is a cut.
//!
//! The HIG asks apps to make motion optional and to be cautious with
//! repeating animation (*motion § Best practices*; *accessibility §
//! Cognitive*). `delight.rs` promises "every one of them is a cut" under
//! Reduce Motion, and its own animations keep that promise, but others
//! never asked: the syncing dot pulses forever (`app/chrome.rs`), the
//! status bar shakes on an error, the notes drawer slides, every sheet
//! drops in from above.
//!
//! The check reads every `.with_animation(…)` in blyg-app's non-test
//! sources. One whose arguments call `.repeat()`, or whose closure sets a
//! position or a size (`left`, `top`, `mt`, `w`, … in `SPATIAL`), must sit
//! in a function that asks `reduce_motion()` before it (a gate in `GATES`).
//! Fades and colour eases (`opacity`, `bg`, `text_color`) may run either
//! way: Reduce Motion replaces movement with fades. Today's violations are
//! the reviewed baseline `fixtures/reduce-motion-allow.txt`
//! (`hig_scan_tests` explains the ratchet).
//!
//! What it does not prove: that the gate's branch is the one that cuts
//! (only that the function asks before the animation; the behaviour is
//! `delight.rs`'s and the screenshots' to show), motion made some other way
//! (a timer that moves something, a web view's CSS), or a closure that
//! moves through a helper it calls.
//!
//! On macOS only. `delight::reduce_motion()` reads the system setting on a
//! Mac and `BLYGGER_REDUCE_MOTION` anywhere; on Windows it never reports
//! the system's setting (`system_reduce_motion` is `false` there until
//! `01:A12` reads it), so a gated site cuts on Windows only under the
//! variable. The test's name says so.

use crate::hig_scan_tests::{Hit, call_open, close_of, hits_in, ratchet, scan_crate};
use crate::key_handlers_tests::is_ident;

const BASELINE: &str = include_str!("../fixtures/reduce-motion-allow.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/reduce-motion-allow.txt";

/// Methods that move an element or change its size.
const SPATIAL: [&str; 27] = [
    "left", "right", "top", "bottom", "inset", "mt", "mb", "ml", "mr", "mx", "my", "m", "pt", "pb",
    "pl", "pr", "px", "py", "p", "w", "h", "size", "min_w", "min_h", "max_w", "max_h", "gap",
];

/// Calls that ask whether Reduce Motion is on.
const GATES: [&str; 1] = ["reduce_motion"];

/// `.name` calls in `code[a..b]`, in order, by name.
fn methods_in(code: &[char], a: usize, b: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = a;
    while i < b {
        if code[i] == '.'
            && code
                .get(i + 1)
                .is_some_and(|&c| c.is_alphabetic() || c == '_')
        {
            let mut e = i + 1;
            while e < b && is_ident(code[e]) {
                e += 1;
            }
            let mut k = e;
            while k < b && code[k].is_whitespace() {
                k += 1;
            }
            if code.get(k) == Some(&'(') {
                out.push(code[i + 1..e].iter().collect());
            }
            i = e;
        } else {
            i += 1;
        }
    }
    out
}

/// Whether a gate is called between the start of the `fn` holding `at`
/// and `at`.
fn gated(code: &[char], at: usize) -> bool {
    // The nearest `fn` keyword before `at`: the function the site is in, or
    // a nested one, which `enclosing_fns` would name too.
    let text: String = code[..at].iter().collect();
    let mut start = 0;
    for (i, _) in text.match_indices("fn ") {
        let before = text[..i].chars().next_back();
        if before.is_none_or(|c| !is_ident(c)) {
            start = i;
        }
    }
    let head: Vec<char> = text[start..].chars().collect();
    GATES.iter().any(|g| {
        let pat = format!("{g}(");
        text[start..].match_indices(&pat).any(|(i, _)| {
            let at = text[start..][..i].chars().count();
            at == 0 || !is_ident(head[at - 1])
        })
    })
}

/// The ungated animations that move, resize or repeat.
fn ungated_motion(_orig: &[char], code: &[char]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for dot in crate::hig_scan_tests::method_calls(code, "with_animation") {
        let open = call_open(code, dot);
        let close = close_of(code, open);
        let calls = methods_in(code, open + 1, close);
        let repeats = calls.iter().any(|m| m == "repeat");
        let mut moves: Vec<&str> = calls
            .iter()
            .map(String::as_str)
            .filter(|m| SPATIAL.contains(m))
            .collect();
        moves.dedup();
        if !(repeats || !moves.is_empty()) || gated(code, dot) {
            continue;
        }
        let what = match (repeats, moves.is_empty()) {
            (true, true) => "repeats, with no Reduce Motion gate".to_string(),
            (true, false) => format!(
                "repeats and moves ({}), with no Reduce Motion gate",
                moves.join(", ")
            ),
            _ => format!("moves ({}), with no Reduce Motion gate", moves.join(", ")),
        };
        out.push((dot, what));
    }
    out
}

/// Every moving or repeating animation asks Reduce Motion first (which only
/// macOS reports; see the module's note).
#[test]
fn reduce_motion_cuts_every_move_and_repeat_on_macos() {
    let hits = scan_crate(ungated_motion);
    if let Err(e) = ratchet(&hits, BASELINE, BASELINE_PATH) {
        panic!(
            "{e}\nWith Reduce Motion on, nothing moves, resizes or repeats (HIG motion § \
             Best practices; accessibility § Cognitive). Ask `delight::reduce_motion()` and \
             cut (or fade) when it is on, and lower the function's count in {BASELINE_PATH}."
        );
    }
}

fn scan(file: &str, src: &str) -> Vec<Hit> {
    hits_in(file, src, ungated_motion)
}

/// `app/chrome.rs`'s status bar as it was on 2026-12-13: the syncing dot
/// pulses forever and the bar shakes on an error, neither asking Reduce
/// Motion.
const OLD_STATUS_BAR: &str = r#"
impl MainView {
    pub(super) fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dot_el = div().size(px(7.)).rounded_full().bg(dot_color);
        let dot_el = if dot == vm::SyncDot::Busy {
            dot_el
                .with_animation(
                    "pulse",
                    Animation::new(Duration::from_millis(1400)).repeat(),
                    |d, t| {
                        let tri = 1.0 - (2.0 * t - 1.0).abs();
                        d.opacity(1.0 - 0.75 * tri)
                    },
                )
                .into_any_element()
        } else {
            self.delight_dot(dot_el, dot_color) // --- delight ---
        };

        if self.shake_gen > 0 {
            bar.with_animation(
                ("shake", self.shake_gen),
                Animation::new(Duration::from_millis(350)),
                |d, t| d.left(px(shake_offset(t))),
            )
            .into_any_element()
        } else {
            bar.into_any_element()
        }
    }
}
"#;

#[test]
fn the_syncing_pulse_and_the_error_shake_are_caught() {
    let hits = scan("app/chrome.rs", OLD_STATUS_BAR);
    let what: Vec<(&str, &str)> = hits
        .iter()
        .map(|h| (h.func.as_str(), h.what.as_str()))
        .collect();
    assert_eq!(
        what,
        [
            ("render_status_bar", "repeats, with no Reduce Motion gate"),
            (
                "render_status_bar",
                "moves (left), with no Reduce Motion gate"
            ),
        ]
    );
    // Asked first, both pass.
    let gated = OLD_STATUS_BAR.replace(
        "let dot_el = if dot == vm::SyncDot::Busy {",
        "let still = crate::app::delight::reduce_motion();\n        let dot_el = if dot == vm::SyncDot::Busy && !still {",
    );
    assert_eq!(scan("app/chrome.rs", &gated), vec![]);
}

/// `notes/drawer.rs`'s slide, as it was: the drawer's width animates.
#[test]
fn the_notes_slide_is_caught() {
    let src = r#"
impl MainView {
    pub(super) fn render_notes_drawer(&self) -> Option<AnyElement> {
        Some(
            div()
                .w(px(w))
                .with_animation(
                    ElementId::NamedInteger(
                        if closing { "notes-out" } else { "notes-in" }.into(),
                        n.shown,
                    ),
                    Animation::new(Duration::from_millis(SLIDE_MS)).with_easing(ease_out_quint()),
                    move |d, t| {
                        let v = if closing { 1.0 - t } else { t };
                        d.w(px(v * w))
                    },
                )
                .into_any_element(),
        )
    }
}
"#;
    let hits = scan("notes/drawer.rs", src);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].what, "moves (w), with no Reduce Motion gate");
}

#[test]
fn fades_and_gated_moves_pass() {
    // `palette.rs`'s drop-in asks first; `delight.rs`'s crossfade is a fade.
    let src = r#"
fn palette_card() {
    let card = if crate::app::delight::reduce_motion() {
        card.into_any_element()
    } else {
        card.with_animation(
            ("palette-in", gen_),
            Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint()),
            |d, t| d.mt(px(-12.0 * (1.0 - t))).opacity(0.5 + 0.5 * t),
        )
        .into_any_element()
    };
}
fn list_fade() {
    wrap.with_animation(
        ("list-fade", gen_),
        Animation::new(Duration::from_millis(FADE_MS)).with_easing(ease_out_quint()),
        |d, t| d.opacity(t),
    )
}
"#;
    assert_eq!(scan("x.rs", src), vec![]);
}

#[test]
fn a_gate_in_another_function_does_not_count() {
    let src = r#"
fn asks() -> bool { reduce_motion() }
fn moves() {
    el.with_animation("x", Animation::new(d), |d, t| d.mb(px(-8.0 * t)))
}
fn not_a_gate() {
    let still = no_reduce_motion();
    el.with_animation("y", Animation::new(d), |d, t| d.top(px(t)))
}
"#;
    let funcs: Vec<String> = scan("x.rs", src).into_iter().map(|h| h.func).collect();
    assert_eq!(funcs, ["moves", "not_a_gate"]);
}
