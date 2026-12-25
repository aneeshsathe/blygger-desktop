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
//! Radii are data now (`theme::Radii`, 03:L-A): a nested corner is made
//! `parent.inside(inset)` where its theme derives it. A layout inset isn't
//! measured, so each row names a nesting in the source: the child's token
//! (a [`Radii`] field), which the source must draw just after the child's
//! anchor; its height (to tell a capsule); the parent's token, from each
//! built-in theme as macOS and as Windows draw it; and the least inset the
//! parent's padding guarantees (`d_min`, anchored in the source). Since
//! the true inset is at least `d_min`, the law gives `r ≤ max(R − d_min,
//! 0)`, and a child rounder than that breaks it for certain. Every anchor
//! and token must still be in its file, so a row can't outlive the code it
//! describes. There is no toast row: nothing rounded sits in a toast.

use std::collections::BTreeMap;

use crate::theme::{Radii, Radius, builtins};

const BASELINE: &str = include_str!("../../fixtures/hig-concentric-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-concentric-baseline.txt";

/// Half a point either way.
const SLACK: f32 = 0.5;

struct Nesting {
    what: &'static str,
    /// The file (under `crates/blyg-app/src`) and the text just before the
    /// child's corner, which is drawn with `token` within 40 lines.
    child_file: &'static str,
    child_anchor: &'static str,
    token: &'static str,
    child: fn(&Radii) -> Radius,
    /// The file and text that round the parent.
    parent_file: &'static str,
    parent_anchor: &'static str,
    parent: fn(&Radii) -> Radius,
    /// The parent's padding between its edge and the child, and where the
    /// source sets it.
    d_min: f32,
    inset_file: &'static str,
    inset_anchor: &'static str,
    /// The child's height at 100%, to tell a capsule from a nested corner.
    height: f32,
}

const SRC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/");

/// The capture panel's footer sits on the card's bottom edge: 8 pt of
/// padding above and below, 16 at the sides.
const CAPTURE_FOOTER: &str = ".px(px(16.))\n            .py(px(CAPTURE_FOOTER_PAD))";

/// The capture card's corner (on macOS at least the window's, held by
/// `surface_tests`), drawn with its material (`theme_ext::capture_card`).
const CAPTURE_CARD: &str = ".corner(t.radii().capture_panel)";

/// GPUI's default line height, φ (gpui-pre `style.rs`).
const PHI: f32 = 1.618;

const NESTINGS: &[Nesting] = &[
    Nesting {
        what: "capture clipboard chip in the capture card",
        child_file: "capture.rs",
        child_anchor: ".debug_selector(|| \"cap-clip\".into())",
        token: ".capture_inner",
        child: |r| r.capture_inner,
        parent_file: "theme_ext.rs",
        parent_anchor: CAPTURE_CARD,
        parent: |r| r.capture_panel,
        d_min: 8.,
        inset_file: "capture.rs",
        inset_anchor: CAPTURE_FOOTER,
        // The footer's 11.5 pt text at GPUI's default line height (nothing
        // in the capture card sets one for the footer), 1 pt of padding and
        // a 1 pt border above and below: 11.5 × 1.618 + 4 = 22.6.
        height: 22.6,
    },
    Nesting {
        what: "capture footer buttons in the capture card",
        child_file: "capture.rs",
        child_anchor: "crate::app::toolbar::button_element(",
        token: ".capture_inner",
        child: |r| r.capture_inner,
        parent_file: "theme_ext.rs",
        parent_anchor: CAPTURE_CARD,
        parent: |r| r.capture_panel,
        d_min: 8.,
        inset_file: "capture.rs",
        inset_anchor: CAPTURE_FOOTER,
        // `button_element`'s `BUTTON_H`.
        height: 22.,
    },
    Nesting {
        what: "toolbar groups under the window's corner",
        child_file: "theme_ext.rs",
        child_anchor: "pub fn bar_group<E: Styled>",
        token: ".bar_group",
        child: |r| r.bar_group,
        parent_file: "app/bars.rs",
        parent_anchor: "pub(crate) const TITLEBAR_H_MAC: f32 = 52.;",
        parent: |r| r.window,
        // (52 − 36) / 2: the bar's height less a group's, above and below.
        d_min: 8.,
        inset_file: "toolbar.rs",
        inset_anchor: "const ITEM_H: f32 = 28.;",
        // A 28 pt item and the group's padding above and below.
        height: 36.,
    },
    Nesting {
        what: "toolbar items on their group's ground",
        child_file: "toolbar.rs",
        child_anchor: "let el = crate::a11y::action_button(format!(\"toolbar.{action}\")",
        token: ".bar_item",
        child: |r| r.bar_item,
        parent_file: "theme_ext.rs",
        parent_anchor: "pub fn bar_group<E: Styled>",
        parent: |r| r.bar_group,
        d_min: 4.,
        inset_file: "theme.rs",
        inset_anchor: "pub const BAR_GROUP_PAD: f32 = 4.;",
        height: 28.,
    },
    Nesting {
        what: "the » button on its group's ground",
        child_file: "title_menu.rs",
        child_anchor: "let (p, hover, corner) = match which {",
        token: ".bar_item",
        child: |r| r.bar_item,
        parent_file: "theme_ext.rs",
        parent_anchor: "pub fn bar_group<E: Styled>",
        parent: |r| r.bar_group,
        d_min: 4.,
        inset_file: "theme.rs",
        inset_anchor: "pub const BAR_GROUP_PAD: f32 = 4.;",
        height: 28.,
    },
    Nesting {
        what: "title-bar menu buttons under the window's corner",
        child_file: "title_menu.rs",
        child_anchor: "let (p, hover, corner) = match which {",
        token: ".bar_group",
        child: |r| r.bar_group,
        parent_file: "app/bars.rs",
        parent_anchor: "pub(crate) const TITLEBAR_H_MAC: f32 = 52.;",
        parent: |r| r.window,
        // (52 − 28) / 2: the views' button alone in the bar.
        d_min: 12.,
        inset_file: "title_menu.rs",
        inset_anchor: ".h(px(item_h(self.prefs.ui_scale)))",
        height: 28.,
    },
    Nesting {
        what: "title-bar menu rows in their popover",
        child_file: "title_menu.rs",
        child_anchor: "crate::a11y::menu_item(SharedString::from(e.id), e.label.clone())",
        token: ".menu_row",
        child: |r| r.menu_row,
        parent_file: "title_menu.rs",
        parent_anchor: "crate::theme_ext::popover(d, &self.theme)",
        parent: |r| r.popover,
        d_min: 4.,
        inset_file: "title_menu.rs",
        inset_anchor: ".p(px(MENU_PAD))",
        // 12.5 pt text and 4 pt of padding above and below.
        height: 12.5 * PHI + 8.,
    },
    Nesting {
        what: "command palette rows in its sheet",
        child_file: "palette.rs",
        child_anchor: "crate::a11y::row((\"palette.row\", n), e.said(), on)",
        token: ".palette_row",
        child: |r| r.palette_row,
        parent_file: "palette.rs",
        parent_anchor: "crate::theme_ext::sheet(d, theme)",
        parent: |r| r.sheet,
        d_min: 10.,
        inset_file: "palette.rs",
        inset_anchor: ".p(px(PALETTE_PAD))",
        // 13 pt text and 4 pt of padding above and below.
        height: 13. * PHI + 8.,
    },
    Nesting {
        what: "command palette field in its sheet",
        child_file: "palette.rs",
        child_anchor: ".debug_selector(|| \"palette-field\".into())",
        token: ".palette_row",
        child: |r| r.palette_row,
        parent_file: "palette.rs",
        parent_anchor: "crate::theme_ext::sheet(d, theme)",
        parent: |r| r.sheet,
        d_min: 10.,
        inset_file: "palette.rs",
        inset_anchor: ".p(px(PALETTE_PAD))",
        // A 13 pt line, 4 pt of padding and a 1 pt border above and below.
        height: 13. * PHI + 10.,
    },
];

fn read(file: &str) -> String {
    std::fs::read_to_string(format!("{SRC}{file}")).unwrap_or_else(|e| panic!("{file}: {e}"))
}

/// The radius of the first `.rounded(px(<n>))` within 40 lines after
/// `anchor` in `text` (the source as it was before the tokens).
fn radius_after(text: &str, anchor: &str) -> Result<f32, String> {
    let window = after(text, anchor)?;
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

/// The 40 lines from `anchor` on.
fn after(text: &str, anchor: &str) -> Result<String, String> {
    let at = text
        .find(anchor)
        .ok_or_else(|| format!("anchor {anchor:?} is gone; update the row"))?;
    Ok(text[at..].lines().take(40).collect::<Vec<_>>().join("\n"))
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

/// Every built-in theme × platform × nesting whose child is rounder than
/// the law allows, as `<theme> | <nesting> | <platform>` →
/// `r <r> > <bound> (R <R>, d ≥ <d>)`.
fn violations() -> BTreeMap<String, String> {
    let t = builtins();
    let mut bad = BTreeMap::new();
    for n in NESTINGS {
        for (file, anchor) in [
            (n.parent_file, n.parent_anchor),
            (n.inset_file, n.inset_anchor),
        ] {
            assert!(
                read(file).contains(anchor),
                "{}: {file} no longer has {anchor:?}; update the row",
                n.what
            );
        }
        let near = after(&read(n.child_file), n.child_anchor)
            .unwrap_or_else(|e| panic!("{}: {}: {e}", n.what, n.child_file));
        assert!(
            near.contains(n.token),
            "{}: {} no longer draws {} after {:?}; update the row",
            n.what,
            n.child_file,
            n.token,
            n.child_anchor
        );
        for id in t.registry.ids() {
            for (platform, mac) in [("macos", true), ("windows", false)] {
                let radii = t.get(&id).radii_on(mac);
                // A capsule isn't a nested corner.
                let Some(r) = (n.child)(&radii).pt() else {
                    continue;
                };
                if is_capsule(r, n.height) {
                    continue;
                }
                let Some(big) = (n.parent)(&radii).pt() else {
                    continue;
                };
                let most = bound(big, n.d_min);
                if r > most + SLACK {
                    bad.insert(
                        format!("{id} | {} | {platform}", n.what),
                        format!("r {r} > {most} (R {big}, d ≥ {})", n.d_min),
                    );
                }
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
    // As Windows draws portolan's card: its own 2 pt sheet corner.
    let portolan = builtins().get("portolan").radii_on(false);
    let big = (chip.parent)(&portolan).pt().expect("a corner");
    assert_eq!(big, 2.);
    assert!(r > bound(big, 0.) + SLACK, "rounder than the parent itself");
    assert!(r > bound(big, chip.d_min) + SLACK);
    // The token in its place holds the law.
    let now = (chip.child)(&portolan).pt().expect("a corner");
    assert!(now <= bound(big, chip.d_min) + SLACK, "{now}");
}
