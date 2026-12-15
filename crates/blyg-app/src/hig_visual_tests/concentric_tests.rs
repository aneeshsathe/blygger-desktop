//! O4, concentric radii, for the nestings listed in [`NESTINGS`]: a rounded
//! child inset by `d` inside a parent of radius `R` has radius
//! `max(R − d, 0)`, within half a point.
//!
//! Where the law comes from: the HIG states it for toolbars, whose
//! components "have corner radii that are concentric with bar corners"
//! (`toolbars § Best practices`). Plan 03 (L-A) extends it to every nested
//! corner in Burrow's chrome; that extension is the plan's choice, not a
//! HIG rule. A capsule (`r ≥ h/2`) is a shape of its own, not a nested
//! corner, and is exempt.
//!
//! The honest form today is one-sided. Radii aren't data yet (the `Radii`
//! token system is 03:L-A) and a laid-out inset isn't measured, so each row
//! names a nesting in the source: the child's radius, read from the source
//! at an anchor; its height (to tell a capsule); the parent's radius, from
//! each built-in theme; and the least inset the parent's padding
//! guarantees (`d_min`, also anchored in the source). Since the true inset
//! is at least `d_min`, the law gives `r ≤ max(R − d_min, 0)`, and a child
//! rounder than that breaks it for certain. A child that is too square
//! (`r` below `R − d`) needs the measured inset and isn't caught; that half
//! lands with L-A, where `Radii::child(parent, inset)` makes every nested
//! radius by construction.
//!
//! The rows are the nestings known to break the law, not every nesting in
//! the app; finding the rest is L-A's audit. Every anchor must still be in
//! its file, so a row can't outlive the code it describes.

use std::collections::BTreeMap;

use crate::theme::{Theme, builtins};

