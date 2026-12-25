//! The concentric radius system (HIG plan 03:L-A): every corner blyg-app
//! draws is a [`Radius`] from the theme's [`Radii`] (`theme.rs`), drawn
//! through `theme_ext::Round`. Here:
//!
//! - the scan: no GPUI `rounded*` call outside `theme.rs`/`theme_ext.rs`
//!   (clippy refuses them too, test code included; this scan names every
//!   site at once, and holds the ban's list against GPUI's methods);
//! - the derivation: the plain look keeps its corners, square themes stay
//!   square, a nested corner is `max(R − d, 0)`, and the window's corner is
//!   the one measured.
//!
//! Which nestings are concentric is O4's (`hig_visual_tests/concentric_tests.rs`).

use crate::hig_scan_tests::{Found, hits_in, method_calls};
use crate::theme::{Radii, Radius, WINDOW_RADIUS_MACOS, builtins};

/// GPUI's corner methods (gpui-pre-macros `styles.rs`,
/// `border_radius_style_methods`): each prefix takes a length, and each
/// with each suffix is a fixed size.
const PREFIXES: &[&str] = &[
    "rounded",
    "rounded_t",
    "rounded_b",
    "rounded_r",
    "rounded_l",
    "rounded_tl",
    "rounded_tr",
    "rounded_bl",
    "rounded_br",
];
const SUFFIXES: &[&str] = &["none", "xs", "sm", "md", "lg", "xl", "2xl", "3xl", "full"];

fn gpui_corner_methods() -> Vec<String> {
    PREFIXES
        .iter()
        .flat_map(|p| {
            std::iter::once(p.to_string()).chain(SUFFIXES.iter().map(move |s| format!("{p}_{s}")))
        })
        .collect()
}

/// The files a raw corner may be drawn in: the theme's radii, and the one
/// impl that turns a [`Radius`] into GPUI's corner.
const ALLOWED: &[&str] = &["theme.rs", "theme_ext.rs"];

fn raw_corners(_orig: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for name in gpui_corner_methods() {
        for pos in method_calls(code, &name) {
            out.push(Found {
                pos,
                key: String::new(),
                what: format!(".{name}(…): draw a corner with theme_ext::Round and a Radius from theme.radii()"),
            });
        }
    }
    out
}

fn raw_corner_sites(sources: &[(String, String)]) -> Vec<String> {
    let mut out: Vec<String> = sources
        .iter()
        .filter(|(file, _)| !ALLOWED.contains(&file.as_str()))
        .flat_map(|(file, src)| hits_in(file, src, raw_corners))
        .map(|h| format!("{}:{}: {}", h.file, h.line, h.what))
        .collect();
    out.sort();
    out
}

#[test]
fn no_corner_is_drawn_outside_the_theme() {
    let bad = raw_corner_sites(&crate::key_handlers_tests::crate_sources());
    assert!(
        bad.is_empty(),
        "{} raw corners (HIG plan 03:L-A):\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// The scan bites on the capture chip as it was before L-A.
#[test]
fn the_scan_catches_the_capture_chip() {
    let was = r#"fn clip_chip() { div().px(px(7.)).py(px(1.)).rounded(px(9.)).border_1() }"#;
    let bad = raw_corner_sites(&[("capture.rs".into(), was.into())]);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].starts_with("capture.rs:1: .rounded("), "{bad:?}");
    // …and leaves the theme's own files alone.
    assert!(raw_corner_sites(&[("theme_ext.rs".into(), was.into())]).is_empty());
}

/// Clippy refuses every GPUI corner method, so a new one fails the build
/// before this scan runs.
#[test]
fn clippy_refuses_every_gpui_corner_method() {
    let toml = include_str!("../clippy.toml");
    let missing: Vec<String> = gpui_corner_methods()
        .into_iter()
        .filter(|m| !toml.contains(&format!("\"gpui::Styled::{m}\"")))
        .collect();
    assert!(
        missing.is_empty(),
        "clippy.toml doesn't ban: {}",
        missing.join(", ")
    );
}

