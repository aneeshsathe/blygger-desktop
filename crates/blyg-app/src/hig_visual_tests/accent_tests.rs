//! 03:M-H: an accent that isn't the theme's own (the system's, or one set
//! in the config) reads wherever a theme draws it, in all four looks (in
//! front or behind, with Increase Contrast or without), whatever the colour.
//!
//! The laws are the contrast oracle's (`contrast_tests::pairs`, and
//! `ic_misses` under Increase Contrast), plus the places an accent wash
//! or mark sits that the oracle has no reason to list for a theme's own
//! tuned accent ([`accent_pairs`]). They are held over macOS's accents as
//! measured, some of Windows', colours chosen to break them, and random
//! ones, in every built-in theme (`color-accent = system` lets any theme
//! follow) and a few of a user's own. The laws of an inactive window
//! (`inactive_tests.rs`) and of the focus ring hold with them too, and the
//! unread and edited marks can be told apart (`ax_marks::unread_shape`).

use std::sync::Arc;

use blyg_core::config::theme::{AccentChoice, Rgba, Slot};
use gpui_kit::{Hsla, WindowAppearance};
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

use super::contrast_tests::{Need, ic_min, ic_misses, measure, over, pairs, user_themes, washes};
use super::inactive_tests::{louder, newly_under, regressions};
use crate::a11y::{ring_colour, sidebar_ring};
use crate::a11y_display::Display;
use crate::ax_marks::unread_shape;
use crate::prefs::Prefs;
use crate::system_accent::SystemAccent;
use crate::theme::{Palette, Theme, Themes, builtins, contrast, hsla, mix};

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

/// The four looks: (Increase Contrast, in front).
const LOOKS: [(bool, bool); 4] = [(false, true), (false, false), (true, true), (true, false)];

