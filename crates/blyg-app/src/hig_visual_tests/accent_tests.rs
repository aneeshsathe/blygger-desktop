//! 03:M-H: an accent that isn't the theme's own (the system's, or one set
//! in the config) reads wherever a theme draws it, in all four looks (in
//! front or behind, with Increase Contrast or without), whatever the colour.
//!
//! The laws are the contrast oracle's (`contrast_tests::pairs`, and
//! `ic_violations` under Increase Contrast), plus the places an accent wash
//! or mark sits that the oracle has no reason to list for a theme's own
//! tuned accent ([`accent_pairs`]). They are held over macOS's accents as
//! measured, some of Windows', colours chosen to break them, and random
//! ones, in every built-in theme (`color-accent = system` lets any theme
//! follow) and a few of a user's own.

use std::sync::Arc;

use blyg_core::config::theme::{AccentChoice, Rgba};
use gpui_kit::{Hsla, WindowAppearance};
use proptest::prelude::*;

use super::contrast_tests::{ic_violations, measure, over, pairs, user_themes, washes};
use crate::a11y_display::Display;
use crate::prefs::Prefs;
use crate::system_accent::SystemAccent;
use crate::theme::{Palette, Theme, Themes, builtins, contrast};

/// macOS 27's accents in light and dark windows (sRGB, as AppKit resolves
/// them): blue, purple, pink, red, orange, yellow, green, graphite.
const MACOS: &[(u32, u32)] = &[
    (0x007aff, 0x007aff),
    (0x953d96, 0xa550a7),
    (0xf74f9e, 0xf74f9e),
    (0xe0383e, 0xff5257),
    (0xf7821b, 0xf7821b),
    (0xffc726, 0xffc600),
    (0x62ba46, 0x62ba46),
    (0x8c8c8c, 0x8c8c8c),
];

/// Windows' default blue and the ends of its picker, then colours that
/// vanish on a light page, on a dark one, or on both alike.
const OTHERS: &[u32] = &[
    0x0078d4, 0xffb900, 0x107c10, 0x4c4a48, 0xffffff, 0xfffffe, 0xffffe0, 0xffff00, 0xfffff8,
    0x000000, 0x010101, 0x161513, 0x00001a, 0x808080, 0x767676, 0x00ff00, 0x0000ff, 0xff00ff,
];

fn accents() -> Vec<SystemAccent> {
    let c = |v: u32| Rgba(v << 8 | 0xff);
    MACOS
        .iter()
        .map(|(l, d)| SystemAccent {
            light: c(*l),
            dark: c(*d),
        })
        .chain(OTHERS.iter().map(|v| SystemAccent::same(c(*v))))
        .collect()
}

/// Theme `id` following the accent `a` (`None`: the system is at
/// Multicolour), as a window draws it.
fn look(
    themes: &Themes,
    id: &str,
    a: Option<SystemAccent>,
    increase: bool,
    active: bool,
) -> Arc<Theme> {
    let prefs = Prefs {
        theme: id.into(),
        accent: Some(AccentChoice::System),
        ..Prefs::default()
    };
    let d = Display {
        increase_contrast: increase,
        accent: a,
        ..Display::default()
    };
    themes.pick_for(&prefs, WindowAppearance::Light, d, active)
}

/// Where an accent is drawn, or lies under text, beyond the oracle's
/// pairs: `(what, fg, bg, minimum)`.
fn accent_pairs(p: &Palette) -> Vec<(&'static str, Hsla, Hsla, f32)> {
    let side = p.on_side();
    let focused = over(p.focus_sel(), p.bg);
    vec![
        ("link on a panel", p.accent, p.panel(), 4.5),
        ("link on a hovered row", p.accent, p.hover(), 4.5),
        ("link on a chosen row", p.accent, p.pick(), 4.5),
        ("accent text", p.accent_text(), p.bg, 4.5),
        ("page text on an accent button", p.bg, p.accent, 4.5),
        ("caret", p.caret(), p.bg, 3.0),
        ("quote rule", p.quote_rule, p.quote_bg, 1.0),
        ("sidebar mark", side.accent, p.side, 3.0),
        (
            "ink on selected text",
            p.ink,
            over(p.text_selection, p.editor),
            4.5,
        ),
        (
            "selected text stands apart",
            over(p.text_selection, p.editor),
            p.editor,
            1.1,
        ),
        ("ink on the focused row", p.ink, focused, 4.5),
        ("muted on the focused row", p.muted, focused, 4.5),
    ]
}

