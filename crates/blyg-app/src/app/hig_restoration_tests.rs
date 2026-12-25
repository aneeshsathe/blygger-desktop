//! HIG oracle `02` O4, restoration: quitting and relaunching on the same
//! data reopens the main window where it was, on the screen and the post
//! you left (HIG *launching* › Best practices, "restore the previous
//! state"; the HIG plan's Decisions: window frame, screen, post).
//!
//! The law, as a GPUI test of the path the app runs: open the main window
//! through `open_main` (what `main` and a Dock click call), go to the
//! posts list, open a post, resize the window, then quit the app (GPUI's
//! shutdown, which runs the quit hooks). A second app on the same data
//! (the same backend and the same data folder, where `AppState` lives)
//! opens its window through `open_main` again. Where it lands is compared
//! with where the first one left off: `frame`, `screen` and `post`.
//!
//! What this covers, and what it doesn't:
//! - The frame is the window's GPUI bounds on the test platform, which
//!   keeps whatever bounds it's given. The fix must restore the frame
//!   through the bounds `open_main` passes in `WindowOptions`
//!   (`window_bounds`), so this test can see it: a restore only through
//!   the macOS native frame (`native_window_state` /
//!   `restore_native_window_state`, the HIG plan's `02:T9`) never reaches
//!   the test platform and fails here. Which display the window is on
//!   isn't covered: the test platform has one.
//! - The relaunch is a second app in the same process. Only the backend
//!   (standing in for the database) and the data folder are shared, so
//!   state kept in a global doesn't carry over; a static would.
//! - The posts list's scroll position is compared by its top row
//!   (`a_relaunch_restores_the_lists_scroll`); the settings section is
//!   `settings_window_tests.rs`'s.
//!
//! Today's violations are in `fixtures/hig-restoration-baseline.txt`.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, LocalId};
use gpui_kit::{Bounds, Pixels, TestAppContext, VisualTestContext, WindowHandle, px, size};

use crate::app::reading::View;
use crate::app::{MainView, Mode};
use crate::connection::{Connection, SwitchBackend};
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle_drawn as settle;

const BASELINE: &str = include_str!("../../fixtures/hig-restoration-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-restoration-baseline.txt";

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

/// Where the main window is, as a relaunch should restore it.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    frame: Bounds<Pixels>,
    screen: View,
    /// The post open in the editor, if one is.
    post: Option<LocalId>,
}

/// What a relaunch got wrong, one line per part.
fn lost(before: &Place, after: &Place) -> Vec<String> {
    let mut out = Vec::new();
    if before.frame != after.frame {
        out.push("frame: a relaunch doesn't reopen the window where it was".to_string());
    }
    if before.screen != after.screen {
        out.push("screen: a relaunch doesn't reopen the screen you were on".to_string());
    }
    if before.post != after.post {
        out.push("post: a relaunch doesn't reopen the post you had open".to_string());
    }
    out
}

/// Start the app on `dir` and `fake` as `main` does, minus the global
/// hotkey and the platform's own setup, and open its main window.
fn launch(cx: &mut TestAppContext, dir: &Path, fake: &Arc<FakeBackend>) -> WindowHandle<MainView> {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    let backend: Arc<dyn Backend> = fake.clone();
    let fake = fake.clone();
    let dir = dir.to_path_buf();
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
        crate::open_main(backend, Some(fake), prefs, Instant::now(), cx).detach();
    });
    cx.run_until_parked();
    cx.update(|cx| crate::capture::main_window(cx))
        .expect("open_main opened the main window")
}

fn place(view: &WindowHandle<MainView>, cx: &mut VisualTestContext) -> Place {
    settle(cx);
    view.update(cx, |v, window, _| Place {
        frame: window.bounds(),
        screen: v.reading.view,
        post: (v.mode == Mode::Edit)
            .then(|| v.current.as_ref().map(|i| i.local_id.clone()))
            .flatten(),
    })
    .expect("the main window is open")
}

