//! The Mac's window items and the Dock menu in a headless app, started the
//! way `main` starts it (`crate::open_main`): which window each command
//! reaches, which windows offer it at all (the menu greys an item out where
//! `is_action_available` says no), and that a command nobody takes ends.

use std::sync::Arc;
use std::time::Instant;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{
    Action, AnyWindowHandle, App, TestAppContext, VisualTestContext, WindowHandle, px, size,
};
use tempfile::TempDir;

use crate::app::MainView;
use crate::connection::{Connection, SwitchBackend};
use crate::fake::{FakeBackend, Timing};
use crate::menu_bar::{CloseWindow, Minimize, ToggleFullScreen, Zoom};
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

// An action no window takes, to show the Dock's hand-off ends.
gpui_kit::actions!(blygger_test, [NobodyTakesThis]);

/// Start the app on a fake as `main` does (menus, the Dock's reopen and
/// About included), minus the global hotkey, and open its main window.
fn launch(cx: &mut TestAppContext) -> (Arc<FakeBackend>, WindowHandle<MainView>, TempDir) {
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    let backend: Arc<dyn Backend> = fake.clone();
    let f = fake.clone();
    let folder = tempfile::tempdir().expect("a data folder");
    let dir = folder.path().to_path_buf();
    cx.update(move |cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(CONNECTED),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
        cx.set_global(Connection {
            switch: SwitchBackend::new(backend.clone(), crate::connection::Mode::Fake),
            data_dir: dir,
            verify: crate::connection::fake_verifier,
        });
        crate::capture::headless_tests::init_without_hotkey(backend.clone(), &prefs, cx);
        crate::about::init(cx);
        let (b, f2, p) = (backend.clone(), f.clone(), prefs.clone());
        cx.set_global(crate::menu_bar::Reopen(std::rc::Rc::new(
            move |cx: &mut App| {
                crate::open_main(b.clone(), Some(f2.clone()), p.clone(), Instant::now(), cx)
            },
        )));
        crate::menu_bar::init(cx);
        crate::open_main(backend, Some(f), prefs, Instant::now(), cx).detach();
    });
    cx.run_until_parked();
    let main = cx
        .update(|cx| crate::capture::main_window(cx))
        .expect("open_main opened the main window");
    (fake, main, folder)
}

fn alive(h: impl Into<AnyWindowHandle>, cx: &mut TestAppContext) -> bool {
    let h: AnyWindowHandle = h.into();
    cx.update(|cx| h.update(cx, |_, _, _| ()).is_ok())
}

fn offers(h: impl Into<AnyWindowHandle>, action: &dyn Action, cx: &mut TestAppContext) -> bool {
    let h: AnyWindowHandle = h.into();
    cx.update(|cx| {
        h.update(cx, |_, window, cx| window.is_action_available(action, cx))
            .unwrap_or(false)
    })
}

fn about(cx: &mut TestAppContext) -> AnyWindowHandle {
    cx.update(crate::about::open);
    cx.run_until_parked();
    cx.update(|cx| crate::about::window(cx))
        .expect("About is open")
        .into()
}

#[gpui_kit::test]
fn close_window_closes_the_main_window(cx: &mut TestAppContext) {
    let (_, main, _dir) = launch(cx);
    assert!(offers(main, &CloseWindow, cx));
    let vcx = &mut VisualTestContext::from_window(main.into(), cx);
    vcx.dispatch_action(CloseWindow);
    vcx.run_until_parked();
    assert!(
        !alive(main, cx),
        "File › Close Window left the main window open"
    );
}

/// Choosing Close Window with About in front reaches About, which doesn't
/// offer it (About's ⌘W is its own close): the main window stays.
#[gpui_kit::test]
fn close_window_with_about_in_front_leaves_the_main_window(cx: &mut TestAppContext) {
    let (_, main, _dir) = launch(cx);
    let about = about(cx);
    assert!(!offers(about, &CloseWindow, cx));
    let vcx = &mut VisualTestContext::from_window(about, cx);
    vcx.dispatch_action(CloseWindow);
    vcx.run_until_parked();
    assert!(alive(main, cx) && alive(about, cx));
    // ⌘W in About closes About alone.
    let vcx = &mut VisualTestContext::from_window(about, cx);
    vcx.simulate_keystrokes(&crate::keymap::keys("cmd-w"));
    vcx.run_until_parked();
    assert!(alive(main, cx), "⌘W in About closed the main window");
    assert!(!alive(about, cx), "⌘W didn't close About");
}

/// Minimize, Zoom and full screen belong to the main window: About can do
/// none of them (it's neither resizable nor minimizable), so the menu greys
/// them out there.
#[gpui_kit::test]
fn the_window_items_are_the_main_windows(cx: &mut TestAppContext) {
    let (_, main, _dir) = launch(cx);
    for a in [&Minimize as &dyn Action, &Zoom, &ToggleFullScreen] {
        assert!(offers(main, a, cx), "main doesn't offer {}", a.name());
    }
    let about = about(cx);
    for a in [
        &Minimize as &dyn Action,
        &Zoom,
        &ToggleFullScreen,
        &CloseWindow,
    ] {
        assert!(!offers(about, a, cx), "About offers {}", a.name());
    }
}

