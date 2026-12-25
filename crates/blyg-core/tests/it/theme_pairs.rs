//! HIG 03:M-F, appearance pairing: a light theme names the dark theme it
//! follows the system into (`pair = <theme>`), so `theme = cutaway` turns
//! dark with macOS unless `theme-dark` says otherwise. A theme without a
//! `pair` line (a user's, as before) stays as it is.

use blyg_core::config::theme::{BUILTIN, Registry};

#[test]
fn a_light_theme_follows_a_dark_system_into_its_pair() {
    let r = Registry::builtin();
    for (light, dark) in [
        ("light", "dark"),
        ("mac-light", "mac-dark"),
        ("cutaway", "fortress"),
        ("kumiko", "fortress"),
        ("shola", "shola-night"),
        ("konkan", "konkan-night"),
        ("aizome", "fortress"),
        ("portolan", "fortress"),
        ("saltspace", "fortress"),
    ] {
        assert_eq!(r.pick(light, None, true).id, dark, "{light} in dark mode");
        assert_eq!(
            r.pick(light, None, false).id,
            light,
            "{light} in light mode"
        );
        assert_eq!(r.pair(light), Some(dark), "{light}'s pair");
    }
}

/// A corner of at most this many points reads as square.
const SQUARE_PT: f32 = 3.;

/// A theme's pair is no rounder than the theme (beyond what still reads
/// as square), so a square theme's night is square too: Portolan,
/// Saltspace and Aizome once followed the system into Konkan at night,
/// whose corners are Konkan's 10.
#[test]
fn a_themes_pair_is_no_rounder_than_the_theme() {
    let r = Registry::builtin();
    for (id, _) in BUILTIN {
        let Some(pair) = r.pair(id) else { continue };
        let (t, n) = (r.resolve(id).unwrap(), r.resolve(pair).unwrap());
        assert!(
            n.radius <= t.radius.max(SQUARE_PT),
            "{id} (radius {}) pairs with {pair} (radius {})",
            t.radius,
            n.radius
        );
        if t.radius <= SQUARE_PT {
            assert!(
                n.chip_radius <= t.chip_radius.max(SQUARE_PT),
                "{id}'s chips are square and {pair}'s aren't"
            );
        }
    }
}

#[test]
fn an_explicit_theme_dark_wins_over_the_pair() {
    let r = Registry::builtin();
    assert_eq!(r.pick("cutaway", Some("portolan"), true).id, "portolan");
    // Naming the light theme itself keeps it in dark mode.
    assert_eq!(r.pick("cutaway", Some("cutaway"), true).id, "cutaway");
    assert_eq!(r.pick("cutaway", Some("portolan"), false).id, "cutaway");
    // An unknown theme-dark is no choice: the pair stands.
    assert_eq!(r.pick("cutaway", Some("nope"), true).id, "fortress");
}

/// A dark theme chosen as `theme` is an explicit choice for light mode
/// too (Settings' ☀ Light slot writes `theme`), so it stays.
#[test]
fn a_dark_theme_chosen_for_light_mode_stays() {
    let r = Registry::builtin();
    assert_eq!(r.pick("fortress", None, false).id, "fortress");
    assert_eq!(r.pick("konkan-night", None, false).id, "konkan-night");
    assert_eq!(r.pair("fortress"), None);
}

/// No built-in is left single-appearance: a light one names a dark pair,
/// and a dark one is some light one's pair.
#[test]
fn every_builtin_has_a_partner_in_the_other_appearance() {
    let r = Registry::builtin();
    assert!(r.diagnostics.is_empty(), "{:#?}", r.diagnostics);
    let ids: Vec<&str> = BUILTIN.iter().map(|(id, _)| *id).collect();
    for id in &ids {
        let t = r.resolve(id).unwrap();
        if t.is_dark() {
            assert!(
                ids.iter().any(|l| r.pair(l) == Some(id)),
                "{id} is dark and no light theme pairs with it"
            );
        } else {
            let pair = r.pair(id).unwrap_or_else(|| panic!("{id} has no pair"));
            assert!(r.resolve(pair).unwrap().is_dark(), "{id}'s pair {pair}");
        }
    }
    for id in ["shola-night", "konkan-night"] {
        assert!(ids.contains(&id), "{id} is a built-in");
    }
}

/// The night variants keep their day theme's character: its family,
/// fonts and ornament slots.
#[test]
fn a_night_variant_keeps_its_day_themes_character() {
    use blyg_core::config::theme::Slot;
    let r = Registry::builtin();
    for (day, night) in [("shola", "shola-night"), ("konkan", "konkan-night")] {
        let (d, n) = (r.resolve(day).unwrap(), r.resolve(night).unwrap());
        assert!(n.is_dark() && !d.is_dark(), "{night}");
        assert_eq!(d.family, n.family, "{night}");
        assert_eq!(d.font_writing, n.font_writing, "{night}");
        assert_eq!(d.font_ui, n.font_ui, "{night}");
        for s in Slot::ALL {
            assert_eq!(
                d.slot(s).kind,
                n.slot(s).kind,
                "{night}: {} is drawn as in {day}",
                s.key()
            );
        }
    }
}

#[test]
fn a_user_theme_without_a_pair_stays_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("mine"), "base = light\n").unwrap();
    // `pair` isn't inherited: a theme built on Cutaway is the user's own.
    std::fs::write(dir.path().join("tweak"), "inherit = cutaway\n").unwrap();
    let r = Registry::load(dir.path());
    assert!(r.diagnostics.is_empty(), "{:#?}", r.diagnostics);
    assert_eq!(r.pick("mine", None, true).id, "mine");
    assert_eq!(r.pick("tweak", None, true).id, "tweak");
    assert_eq!(r.pair("tweak"), None);
}

#[test]
fn a_user_theme_can_name_its_pair() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("day"), "base = light\npair = night\n").unwrap();
    std::fs::write(dir.path().join("night"), "base = dark\n").unwrap();
    std::fs::write(
        dir.path().join("sunny"),
        "inherit = shola\npair = fortress\n",
    )
    .unwrap();
    let r = Registry::load(dir.path());
    assert!(r.diagnostics.is_empty(), "{:#?}", r.diagnostics);
    assert_eq!(r.pick("day", None, true).id, "night");
    assert_eq!(r.pick("day", None, false).id, "day");
    assert_eq!(r.pick("sunny", None, true).id, "fortress");
    assert_eq!(
        r.pick("day", Some("dark"), true).id,
        "dark",
        "theme-dark wins"
    );
}

/// A pair that can't be followed is said, with its line, and ignored.
#[test]
fn a_pair_that_cannot_be_followed_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a"), "base = light\n\npair = nope\n").unwrap();
    std::fs::write(dir.path().join("b"), "base = light\npair = cutaway\n").unwrap();
    std::fs::write(dir.path().join("c"), "base = dark\npair = cutaway\n").unwrap();
    let r = Registry::load(dir.path());
    let said = |file: &str| {
        r.diagnostics
            .iter()
            .find(|d| d.file.ends_with(file))
            .unwrap_or_else(|| panic!("{file}: no diagnostic in {:#?}", r.diagnostics))
    };
    assert_eq!(said("a").line, 3);
    assert!(said("a").message.contains("nope"), "{}", said("a").message);
    assert!(said("b").message.contains("dark"), "{}", said("b").message);
    assert!(said("c").message.contains("light"), "{}", said("c").message);
    for id in ["a", "b"] {
        assert_eq!(r.pick(id, None, true).id, id);
    }
    assert_eq!(r.pick("c", None, false).id, "c");
}
