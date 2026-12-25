//! HIG 03:M-F, appearance pairing, as the app picks a window's theme: a
//! light theme follows a dark system into its pair unless `theme-dark`
//! names one, and the night variants are listed with their families (so
//! every colour oracle under `hig_visual_tests/`, which walks the
//! registry, holds them to its law).

use gpui_kit::WindowAppearance;

use crate::prefs::Prefs;
use crate::theme::builtins;

fn pick(p: &Prefs, a: WindowAppearance) -> String {
    builtins()
        .pick_for(p, a, Default::default(), true)
        .id
        .clone()
}

#[test]
fn a_light_theme_turns_dark_with_the_system() {
    let mut p = Prefs {
        theme: "cutaway".into(),
        ..Prefs::default()
    };
    assert_eq!(pick(&p, WindowAppearance::Light), "cutaway");
    assert_eq!(pick(&p, WindowAppearance::Dark), "fortress");
    assert_eq!(pick(&p, WindowAppearance::VibrantDark), "fortress");
    p.theme = "shola".into();
    assert_eq!(pick(&p, WindowAppearance::Dark), "shola-night");
    p.theme = "aizome".into();
    assert_eq!(pick(&p, WindowAppearance::Dark), "konkan-night");
}

#[test]
fn theme_dark_wins_over_the_pair() {
    let p = Prefs {
        theme: "cutaway".into(),
        theme_dark: Some("cutaway".into()),
        ..Prefs::default()
    };
    assert_eq!(pick(&p, WindowAppearance::Dark), "cutaway");
}

#[test]
fn the_night_variants_sit_with_their_families() {
    let groups = builtins().grouped();
    let names = |f: usize| groups[f].1.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
    assert_eq!(names(0), ["light", "dark", "mac-light", "mac-dark"]);
    assert_eq!(
        names(1),
        ["cutaway", "kumiko", "shola", "shola-night", "fortress"]
    );
    assert_eq!(
        names(2),
        ["portolan", "aizome", "saltspace", "konkan", "konkan-night"]
    );
    for id in ["shola-night", "konkan-night"] {
        let t = builtins().get(id);
        assert_eq!(t.id, id, "{id} is loaded, not the fallback");
        assert!(t.palette.dark, "{id} is dark");
    }
}