/// The Mac's convention: Close Window is unavailable while a sheet is up.
#[gpui_kit::test]
fn close_window_waits_for_the_sheet(cx: &mut TestAppContext) {
    let (_, main, _dir) = launch(cx);
    let vcx = &mut VisualTestContext::from_window(main.into(), cx);
    // Saved's sheet (Settings is a window of its own now, HIG 02:T10).
    vcx.dispatch_action(crate::app::shelf::ShowShelf);
    vcx.run_until_parked();
    assert!(
        main.update(vcx, |v, _, _| v.sheet.is_open()).unwrap(),
        "Saved opened no sheet"
    );
    assert!(!offers(main, &CloseWindow, cx));
    let vcx = &mut VisualTestContext::from_window(main.into(), cx);
    vcx.simulate_keystrokes(&crate::keymap::keys("cmd-w"));
    vcx.run_until_parked();
    assert!(alive(main, cx), "⌘W closed the window under a sheet");
}

/// Quick Capture's panel takes ⌘W, ⌘M and ⌃⌘F itself, so the menu bar
/// never gets them for the main window behind it: ⌘W keeps the note, as
/// esc does, and the others do nothing. macOS only: on Windows the keys
/// are the Mac's alone (`menu_bar::MAC_ONLY_ACTIONS`).
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn the_capture_panel_keeps_the_window_keys(cx: &mut TestAppContext) {
    let (fake, main, _dir) = launch(cx);
    let before: Vec<AnyWindowHandle> = cx.update(|cx| cx.windows());
    cx.update(crate::capture::toggle);
    cx.run_until_parked();
    let panel = cx
        .update(|cx| cx.windows())
        .into_iter()
        .find(|w| !before.contains(w))
        .expect("the capture panel opened");
    for a in [&CloseWindow as &dyn Action, &Minimize, &ToggleFullScreen] {
        assert!(offers(panel, a, cx), "the panel lets {} through", a.name());
    }
    let vcx = &mut VisualTestContext::from_window(panel, cx);
    vcx.simulate_input("a note from the panel");
    vcx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-f"));
    vcx.simulate_keystrokes(&crate::keymap::keys("cmd-m"));
    vcx.simulate_keystrokes(&crate::keymap::keys("cmd-w"));
    vcx.run_until_parked();
    assert!(alive(main, cx), "⌘W in the panel closed the main window");
    assert!(
        !main
            .update(cx, |_, window, _| window.is_fullscreen())
            .unwrap()
    );
    assert!(!alive(panel, cx), "⌘W didn't close the panel");
    assert!(
        fake.items()
            .iter()
            .any(|i| i.content_md == "a note from the panel"),
        "⌘W lost the note"
    );
}

/// A Dock command after File › Close Window opens the main window again
/// and runs there: New Post leaves it editing a new post. (The test
/// platform keeps a closed window as the active one, so the command is sent
/// from About.) macOS only: Windows has no Dock menu (its twin below).
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_dock_command_reopens_the_main_window_and_runs(cx: &mut TestAppContext) {
    let (_, main, _dir) = launch(cx);
    let vcx = &mut VisualTestContext::from_window(main.into(), cx);
    vcx.dispatch_action(CloseWindow);
    vcx.run_until_parked();
    assert!(!alive(main, cx));
    // The command reaches the window in front (About here; on a Mac with no
    // window, the app), which doesn't take it.
    let about = about(cx);
    let vcx = &mut VisualTestContext::from_window(about, cx);
    vcx.dispatch_action(crate::app::NewDraft);
    vcx.run_until_parked();
    let again = cx
        .update(|cx| crate::capture::main_window(cx))
        .expect("a main window");
    assert_ne!(again, main, "no new main window");
    assert!(
        alive(again, cx),
        "the Dock's New Post didn't reopen the window"
    );
    assert_eq!(
        again.update(cx, |v, _, _| v.mode).unwrap(),
        crate::app::Mode::Edit,
        "New Post didn't run in the reopened window"
    );
}

/// Windows has no Dock menu, so nothing hands a command over: one the
/// window in front doesn't take opens no main window (`menu_bar::init`
/// registers `to_main` on the Mac only).
#[cfg(target_os = "windows")]
#[gpui_kit::test]
fn on_windows_a_command_opens_no_main_window(cx: &mut TestAppContext) {
    let (_, main, _dir) = launch(cx);
    let vcx = &mut VisualTestContext::from_window(main.into(), cx);
    vcx.dispatch_action(CloseWindow);
    vcx.run_until_parked();
    assert!(!alive(main, cx));
    let about = about(cx);
    let windows = cx.update(|cx| cx.windows().len());
    let vcx = &mut VisualTestContext::from_window(about, cx);
    vcx.dispatch_action(crate::app::NewDraft);
    vcx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.windows().len()), windows);
    assert_eq!(cx.update(|cx| crate::capture::main_window(cx)), Some(main));
}

