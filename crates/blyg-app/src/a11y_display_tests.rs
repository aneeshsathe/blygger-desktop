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
        accent: None,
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

/// Tests read no machine's settings: the system's are all off, whatever
/// the machine or the shell set; a forced setting holds on its thread
/// until its guard drops, and then the dev flags over the system stand
/// again.
#[test]
fn a_forced_setting_holds_until_its_guard_drops() {
    assert_eq!(a11y_display::system(), Display::default());
    let unforced = || a11y_display::with_flags(a11y_display::system(), crate::dev_flags::get());
    assert_eq!(a11y_display::get(), unforced());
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
    assert_eq!(a11y_display::get(), unforced());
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
    let _off = a11y_display::force(Display::default());
    let page = Palette::light().bg;
    let wash = gpui_kit::black().opacity(0.2);
    assert_eq!(a11y_display::surface(wash, page), wash);
    let _g = a11y_display::force(Display {
        reduce_transparency: true,
        ..Display::default()
    });
    let flat = a11y_display::surface(wash, page);
    assert_eq!(flat.a, 1.0);
    assert!(
        crate::theme::contrast(flat, page) > 1.2,
        "a wash, laid solid: darker than the page"
    );
    let solid = Palette::light().ink;
    assert_eq!(a11y_display::surface(solid, page), solid, "opaque stays");
}

/// Every floating chrome surface's ground, all of which carry text:
/// toolbar groups (a hovered button), sheets, cards and popovers, toasts
/// and tooltips, the capture panel, and what follows the pointer on a
/// drag.
fn chrome_grounds(p: &Palette) -> Vec<(&'static str, Hsla)> {
    vec![
        ("sheet", p.sheet_ground()),
        ("popover", p.popover_ground()),
        ("toast", p.toast_ground()),
        ("tooltip", p.tip().0),
        ("toolbar hover", p.on_bar().bar_hover()),
        ("drag chip", crate::theme_ext::drag_chip_ground()),
    ]
}

/// The veils behind a modal card: dims with no text on them.
fn veils(p: &Palette) -> Vec<(&'static str, Hsla)> {
    vec![
        ("scrim", p.scrim()),
        (
            "profile veil",
            p.veil(gpui_kit::black().opacity(if p.dark { 0.35 } else { 0.18 })),
        ),
        ("tour veil", p.veil(p.shadow.opacity(0.25))),
    ]
}

/// A veil carries no text and is no material, so under Reduce
/// Transparency it stays a translucent dim: flattened, it hid the whole
/// app behind every modal card (03:M-E, as decided).
#[test]
fn veils_stay_translucent_dims_under_reduce_transparency() {
    let _g = a11y_display::force(Display {
        reduce_transparency: true,
        ..Display::default()
    });
    for id in builtins().registry.ids() {
        let p = builtins().get(&id).palette;
        for (what, c) in veils(&p) {
            assert!(c.a < 1.0, "{id} | {what}: a veil was flattened");
            assert!(c.a > 0.0, "{id} | {what}: a veil still dims");
        }
    }
}