fn radii(id: &str) -> Radii {
    builtins().get(id).radii()
}

fn pt(r: Radius) -> f32 {
    r.pt().unwrap_or_else(|| panic!("{r:?} is a capsule"))
}

/// The plain look (`radius` 8, `sheet.radius` 12) keeps the corners it
/// drew before the tokens.
#[test]
fn the_plain_look_keeps_its_corners() {
    let r = radii("light");
    let want = [
        ("row", r.row, 8.),
        ("field", r.field, 8.),
        ("popover", r.popover, 8.),
        ("quote", r.quote, 6.),
        ("control", r.control, 6.),
        ("button", r.button, 5.),
        ("small", r.small, 4.),
        ("mark", r.mark, 2.),
        ("sheet", r.sheet, 12.),
        ("toast", r.toast, 8.),
        ("tip", r.tip, 6.),
        ("kbd", r.kbd, 5.),
    ];
    for (what, got, v) in want {
        assert_eq!(pt(got), v, "{what}");
    }
    assert_eq!(r.bar_group, Radius::Capsule, "a round theme's bar buttons");
    assert_eq!(r.pill, Radius::Capsule, "a round theme's pill buttons");
}

/// A square theme stays square: portolan's `radius` is 0, so every corner
/// that scales with it, and every one nested in a square parent, is 0.
#[test]
fn square_themes_stay_square() {
    let r = radii("portolan");
    for (what, got) in [
        ("row", r.row),
        ("field", r.field),
        ("popover", r.popover),
        ("quote", r.quote),
        ("control", r.control),
        ("button", r.button),
        ("small", r.small),
        ("mark", r.mark),
        ("bar_group", r.bar_group),
        ("pill", r.pill),
        ("menu_row", r.menu_row),
        ("palette_row", r.palette_row),
    ] {
        assert_eq!(got, Radius::SQUARE, "portolan {what}");
    }
    let f = radii("fortress");
    for (what, got) in [
        ("row", f.row),
        ("control", f.control),
        ("button", f.button),
        ("bar_group", f.bar_group),
        ("menu_row", f.menu_row),
        ("palette_row", f.palette_row),
    ] {
        assert!(pt(got) <= 2., "fortress {what}: {got:?}");
    }
}

#[test]
fn a_nested_corner_is_its_parents_less_the_inset() {
    assert_eq!(Radius::Pt(12.).inside(8.), Radius::Pt(4.));
    assert_eq!(Radius::Pt(4.).inside(8.), Radius::SQUARE);
    assert_eq!(Radius::Capsule.inside(8.), Radius::Capsule);
    assert_eq!(Radius::Pt(6.).at_most(Radius::Pt(4.)), Radius::Pt(4.));
    assert_eq!(Radius::Capsule.at_most(Radius::Pt(4.)), Radius::Pt(4.));
    for id in builtins().registry.ids() {
        let r = radii(&id);
        assert_eq!(r.menu_row, r.popover.inside(crate::theme::MENU_PAD), "{id}");
        assert_eq!(
            r.palette_row,
            r.sheet.inside(crate::theme::PALETTE_PAD),
            "{id}"
        );
        assert_eq!(
            r.capture_inner,
            r.capture_panel.inside(crate::theme::CAPTURE_FOOTER_PAD),
            "{id}"
        );
    }
}

/// The window's corner is what spike L0 measured on macOS 27.2.1, the same
/// in every theme.
#[test]
fn the_window_corner_is_the_measured_one() {
    assert_eq!(WINDOW_RADIUS_MACOS, 16.);
    for id in builtins().registry.ids() {
        let w = radii(&id).window;
        if cfg!(target_os = "macos") {
            assert_eq!(w, Radius::Pt(16.), "{id}");
        } else {
            assert!(w.pt().is_some(), "{id}");
        }
    }
}
