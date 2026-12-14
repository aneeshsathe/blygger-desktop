//! HIG `01` O3, in the running view: with Reduce Motion on, every
//! animation that moves, resizes or repeats takes its still variant.
//!
//! `reduce_motion_tests.rs` reads the sources: a moving animation sits in
//! the `Moving` arm of `delight::motion(site)`, and the `Still` arm doesn't
//! move. These play the scenes that draw each site, in the app's own render
//! path, with Reduce Motion forced on and then off
//! (`delight::force_reduce_motion`), and read which way each site went: on,
//! it went `Still` and never `Moving`; off, `Moving` (so the scene does
//! reach it, and the gate is what chose).
//!
//! The AI's dot, the tour's ring and the reading slots' sheet need their
//! own set-ups: their tests are in `ai/view_tests.rs` and
//! `onboarding/tests.rs`, through [`cuts`].
//!
//! Windows reports no Reduce Motion setting of its own yet (`01:A12`), so
//! there a site goes `Still` only under `BLYGGER_REDUCE_MOTION`; the forcing
//! here is the same on both.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use crate::app::MainView;
use crate::app::delight::{Motion, force_reduce_motion, motions_seen};
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::scenes::Scene;
use crate::test_wait::{settle, settle_drawn};

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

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

/// Play `scene`'s steps.
fn play(view: &Entity<MainView>, scene: Scene, cx: &mut VisualTestContext) {
    for n in 0..3 {
        view.update_in(cx, |v, window, cx| v.demo_step(scene, n, window, cx));
        settle(cx);
    }
}

/// The ways `site` went since the last forcing.
fn went(site: &str) -> Vec<Motion> {
    motions_seen()
        .into_iter()
        .filter(|(s, _)| *s == site)
        .map(|(_, m)| m)
        .collect()
}

/// With Reduce Motion on, `site` (drawn by `arrange`) went `Still` and
/// never `Moving`; drawn again with it off, it went `Moving`.
fn site_cuts(
    site: &str,
    cx: &mut TestAppContext,
    arrange: impl FnOnce(&Entity<MainView>, &mut VisualTestContext),
) {
    let (view, cx) = setup(cx);
    cuts(site, &view, cx, arrange);
}

/// [`site_cuts`] in a window a test has set up its own way (the tour's,
/// the AI's).
pub(crate) fn cuts(
    site: &str,
    view: &Entity<MainView>,
    cx: &mut VisualTestContext,
    arrange: impl FnOnce(&Entity<MainView>, &mut VisualTestContext),
) {
    let on = force_reduce_motion(true);
    arrange(view, cx);
    redraw(cx);
    let seen = went(site);
    assert!(
        seen.contains(&Motion::Still) && !seen.contains(&Motion::Moving),
        "with Reduce Motion on, {site} went {seen:?} (all: {:?})",
        motions_seen()
    );
    drop(on);
    let _off = force_reduce_motion(false);
    redraw(cx);
    let seen = went(site);
    assert!(
        seen.contains(&Motion::Moving),
        "with Reduce Motion off, {site} went {seen:?}: the scene no longer draws it"
    );
}

/// Draw every window again (quick capture's panel is a window of its own).
fn redraw(cx: &mut VisualTestContext) {
    settle_drawn(cx);
    cx.update(|_, cx| {
        for w in cx.windows() {
            let _ = w.update(cx, |_, window, _| window.refresh());
        }
    });
    cx.run_until_parked();
}

fn scene(s: Scene) -> impl FnOnce(&Entity<MainView>, &mut VisualTestContext) {
    move |view, cx| play(view, s, cx)
}

/// The toast fades where it rests (no rise).
#[gpui_kit::test]
fn the_toast_fades_in_place(cx: &mut TestAppContext) {
    site_cuts("toast", cx, scene(Scene::Toast));
}

/// The status bar's refusal is a colour flash, not a shake.
#[gpui_kit::test]
fn the_status_bar_flashes_instead_of_shaking(cx: &mut TestAppContext) {
    site_cuts("shake", cx, |view, cx| {
        view.update(cx, |v, cx| {
            v.shake_gen += 1;
            cx.notify();
        });
    });
}

/// The syncing dot holds still instead of breathing.
#[gpui_kit::test]
fn the_syncing_dot_holds_still(cx: &mut TestAppContext) {
    site_cuts("sync-pulse", cx, |view, cx| {
        view.update(cx, |v, cx| {
            v.loading = true;
            v.publishing = false;
            cx.notify();
        });
    });
}

/// Quick capture's panel fades in where it rests.
#[gpui_kit::test]
fn quick_capture_fades_in_place(cx: &mut TestAppContext) {
    site_cuts("capture", cx, scene(Scene::Capture));
}

/// The notes pane opens at its width and fades in, not grows.
#[gpui_kit::test]
fn the_notes_pane_fades_instead_of_growing(cx: &mut TestAppContext) {
    site_cuts("notes-drawer", cx, scene(Scene::NotesOpen));
}

/// The notes pane's room holds its width while it fades out: the layout
/// beside it doesn't slide either.
#[gpui_kit::test]
fn the_notes_room_holds_while_it_fades(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    let _on = force_reduce_motion(true);
    play(&view, Scene::NotesOpen, cx);
    view.update_in(cx, |v, window, cx| v.close_notes(window, cx));
    view.read_with(cx, |v, cx| {
        let now = cx.background_executor().now();
        assert!(v.notes.closing, "the pane is fading out");
        assert_eq!(v.notes.room_at(now), gpui_kit::px(v.notes.dock_w));
    });
}

/// The Publish sheet fades in where it rests (no drop).
#[gpui_kit::test]
fn the_publish_sheet_fades_in_place(cx: &mut TestAppContext) {
    site_cuts("sheet", cx, scene(Scene::Publish));
}

/// The Site sheet fades in where it rests.
#[gpui_kit::test]
fn the_site_sheet_fades_in_place(cx: &mut TestAppContext) {
    site_cuts("site-sheet", cx, scene(Scene::SiteAppearance));
}

/// The Reading sheets fade in where they rest.
#[gpui_kit::test]
fn a_reading_sheet_fades_in_place(cx: &mut TestAppContext) {
    site_cuts("reading-sheet", cx, scene(Scene::RdSubscribe));
}

/// The extensions' sheets fade in where they rest.
#[gpui_kit::test]
fn an_extension_sheet_fades_in_place(cx: &mut TestAppContext) {
    site_cuts("ext-sheet", cx, scene(Scene::ExtManage));
}

/// A profile fades in where it rests (no slide from the right).
#[gpui_kit::test]
fn a_profile_fades_in_place(cx: &mut TestAppContext) {
    site_cuts("profile-sheet", cx, scene(Scene::PfFeed));
}

/// The browser pane is in place at once (no slide from the right).
#[gpui_kit::test]
fn the_browser_pane_fades_in_place(cx: &mut TestAppContext) {
    site_cuts("browser-slide", cx, scene(Scene::BrSlide));
}