const BASELINE: &str = include_str!("../../fixtures/hig-concentric-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-concentric-baseline.txt";

/// Half a point either way.
const SLACK: f32 = 0.5;

struct Nesting {
    what: &'static str,
    /// The file (under `crates/blyg-app/src`) and the text just before the
    /// child's `.rounded(px(<r>))`.
    child_file: &'static str,
    child_anchor: &'static str,
    /// The file and text that round the parent with the theme's radius.
    parent_file: &'static str,
    parent_anchor: &'static str,
    parent: fn(&Theme) -> f32,
    /// The parent's padding between its edge and the child, and where the
    /// source sets it.
    d_min: f32,
    inset_anchor: &'static str,
    /// The child's height, to tell a capsule from a nested corner.
    height: f32,
}

const SRC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/");

/// The capture panel's footer sits on the card's bottom edge: 8 pt of
/// padding above and below, 16 at the sides.
const CAPTURE_FOOTER: &str = ".px(px(16.))\n            .py(px(8.))";

/// The capture card's corner. On macOS it is at least the window's
/// (`capture::panel_radius`, held by `surface_tests`), so the theme's own,
/// as Windows draws it, is the tighter bound held here.
const CAPTURE_CARD: &str = ".rounded(px(panel_radius(\n                theme.sheet_radius,\n                cfg!(target_os = \"macos\"),\n            )))";

const NESTINGS: &[Nesting] = &[
    Nesting {
        what: "capture clipboard chip in the capture card",
        child_file: "capture.rs",
        child_anchor: ".debug_selector(|| \"cap-clip\".into())",
        parent_file: "capture.rs",
        parent_anchor: CAPTURE_CARD,
        parent: |t| t.sheet_radius,
        d_min: 8.,
        inset_anchor: CAPTURE_FOOTER,
        // The footer's 11.5 pt text at GPUI's default line height (φ,
        // gpui-pre `style.rs`; nothing in the capture card sets one for the
        // footer), 1 pt of padding and a 1 pt border above and below:
        // 11.5 × 1.618 + 4 = 22.6. A capsule would be rounded 11.3.
        height: 22.6,
    },
    Nesting {
        what: "capture footer buttons in the capture card",
        child_file: "toolbar.rs",
        child_anchor: "pub fn button_element(",
        parent_file: "capture.rs",
        parent_anchor: CAPTURE_CARD,
        parent: |t| t.sheet_radius,
        d_min: 8.,
        inset_anchor: CAPTURE_FOOTER,
        // `button_element`'s `.h(px(22.))`.
        height: 22.,
    },
];

fn read(file: &str) -> String {
    std::fs::read_to_string(format!("{SRC}{file}")).unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// The radius of the first `.rounded(px(<n>))` within 40 lines after
/// `anchor` in `file`.
fn child_radius(file: &str, anchor: &str) -> f32 {
    radius_after(&read(file), anchor).unwrap_or_else(|e| panic!("{file}: {e}"))
}

fn radius_after(text: &str, anchor: &str) -> Result<f32, String> {
    let at = text
        .find(anchor)
        .ok_or_else(|| format!("anchor {anchor:?} is gone; update the row"))?;
    let window = text[at..].lines().take(40).collect::<Vec<_>>().join("\n");
    let open = ".rounded(px(";
    let start = window
        .find(open)
        .ok_or_else(|| format!("no {open}..)) after {anchor:?}"))?
        + open.len();
    let end = window[start..].find(')').ok_or("no closing paren")?;
    let num = window[start..start + end].trim();
    num.parse()
        .map_err(|_| format!("radius {num:?} after {anchor:?} isn't a number"))
}

/// The law's bound on a child: `max(R − d_min, 0)`.
fn bound(parent: f32, d_min: f32) -> f32 {
    (parent - d_min).max(0.)
}

/// Rounded to half its height or more: a capsule.
fn is_capsule(r: f32, height: f32) -> bool {
    r >= height / 2. - SLACK
}

/// How far past its bound a child is (`r 9 > 4 …` → 5): less is better.
fn score(figure: &str) -> f32 {
    let mut nums = figure
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter_map(|w| w.parse::<f32>().ok());
    let (r, most) = (nums.next().expect("r"), nums.next().expect("bound"));
    most - r
}

/// Every built-in theme × nesting whose child is rounder than the law
/// allows, as `<theme> | <nesting>` → `r <r> > <bound> (R <R>, d ≥ <d>)`.
fn violations() -> BTreeMap<String, String> {
    let t = builtins();
    let mut bad = BTreeMap::new();
    for n in NESTINGS {
        let r = child_radius(n.child_file, n.child_anchor);
        for (file, anchor) in [
            (n.parent_file, n.parent_anchor),
            (n.parent_file, n.inset_anchor),
        ] {
            assert!(
                read(file).contains(anchor),
                "{}: {file} no longer has {anchor:?}; update the row",
                n.what
            );
        }
        // A capsule isn't a nested corner.
        if is_capsule(r, n.height) {
            continue;
        }
        for id in t.registry.ids() {
            let big = (n.parent)(&t.get(&id));
            let most = bound(big, n.d_min);
            if r > most + SLACK {
                bad.insert(
                    format!("{id} | {}", n.what),
                    format!("r {r} > {most} (R {big}, d ≥ {})", n.d_min),
                );
            }
        }
    }
    bad
}

#[test]
fn a_nested_corner_is_no_rounder_than_its_parent_allows() {
    crate::hig_ratchet_tests::Baseline {
        oracle: "O4 concentric radii",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: crate::hig_ratchet_tests::Measure::Score(score),
    }
    .assert(&crate::hig_ratchet_tests::scored(violations()), "");
}

/// The instance the oracle landed on: the capture panel's clipboard chip,
/// `rounded(px(9.))` (`capture.rs`, written out here), 22.6 pt tall and
/// so not a capsule, inside
/// portolan's 2 pt sheet corner. A child rounder than its parent breaks
/// the law at any inset.
#[test]
fn the_oracle_catches_the_capture_chip_in_portolans_card() {
    let was = "            div()
                .id(\"cap-clip\")
                .debug_selector(|| \"cap-clip\".into())
                .px(px(7.))
                .py(px(1.))
                .rounded(px(9.))";
    let chip = &NESTINGS[0];
    let r = radius_after(was, chip.child_anchor).expect("the chip's radius");
    assert_eq!(r, 9.);
    assert!(
        !is_capsule(r, chip.height),
        "a capsule would be {}",
        chip.height / 2.
    );
    let portolan = builtins().get("portolan");
    let big = (chip.parent)(&portolan);
    assert_eq!(big, 2.);
    assert!(r > bound(big, 0.) + SLACK, "rounder than the parent itself");
    assert!(r > bound(big, chip.d_min) + SLACK);
}
