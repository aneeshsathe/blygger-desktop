//! O3, hit targets, across the app: every pressable element an `a11y::`
//! constructor builds is at least 20×20 pt in each scene of [`WALK`] (HIG
//! `accessibility § Mobility`: default 28×28, minimum 20×20).
//!
//! `hit_targets_tests` reads `debug_selector`s, so it sees only what it
//! lists. This one plays the demo scenes (`scenes.rs`) in a headless window
//! with accessibility on, and each control notes its own laid-out size as
//! it enters the tree (`a11y::hit_probe`). Every click target in blyg-app
//! is built from an `a11y::` control (O1, `a11y_names_tests`), so a new
//! control in a scene is measured with nothing to register. [`WALK`] was
//! chosen to draw every control that any demo scene draws, in the fewest
//! scenes; `every_demo_scene_holds_the_law` plays them all (minutes, so it
//! is ignored): run it after adding a scene or a surface.
//!
//! There is no baseline: the 60-odd controls it found were fixed with it.
//!
//! What it doesn't see:
//! - The size is the element's own box. An ancestor that clips
//!   (`overflow_hidden`) can cut the part that takes clicks; GPUI tells a
//!   test the one and not the other.
//! - Text is measured with the test platform's stand-in font: heights are
//!   the real line heights, widths are close, not exact.
//! - Links inside running text (`InteractiveText`) have no element of
//!   their own, and gpui-kit's own widgets aren't `a11y::` controls.
//! - A [`Role::Splitter`] is let through: a pane divider is dragged along
//!   its whole length, and is 5 pt across so it doesn't take clicks from
//!   the panes beside it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, Role, TestAppContext, VisualTestContext, px, size};

use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::scenes::Scene;
use crate::test_wait::settle;

/// The macOS minimum, in points.
const MIN: f64 = 20.;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

/// The scenes played, a test each group.
const WALK: [&[&str]; 4] = [
    // Writing, publishing, settings, the side panes, the other windows.
    &[
        "about",
        "ai-checkpoint-details",
        "ai-palette",
        "ai-settings",
        "capture",
        "cm-mention",
        "conflict",
        "connect",
        "disconnect",
        "no-disclosure",
        "notes-menu",
        "publish",
        "settings-full",
        "side-writing",
        "switcher",
        "tb-delete",
        "tb-discard",
        "tb-format-row",
        "tb-withdraw",
        "upkeep-diff",
        "upkeep-signals",
        "upkeep-stale-refs",
    ],
    // Reading, profiles.
    &[
        "pf-blogroll",
        "pf-connections",
        "pf-own",
        "rd-browse-history",
        "rd-burst",
        "rd-discover",
        "rd-folder-menu",
        "rd-hopper-picker",
        "rd-in-response",
        "rd-mentions",
        "rd-more-menu",
        "rd-own-fork",
        "rd-pill",
        "rd-post-menu",
        "rd-quote",
        "rd-site",
        "rd-stream-catchup",
        "rd-stream-fetch",
        "rd-stream-lineage",
        "rd-stub-passage",
        "rd-sub-menu",
        "rd-sub-rename",
        "rd-subscribe",
    ],
    // Access, contacts, extensions, the blyg's site, onboarding.
    &[
        "aa-access",
        "aa-ai",
        "aa-dictionary",
        "aa-publish",
        "aa-token",
        "ct-author",
        "ct-book",
        "ct-sent",
        "ext-manage",
        "ext-palette",
        "ob-ai",
        "ob-buttons",
        "ob-connect",
        "ob-news",
        "ob-tour",
        "ob-welcome",
        "site-custom",
        "site-extensions",
        "site-home",
        "site-links",
        "site-network",
        "site-profile",
        "site-updates",
    ],
    // The tours.
    &[
        "tut-agentic-edition+",
        "tut-consent",
        "tut-cross-post+",
        "tut-discover+",
        "tut-focus+",
        "tut-generated",
        "tut-opml+",
        "tut-palette+",
        "tut-quiet-writing",
        "tut-ring+",
        "tut-serendipity+",
        "tut-tangle+",
        "tut-tour-extensions",
        "tut-tour-extensions-end",
        "tut-tours",
        "tut-trash",
    ],
];

/// Controls this oracle found too small, with the scene that draws each:
/// the walk fails if one is no longer drawn there, so it can't pass on
/// nothing. (The start of the AX identifier; the rest is data.)
const HELD: &[(&str, &str)] = &[
    ("side-writing", "nearby.close"),
    ("side-writing", "status.kind"),
    ("notes-menu", "notes.close"),
    ("connect", "connect.by-token"),
    ("settings-full", "help.on-launch"),
    ("conflict", "status.conflict"),
    ("upkeep-stale-refs", "refs.last-run"),
    ("ai-checkpoint-details", "tk.checkpoint-details"),
    ("rd-browse-history", "browse.history-close"),
    ("rd-burst", "background.part"),
    ("rd-discover", "discover.client"),
    ("rd-mentions", "responses.page"),
    ("rd-stream-fetch", "stream.date"),
    ("rd-quote", "picker.src-mine"),
    ("rd-quote", "lineage.glyph"),
    ("rd-stub-passage", "stub.choose"),
    ("rd-stream-fetch", "reading.copies"),
    ("aa-access", "access.revoke"),
    ("ct-book", "contact.url"),
    ("ct-sent", "sent.target"),
    ("site-custom", "site.from-paper"),
    ("site-links", "site.up"),
    ("site-links", "site.down"),
    ("site-links", "site.remove"),
    ("ob-welcome", "ob.blygger-org"),
    ("ob-connect", "ob.back"),
    ("tut-cross-post+", "macro.folded"),
    ("tut-tour-extensions-end", "ext.notice"),
    ("tut-trash", "tutorial.end"),
];