/// An action handed to the main window that the main window doesn't take
/// ends there: it isn't handed over again and again (that would never let
/// the app settle, so this test would hang), and no window opens.
#[gpui_kit::test]
fn a_command_nobody_takes_is_handed_over_once(cx: &mut TestAppContext) {
    let (_, main, _dir) = launch(cx);
    cx.update(crate::menu_bar::to_main::<NobodyTakesThis>);
    let about = about(cx);
    let windows = cx.update(|cx| cx.windows().len());
    let vcx = &mut VisualTestContext::from_window(about, cx);
    vcx.dispatch_action(NobodyTakesThis);
    vcx.run_until_parked();
    assert!(alive(main, cx));
    assert_eq!(cx.update(|cx| cx.windows().len()), windows);
}

/// View › Enter/Exit Full Screen follows the main window, and the bar is
/// rebuilt only when the state changes, not on every resize.
#[gpui_kit::test]
fn the_full_screen_label_is_rebuilt_only_when_it_changes(cx: &mut TestAppContext) {
    let (_, main, _dir) = launch(cx);
    let builds = |cx: &mut TestAppContext| cx.update(|cx| crate::menu_bar::builds(cx));
    let vcx = &mut VisualTestContext::from_window(main.into(), cx);
    let start = builds(vcx);
    vcx.simulate_resize(size(px(900.), px(640.)));
    vcx.run_until_parked();
    assert_eq!(builds(vcx), start, "a resize rebuilt the menu bar");
    vcx.dispatch_action(ToggleFullScreen);
    vcx.run_until_parked();
    vcx.simulate_resize(size(px(1200.), px(800.)));
    vcx.run_until_parked();
    assert!(vcx.update(|_, cx| crate::menu_bar::full_screen(cx)));
    assert_eq!(builds(vcx), start + 1);
    vcx.simulate_resize(size(px(1100.), px(780.)));
    vcx.run_until_parked();
    assert_eq!(builds(vcx), start + 1, "no change, but a rebuild");
    // Closing the main window forgets it was full screen.
    vcx.dispatch_action(CloseWindow);
    vcx.run_until_parked();
    assert!(!cx.update(|cx| crate::menu_bar::full_screen(cx)));
}

/// Every open main window.
fn mains(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| {
        cx.windows()
            .into_iter()
            .filter(|w| w.downcast::<MainView>().is_some())
            .count()
    })
}

/// GPUI opens a window on the event loop's next turn: two requests to
/// reopen the main window in one turn (a Dock click and a Dock command)
/// open one. A second would take the backend's events from the first.
#[gpui_kit::test]
fn two_reopens_in_one_turn_open_one_main_window(cx: &mut TestAppContext) {
    let (_, main, _dir) = launch(cx);
    let vcx = &mut VisualTestContext::from_window(main.into(), cx);
    vcx.dispatch_action(CloseWindow);
    vcx.run_until_parked();
    assert_eq!(mains(cx), 0);
    cx.update(|cx| {
        let reopen = cx.global::<crate::menu_bar::Reopen>().0.clone();
        reopen(cx).detach();
        reopen(cx).detach();
    });
    cx.run_until_parked();
    assert_eq!(mains(cx), 1, "one main window");
    let again = cx
        .update(|cx| crate::capture::main_window(cx))
        .expect("a main window");
    assert!(alive(again, cx));
}

/// About › About Burrow twice in one turn opens one About window.
#[gpui_kit::test]
fn two_about_requests_in_one_turn_open_one_about(cx: &mut TestAppContext) {
    let _ = launch(cx);
    cx.update(|cx| {
        crate::about::open(cx);
        crate::about::open(cx);
    });
    cx.run_until_parked();
    let abouts = cx.update(|cx| {
        cx.windows()
            .into_iter()
            .filter(|w| w.downcast::<crate::about::AboutView>().is_some())
            .count()
    });
    assert_eq!(abouts, 1);
}

/// An open whose task was dropped still opens the main window and sets it
/// up (the window `capture::main_window` names, and the opening guard let
/// go): the next close and reopen open one main window.
#[gpui_kit::test]
fn a_dropped_open_still_opens_and_lets_go(cx: &mut TestAppContext) {
    let (_, main, _dir) = launch(cx);
    let vcx = &mut VisualTestContext::from_window(main.into(), cx);
    vcx.dispatch_action(CloseWindow);
    vcx.run_until_parked();
    assert_eq!(mains(cx), 0);
    cx.update(|cx| {
        let reopen = cx.global::<crate::menu_bar::Reopen>().0.clone();
        drop(reopen(cx));
    });
    cx.run_until_parked();
    assert_eq!(mains(cx), 1);
    let again = cx
        .update(|cx| crate::capture::main_window(cx))
        .expect("a main window");
    assert!(
        alive(again, cx),
        "the window opened isn't set up as the main one"
    );
    let vcx = &mut VisualTestContext::from_window(again.into(), cx);
    vcx.dispatch_action(CloseWindow);
    vcx.run_until_parked();
    cx.update(|cx| {
        let reopen = cx.global::<crate::menu_bar::Reopen>().0.clone();
        reopen(cx).detach();
    });
    cx.run_until_parked();
    assert_eq!(mains(cx), 1, "the next open was blocked");
}
