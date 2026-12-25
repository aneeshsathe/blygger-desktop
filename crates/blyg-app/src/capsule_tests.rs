//! A capsule is for what is round by nature (HIG plan 03:L-A, the 0.37
//! user test): a dot, an avatar. A control, a badge or a chip takes its
//! corner from the theme (`theme.radii().chip`, `pill`, `button`), which
//! is a capsule in the round themes and square in the square ones; a bare
//! `.capsule()` stays a pill under Portolan, whose `radius` is 0. The
//! sites that may draw one are a reviewed list,
//! `fixtures/capsule-sites.txt`, keyed `<file> <fn> | <count>`.

use crate::hig_ratchet_tests::{Baseline, Measure};
use crate::hig_scan_tests::{Found, findings, hits_in, method_calls, scan_crate};

const LIST: &str = include_str!("../fixtures/capsule-sites.txt");
const PATH: &str = "crates/blyg-app/fixtures/capsule-sites.txt";

fn capsules(_orig: &[char], code: &[char]) -> Vec<Found> {
    method_calls(code, "capsule")
        .into_iter()
        .map(|pos| Found {
            pos,
            key: String::new(),
            what: "`.capsule()`".into(),
        })
        .collect()
}

/// Only dots and avatars are capsules whatever the theme.
#[test]
fn only_dots_and_avatars_are_always_capsules() {
    Baseline {
        oracle: "capsules outside the theme's radii (03:L-A)",
        path: PATH,
        text: LIST,
        measure: Measure::Count,
    }
    .assert(
        &findings(&scan_crate(capsules)),
        "A control, badge or chip takes `.corner(theme.radii().chip)` (or `pill`, `button`), \
         which is a capsule only in a round theme. `.capsule()` is for a dot or an avatar: only \
         those go on this list, in review.",
    );
}

/// The scan bites on a badge as the reading list drew it in 0.37.0, and
/// leaves the theme's corners alone.
#[test]
fn the_scan_catches_a_capsule_badge() {
    let was = "fn badge(p: Palette) -> Div { div().px(px(6.)).capsule().ui_text(TextSize::Small) }";
    let hits = hits_in("reading/stream.rs", was, capsules);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!((hits[0].func.as_str(), hits[0].line), ("badge", 1));
    let now = "fn badge(r: Radii) -> Div { div().px(px(6.)).corner(r.chip) }";
    assert!(hits_in("reading/stream.rs", now, capsules).is_empty());
}
