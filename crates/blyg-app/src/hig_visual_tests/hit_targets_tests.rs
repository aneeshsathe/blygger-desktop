//! O3, hit targets: every click target measured here is at least 20×20 pt,
//! the macOS minimum (HIG `accessibility § Mobility`: default 28×28,
//! minimum 20×20).
//!
//! It draws real scenes in a headless window on the FakeBackend and reads
//! each target's laid-out bounds (`debug_bounds`, the harness the GPUI
//! tests here already use). A scene lists its click targets from the same
//! data the view draws them from (the toolbar's buttons, the sources
//! pane's entries), so a new button or a new kind of source row is
//! measured without editing this file. Each scene must measure at least
//! as many targets as it does today, and the Reader at least one of each
//! kind of sources row.
//!
//! What it can't see yet: an element is measurable only when it carries a
//! `debug_selector`, and of the app's ~415 `.on_click(` sites many don't
//! (the sources pane's folder and subscription rows, for example). The
//! exhaustive walk waits for the accessibility annotations (01:A2–A6),
//! which give every click target a role and a name; until then the scenes
//! below are the oracle's reach, and each one fails if a target it lists
//! isn't drawn.

use std::collections::BTreeMap;
use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, px, size};

use crate::app::MainView;
use crate::app::reading::sources_vm::Entry;
use crate::app::reading::stream_vm::ReadMode;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle;

const BASELINE: &str = include_str!("../../fixtures/hig-hit-target-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-hit-target-baseline.txt";

/// The macOS minimum, in points (one GPUI pixel is one point).
const MIN: f32 = 20.;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(CONNECTED),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
    });
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let backend: Arc<dyn Backend> = fake.clone();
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
    // Wide enough that the toolbar draws every button.
    cx.simulate_resize(size(px(1600.), px(1000.)));
    settle(cx);
    (view, cx)
}

/// A selector as `debug_bounds` wants it. Leaked: a test draws a few
/// dozen.
fn leak(s: String) -> &'static str {
    s.leak()
}

/// The toolbar's buttons as this scene draws them.
fn toolbar_targets(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Vec<&'static str> {
    view.read_with(cx, |v, cx| {
        v.toolbar_buttons(cx)
            .into_iter()
            .map(|b| leak(format!("tb-{}", b.action)))
            .collect()
    })
}

/// The sources pane's click targets that carry a selector: smart feeds,
/// your blyg, Mentions, Private, hoppers, and each folder's disclosure
/// triangle (`src-disclose-<folder>`).
fn sources_targets(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Vec<&'static str> {
    let mut out = vec!["sources-toggle"];
    out.extend(view.read_with(cx, |v, _| {
        v.source_entries()
            .into_iter()
            .filter_map(|e| match e {
                Entry::Smart { smart, .. } => Some(format!("src-smart-{}", smart.label())),
                Entry::Own => Some("src-own".into()),
                Entry::Mentions { .. } => Some("src-mentions".into()),
                Entry::Private { .. } => Some("src-private".into()),
                Entry::Hopper(h) => Some(format!("src-hopper-{}", h.id)),
                Entry::Folder { folder, .. } => Some(format!("src-disclose-{}", folder.id)),
                // No selector on these rows yet (see the module docs).
                Entry::Heading(_) | Entry::Sub { .. } | Entry::Trail(_) => None,
            })
            .map(leak)
            .collect::<Vec<_>>()
    }));
    out
}

