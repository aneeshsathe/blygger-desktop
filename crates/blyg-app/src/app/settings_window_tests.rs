//! HIG plan `02:T10`: Settings is a window of its own on ⌘, (Ctrl+, on
//! Windows), not a page over the main window (HIG *settings* › macOS; the
//! plan's Decisions). Same content (`render_settings_page`), another host:
//! titled "Burrow Settings", its minimise and zoom buttons dimmed (not
//! minimisable, not resizable), one window however often ⌘, is pressed (a
//! second press brings it forward), and it reopens on the part of the page
//! it was left on, in this session and after a relaunch.
//!
//! Each test drives the keys the app answers: ⌘, in the main window, esc in
//! the Settings window.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, TestAppContext, VisualTestContext, point, px};

use crate::app::MainView;
use crate::app::settings_window;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle_drawn as settle;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn setup<'a>(
    cx: &'a mut TestAppContext,
    dir: &std::path::Path,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let backend: Arc<dyn Backend> = fake.clone();
    let dir = dir.to_path_buf();
    {
        let backend = backend.clone();
        cx.update(move |cx| {
            gpui_kit::init(cx);
            crate::app::bind_keys(cx);
            crate::settings::init(
                ConfigStore::in_memory(CONNECTED),
                Arc::new(MemoryTokenStore::default()),
                None,
                cx,
            );
            cx.set_global(crate::connection::Connection {
                switch: crate::connection::SwitchBackend::new(
                    backend,
                    crate::connection::Mode::Fake,
                ),
                data_dir: dir,
                verify: crate::connection::fake_verifier,
            });
        });
    }
    let f2 = fake.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(
            backend,
            Some(f2),
            prefs,
            std::time::Instant::now(),
            window,
            cx,
        )
    });
    settle(cx);
    (view, cx)
}

/// ⌘, in the main window (Ctrl+, on Windows).
fn press_settings(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
    settle(cx);
}

/// The Settings window's own test context.
fn settings_cx(cx: &mut VisualTestContext) -> VisualTestContext {
    settings_window::test_cx(cx)
}

#[gpui_kit::test]
fn cmd_comma_opens_settings_in_a_window_of_its_own(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a data folder");
    let (_view, cx) = setup(cx, dir.path());
    let before = cx.windows().len();
    press_settings(cx);
    assert_eq!(cx.windows().len(), before + 1, "a second window opened");
    assert!(
        cx.debug_bounds("settings-page").is_none(),
        "the page isn't drawn over the main window any more"
    );
    let mut scx = settings_cx(cx);
    assert!(
        scx.debug_bounds("settings-page").is_some(),
        "the Settings window draws the page"
    );
    assert!(
        scx.debug_bounds("settings-row-THEME").is_some(),
        "with the same rows"
    );
    assert_eq!(scx.window_title().as_deref(), Some("Burrow Settings"));
}

#[gpui_kit::test]
fn the_settings_window_cant_be_minimised_or_zoomed(cx: &mut TestAppContext) {
    let opts = cx.update(|cx| settings_window::options(cx));
    assert!(!opts.is_minimizable, "minimise is dimmed");
    assert!(!opts.is_resizable, "zoom is dimmed");
    let title = opts.titlebar.and_then(|t| t.title).map(|t| t.to_string());
    assert_eq!(title.as_deref(), Some("Burrow Settings"));
}

#[gpui_kit::test]
fn a_second_cmd_comma_brings_the_open_one_forward(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a data folder");
    let (_view, cx) = setup(cx, dir.path());
    press_settings(cx);
    let first = cx.update(|_, cx| settings_window::window(cx));
    let n = cx.windows().len();
    // From the main window, again: no second Settings window.
    press_settings(cx);
    assert_eq!(cx.windows().len(), n, "still one Settings window");
    assert_eq!(cx.update(|_, cx| settings_window::window(cx)), first);
    // And ⌘, inside Settings doesn't close it either: it's a window now.
    let mut scx = settings_cx(cx);
    scx.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
    settle(&mut scx);
    assert_eq!(cx.update(|_, cx| settings_window::window(cx)), first);
}

#[gpui_kit::test]
fn esc_closes_the_settings_window(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a data folder");
    let (_view, cx) = setup(cx, dir.path());
    let before = cx.windows().len();
    press_settings(cx);
    let mut scx = settings_cx(cx);
    scx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(cx.windows().len(), before, "esc closed it");
    assert!(cx.update(|_, cx| settings_window::window(cx)).is_none());
}

#[gpui_kit::test]
fn settings_reopens_where_it_was_left(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a data folder");
    let (view, cx) = setup(cx, dir.path());
    press_settings(cx);
    let at = point(px(0.), px(-480.));
    view.update(cx, |v, cx| {
        v.settings_scroll()
            .expect("Settings is open")
            .set_offset(at);
        cx.notify();
    });
    let mut scx = settings_cx(cx);
    scx.simulate_keystrokes("escape");
    settle(cx);
    press_settings(cx);
    let _ = settings_cx(cx);
    let now = view.read_with(cx, |v, _| v.settings_scroll().map(|s| s.offset()));
    assert_eq!(now, Some(at), "it reopens on the part it was left on");
    // A relaunch reads it back from state.json.
    let kept = blyg_core::state::AppState::load(dir.path()).settings_scroll;
    assert_eq!(kept, Some(480.), "the place is kept for the next launch");
}

/// File › Close Window (⌘W on a Mac) closes the Settings window, as esc
/// does; the main window stays.
#[gpui_kit::test]
fn close_window_closes_the_settings_window(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a data folder");
    let (view, cx) = setup(cx, dir.path());
    press_settings(cx);
    let scx = &mut settings_cx(cx);
    scx.dispatch_action(crate::menu_bar::CloseWindow);
    settle(cx);
    assert!(cx.update(|_, cx| settings_window::window(cx)).is_none());
    assert!(view.read_with(cx, |v, _| v.settings.is_none()));
}
