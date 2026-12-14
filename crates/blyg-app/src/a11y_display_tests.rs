//! HIG 03:M-D and M-E: the system's display settings (Reduce Transparency,
//! Increase Contrast, Differentiate Without Colour, Reduce Motion) are read
//! in one place, `a11y_display`, which the dev flags override and the
//! tests force; Reduce Transparency makes every chrome surface opaque.

use std::ffi::OsString;

use gpui_kit::Hsla;

use crate::a11y_display::{self, Display};
use crate::dev_flags::{CLASSES, Class, DevFlags};
use crate::theme::{Palette, builtins};

fn parse(vars: &[(&str, &str)]) -> DevFlags {
    DevFlags::parse(&|k| {
        vars.iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| OsString::from(v))
    })
    .unwrap()
}

/// `BLYGGER_REDUCE_TRANSPARENCY` and `BLYGGER_INCREASE_CONTRAST` read as
/// `BLYGGER_REDUCE_MOTION` does: set is on unless it is `0`; unset follows
/// the system.
#[test]
fn the_display_settings_are_dev_flags() {
    let f = parse(&[
        ("BLYGGER_REDUCE_TRANSPARENCY", "1"),
        ("BLYGGER_INCREASE_CONTRAST", "0"),
    ]);
    assert_eq!(f.reduce_transparency, Some(true));
    assert_eq!(f.increase_contrast, Some(false));
    let none = parse(&[]);
    assert_eq!(
        (none.reduce_transparency, none.increase_contrast),
        (None, None)
    );
    for name in ["BLYGGER_REDUCE_TRANSPARENCY", "BLYGGER_INCREASE_CONTRAST"] {
        assert!(
            CLASSES.contains(&(name, Class::Always)),
            "{name} is read in every build"
        );
    }
}

/// A dev flag wins over the system's setting, either way; unset, the
/// system's stands. Reduce Motion's flag goes through the same reader.
#[test]
fn a_dev_flag_wins_over_the_system() {
    let on = Display {
        reduce_transparency: true,
        increase_contrast: true,
        differentiate_without_color: true,
        reduce_motion: true,
    };
    let off = Display::default();
    let flags = parse(&[
        ("BLYGGER_REDUCE_TRANSPARENCY", "1"),
        ("BLYGGER_INCREASE_CONTRAST", "1"),
        ("BLYGGER_REDUCE_MOTION", "1"),
    ]);
    let got = a11y_display::with_flags(off, &flags);
    assert!(got.reduce_transparency && got.increase_contrast && got.reduce_motion);
    assert!(!got.differentiate_without_color, "no flag: the system's");
    let flags = parse(&[
        ("BLYGGER_REDUCE_TRANSPARENCY", "0"),
        ("BLYGGER_INCREASE_CONTRAST", "0"),
    ]);
    let got = a11y_display::with_flags(on, &flags);
    assert!(!got.reduce_transparency && !got.increase_contrast);
    assert!(got.differentiate_without_color && got.reduce_motion);
    assert_eq!(a11y_display::with_flags(on, &parse(&[])), on);
}

/// Tests read no machine's settings: everything is off until a test forces
/// it, and a forced setting holds on its thread until its guard drops.
#[test]
fn a_forced_setting_holds_until_its_guard_drops() {
    assert_eq!(a11y_display::get(), Display::default());
    {
        let _g = a11y_display::force(Display {
            reduce_transparency: true,
            ..Display::default()
        });
        assert!(a11y_display::reduce_transparency());
        assert!(!a11y_display::get().increase_contrast);
        {
            let _h = a11y_display::force(Display {
                increase_contrast: true,
                ..Display::default()
            });
            assert!(a11y_display::get().increase_contrast);
            assert!(!a11y_display::reduce_transparency());
        }
        assert!(
            a11y_display::reduce_transparency(),
            "the outer guard's again"
        );
    }
    assert_eq!(a11y_display::get(), Display::default());
}

/// One reader: Reduce Motion is no longer read by `delight.rs` itself, and
/// the reader asks for each setting, on each platform, and listens for
/// changes on macOS.
#[test]
fn the_settings_are_read_in_one_place() {
    let delight = include_str!("delight.rs");
    assert!(
        !delight.contains("accessibilityDisplayShouldReduceMotion"),
        "delight.rs reads Reduce Motion through a11y_display"
    );
    assert!(delight.contains("a11y_display::"));
    let reader = include_str!("a11y_display.rs");
    for needle in [
        "accessibilityDisplayShouldReduceTransparency",
        "accessibilityDisplayShouldIncreaseContrast",
        "accessibilityDisplayShouldDifferentiateWithoutColor",
        "accessibilityDisplayShouldReduceMotion",
        "NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification",
        "EnableTransparency",
        "SPI_GETHIGHCONTRAST",
    ] {
        assert!(reader.contains(needle), "a11y_display.rs reads {needle}");
    }
}