pub(super) fn accents() -> Vec<SystemAccent> {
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
pub(super) fn look(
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
/// pairs: `(what, fg, bg, need)`.
fn accent_pairs(th: &Theme) -> Vec<(&'static str, Hsla, Hsla, Need)> {
    use Need::{Apart, Text};
    let p = &th.palette;
    let side = p.on_side();
    let focused = over(p.focus_sel(), p.bg);
    let mark = Apart(3.0);
    let mut out = vec![
        ("link on a panel", p.accent, p.panel(), Text),
        ("link on a hovered row", p.accent, p.hover(), Text),
        ("link on a chosen row", p.accent, p.pick(), Text),
        ("accent text", p.accent_text(), p.bg, Text),
        ("page text on an accent button", p.bg, p.accent, Text),
        ("caret", p.caret(), p.bg, mark),
        ("sidebar mark", side.accent, p.side, mark),
        (
            "ink on selected text",
            p.ink,
            over(p.text_selection, p.editor),
            Text,
        ),
        (
            "selected text stands apart",
            over(p.text_selection, p.editor),
            p.editor,
            Apart(1.1),
        ),
        ("ink on the focused row", p.ink, focused, Text),
        ("muted on the focused row", p.muted, focused, Text),
        ("focus ring on the page", ring_colour(p), p.bg, mark),
    ];
    // A rule the theme set to a colour of its own isn't the accent's.
    if p.quote_rule == p.accent {
        out.push(("quote rule", p.quote_rule, p.quote_bg, mark));
    }
    // The ring round the sidebar's lists, over its ornament too.
    let ring = sidebar_ring(th);
    out.push(("focus ring on the sidebar", ring, p.side, mark));
    for slot in [Slot::SidebarGround, Slot::SidebarTop] {
        let o = th.slot(slot);
        for c in &o.colors {
            let g = mix(p.side, hsla(*c), o.opacity.unwrap_or(1.0));
            out.push(("focus ring on the sidebar's ornament", ring, g, mark));
        }
    }
    out
}

/// Every law `th` misses, at its look's minimums (7:1 for text under
/// Increase Contrast): the pair, its contrast, the minimum.
fn misses(th: &Theme) -> Vec<(String, f32, f32)> {
    let p = &th.palette;
    let mut bad = if p.increased {
        ic_misses(th)
    } else {
        pairs(p, washes(th))
            .into_iter()
            .map(|pr| (pr.what.clone(), measure(&pr), pr.need.min()))
            .filter(|(_, c, min)| c < min)
            .collect()
    };
    for (what, fg, bg, need) in accent_pairs(th) {
        let min = if p.increased {
            ic_min(need)
        } else {
            need.min()
        };
        let c = contrast(fg, bg);
        if c < min {
            bad.push((what.to_string(), c, min));
        }
    }
    bad
}

/// What `a` breaks in theme `id`, in any look. A theme of the user's own
/// (`excuse`) is forgiven a pair it misses with its own accent too, when
/// `a` leaves that pair no worse: its file may set one that nothing here
/// moves.
fn broken(themes: &Themes, id: &str, a: SystemAccent, excuse: bool) -> Vec<String> {
    let mut bad = Vec::new();
    for (increase, active) in LOOKS {
        let th = look(themes, id, Some(a), increase, active);
        assert_eq!(th.id, id);
        let own = if excuse {
            misses(&look(themes, id, None, increase, active))
        } else {
            Vec::new()
        };
        for (what, c, min) in misses(&th) {
            if own.iter().any(|(o, was, _)| *o == what && c >= was - 0.01) {
                continue;
            }
            bad.push(format!(
                "{} (increased {increase}, in front {active}) | {what}: {c:.2} < {min}",
                named(id, a)
            ));
        }
    }
    bad
}

fn named(id: &str, a: SystemAccent) -> String {
    format!("{id} {}/{}", a.light.hex(), a.dark.hex())
}

/// `law` over every built-in with every listed accent.
fn sweep(law: impl Fn(&Themes, &str, SystemAccent) -> Vec<String>) {
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        for a in accents() {
            bad.extend(law(t, &id, a));
        }
    }
    assert!(bad.is_empty(), "{} misses:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn every_listed_accent_reads_in_every_builtin() {
    sweep(|t, id, a| broken(t, id, a, false));
}

/// A built-in's own accent reads as a link on panels and on hovered and
/// chosen rows under Increase Contrast too.
#[test]
fn every_builtins_own_accent_reads_under_increase_contrast() {
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        for active in [true, false] {
            for (what, c, min) in misses(&look(t, &id, None, true, active)) {
                bad.push(format!("{id} (in front {active}) | {what}: {c:.2} < {min}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} misses:\n{}", bad.len(), bad.join("\n"));
}

/// Behind another window, a theme with another accent is as quiet as
/// `inactive_tests.rs` holds it with its own: nothing is louder than in
/// front, what read still reads, and links keep their colour; under
/// Increase Contrast too.
#[test]
fn every_listed_accent_is_quieter_behind() {
    sweep(|t, id, a| {
        let name = named(id, a);
        let th = |increase, active| look(t, id, Some(a), increase, active);
        let mut bad = regressions(&name, &th(false, true), &th(false, false));
        let (front, behind) = (th(true, true), th(true, false));
        let increased = format!("{name}, increased");
        bad.extend(louder(&increased, &front.palette, &behind.palette));
        for lost in newly_under(&front, &behind) {
            bad.push(format!("{increased}: {lost}"));
        }
        for increase in [false, true] {
            let links = |active| th(increase, active).palette.accent;
            if links(true) != links(false) {
                bad.push(format!("{name}: links changed (increased {increase})"));
            }
        }
        bad
    });
}

/// The focus ring is the accent on the page (it reads there at 4.5:1, over
/// the ring's 3:1), whatever the accent.
#[test]
fn the_focus_ring_takes_the_accent() {
    sweep(|t, id, a| {
        let mut bad = Vec::new();
        for (increase, active) in LOOKS {
            let p = look(t, id, Some(a), increase, active).palette;
            if ring_colour(&p) != p.accent {
                bad.push(format!("{} (increased {increase})", named(id, a)));
            }
        }
        bad
    });
}

/// A colour's hue in degrees and its chroma (0 to 1), from its channels.
fn hue_and_chroma(c: Hsla) -> (f32, f32) {
    let c = c.to_rgb();
    let (max, min) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let d = max - min;
    let hue = if d == 0. {
        0.
    } else if max == c.r {
        60. * ((c.g - c.b) / d).rem_euclid(6.)
    } else if max == c.g {
        60. * ((c.b - c.r) / d + 2.)
    } else {
        60. * ((c.r - c.g) / d + 4.)
    };
    (hue, d)
}

/// Unread is marked in the accent and edited in `color-edited`, a blue in
/// Paper and Ink: an accent within 30° of it, or too grey to tell from
/// secondary text, gives the two marks the shapes they have under
/// Differentiate Without Colour. No accent is moved away from its hue, and
/// one that can be told apart keeps the theme's marks.
#[test]
fn unread_and_edited_are_told_apart_with_every_listed_accent() {
    let _off = crate::a11y_display::force(Display::default());
    sweep(|t, id, a| {
        let mut bad = Vec::new();
        for (increase, active) in LOOKS {
            let th = look(t, id, Some(a), increase, active);
            let p = th.palette;
            let ((h, grey), (edited, _)) = (hue_and_chroma(p.accent), hue_and_chroma(p.edited));
            let apart = (h - edited).abs();
            // A theme that draws the two with marks of its own (Fortress's
            // `*` and `Δ`) keeps them: they're already told apart.
            let own = th.has(Slot::MarkerNew) && th.has(Slot::MarkerEdited);
            let alike = !own && (grey < 0.1 || apart.min(360. - apart) < 30.);
            let (unread, edits) = (unread_shape(false, &th, &p), unread_shape(true, &th, &p));
            let shaped = unread.is_some() && edits.is_some() && unread != edits;
            let plain = unread.is_none() && edits.is_none();
            if !(if alike { shaped } else { plain }) {
                bad.push(format!(
                    "{} (increased {increase}, in front {active}): alike {alike} \
                     ({h:.0}° and {edited:.0}°), drawn {unread:?} and {edits:?}",
                    named(id, a)
                ));
            }
        }
        bad
    });
}

/// The instances: macOS's blue and Windows' default blue in Paper and Ink,
/// and graphite; a theme's own accent keeps its marks.
#[test]
fn blue_and_graphite_accents_shape_the_marks() {
    let _off = crate::a11y_display::force(Display::default());
    let t = builtins();
    let shape = |id: &str, a: Option<u32>| {
        let a = a.map(|v| SystemAccent::same(Rgba(v << 8 | 0xff)));
        let th = look(t, id, a, false, true);
        unread_shape(true, &th, &th.palette)
    };
    for id in ["light", "dark"] {
        for blue_or_grey in [0x007aff, 0x0078d4, 0x8c8c8c] {
            assert!(shape(id, Some(blue_or_grey)).is_some(), "{id}");
        }
        assert_eq!(shape(id, Some(0xe0383e)), None, "{id}: red");
    }
    for id in t.registry.ids() {
        assert_eq!(shape(&id, None), None, "{id}: its own accent");
    }
}

/// Fortress marks unread `*` and edited `Δ`: an accent like its edited
/// colour leaves them be, except where colour isn't to be relied on, or
/// where Increase Contrast has put the ornaments away.
#[test]
fn a_themes_own_two_marks_are_kept() {
    let t = builtins();
    let grey = SystemAccent::same(Rgba(0x8c8c8cff));
    let shapes = |increase| {
        let th = look(t, "fortress", Some(grey), increase, true);
        assert!(th.palette.marks_alike(), "a grey accent");
        [false, true].map(|edited| unread_shape(edited, &th, &th.palette))
    };
    {
        let _off = crate::a11y_display::force(Display::default());
        assert_eq!(shapes(false), [None, None], "its own marks");
        assert!(shapes(true).iter().all(Option::is_some), "ornaments off");
    }
    let _on = crate::a11y_display::force(Display {
        differentiate_without_color: true,
        ..Display::default()
    });
    assert!(shapes(false).iter().all(Option::is_some));
}

/// A mark's shape is decided by the palette it is drawn in: in the sidebar
/// of a theme with a side accent of its own, the accent that is like the
/// edited colour isn't the one drawn. Every caller says which palette
/// (Settings' preview draws rows of the theme being tried).
#[test]
fn a_marks_shape_is_decided_by_the_palette_it_is_drawn_in() {
    let _off = crate::a11y_display::force(Display::default());
    let t = builtins();
    let grey = SystemAccent::same(Rgba(0x8c8c8cff));
    let th = look(t, "konkan", Some(grey), false, true);
    let side = th.palette.on_side();
    assert!(unread_shape(false, &th, &th.palette).is_some(), "the page");
    assert_eq!(unread_shape(false, &th, &side), None, "its own side accent");
    let src = include_str!("../settings_page.rs");
    assert!(src.contains("self.unread_marker(&rp)"), "the preview's row");
}

/// Increase Contrast's palette is settled whatever the accent: taken
/// again, nothing moves.
#[test]
fn the_increased_palette_is_settled_with_every_listed_accent() {
    sweep(|t, id, a| {
        let mut bad = Vec::new();
        for active in [true, false] {
            let once = look(t, id, Some(a), false, active).palette.increased();
            if once.increased() != once {
                bad.push(format!(
                    "{} (in front {active}): still moving",
                    named(id, a)
                ));
            }
        }
        bad
    });
}

/// A side accent the theme set itself stays as it is, and so does the wash
/// made of it: the page's accent is what was asked for.
#[test]
fn a_side_accent_of_the_themes_own_is_kept() {
    let mut with_own = 0;
    let t = builtins();
    for id in t.registry.ids() {
        let own = t.get(&id).palette;
        if own.side_accent == own.accent {
            continue;
        }
        with_own += 1;
        for a in accents() {
            let p = look(t, &id, Some(a), false, true).palette;
            assert_eq!(p.side_accent, own.side_accent, "{}", named(&id, a));
            assert_eq!(
                p.on_side().focus_wash(),
                own.on_side().focus_wash(),
                "{}: the focused row",
                named(&id, a)
            );
        }
    }
    assert!(with_own >= 3, "some built-ins set their own");
}

/// A user theme's secondary text is made to read before the accent goes
/// over it, so it's the same colour whatever the accent.
#[test]
fn secondary_text_doesnt_follow_the_accent() {
    let files = [
        ("faint-light", "base = light\ncolor-muted = #d8d4ca\n"),
        ("faint-dark", "base = dark\ncolor-muted = #3a3732\n"),
        (
            "faint-side",
            "base = light\ncolor-side = #2f4a2a\ncolor-side-ink = #e9f1dc\n\
             color-side-muted = #4a6a44\n",
        ),
    ];
    let themes = user_themes(&files);
    for (id, _) in files {
        let own = themes.get(id).palette;
        for a in accents() {
            let p = look(&themes, id, Some(a), false, true).palette;
            let texts = |p: &Palette| (p.muted, p.side_muted, p.sel_muted, p.bar_ink);
            assert_eq!(texts(&p), texts(&own), "{}", named(id, a));
        }
    }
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
            bad.extend(broken(&themes, id, a, true));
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
    assert_eq!(p.accent, hsla(purple.light));
    let yellow = SystemAccent::same(Rgba(0xffc726ff));
    let p = look(t, "light", Some(yellow), false, true).palette;
    let hue = hsla(yellow.light).h;
    assert!((p.accent.h - hue).abs() < 0.02, "{:?}", p.accent);
    assert!(p.accent.s > 0.5, "still a colour: {:?}", p.accent);
}

proptest! {
    // The seed is pinned: the same 48 pairs on every run and machine, so a
    // failure here is a change in the code. To search further, change the
    // seed for a run, and list what it finds in `OTHERS`.
    #![proptest_config(ProptestConfig {
        cases: 48,
        rng_seed: RngSeed::Fixed(0x03_4d48),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn any_accent_reads_in_every_builtin(light in 0u32..0x100_0000, dark in 0u32..0x100_0000) {
        let t = builtins();
        let a = SystemAccent { light: Rgba(light << 8 | 0xff), dark: Rgba(dark << 8 | 0xff) };
        let bad: Vec<String> = t.registry.ids().iter().flat_map(|id| broken(t, id, a, false)).collect();
        prop_assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
