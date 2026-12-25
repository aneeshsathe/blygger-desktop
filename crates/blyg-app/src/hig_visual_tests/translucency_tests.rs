//! O6, Reduce Transparency's half (03:M-E): a ground drawn under text in
//! floating chrome is opaque when the system asks for it. Floating chrome
//! (sheets, cards, popovers and menus, toasts, tooltips, the capture panel,
//! drag chips, the toolbar's hover) takes its ground from a helper that
//! goes through `a11y_display::surface` (`theme_ext.rs`: `sheet_ground`,
//! `popover_ground`, `toast_ground`, `bar_hover`, `drag_chip_ground`) or
//! draws the material (03:L-C: `bar_group`, `sheet`, `card`, `popover`,
//! `popover_with`, `toast`, `capture_card`), which is its tint made solid
//! (`theme_ext/material_tests.rs`).
//!
//! A scan of blyg-app's non-test sources for every translucent fill
//! written where it is drawn: a `.bg(…)` whose colour has an `.opacity(…)`,
//! an alpha hex (`rgba(0x…)` not ending in `ff`, `hsla(…)` with alpha
//! under 1), or `p.raised()` (the popover ground) used without
//! `popover_ground`. Today's sites are washes over the app's own opaque
//! grounds (a hovered or picked row, a badge, a meter's track), which stay
//! translucent under Reduce Transparency as macOS's own lists do; they are
//! a shrink-only list (`fixtures/hig-translucency-baseline.txt`, by file
//! and colour, with a count). A new translucent fill fails: route it
//! through a helper, or, if it is a wash over the app's own ground, say so
//! in review and add its line. Veils (`Palette::veil`, `scrim`) are dims
//! with no text on them and stay translucent by decision; they aren't
//! matched. `theme.rs`, `theme_ext.rs` and `a11y_display.rs`, which own
//! the helpers, are exempt. Limits: it reads text, so a translucent colour
//! bound to a variable first and passed to `.bg(…)` later isn't seen.

use std::collections::BTreeMap;
use std::path::Path;

const BASELINE: &str = include_str!("../../fixtures/hig-translucency-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-translucency-baseline.txt";

/// The files that own the grounds and the helper.
const EXEMPT: &[&str] = &["theme.rs", "theme_ext.rs", "a11y_display.rs"];

/// An alpha written in hex under `ff` (`rgba(0xRRGGBBAA)`), or an `hsla`
/// literal whose fourth argument is under 1.
fn alpha_literal(arg: &str) -> bool {
    let hex = arg.match_indices("rgba(0x").any(|(i, m)| {
        let digits: String = arg[i + m.len()..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        digits.len() == 8 && !digits.to_ascii_lowercase().ends_with("ff")
    });
    let hsla = arg.match_indices("hsla(").any(|(i, m)| {
        let rest = &arg[i + m.len()..];
        let inner = rest.split(')').next().unwrap_or("");
        inner
            .split(',')
            .nth(3)
            .and_then(|a| {
                a.trim()
                    .trim_end_matches("f32")
                    .trim_end_matches('.')
                    .parse::<f32>()
                    .ok()
            })
            .is_some_and(|a| a < 1.0)
    });
    hex || hsla
}

/// Each translucent `.bg(…)` in `text`, as its colour expression.
fn translucent(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let open = ".bg(";
    let mut from = 0;
    while let Some(at) = text[from..].find(open) {
        let start = from + at + open.len();
        let mut depth = 1;
        let mut end = start;
        for (i, c) in text[start..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                end = start + i;
                break;
            }
        }
        from = end.max(start);
        if end <= start {
            continue;
        }
        let arg: String = text[start..end]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let veil = arg.contains(".veil(") || arg.contains(".scrim()");
        let raised = arg.contains("raised()") && !arg.contains("popover_ground");
        if !veil && (arg.contains(".opacity(") || alpha_literal(&arg) || raised) {
            out.push(arg);
        }
    }
    out
}

fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, usize>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("src is readable")
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        let rel = path
            .strip_prefix(root)
            .expect("under src")
            .to_string_lossy()
            .replace('\\', "/");
        if path.is_dir() {
            if rel != "hig_visual_tests" {
                walk(&path, root, out);
            }
            continue;
        }
        let test_file = rel.ends_with("_tests.rs") || rel.ends_with("/tests.rs");
        if !rel.ends_with(".rs") || test_file || EXEMPT.contains(&rel.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("readable");
        for arg in translucent(super::text_dimming_tests::product(&text)) {
            *out.entry(format!("{rel} | {arg}")).or_default() += 1;
        }
    }
}

fn violations() -> BTreeMap<String, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut counts = BTreeMap::new();
    walk(&root, &root, &mut counts);
    counts
        .into_iter()
        .map(|(k, n)| (k, format!("{n} site{}", if n == 1 { "" } else { "s" })))
        .collect()
}

/// Fewer sites is better.
fn score(figure: &str) -> f32 {
    -crate::hig_ratchet_tests::first_number(figure)
}

#[test]
fn translucent_grounds_go_through_the_helpers() {
    crate::hig_ratchet_tests::Baseline {
        oracle: "O6 translucency",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: crate::hig_ratchet_tests::Measure::Score(score),
    }
    .assert(&crate::hig_ratchet_tests::scored(violations()), "");
}

/// The instances the scan landed on, as they were: the hover card's and
/// the composer popup's raw `raised()` ground (`hover_card.rs`,
/// `composer/assist.rs`), a drag chip's black at 78%; and what it lets
/// through: a veil, the helpers, an opaque hex.
#[test]
fn the_scan_catches_raw_translucent_grounds() {
    assert_eq!(translucent("        .bg(p.raised())\n"), ["p.raised()"]);
    assert_eq!(translucent("        e.bg(p.raised())"), ["p.raised()"]);
    assert_eq!(
        translucent(".bg(gpui_kit::black().opacity(0.78))"),
        ["gpui_kit::black().opacity(0.78)"]
    );
    assert_eq!(translucent(".bg(rgba(0x11223380))"), ["rgba(0x11223380)"]);
    assert_eq!(
        translucent(".bg(hsla(0.1, 0.2, 0.3, 0.5))"),
        ["hsla(0.1, 0.2, 0.3, 0.5)"]
    );
    for fine in [
        ".bg(p.popover_ground())",
        ".bg(p.scrim())",
        ".bg(p.veil(p.shadow.opacity(0.25)))",
        ".bg(rgba(0x112233ff))",
        ".bg(p.sel)",
    ] {
        assert!(translucent(fine).is_empty(), "{fine}");
    }
}