/// The toolbar's hovered button stands apart from the bar it sits on, as
/// a wash toward the bar's ink, with Reduce Transparency on or off. (Laid
/// on the page instead of the bar, it vanished on Portolan and Shola, at
/// 1.02:1 and 1.05:1, and went lighter than the bar on Kumiko.)
#[test]
fn the_toolbar_hover_stands_apart_from_the_bar() {
    use crate::theme::{contrast, mix};
    let mut bad = Vec::new();
    for rt in [false, true] {
        let _g = a11y_display::force(Display {
            reduce_transparency: rt,
            ..Display::default()
        });
        for id in builtins().registry.ids() {
            let p = builtins().get(&id).palette;
            let bar = p.on_bar();
            let h = bar.bar_hover();
            let drawn = mix(p.bar, Hsla { a: 1.0, ..h }, h.a);
            let ink = Hsla { a: 1.0, ..bar.ink };
            let apart = contrast(drawn, p.bar);
            if apart < 1.08 {
                bad.push(format!("{id} (rt {rt}): {apart:.2} from the bar"));
            }
            if contrast(ink, drawn) > contrast(ink, p.bar) {
                bad.push(format!("{id} (rt {rt}): moves away from the bar's ink"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Under Reduce Transparency every floating chrome surface draws an
/// opaque ground, in every built-in theme and a user theme whose toast, page
/// and selected row are translucent, in front and behind another window;
/// without it the hover and the drag chip are still
/// see-through (so the flag is what changed them).
#[test]
fn every_chrome_surface_is_opaque_under_reduce_transparency() {
    let mut r = blyg_core::config::theme::Registry::builtin();
    r.add_user(
        "glassy",
        "base = light\ncolor-toast = #22222280\ncolor-bg = #fffff8c0\ncolor-sel = #00000010\n",
        std::path::Path::new("glassy"),
    );
    let themes = crate::theme::Themes::new(r);
    let mut ids = builtins().registry.ids();
    ids.push("glassy".into());
    let _off = a11y_display::force(Display::default());
    let see_through = chrome_grounds(&Palette::light())
        .into_iter()
        .filter(|(_, c)| c.a < 1.0)
        .count();
    assert!(
        see_through >= 2,
        "the hover and the drag chip are translucent"
    );
    let _g = a11y_display::force(Display {
        reduce_transparency: true,
        ..Display::default()
    });
    let mut bad = Vec::new();
    for id in ids {
        // In front and behind another window (03:M-G), with Increase
        // Contrast off and on.
        for (increase_contrast, active) in
            [(false, true), (false, false), (true, true), (true, false)]
        {
            let prefs = crate::prefs::Prefs {
                theme: id.clone(),
                ..crate::prefs::Prefs::default()
            };
            let display = Display {
                increase_contrast,
                ..a11y_display::get()
            };
            let look = gpui_kit::WindowAppearance::Light;
            let t = themes.pick_for(&prefs, look, display, active);
            assert_eq!(t.id, id);
            let p = &t.palette;
            let mut grounds = chrome_grounds(p);
            if increase_contrast {
                // Increase Contrast's selections are solid as well.
                grounds.extend([
                    ("selected row", p.sel),
                    ("selected row on the page", p.page_sel()),
                    ("chosen menu row", p.pick()),
                    ("active title-bar button", p.on_bar().sel),
                    ("focused list row", p.focus_sel()),
                    ("focused sources row", p.on_side().focus_wash()),
                    ("selected text", p.text_selection),
                ]);
            }
            for (what, c) in grounds {
                if c.a < 1.0 {
                    bad.push(format!(
                        "{id} (increased {increase_contrast}, active {active}) | {what}: alpha {}",
                        c.a
                    ));
                }
            }
        }
    }
    assert!(bad.is_empty(), "translucent chrome:\n{}", bad.join("\n"));
    assert!(
        crate::theme::tip_style().bg.a >= 1.0,
        "the tooltip before a theme is set"
    );
}

/// Increase Contrast's palette is settled: taken again, nothing moves
/// (its rounds ended because they converged, not because they ran out),
/// for every built-in and some faint user themes.
#[test]
fn the_increased_palette_is_settled() {
    let mut r = blyg_core::config::theme::Registry::builtin();
    let files = [
        (
            "faint-light",
            "base = light\ncolor-muted = #d8d4ca\ncolor-line = #f4f2ea\n",
        ),
        (
            "faint-dark",
            "base = dark\ncolor-muted = #3a3732\ncolor-accent = #3a2a8f\n",
        ),
        (
            "mid-chrome",
            "base = light\ncolor-bar = #7a8a5a\ncolor-bar-ink = #9aa080\n\
             color-status = #8a6a5a\ncolor-side = #6a7a8a\ncolor-sel = #8a8a8a\n",
        ),
    ];
    for (id, text) in files {
        r.add_user(id, text, std::path::Path::new(id));
    }
    let themes = crate::theme::Themes::new(r);
    let mut ids = builtins().registry.ids();
    ids.extend(files.iter().map(|(id, _)| id.to_string()));
    for id in ids {
        let once = themes.get(&id).palette.increased();
        assert_eq!(once.increased(), once, "{id}: still moving");
    }
}

/// Differentiate Without Colour: an unread and an edited row's marks are
/// told apart by shape, not by colour alone; with it off the theme's own
/// marker stands.
#[test]
fn unread_marks_have_shapes_without_colour() {
    use crate::ax_marks::DotShape;
    let light = builtins().get("light");
    let unread_shape = |edited| crate::ax_marks::unread_shape(edited, &light, &light.palette);
    let _off = a11y_display::force(Display::default());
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