/// One control as a scene drew it.
struct Target {
    id: String,
    role: Role,
    w: f64,
    h: f64,
}

impl Target {
    fn too_small(&self) -> bool {
        self.role != Role::Splitter && (self.w < MIN || self.h < MIN)
    }
}

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let backend: Arc<dyn Backend> = fake.clone();
    let (b2, p2) = (backend.clone(), prefs.clone());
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
    // Wide enough that the toolbar draws every button.
    cx.simulate_resize(size(px(1600.), px(1000.)));
    settle(cx);
    (view, cx)
}

/// What the window of `cx` draws now.
fn drawn(cx: &mut VisualTestContext) -> Vec<Target> {
    cx.simulate_accessibility_activation();
    crate::a11y::hit_probe::SEEN.take();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let scale = f64::from(cx.update(|window, _| window.scale_factor()));
    crate::a11y::hit_probe::SEEN
        .take()
        .into_iter()
        .map(|(id, role, r)| Target {
            id,
            role,
            w: r.width() / scale,
            h: r.height() / scale,
        })
        .collect()
}

/// Plays `name` in a new window and measures it, with any window the scene
/// opened (About, quick capture); then closes them all.
fn play(name: &str, cx: &mut TestAppContext) -> Vec<Target> {
    let scene = Scene::parse(name).unwrap_or_else(|e| panic!("{e}"));
    let (view, cx) = setup(cx);
    for n in 0..3 {
        view.update_in(cx, |v, window, cx| v.demo_step(scene, n, window, cx));
        settle(cx);
    }
    let mut out = Vec::new();
    for w in cx.update(|_, cx| cx.windows()) {
        out.extend(drawn(&mut VisualTestContext::from_window(w, cx)));
    }
    drop(view);
    cx.update(|_, cx| {
        for w in cx.windows() {
            let _ = w.update(cx, |_, window, _| window.remove_window());
        }
    });
    cx.run_until_parked();
    out
}

/// Plays `names` and fails on every target under the minimum, each named
/// once with its smallest size and a scene that draws it.
fn walk(names: &[&str], cx: &mut TestAppContext) {
    let mut small: BTreeMap<String, String> = BTreeMap::new();
    let mut missing: BTreeSet<String> = BTreeSet::new();
    for &name in names {
        let targets = play(name, cx);
        for (scene, id) in HELD {
            if *scene == name && !targets.iter().any(|t| t.id.starts_with(id)) {
                missing.insert(format!("{scene} no longer draws {id}"));
            }
        }
        if targets.len() < 3 {
            missing.insert(format!("{name} draws {} targets", targets.len()));
        }
        for t in targets.iter().filter(|t| t.too_small()) {
            small
                .entry(t.id.clone())
                .or_insert_with(|| format!("{:.1}×{:.1} pt in {name}", t.w, t.h));
        }
    }
    assert!(missing.is_empty(), "the walk lost its reach: {missing:#?}");
    assert!(
        small.is_empty(),
        "{} click targets are under 20×20 pt. Grow the box, not the look: \
         `hit_tall`, `hit_slop` or `min_hit_target` (a11y.rs, *Hit targets*). {small:#?}",
        small.len()
    );
}

#[gpui_kit::test]
fn the_writing_scenes_targets_are_20_pt(cx: &mut TestAppContext) {
    walk(WALK[0], cx);
}

#[gpui_kit::test]
fn the_reading_scenes_targets_are_20_pt(cx: &mut TestAppContext) {
    walk(WALK[1], cx);
}

#[gpui_kit::test]
fn the_blyg_and_setup_scenes_targets_are_20_pt(cx: &mut TestAppContext) {
    walk(WALK[2], cx);
}

#[gpui_kit::test]
fn the_tours_targets_are_20_pt(cx: &mut TestAppContext) {
    walk(WALK[3], cx);
}

/// Every demo scene that needs no real blyg.
#[gpui_kit::test]
#[ignore = "plays all 370 scenes, minutes: run by hand after adding a scene"]
fn every_demo_scene_holds_the_law(cx: &mut TestAppContext) {
    let all = Scene::all();
    let names: Vec<&str> = all
        .iter()
        .map(String::as_str)
        .filter(|n| !n.starts_with("live") && *n != "connect-check")
        .collect();
    walk(&names, cx);
}

/// Every row of [`HELD`] is in a scene the walk plays.
#[test]
fn held_controls_are_in_the_walk() {
    for (scene, id) in HELD {
        assert!(
            WALK.iter().any(|g| g.contains(scene)),
            "{id}: {scene} isn't played"
        );
    }
}
