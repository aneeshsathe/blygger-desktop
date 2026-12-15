//! HIG 03:M-H, the config and theme-file half: `color-accent` in the config
//! file (`system` or a colour), and `color-accent = system` in a theme
//! file, which Paper and Ink ship with and no other built-in does.

use std::path::Path;

use blyg_core::ConfigStore;
use blyg_core::config::theme::{AccentChoice, BUILTIN, Family, Registry, Rgba};

fn config_accent(text: &str) -> (Option<AccentChoice>, usize) {
    let s = ConfigStore::in_memory(text);
    (s.config().color_accent(), s.diagnostics().len())
}

fn registry(text: &str) -> Registry {
    let mut r = Registry::builtin();
    r.add_user("mine", text, Path::new("/tmp/themes/mine"));
    r
}

/// Unset by default (each theme decides); `system` or an opaque colour; a
/// bad value is an error that leaves it unset.
#[test]
fn the_config_key_takes_system_or_a_colour() {
    assert_eq!(config_accent(""), (None, 0));
    assert_eq!(
        config_accent("color-accent = System\n"),
        (Some(AccentChoice::System), 0)
    );
    for (value, want) in [("#2A9D8F", 0x2a9d8fff), ("#abc", 0xaabbccff)] {
        assert_eq!(
            config_accent(&format!("color-accent = {value}\n")),
            (Some(AccentChoice::Color(Rgba(want))), 0),
            "{value}"
        );
    }
    for bad in ["blue", "#12345", "#2a9d8f80", "system #2a9d8f"] {
        assert_eq!(
            config_accent(&format!("color-accent = {bad}\n")),
            (None, 1),
            "{bad}"
        );
    }
}

/// The plain built-ins follow the system; the woody and oceanic ones keep
/// their brand accent. Each still has a colour of its own.
#[test]
fn only_the_plain_builtins_follow_the_system() {
    let r = Registry::builtin();
    for (id, _) in BUILTIN {
        let t = r.resolve(id).unwrap();
        assert_eq!(
            t.accent_follows_system,
            t.family == Family::Plain,
            "{id} ({:?})",
            t.family
        );
    }
    let own = |id: &str| r.resolve(id).unwrap().color("accent");
    assert_eq!(
        own("light"),
        Rgba(0xa4271bff),
        "Paper's red is the fallback"
    );
    assert_eq!(own("dark"), Rgba(0xe0775aff), "Ink's coral is the fallback");
}

/// A theme file follows, or not, by its topmost `color-accent`; `system`
/// may name the colour for when the system has none, and otherwise leaves
/// the one from the layers below.
#[test]
fn a_theme_file_says_whether_it_follows() {
    for (text, follows, own) in [
        ("base = light\n", true, 0xa4271bff),
        ("base = dark\ncolor-accent = #7a5cff\n", false, 0x7a5cffff),
        ("inherit = kumiko\n", false, 0x2e4a78ff),
        (
            "inherit = kumiko\ncolor-accent = system\n",
            true,
            0x2e4a78ff,
        ),
        (
            "inherit = kumiko\ncolor-accent = system #123456\n",
            true,
            0x123456ff,
        ),
    ] {
        let r = registry(text);
        assert!(r.diagnostics.is_empty(), "{text}: {:?}", r.diagnostics);
        let t = r.resolve("mine").unwrap();
        assert_eq!(
            (t.accent_follows_system, t.color("accent")),
            (follows, Rgba(own)),
            "{text}"
        );
    }
    for bad in ["color-accent = system blue\n", "color-bg = system\n"] {
        assert_eq!(registry(bad).diagnostics.len(), 1, "{bad}");
    }
}

/// An accent put over a theme reaches every colour that is the theme's
/// accent (marks, the quote rule, selected text at its own alpha), and no
/// colour the theme chose for itself.
#[test]
fn an_accent_reaches_what_is_made_from_it() {
    let new = Rgba(0x0a7affff);
    let r = Registry::builtin();
    let ink = r.resolve("dark").unwrap();
    let t = ink.with_accent(new);
    for name in ["accent", "side-accent", "quote-rule"] {
        assert!(ink.takes_accent(name), "{name}");
        assert_eq!(t.color(name), new, "{name}");
    }
    assert_eq!(
        t.color("text-selection"),
        Rgba(0x0a7aff40),
        "Ink's selection keeps its alpha"
    );
    for name in ["bg", "ink", "over", "warn", "sel", "edited"] {
        assert!(!ink.takes_accent(name), "{name}");
        assert_eq!(t.color(name), ink.color(name), "{name}");
    }
    let mine = registry("base = light\ncolor-side-accent = #225533\n")
        .resolve("mine")
        .unwrap();
    assert_eq!(mine.with_accent(new).color("side-accent"), Rgba(0x225533ff));
}
