//! The window a scene is shot in (`MainView::scene_window`). Since 0.36.0
//! Settings is a window of its own, so a scene that opens it ends with two
//! windows; its `BLYGGER_SNAPSHOT` frame, and the redraws that let a window
//! nobody brought forward show the last step, are the Settings window's,
//! not the main window's behind it. Every other scene is shot in the main
//! window. (`scripts/verify/burrow-verify.sh shot` captures every window
//! the app owns, so it has both; its selftest holds that.)

use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, VisualTestContext};

use crate::app::MainView;
use crate::app::settings_window;
use crate::hig_visual_tests::hit_walk_tests::{CONNECTED, demo, init, window};

/// The scenes that end with Settings open: the ones named for it, the
/// toolbar's and HOUSEKEEPING's ways in, and the tour's steps that open it.
const IN_SETTINGS: &[&str] = &[
    "settings",
    "settings-full",
    "settings-preview",
    "settings-count-read",
    "settings-background-keys",
    "settings-background-locked",
    "tb-settings",
    "upkeep-housekeeping",
    "tut-interface-size+",
];

/// Scenes that never open Settings.
const IN_MAIN: &[&str] = &["search", "new-post", "tb-main", "preview"];

/// Plays `name` and says which window it is shot in, and which windows
/// were open: (shot, main, Settings).
fn shot_in(
    name: &str,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, AnyWindowHandle, Option<AnyWindowHandle>) {
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx): (Entity<MainView>, &mut VisualTestContext) =
        window(fake.clone(), Some(fake), prefs, cx);
    demo(&view, name, cx);
    let main = cx.update(|window, _| window.window_handle());
    let shot = cx.update(|window, cx| view.read(cx).scene_window(window, cx));
    let settings = cx.update(|_, cx| settings_window::window(cx).map(Into::into));
    // Closed from the app, so the next scene starts with none open.
    let app: &mut TestAppContext = cx;
    app.update(|cx| {
        for w in cx.windows() {
            let _ = w.update(cx, |_, window, _| window.remove_window());
        }
    });
    app.run_until_parked();
    (shot, main, settings)
}

#[gpui_kit::test]
fn a_scene_that_opens_settings_is_shot_in_the_settings_window(cx: &mut TestAppContext) {
    for name in IN_SETTINGS {
        let (shot, main, settings) = shot_in(name, cx);
        let settings = settings.unwrap_or_else(|| panic!("{name} leaves Settings open"));
        assert_ne!(settings, main);
        assert_eq!(
            shot, settings,
            "{name} is shot in the Settings window, not the main window behind it"
        );
    }
}

#[gpui_kit::test]
fn any_other_scene_is_shot_in_the_main_window(cx: &mut TestAppContext) {
    for name in IN_MAIN {
        let (shot, main, settings) = shot_in(name, cx);
        assert!(settings.is_none(), "{name} opens no Settings window");
        assert_eq!(shot, main, "{name} is shot in the main window");
    }
}