/// Every law `th` misses, at its look's minimums.
fn misses(th: &Theme) -> Vec<String> {
    let p = &th.palette;
    if p.increased {
        return ic_violations(th);
    }
    let held = pairs(p, washes(th)).into_iter().filter_map(|pr| {
        let c = measure(&pr);
        (c < pr.need.min()).then(|| format!("{}: {c:.2}", pr.what))
    });
    let added = accent_pairs(p)
        .into_iter()
        .filter_map(|(what, fg, bg, min)| {
            let c = contrast(fg, bg);
            (c < min).then(|| format!("{what}: {c:.2}"))
        });
    held.chain(added).collect()
}

/// What `a` breaks in theme `id`: every miss in any look that the theme
/// doesn't have with its own accent.
fn broken(themes: &Themes, id: &str, a: SystemAccent) -> Vec<String> {
    let mut bad = Vec::new();
    for (increase, active) in [(false, true), (false, false), (true, true), (true, false)] {
        let th = look(themes, id, Some(a), increase, active);
        assert_eq!(th.id, id);
        let own: Vec<String> = misses(&look(themes, id, None, increase, active))
            .iter()
            .map(|m| m.split(": ").next().unwrap_or_default().to_string())
            .collect();
        for m in misses(&th) {
            if !own.iter().any(|o| m.starts_with(o.as_str())) {
                bad.push(format!(
                    "{id} {a:?} (increased {increase}, in front {active}) | {m}"
                ));
            }
        }
    }
    bad
}

/// The built-ins meet the added pairs with their own accents, so nothing is
/// excused in `broken` for them.
#[test]
fn the_builtins_own_accents_miss_nothing() {
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        for (increase, active) in [(false, true), (false, false), (true, true), (true, false)] {
            let th = look(t, &id, None, increase, active);
            bad.extend(misses(&th).into_iter().map(|m| format!("{id} | {m}")));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn every_listed_accent_reads_in_every_builtin() {
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        for a in accents() {
            bad.extend(broken(t, &id, a));
        }
    }
    assert!(bad.is_empty(), "{} misses:\n{}", bad.len(), bad.join("\n"));
}

/// Themes of a user's own: what reads with the theme's accent reads with
/// the system's, on grounds that pull different ways (a dark sidebar or
/// title bar on a light page, a pale selected row in a dark sidebar).
#[test]
fn every_listed_accent_reads_in_a_user_theme() {
    let files = [
        ("plain", "base = dark\ncolor-bg = #202830\n"),
        (
            "dark-side",
            "base = light\ncolor-side = #2f4a2a\ncolor-side-ink = #e9f1dc\n\
             color-side-muted = #b7c8a8\ncolor-sel = #fff8e8\n\
             color-sel-ink = #1f2a1c\ncolor-sel-muted = #4a5a44\n",
        ),
        (
            "dark-chrome",
            "base = light\ncolor-bar = #26356b\ncolor-bar-ink = #c0c8e8\n\
             color-status = #1a2550\ncolor-status-ink = #c0c8e8\n",
        ),
    ];
    let themes = user_themes(&files);
    let mut bad = Vec::new();
    for (id, _) in files {
        for a in accents() {
            bad.extend(broken(&themes, id, a));
        }
    }
    assert!(bad.is_empty(), "{} misses:\n{}", bad.len(), bad.join("\n"));
}

/// A colour that already reads is taken as it is, not washed out to be
/// safe; one that doesn't keeps its hue.
#[test]
fn an_accent_that_reads_is_kept() {
    let t = builtins();
    let purple = SystemAccent::same(Rgba(0x953d96ff));
    let p = look(t, "light", Some(purple), false, true).palette;
    assert_eq!(p.accent, crate::theme::hsla(purple.light));
    let yellow = SystemAccent::same(Rgba(0xffc726ff));
    let p = look(t, "light", Some(yellow), false, true).palette;
    let hue = crate::theme::hsla(yellow.light).h;
    assert!((p.accent.h - hue).abs() < 0.02, "{:?}", p.accent);
    assert!(p.accent.s > 0.5, "still a colour: {:?}", p.accent);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn any_accent_reads_in_every_builtin(light in 0u32..0x100_0000, dark in 0u32..0x100_0000) {
        let t = builtins();
        let a = SystemAccent { light: Rgba(light << 8 | 0xff), dark: Rgba(dark << 8 | 0xff) };
        let bad: Vec<String> = t.registry.ids().iter().flat_map(|id| broken(t, id, a)).collect();
        prop_assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
