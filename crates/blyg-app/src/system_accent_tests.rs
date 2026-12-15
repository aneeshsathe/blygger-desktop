//! HIG 03:M-H: the system's accent colour, how it is read (`system_accent`),
//! the dev flag over it, and which themes take it. No test reads this
//! machine's accent: `a11y_display::system()` has none in tests, and each
//! test forces or passes its own. That any accent reads in every look is
//! `hig_visual_tests/accent_tests.rs`.

use std::ffi::OsString;
use std::sync::Arc;

use blyg_core::config::theme::{AccentChoice, Family, Rgba};
use gpui_kit::WindowAppearance;

use crate::a11y_display::{self, Display};
use crate::dev_flags::{CLASSES, Class, DevFlags};
use crate::prefs::Prefs;
use crate::system_accent::{SystemAccent, after_read, from_tints};
use crate::theme::{Theme, Themes, builtins, hsla, reader_theme_css};

const PURPLE: Rgba = Rgba(0x953d96ff);
const GREEN: Rgba = Rgba(0x225533ff);

fn parse(value: Option<&str>) -> Result<DevFlags, String> {
    DevFlags::parse(&|k| {
        (k == "BLYGGER_SYSTEM_ACCENT")
            .then(|| value.map(OsString::from))
            .flatten()
    })
}

fn pick(id: &str, choice: Option<AccentChoice>, accent: Option<SystemAccent>) -> Arc<Theme> {
    pick_in(builtins(), id, choice, accent)
}

fn pick_in(
    themes: &Themes,
    id: &str,
    choice: Option<AccentChoice>,
    accent: Option<SystemAccent>,
) -> Arc<Theme> {
    let prefs = Prefs {
        theme: id.into(),
        accent: choice,
        ..Prefs::default()
    };
    let d = Display {
        accent,
        ..Display::default()
    };
    themes.pick_for(&prefs, WindowAppearance::Light, d, true)
}

/// `BLYGGER_SYSTEM_ACCENT`: a colour, or `multicolor` for none; unset
/// follows the system; anything else is an error naming the variable. It is
/// read in every build, like the other display flags.
#[test]
fn the_accent_is_a_dev_flag() {
    assert_eq!(parse(None).unwrap().system_accent, None);
    assert_eq!(
        parse(Some("#953d96")).unwrap().system_accent,
        Some(Some(SystemAccent::same(PURPLE)))
    );
    for none in ["multicolor", "Multicolor", "multicolour", " Multicolour "] {
        assert_eq!(parse(Some(none)).unwrap().system_accent, Some(None));
    }
    let e = parse(Some("purple")).unwrap_err();
    assert!(e.contains("BLYGGER_SYSTEM_ACCENT"), "{e}");
    assert!(CLASSES.contains(&("BLYGGER_SYSTEM_ACCENT", Class::Always)));
}

/// The flag wins over the system either way, and tests have no system
/// accent to start from.
#[test]
fn the_flag_wins_over_the_system() {
    assert_eq!(a11y_display::system().accent, None, "no machine's accent");
    let sys = Display {
        accent: Some(SystemAccent::same(GREEN)),
        ..Display::default()
    };
    let with = |v| a11y_display::with_flags(sys, &parse(v).unwrap()).accent;
    assert_eq!(with(None), sys.accent);
    assert_eq!(with(Some("multicolor")), None);
    assert_eq!(with(Some("#953d96")), Some(SystemAccent::same(PURPLE)));
}

/// Windows: a read that fails leaves the accent as it was last read, rather
/// than dropping to the theme's own until the next one works.
#[test]
fn a_failed_read_keeps_the_last_accent() {
    let last = Some(SystemAccent::same(PURPLE));
    let now = Some(SystemAccent::same(GREEN));
    assert_eq!(after_read(last, None), last, "couldn't be read");
    assert_eq!(after_read(last, Some(now)), now);
    assert_eq!(after_read(last, Some(None)), None, "macOS's Multicolour");
    assert_eq!(after_read(None, None), None, "never read");
}

/// AppKit is asked on the main thread alone: the watcher reads the settings
/// before any other thread can be the first to want them, and a read off
/// the main thread is refused.
#[test]
fn the_accent_is_read_on_the_main_thread() {
    let watch = include_str!("a11y_display.rs")
        .split("pub fn watch(")
        .nth(1)
        .expect("watch");
    let primed = watch.find("system();").expect("watch reads the settings");
    assert!(primed < watch.find("cx.spawn").unwrap(), "first");
    let mac = include_str!("system_accent.rs")
        .split("mod mac {")
        .nth(1)
        .expect("the macOS reader");
    assert!(mac.contains("MainThreadMarker::new()?"));
}