#[gpui_kit::test]
fn a_relaunch_restores_where_you_were(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a data folder");
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());

    // First launch: it opens on Reading. Go to the posts list, open the
    // harbour post, and make the window smaller.
    let first = launch(cx, dir.path(), &fake);
    let before = {
        let vcx = &mut VisualTestContext::from_window(first.into(), cx);
        settle(vcx);
        assert_eq!(
            place(&first, vcx).screen,
            View::Reading,
            "a launch opens on Reading"
        );
        vcx.simulate_keystrokes(&crate::keymap::keys("cmd-l"));
        settle(vcx);
        vcx.simulate_input("harb");
        settle(vcx);
        vcx.simulate_keystrokes("enter");
        settle(vcx);
        vcx.simulate_resize(size(px(900.), px(640.)));
        place(&first, vcx)
    };
    assert_eq!(
        (before.screen, before.post.clone()),
        (View::Posts, Some(LocalId("01J9PX1".into()))),
        "the first launch should end on the posts list with the harbour post open"
    );
    assert_eq!(before.frame.size, size(px(900.), px(640.)));
    cx.quit();

    // Relaunch on the same data.
    let mut second = cx.new_app();
    let handle = launch(&mut second, dir.path(), &fake);
    let after = {
        let vcx = &mut VisualTestContext::from_window(handle.into(), &second);
        place(&handle, vcx)
    };
    second.quit();

    let found = lost(&before, &after);
    if !found.is_empty() {
        eprintln!("before quitting: {before:?}\nafter relaunching: {after:?}");
    }
    crate::hig_ratchet_tests::Baseline {
        oracle: "the restoration oracle (02 O4)",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: crate::hig_ratchet_tests::Measure::Listed,
    }
    .assert(&crate::hig_ratchet_tests::keys(found), "");
}

/// The posts list reopens scrolled where it was left: the same row at its
/// top (HIG *launching*: "restore … scroll position").
#[gpui_kit::test]
fn a_relaunch_restores_the_lists_scroll(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a data folder");
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let first = launch(cx, dir.path(), &fake);
    let top = {
        let vcx = &mut VisualTestContext::from_window(first.into(), cx);
        settle(vcx);
        vcx.simulate_resize(size(px(640.), px(380.)));
        vcx.simulate_keystrokes(&crate::keymap::keys("cmd-l"));
        settle(vcx);
        first
            .update(vcx, |v, _, cx| {
                v.list_scroll.scroll_to_item_strict(
                    v.list.results().len() - 1,
                    gpui_kit::ScrollStrategy::Top,
                );
                cx.notify();
            })
            .expect("the main window is open");
        settle(vcx);
        first
            .update(vcx, |v, _, _| {
                crate::app::restore::top_row(&v.list_scroll, v.list.results().len())
            })
            .expect("the main window is open")
    };
    assert!(top > 0, "the list scrolled");
    cx.quit();

    let mut second = cx.new_app();
    let handle = launch(&mut second, dir.path(), &fake);
    let after = {
        let vcx = &mut VisualTestContext::from_window(handle.into(), &second);
        settle(vcx);
        handle
            .update(vcx, |v, _, _| {
                (
                    v.reading.view,
                    crate::app::restore::top_row(&v.list_scroll, v.list.results().len()),
                )
            })
            .expect("the main window is open")
    };
    second.quit();
    assert_eq!(after, (View::Posts, top), "the same row at the list's top");
}