/// Each target's bounds in this frame; fails on one that isn't drawn.
fn measure(
    scene: &str,
    targets: &[&'static str],
    cx: &mut VisualTestContext,
) -> BTreeMap<String, Bounds<Pixels>> {
    targets
        .iter()
        .map(|&sel| {
            let b = cx
                .debug_bounds(sel)
                .unwrap_or_else(|| panic!("{scene}: {sel} is listed but not drawn"));
            (format!("{scene} | {sel}"), b)
        })
        .collect()
}

/// The fewest targets each scene measures today, so a scene that stops
/// drawing its toolbar or its sources pane fails rather than passing on
/// nothing.
const POSTS_MIN: usize = 10;
const READER_MIN: usize = 28;

/// Each kind of sources-pane row the Reader scene must measure at least
/// one of.
const SOURCE_KINDS: &[&str] = &[
    "src-smart-",
    "src-own",
    "src-mentions",
    "src-hopper-",
    "src-disclose-",
];

/// Every scene's measured targets: the Posts screen as it opens, then the
/// Reader with its sources pane.
fn measured(cx: &mut TestAppContext) -> BTreeMap<String, Bounds<Pixels>> {
    let (view, cx) = setup(cx);
    let mut all = BTreeMap::new();
    let posts = toolbar_targets(&view, cx);
    all.extend(measure("posts", &posts, cx));
    view.update_in(cx, |v, window, cx| {
        v.set_read_mode(ReadMode::Reader, window, cx)
    });
    settle(cx);
    let mut reader = toolbar_targets(&view, cx);
    reader.extend(sources_targets(&view, cx));
    all.extend(measure("reader", &reader, cx));
    let count = |scene: &str| all.keys().filter(|k| k.starts_with(scene)).count();
    let (p, r) = (count("posts | "), count("reader | "));
    assert!(
        p >= POSTS_MIN && r >= READER_MIN,
        "measured {p} targets in posts (at least {POSTS_MIN}) and {r} in reader (at least {READER_MIN})"
    );
    for kind in SOURCE_KINDS {
        assert!(
            all.keys()
                .any(|k| k.starts_with(&format!("reader | {kind}"))),
            "no {kind} target measured in the Reader"
        );
    }
    all
}

/// A target's size as a figure: `<w>×<h> pt`, to a tenth.
fn figure(b: &Bounds<Pixels>) -> String {
    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
    format!("{w:.1}×{h:.1} pt")
}

/// The law, on one target: `None` when it is at least [`MIN`] each way.
fn too_small(b: &Bounds<Pixels>) -> Option<String> {
    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
    (w < MIN || h < MIN).then(|| figure(b))
}

/// A figure's smaller side: bigger is better.
fn score(figure: &str) -> f32 {
    figure
        .trim_end_matches(" pt")
        .split('×')
        .map(|n| n.parse::<f32>().expect("a size"))
        .fold(f32::INFINITY, f32::min)
}

#[gpui_kit::test]
fn every_measured_click_target_is_at_least_20_pt(cx: &mut TestAppContext) {
    let found = measured(cx);
    let bad: BTreeMap<String, String> = found
        .iter()
        .filter_map(|(k, b)| too_small(b).map(|f| (k.clone(), f)))
        .collect();
    crate::hig_ratchet_tests::Baseline {
        oracle: "O3 hit targets",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: crate::hig_ratchet_tests::Measure::Score(score),
    }
    .assert(&crate::hig_ratchet_tests::scored(bad), "");
}

/// The instance the oracle landed on: the sources pane's folder
/// disclosure triangle (`reading/sources.rs`, `src-disclose-<folder>`),
/// a 10 pt-wide `▸`, measured in the Reader. HIG 01:A13 made it 20×20
/// (`min_hit_target`) and deleted its baseline lines, so the oracle now
/// measures it at the floor and finds nothing.
#[gpui_kit::test]
fn the_folder_disclosure_is_20_pt(cx: &mut TestAppContext) {
    let found = measured(cx);
    let key = format!(
        "reader | src-disclose-{}",
        crate::fake::reading_seed::FOLDER_FRIENDS
    );
    let b = found
        .get(&key)
        .unwrap_or_else(|| panic!("{key} isn't measured"));
    assert_eq!(f32::from(b.size.width), 20., "{b:?}");
    assert_eq!(f32::from(b.size.height), 20., "{b:?}");
    assert_eq!(too_small(b), None);
}

/// The oracle's measure on the triangle's old box and on its new one: a
/// 10×16 target is too small and says its size, a 20×20 one is not.
#[test]
fn too_small_tells_the_old_triangle_from_the_new() {
    let at = |w: f32, h: f32| Bounds::new(gpui_kit::point(px(0.), px(0.)), size(px(w), px(h)));
    assert_eq!(too_small(&at(10., 16.)).as_deref(), Some("10.0×16.0 pt"));
    assert_eq!(too_small(&at(20., 20.)), None);
}
