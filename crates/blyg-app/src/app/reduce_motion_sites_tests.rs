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

/// The notes pane's room holds its width for as long as the pane is drawn
/// fading out, however long the frame comes after the slide's time, and
/// goes in the frame the pane does: the layout beside it doesn't slide
/// either.
#[gpui_kit::test]
fn the_notes_room_holds_while_it_fades(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    let _on = force_reduce_motion(true);
    play(&view, Scene::NotesOpen, cx);
    view.update_in(cx, |v, window, cx| v.close_notes(window, cx));
    let late = std::time::Duration::from_millis(crate::app::notes::SLIDE_MS * 4);
    view.read_with(cx, |v, cx| {
        let now = cx.background_executor().now();
        assert!(v.notes.closing, "the pane is fading out");
        assert_eq!(v.notes.room_at(now), gpui_kit::px(v.notes.dock_w));
        assert_eq!(
            v.notes.room_at(now + late),
            gpui_kit::px(v.notes.dock_w),
            "still drawn after the slide's time: its room stays"
        );
    });
    cx.executor().advance_clock(late);
    cx.run_until_parked();
    view.read_with(cx, |v, cx| {
        let now = cx.background_executor().now();
        assert!(!v.notes.closing, "the pane is gone");
        assert_eq!(v.notes.room_at(now), gpui_kit::px(0.));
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

/// The site names the sources give `delight::motion("…")` and
/// `delight::sheet_in(…, "…")`, with the file each is in.
fn sites_in_sources() -> Vec<(String, String)> {
    use crate::hig_scan_tests::close_of;
    use crate::key_handlers_tests::{crate_sources, is_ident, prepare};
    let literal_at = |orig: &[char], from: usize, to: usize| -> Option<String> {
        let q = (from..to).find(|&i| orig[i] == '"')?;
        let e = (q + 1..to).find(|&i| orig[i] == '"')?;
        Some(orig[q + 1..e].iter().collect())
    };
    let mut out = Vec::new();
    for (file, src) in crate_sources() {
        let (orig, code) = prepare(&src);
        let text: String = code.iter().collect();
        for name in ["motion(", "sheet_in("] {
            for (b, _) in text.match_indices(name) {
                // Char positions (the prepared code is char-aligned).
                let i = text[..b].chars().count();
                if i > 0 && (is_ident(code[i - 1]) || code[i - 1] == '.') {
                    continue;
                }
                let open = i + name.len() - 1;
                let close = close_of(&code, open);
                let site = if name == "motion(" {
                    // `motion(site)` in `sheet_in` passes its own argument on.
                    literal_at(&orig, open, close)
                } else {
                    // Its last argument.
                    let last = (open..close).rev().find(|&k| orig[k] == '"');
                    let first =
                        last.and_then(|l| (open..l).rev().find(|&k| orig[k] == '"').zip(Some(l)));
                    first.and_then(|(f, l)| literal_at(&orig, f, l + 1))
                };
                let is_def = text[..b].trim_end().ends_with("fn");
                if let Some(site) = site.filter(|_| !is_def) {
                    out.push((site, file.clone()));
                }
            }
        }
    }
    out
}

/// The site names the tests play: `cuts("…"` and `site_cuts("…"`.
fn sites_in_tests() -> Vec<String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out = Vec::new();
    let mut dirs = vec![root];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).expect("read src") {
            let p = e.expect("entry").path();
            if p.is_dir() {
                dirs.push(p);
                continue;
            }
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !(name.ends_with("_tests.rs") || name == "tests.rs") {
                continue;
            }
            let src = std::fs::read_to_string(&p).expect("read");
            for (i, _) in src.match_indices("cuts(") {
                let rest = src[i + "cuts(".len()..].trim_start();
                if let Some(rest) = rest.strip_prefix('"')
                    && let Some((site, _)) = rest.split_once('"')
                {
                    out.push(site.to_string());
                }
            }
        }
    }
    out
}

/// Every site the sources name has one name, and a test above (or in
/// `ai/view_tests.rs`, `onboarding/tests.rs`) that plays it.
#[test]
fn every_motion_site_is_unique_and_played_by_a_test() {
    let sites = sites_in_sources();
    assert!(sites.len() >= 14, "the scan finds the sites: {sites:?}");
    let mut names: Vec<&str> = sites.iter().map(|(s, _)| s.as_str()).collect();
    names.sort_unstable();
    let twice: Vec<&&str> = names
        .windows(2)
        .filter(|w| w[0] == w[1])
        .map(|w| &w[0])
        .collect();
    assert!(twice.is_empty(), "site names used twice: {twice:?}");
    let played = sites_in_tests();
    let unplayed: Vec<&(String, String)> =
        sites.iter().filter(|(s, _)| !played.contains(s)).collect();
    assert!(
        unplayed.is_empty(),
        "sites no test plays (add a `cuts`/`site_cuts` test): {unplayed:?}"
    );
}

/// A forcing that ends puts back the one it was made under.
#[test]
fn a_forcing_puts_back_the_one_before_it() {
    let _outer = force_reduce_motion(true);
    {
        let _inner = force_reduce_motion(false);
        assert!(!crate::app::delight::reduce_motion());
    }
    assert!(
        crate::app::delight::reduce_motion(),
        "the outer forcing holds again"
    );
}