/// `surface`: a fill as drawn, or under Reduce Transparency laid over its
/// ground and drawn opaque.
#[test]
fn a_surface_goes_opaque_under_reduce_transparency() {
    let page = Palette::light().bg;
    let veil = gpui_kit::black().opacity(0.2);
    assert_eq!(a11y_display::surface(veil, page), veil);
    let _g = a11y_display::force(Display {
        reduce_transparency: true,
        ..Display::default()
    });
    let flat = a11y_display::surface(veil, page);
    assert_eq!(flat.a, 1.0);
    assert!(
        crate::theme::contrast(flat, page) > 1.2,
        "a veil, flattened: darker than the page"
    );
    let solid = Palette::light().ink;
    assert_eq!(a11y_display::surface(solid, page), solid, "opaque stays");
}

/// Every chrome surface's ground: toolbar groups (an active or hovered
/// button), sheets, cards and popovers, toasts and tooltips, the veils
/// behind a modal card, the capture panel, and what follows the pointer
/// on a drag.
fn chrome_grounds(p: &Palette) -> Vec<(&'static str, Hsla)> {
    vec![
        ("sheet", p.sheet_ground()),
        ("popover", p.popover_ground()),
        ("toast", p.toast_ground()),
        ("tooltip", p.tip().0),
        ("scrim", p.scrim()),
        (
            "profile veil",
            p.veil(gpui_kit::black().opacity(if p.dark { 0.35 } else { 0.18 })),
        ),
        ("tour veil", p.veil(p.shadow.opacity(0.25))),
        ("toolbar hover", p.on_bar().bar_hover()),
        ("drag chip", crate::theme_ext::drag_chip_ground()),
    ]
}

/// Under Reduce Transparency every chrome surface draws an opaque ground,
/// in every built-in theme and a user theme whose toast and page are
/// translucent; without it the veils are still see-through (so the flag
/// is what changed them).
#[test]
fn every_chrome_surface_is_opaque_under_reduce_transparency() {
    let mut r = blyg_core::config::theme::Registry::builtin();
    r.add_user(
        "glassy",
        "base = light\ncolor-toast = #22222280\ncolor-bg = #fffff8c0\n",
        std::path::Path::new("glassy"),
    );
    let themes = crate::theme::Themes::new(r);
    let mut ids = builtins().registry.ids();
    ids.push("glassy".into());
    let see_through = chrome_grounds(&Palette::light())
        .into_iter()
        .filter(|(_, c)| c.a < 1.0)
        .count();
    assert!(
        see_through >= 3,
        "the veils and the drag chip are translucent"
    );
    let _g = a11y_display::force(Display {
        reduce_transparency: true,
        ..Display::default()
    });
    let mut bad = Vec::new();
    for id in ids {
        let t = themes.get(&id);
        assert_eq!(t.id, id);
        for (what, c) in chrome_grounds(&t.palette) {
            if c.a < 1.0 {
                bad.push(format!("{id} | {what}: alpha {}", c.a));
            }
        }
    }
    assert!(bad.is_empty(), "translucent chrome:\n{}", bad.join("\n"));
    assert!(
        crate::theme::tip_style().bg.a >= 1.0,
        "the tooltip before a theme is set"
    );
}

/// The listed surfaces take their ground from those helpers: no chrome
/// file fills a ground with a raw translucent black or shadow, which
/// Reduce Transparency would miss.
#[test]
fn chrome_files_draw_their_grounds_through_the_helpers() {
    let files: &[(&str, &str)] = &[
        ("trails.rs", include_str!("trails.rs")),
        ("tray.rs", include_str!("tray.rs")),
        ("reading/sources.rs", include_str!("reading/sources.rs")),
        ("profiles/view.rs", include_str!("profiles/view.rs")),
        (
            "onboarding/tutorial.rs",
            include_str!("onboarding/tutorial.rs"),
        ),
        ("onboarding/mod.rs", include_str!("onboarding/mod.rs")),
        ("toolbar.rs", include_str!("toolbar.rs")),
        ("app/chrome.rs", include_str!("app/chrome.rs")),
        ("capture.rs", include_str!("capture.rs")),
        ("theme_ext.rs", include_str!("theme_ext.rs")),
    ];
    let raw = [
        ".bg(gpui_kit::black().opacity(",
        ".bg(black().opacity(",
        ".bg(p.shadow.opacity(",
        ".bg(p.toast)",
        "p.ink.opacity(0.1))",
    ];
    let mut bad = Vec::new();
    for (name, text) in files {
        for r in raw {
            if text.contains(r) {
                bad.push(format!("{name}: {r}"));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "raw translucent grounds:\n{}",
        bad.join("\n")
    );
}

/// Differentiate Without Colour: an unread and an edited row's marks are
/// told apart by shape, not by colour alone; with it off the theme's own
/// marker stands.
#[test]
fn unread_marks_have_shapes_without_colour() {
    use crate::ax_marks::{DotShape, unread_shape};
    assert_eq!(unread_shape(false), None);
    assert_eq!(unread_shape(true), None);
    let _g = a11y_display::force(Display {
        differentiate_without_color: true,
        ..Display::default()
    });
    let (unread, edited) = (unread_shape(false), unread_shape(true));
    assert_eq!(unread, Some(DotShape::Filled));
    assert_eq!(edited, Some(DotShape::Centre));
    assert_ne!(unread, edited);
}