/// macOS: a tint made with a preferred colour takes that colour only while
/// the setting is Multicolour, so two tints that differ mean Multicolour
/// and two that agree are the chosen accent.
#[test]
fn two_tints_tell_multicolour_from_a_chosen_accent() {
    assert_eq!(from_tints(Some(PURPLE), Some(GREEN)), None);
    assert_eq!(from_tints(Some(PURPLE), Some(PURPLE)), Some(PURPLE));
    assert_eq!(from_tints(None, Some(PURPLE)), None);
    assert_eq!(from_tints(None, None), None);
}

/// The readers ask the documented APIs, macOS by notification, and neither
/// the undocumented defaults key nor the registry.
#[test]
fn the_accent_is_read_through_documented_apis() {
    let reader = include_str!("system_accent.rs");
    for needle in [
        "tintConfigurationWithPreferredColor",
        "equivalentContentTintColor",
        "UIColorType::Accent",
    ] {
        assert!(reader.contains(needle), "system_accent.rs uses {needle}");
    }
    assert!(!reader.contains("AppleAccentColor"));
    assert!(include_str!("a11y_display.rs").contains("NSSystemColorsDidChangeNotification"));
}

/// Unset in the config: the plain themes take the system's accent, the
/// others keep their own; with no system accent (Multicolour) every theme
/// is its own.
#[test]
fn the_plain_themes_follow_by_default() {
    let t = builtins();
    for id in t.registry.ids() {
        let own = t.get(&id);
        let got = pick(&id, None, Some(SystemAccent::same(PURPLE)));
        if own.family == Family::Plain {
            assert_ne!(got.palette.accent, own.palette.accent, "{id} follows");
        } else {
            assert!(Arc::ptr_eq(&got, &own), "{id} keeps its brand accent");
        }
        assert!(
            Arc::ptr_eq(&pick(&id, None, None), &own),
            "{id}: multicolour"
        );
    }
}

/// `color-accent = system` makes any theme follow, back to its own accent
/// at Multicolour; a colour wins over the system in every theme.
#[test]
fn the_config_decides_over_the_theme() {
    let t = builtins();
    let sys = Some(SystemAccent::same(PURPLE));
    for id in t.registry.ids() {
        let own = t.get(&id);
        let system = pick(&id, Some(AccentChoice::System), sys);
        assert_ne!(system.palette.accent, own.palette.accent, "{id}");
        let multi = pick(&id, Some(AccentChoice::System), None);
        assert!(Arc::ptr_eq(&multi, &own), "{id}: multicolour");
        let mine = Some(AccentChoice::Color(GREEN));
        assert_eq!(
            pick(&id, mine, sys).palette,
            pick(&id, mine, None).palette,
            "{id}: the system has no say"
        );
        assert_ne!(pick(&id, mine, sys).palette, system.palette, "{id}");
    }
}

/// macOS's accents differ a little in light and dark: a theme takes the
/// one for its own ground.
#[test]
fn a_theme_takes_the_accent_for_its_ground() {
    let a = SystemAccent {
        light: GREEN,
        dark: Rgba(0xff9fa5ff),
    };
    assert_eq!(pick("light", None, Some(a)).palette.accent, hsla(a.light));
    assert_eq!(pick("dark", None, Some(a)).palette.accent, hsla(a.dark));
}

/// A look with an accent is built once too, and again only for another
/// colour.
#[test]
fn a_look_with_an_accent_is_built_once() {
    let themes = Themes::load(None);
    let with = |c| pick_in(&themes, "light", None, Some(SystemAccent::same(c)));
    let first = with(PURPLE);
    assert!(Arc::ptr_eq(&first, &with(PURPLE)));
    assert_ne!(with(GREEN).palette.accent, first.palette.accent);
    assert_eq!(with(PURPLE).palette, first.palette);
}

/// The reader's page for Paper and Ink is the fallback stylesheet's
/// colours: with an accent over the theme its links and selected text take
/// that accent, and without one nothing changes.
#[test]
fn the_plain_reader_takes_the_accent() {
    let own = reader_theme_css(&builtins().get("light"));
    assert!(own.contains("--accent: #a4271b"), "{own}");
    let css = reader_theme_css(&pick("light", None, Some(SystemAccent::same(PURPLE))));
    assert!(css.starts_with(&own), "the same page: {css}");
    assert!(css[own.len()..].contains("--accent: #953d96"), "{css}");
    assert!(css[own.len()..].contains("--selection: "), "{css}");
}
