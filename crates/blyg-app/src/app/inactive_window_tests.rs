//! 03:M-G, the window half: the main window draws in its theme's
//! unemphasized palette while it isn't the one in front (HIG *color*,
//! *windows*), and in its own again once it is. The palette laws are
//! `hig_visual_tests/inactive_tests.rs`; the contrast oracle holds the
//! quiet palette's text.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle;
use crate::theme::{Palette, contrast};

/// Kumiko: a light theme whose title-bar ink has room to be muted (Paper's
/// has none; `hig_visual_tests/inactive_tests.rs`).
const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\ntheme = kumiko\n";

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let backend: Arc<dyn Backend> = fake.clone();
    let p2 = prefs.clone();
    let b2 = backend.clone();
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(CONNECTED),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
        crate::capture::headless_tests::init_without_hotkey(b2, &p2, cx);
    });
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(
            backend,
            Some(fake),
            prefs,
            std::time::Instant::now(),
            window,
            cx,
        )
    });
    cx.run_until_parked();
    (view, cx)
}

/// The palette the window draws this frame, the one its ornaments take,
/// and the theme's own and quiet palettes for the window's appearance.
fn palettes(
    view: &Entity<MainView>,
    cx: &mut VisualTestContext,
) -> (Palette, Palette, Palette, Palette) {
    view.update_in(cx, |v, window, cx| {
        let own = crate::theme::resolve(&v.prefs, window.appearance(), true, cx);
        let quiet = crate::theme_inactive::quiet(&own).palette;
        (v.palette, v.theme.palette, own.palette, quiet)
    })
}

fn activate(cx: &mut VisualTestContext) {
    cx.update(|w, _| w.activate_window());
    settle(cx);
    assert!(
        cx.update(|w, _| w.is_window_active()),
        "the window is in front"
    );
}

#[gpui_kit::test]
fn deactivating_the_window_quiets_it_and_reactivating_restores_it(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    activate(cx);
    let (drawn, ornaments, own, _) = palettes(&view, cx);
    assert_eq!(
        drawn, own,
        "in front, the window draws its theme's own palette"
    );
    assert_eq!(ornaments, own, "and so do its ornaments");

    cx.deactivate_window();
    settle(cx);
    assert!(!cx.update(|w, _| w.is_window_active()));
    let (drawn, ornaments, own, quiet) = palettes(&view, cx);
    assert_eq!(drawn, quiet, "behind, the quiet palette");
    assert_eq!(ornaments, quiet, "for the ornaments too");
    assert_ne!(drawn.sel, own.sel, "the selection ground changed");
    assert!(
        drawn.side_accent.s < own.side_accent.s,
        "the sidebar's accent is desaturated ({} → {})",
        own.side_accent.s,
        drawn.side_accent.s
    );
    assert_eq!(drawn.accent, own.accent, "links keep their colour");
    assert!(
        contrast(drawn.bar_ink, own.bar) < contrast(own.bar_ink, own.bar),
        "the title-bar ink is muted"
    );

    activate(cx);
    let (drawn, ornaments, own, _) = palettes(&view, cx);
    assert_eq!(drawn, own, "back in front, the theme's own palette again");
    assert_eq!(ornaments, own);
}

/// A window that opens behind another (GPUI's test windows open inactive)
/// draws quiet from its first frame, not only after its first change of
/// activation.
#[gpui_kit::test]
fn a_window_that_opens_behind_draws_quiet(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    assert!(!cx.update(|w, _| w.is_window_active()), "it opened behind");
    let (drawn, ornaments, own, quiet) = palettes(&view, cx);
    assert_ne!(drawn, own);
    assert_eq!(drawn, quiet, "the quiet palette from the first frame");
    assert_eq!(ornaments, quiet);
}

/// `MainView::new` itself picks the frame's theme: a window built behind
/// (as GPUI's test windows are) holds the quiet palette before anything
/// re-applies the theme.
#[gpui_kit::test]
fn a_new_main_view_built_behind_holds_the_quiet_palette(cx: &mut TestAppContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let backend: Arc<dyn Backend> = fake.clone();
    let (p2, b2) = (prefs.clone(), backend.clone());
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(CONNECTED),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
        crate::capture::headless_tests::init_without_hotkey(b2, &p2, cx);
    });
    let seen = std::rc::Rc::new(std::cell::Cell::new(None));
    let seen2 = seen.clone();
    let _ = cx.add_window_view(move |window, cx| {
        let active = window.is_window_active();
        let own = crate::theme::resolve(&prefs, window.appearance(), true, cx);
        let v = MainView::new(
            backend,
            Some(fake),
            prefs,
            std::time::Instant::now(),
            window,
            cx,
        );
        let quiet = crate::theme_inactive::quiet(&own).palette;
        seen2.set(Some((active, v.palette == quiet, v.theme.palette == quiet)));
        v
    });
    assert_eq!(
        seen.get(),
        Some((false, true, true)),
        "(active, palette quiet, theme quiet) as built"
    );
}

/// Increase Contrast turned on while the window is behind: it draws the
/// quiet palette increased (quiet first, so 7:1 has the last word), and
/// its own palette increased once it is in front.
#[gpui_kit::test]
fn a_window_behind_under_increase_contrast_draws_both(cx: &mut TestAppContext) {
    use crate::a11y_display::{Changed, Display, force};
    let _off = force(Display::default());
    let (view, cx) = setup(cx);
    let kumiko = crate::theme::builtins().get("kumiko").palette;
    let on = force(Display {
        increase_contrast: true,
        ..Display::default()
    });
    cx.update(|_, cx| cx.set_global(Changed));
    settle(cx);
    let drawn = view.read_with(cx, |v, _| (v.palette, v.theme.palette));
    let both = cx.update(|window, cx| {
        let prefs = view.read(cx).prefs.clone();
        let (look, display) = (window.appearance(), crate::a11y_display::get());
        crate::theme::builtins().pick_for(&prefs, look, display, false)
    });
    let both = both.palette;
    assert!(both.increased, "the setting is on");
    assert_eq!(drawn, (both, both), "behind: quiet, then increased");

    activate(cx);
    let drawn = view.read_with(cx, |v, _| (v.palette, v.theme.palette));
    let front = kumiko.increased();
    assert_ne!(front, both);
    assert_eq!(drawn, (front, front), "in front: increased");

    cx.deactivate_window();
    drop(on);
    cx.update(|_, cx| cx.set_global(Changed));
    settle(cx);
    let drawn = view.read_with(cx, |v, _| v.palette);
    assert_eq!(
        drawn,
        kumiko.unemphasized(),
        "behind, the setting off again"
    );
}