/// Reading reopens on the source you were reading (a subscription here),
/// with the post you had open in it, as the posts screen reopens its post.
#[gpui_kit::test]
fn a_relaunch_restores_the_reading_source_and_post(cx: &mut TestAppContext) {
    use crate::app::reading::sources_vm::Source;
    let dir = tempfile::tempdir().expect("a data folder");
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let first = launch(cx, dir.path(), &fake);
    let before = {
        let vcx = &mut VisualTestContext::from_window(first.into(), cx);
        settle(vcx);
        first
            .update(vcx, |v, _, cx| {
                v.select_source(Source::Sub("sub-rue".into()), cx)
            })
            .expect("the main window is open");
        settle(vcx);
        let key = first
            .read_with(vcx, |v, _| {
                v.reading
                    .shown_rows()
                    .nth(1)
                    .map(crate::app::reading::vm::key)
            })
            .expect("the main window is open")
            .expect("Rue has posts");
        first
            .update(vcx, |v, window, cx| v.open_reading(key.clone(), window, cx))
            .expect("the main window is open");
        settle(vcx);
        reading_place(&first, vcx)
    };
    assert_eq!(before.0, View::Reading);
    assert_eq!(before.1, Source::Sub("sub-rue".into()));
    assert!(before.2.is_some(), "a post is open");
    cx.quit();

    let mut second = cx.new_app();
    let handle = launch(&mut second, dir.path(), &fake);
    let after = {
        let vcx = &mut VisualTestContext::from_window(handle.into(), &second);
        settle(vcx);
        reading_place(&handle, vcx)
    };
    second.quit();
    assert_eq!(after, before, "the same screen, source and open post");
}

/// The reading screen's place: the screen, the source and the open post.
fn reading_place(
    view: &WindowHandle<MainView>,
    cx: &mut VisualTestContext,
) -> (
    View,
    crate::app::reading::sources_vm::Source,
    Option<crate::app::reading::vm::Key>,
) {
    view.read_with(cx, |v, _| {
        (
            v.reading.view,
            v.reading.source.clone(),
            v.reading.opened.as_ref().map(|o| o.key.clone()),
        )
    })
    .expect("the main window is open")
}

/// A source keeps one stable name in `state.json` and reads back from it.
#[test]
fn every_source_reads_back_by_its_kept_name() {
    use crate::app::reading::sources_vm::{Smart, Source};
    let mut all: Vec<Source> = Smart::ALL.into_iter().map(Source::Smart).collect();
    all.extend([
        Source::Folder("f1".into()),
        Source::Sub("sub-rue".into()),
        Source::Own,
        Source::Hopper("h1".into()),
        Source::Trail("t1".into()),
        Source::Mentions,
        Source::Private,
    ]);
    for s in all {
        let kept = s.kept_name();
        assert_eq!(Source::from_kept_name(&kept), Some(s.clone()), "{kept}");
    }
    // The liked feeds keep the ids they had before they were renamed.
    assert_eq!(Source::Smart(Smart::Thumbed).kept_name(), "smart:thumbed");
    assert_eq!(Source::Smart(Smart::Disliked).kept_name(), "smart:disliked");
    assert_eq!(Source::from_kept_name("nowhere"), None);
}

/// The real instance the oracle landed on, held verbatim so it stays
/// caught after the fix: Burrow 0.34.0 left on the posts list with a post
/// open in a 900×640 window, and relaunched centred at 1100×720
/// (`open_main`'s `Bounds::centered`) on Reading (`launch_into_reading`)
/// with no post open, at `dfbe18b8`.
#[test]
fn the_relaunch_of_0_34_0_is_caught() {
    let at = |w: f32, h: f32| Bounds {
        origin: gpui_kit::point(px(0.), px(0.)),
        size: size(px(w), px(h)),
    };
    let before = Place {
        frame: at(900., 640.),
        screen: View::Posts,
        post: Some(LocalId("01J9PX1".into())),
    };
    let after = Place {
        frame: at(1100., 720.),
        screen: View::Reading,
        post: None,
    };
    assert_eq!(
        lost(&before, &after),
        vec![
            "frame: a relaunch doesn't reopen the window where it was",
            "screen: a relaunch doesn't reopen the screen you were on",
            "post: a relaunch doesn't reopen the post you had open",
        ]
    );
    assert!(lost(&before, &before.clone()).is_empty());
}
