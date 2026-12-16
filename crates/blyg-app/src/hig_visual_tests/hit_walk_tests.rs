//! O3, hit targets, across the app: every pressable element an `a11y::`
//! constructor builds is at least 20×20 pt in each scene of [`WALK`], and
//! in the states of `app/hig_hit_states_tests.rs` that no scene reaches
//! (HIG `accessibility § Mobility`: default 28×28, minimum 20×20).
//!
//! `hit_targets_tests` reads `debug_selector`s, so it sees only what it
//! lists. This one plays the demo scenes (`scenes.rs`) in a headless window
//! with accessibility on, and each control notes its own laid-out size, and
//! the `a11y::` call that built it, as it enters the tree
//! (`a11y::hit_probe`). A click target is an `a11y::` control, or a chain
//! that says its own role and label (O1, `a11y_names_tests`); this measures
//! the first kind, which is nearly all of them.
//!
//! Two reviewed lists say what the walk leaves out, and both fail when they
//! go stale:
//! - `fixtures/hig-hit-scenes.txt`: each demo scene that isn't in [`WALK`],
//!   with the scenes that draw its controls. A new scene fails until it is
//!   in one or the other.
//! - `fixtures/hig-hit-unmeasured.txt`: each `a11y::` control in the source
//!   that nothing here draws, with the reason. A new control fails until
//!   something draws it, or it is listed. The last part of the walk to
//!   finish compares; a run filtered to some parts says it didn't.
//!
//! `every_demo_scene_holds_the_law` plays all the scenes and checks the
//! first list's claims (minutes, so it is ignored).
//!
//! There is no baseline of small controls: the ones it found were fixed
//! with it.
//!
//! What it doesn't see:
//! - The size is the element's own box. An ancestor that clips
//!   (`overflow_hidden`) can cut the part that takes clicks; GPUI tells a
//!   test the one and not the other. (`hig_hit_states_tests` checks the
//!   clipping parents known to matter.)
//! - Text is measured with the test platform's stand-in font: heights are
//!   the real line heights, widths are close, not exact.
//! - Links inside running text (`InteractiveText`) have no element of
//!   their own, and gpui-kit's own widgets aren't `a11y::` controls.
//! - A [`Role::Splitter`] is let through: a pane divider is dragged along
//!   its whole length, and is 5 pt across so it doesn't take clicks from
//!   the panes beside it.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::sync::{Arc, Mutex};

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Bounds, Entity, Pixels, Role, TestAppContext, VisualTestContext, point, px, size};

use crate::a11y::hit_probe;
use crate::a11y_names_tests::CONTROLS;
use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::key_handlers_tests::{crate_sources, enclosing_fns, line_of, prepare};
use crate::prefs::Prefs;
use crate::scenes::Scene;
use crate::test_wait::settle;

/// The macOS minimum, in points.
const MIN: f32 = 20.;

pub(crate) const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

/// The scenes played, a test each group.
pub(crate) const WALK: [&[&str]; 4] = [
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
        "update",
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
const HELD_IN_SCENES: &[(&str, &str)] = &[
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
    ("rd-stream-fetch", "lineage.glyph"),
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

/// The `a11y::` call that built a control: the file (under `src/`) and line.
pub(crate) type Site = (String, usize);

/// One control as a scene drew it.
pub(crate) struct Target {
    pub id: String,
    pub role: Role,
    /// Where it is in its window.
    pub at: Bounds<Pixels>,
    /// What its ancestors clip it to, and which they are.
    pub place: hit_probe::Place,
    pub site: Site,
}

impl Target {
    fn size(&self) -> (f32, f32) {
        (
            f32::from(self.at.size.width),
            f32::from(self.at.size.height),
        )
    }

    fn too_small(&self) -> bool {
        let (w, h) = self.size();
        // A device pixel's rounding is no shortfall.
        self.role != Role::Splitter && (w < MIN - 0.01 || h < MIN - 0.01)
    }
}

/// The app's globals and the sample blyg, with `config` as the config file.
pub(crate) fn init(config: &str, cx: &mut TestAppContext) -> (Arc<FakeBackend>, Prefs) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(config).config());
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let (b2, p2): (Arc<dyn Backend>, _) = (fake.clone(), prefs.clone());
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(config),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
        crate::capture::headless_tests::init_without_hotkey(b2, &p2, cx);
    });
    (fake, prefs)
}

/// The main window over `backend`, wide enough that the toolbar draws
/// every button.
pub(crate) fn window(
    backend: Arc<dyn Backend>,
    fake: Option<Arc<FakeBackend>>,
    prefs: Prefs,
    cx: &mut TestAppContext,
) -> (Entity<MainView>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(backend, fake, prefs, std::time::Instant::now(), window, cx)
    });
    cx.simulate_resize(size(px(1600.), px(1000.)));
    settle(cx);
    (view, cx)
}

/// Plays the demo scene `name`.
pub(crate) fn demo(view: &Entity<MainView>, name: &str, cx: &mut VisualTestContext) {
    let scene = Scene::parse(name).unwrap_or_else(|e| panic!("{e}"));
    for n in 0..3 {
        view.update_in(cx, |v, window, cx| v.demo_step(scene, n, window, cx));
        settle(cx);
    }
}

/// What the window of `cx` draws now.
pub(crate) fn drawn(cx: &mut VisualTestContext) -> Vec<Target> {
    cx.simulate_accessibility_activation();
    let seen = hit_probe::watch(|| {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    });
    let scale = f64::from(cx.update(|window, _| window.scale_factor()));
    seen.into_iter()
        .map(|s| {
            let pt = |v: f64| px((v / scale) as f32);
            Target {
                id: s.id,
                role: s.role,
                at: Bounds::from_corners(
                    point(pt(s.bounds.x0), pt(s.bounds.y0)),
                    point(pt(s.bounds.x1), pt(s.bounds.y1)),
                ),
                place: s.place,
                site: site_of(s.built.file(), s.built.line()),
            }
        })
        .collect()
}

/// `file` as the source scan names it: under `src/`, with `/`, and without
/// the `dir/..` a `#[path]` leaves in it.
fn site_of(file: &str, line: u32) -> Site {
    let file = file.replace('\\', "/");
    let file = file
        .rsplit_once("blyg-app/src/")
        .map_or(file.as_str(), |(_, f)| f);
    let mut parts: Vec<&str> = Vec::new();
    for p in file.split('/') {
        match p {
            ".." => drop(parts.pop()),
            p => parts.push(p),
        }
    }
    (parts.join("/"), line as usize)
}

/// Every window's targets (a scene may open About, or quick capture), then
/// closes them all.
pub(crate) fn drawn_everywhere(cx: &mut VisualTestContext) -> Vec<Target> {
    let mut out = Vec::new();
    for w in cx.update(|_, cx| cx.windows()) {
        out.extend(drawn(&mut VisualTestContext::from_window(w, cx)));
    }
    // From the app, not from the window: one that is being updated can't be
    // closed, and would be drawn again with the next scene's.
    let app: &mut TestAppContext = cx;
    app.update(|cx| {
        for w in cx.windows() {
            w.update(cx, |_, window, _| window.remove_window())
                .expect("the window closes");
        }
    });
    cx.run_until_parked();
    out
}

fn play(name: &str, cx: &mut TestAppContext) -> Vec<Target> {
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    demo(&view, name, cx);
    drop(view);
    drawn_everywhere(cx)
}

/// Fails on every target under the minimum, each named once with its
/// smallest size and the scene that draws it, and on a `held` control that its scene no longer draws.
pub(crate) fn assert_big_enough(scenes: &[(&str, Vec<Target>)], held: &[(&str, &str)]) {
    let mut small: BTreeMap<String, String> = BTreeMap::new();
    let mut missing: BTreeSet<String> = BTreeSet::new();
    for (name, targets) in scenes {
        for (scene, id) in held {
            if scene == name && !targets.iter().any(|t| t.id.starts_with(id)) {
                missing.insert(format!("{scene} no longer draws {id}"));
            }
        }
        if targets.len() < 3 {
            missing.insert(format!("{name} draws {} targets", targets.len()));
        }
        for t in targets.iter().filter(|t| t.too_small()) {
            let (w, h) = t.size();
            small
                .entry(t.id.clone())
                .or_insert_with(|| format!("{w:.1}×{h:.1} pt in {name}"));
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

fn played(names: &[&'static str], cx: &mut TestAppContext) -> Vec<(&'static str, Vec<Target>)> {
    names.iter().map(|n| (*n, play(n, cx))).collect()
}

/// One part of the walk: measured, then compared with the source if it is
/// the last part to finish.
pub(crate) fn part(name: &'static str, scenes: &[(&str, Vec<Target>)], held: &[(&str, &str)]) {
    let undrawn = compare_if_last(name, scenes);
    assert_big_enough(scenes, held);
    assert!(undrawn.is_empty(), "{undrawn}");
}

// ---------------------------------------------- every control in the source

/// The parts of the walk, which together draw what there is.
const PARTS: [&str; 5] = ["writing", "reading", "blyg", "tours", "states"];

static DREW: Mutex<BTreeMap<&'static str, BTreeSet<Site>>> = Mutex::new(BTreeMap::new());

fn compare_if_last(name: &'static str, scenes: &[(&str, Vec<Target>)]) -> String {
    assert!(PARTS.contains(&name), "{name} isn't one of PARTS");
    let sites = scenes
        .iter()
        .flat_map(|(_, ts)| ts.iter().map(|t| t.site.clone()))
        .collect();
    let mut drew = DREW.lock().unwrap_or_else(|e| e.into_inner());
    drew.insert(name, sites);
    // Windows draws its own menu panel, and macOS its own key buttons: the
    // list is macOS's.
    if !cfg!(target_os = "macos") {
        return String::new();
    }
    if drew.len() < PARTS.len() {
        // Past libtest's capture: in a filtered run this is the last word.
        let _ = writeln!(
            std::io::stderr(),
            "hit walk: {} of {} parts done; hig-hit-unmeasured.txt is compared only after all",
            drew.len(),
            PARTS.len()
        );
        return String::new();
    }
    let all: BTreeSet<Site> = drew.values().flatten().cloned().collect();
    let listed = listed(UNMEASURED);
    unmeasured_faults(&source_sites(), &all, &listed)
}

const UNMEASURED: &str = include_str!("../../fixtures/hig-hit-unmeasured.txt");
const SCENES: &str = include_str!("../../fixtures/hig-hit-scenes.txt");

/// A fixture's `<key> | <reason>` lines.
fn listed(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for l in text.lines() {
        if l.trim().is_empty() || l.starts_with('#') {
            continue;
        }
        let (key, why) = l
            .split_once(" | ")
            .unwrap_or_else(|| panic!("no reason: {l}"));
        assert!(!why.trim().is_empty(), "no reason: {l}");
        assert!(
            out.insert(key.trim().to_string(), why.trim().to_string())
                .is_none(),
            "listed twice: {key}"
        );
    }
    out
}

/// Every `a11y::` control call in the crate, keyed `<file> <fn> <id as
/// written>` (and ` #2` for a second with the same key).
pub(crate) fn source_sites() -> BTreeMap<Site, String> {
    let mut out = BTreeMap::new();
    let mut files = crate_sources();
    files.sort();
    for (file, src) in files {
        sites_in(&file, &src, &mut out);
    }
    out
}

fn sites_in(file: &str, src: &str, out: &mut BTreeMap<Site, String>) {
    let (orig, code) = prepare(src);
    let chars = &code;
    let mut calls = Vec::new();
    let path: Vec<char> = "a11y::".chars().collect();
    for at in 0..chars.len().saturating_sub(path.len()) {
        if chars[at..at + path.len()] != path[..] {
            continue;
        }
        let start = at + path.len();
        let end = (start..chars.len())
            .find(|&i| !crate::key_handlers_tests::is_ident(chars[i]))
            .unwrap_or(chars.len());
        let name: String = chars[start..end].iter().collect();
        let control = CONTROLS.contains(&name.as_str()) || name == "said_button";
        if chars.get(end) == Some(&'(') && control {
            calls.push((at, end));
        }
    }
    let funcs = enclosing_fns(&code, &calls.iter().map(|c| c.0).collect::<Vec<_>>());
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for ((at, open), func) in calls.into_iter().zip(funcs) {
        let id = first_arg(&orig, &code, open);
        let key = format!("{file} {func} {id}");
        let n = seen.entry(key.clone()).or_default();
        *n += 1;
        let key = if *n == 1 { key } else { format!("{key} #{n}") };
        out.insert((file.to_string(), line_of(&code, at)), key);
    }
}

/// The first argument of the call whose `(` is at `open`, as written with
/// its spaces removed.
fn first_arg(orig: &[char], code: &[char], open: usize) -> String {
    let mut depth = 0i32;
    let mut end = open + 1;
    for (i, &c) in code.iter().enumerate().skip(open) {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        end = i;
        if depth == 0 || (depth == 1 && c == ',') {
            break;
        }
    }
    orig[open + 1..end]
        .iter()
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// What is wrong between the source's controls, those drawn, and the list
/// of those that aren't (empty: nothing).
fn unmeasured_faults(
    source: &BTreeMap<Site, String>,
    drew: &BTreeSet<Site>,
    listed: &BTreeMap<String, String>,
) -> String {
    let undrawn: BTreeMap<&str, &Site> = source
        .iter()
        .filter(|(site, _)| !drew.contains(*site))
        .map(|(site, key)| (key.as_str(), site))
        .collect();
    let mut out = Vec::new();
    for site in drew.iter().filter(|s| !source.contains_key(*s)) {
        out.push(format!("drawn, but the scan doesn't find it: {site:?}"));
    }
    for (key, (file, line)) in &undrawn {
        if !listed.contains_key(*key) {
            out.push(format!("nothing draws it ({file}:{line}): {key}"));
        }
    }
    for key in listed.keys().filter(|k| !undrawn.contains_key(k.as_str())) {
        out.push(format!("listed, but it is drawn or gone: {key}"));
    }
    if out.is_empty() {
        return String::new();
    }
    format!(
        "the controls the walk doesn't draw aren't the ones in \
         fixtures/hig-hit-unmeasured.txt. Draw a new control in a state of \
         app/hig_hit_states_tests.rs, or list it with the reason:\n{}",
        out.join("\n")
    )
}

#[test]
fn a_control_nothing_draws_must_be_listed() {
    let src = "fn bar() {\n    crate::a11y::button(\"a.open\", \"Open\");\n    \
               a11y::link((\"a.row\", i), x);\n    // a11y::button(\"no\", \"\")\n}\n";
    let mut source = BTreeMap::new();
    sites_in("x.rs", src, &mut source);
    let site = |line| ("x.rs".to_string(), line);
    assert_eq!(
        source.values().collect::<Vec<_>>(),
        ["x.rs bar \"a.open\"", "x.rs bar (\"a.row\",i)"]
    );
    let drew = BTreeSet::from([site(2)]);
    let none = BTreeMap::new();
    assert!(unmeasured_faults(&source, &drew, &none).contains("nothing draws it (x.rs:3)"));
    let ok = BTreeMap::from([("x.rs bar (\"a.row\",i)".to_string(), "why".to_string())]);
    assert_eq!(unmeasured_faults(&source, &drew, &ok), "");
    let both = BTreeSet::from([site(2), site(3)]);
    assert!(unmeasured_faults(&source, &both, &ok).contains("it is drawn or gone"));
}

// ------------------------------------------------------- every demo scene

/// The scenes a line of [`SCENES`] says draw the same controls.
fn covered_by(why: &str) -> Vec<&str> {
    why.strip_prefix("covered by ")
        .map(|c| c.split(", ").collect())
        .unwrap_or_default()
}

/// A scene added to `scenes.rs` is either played by the walk or listed with
/// the scenes that cover it.
#[test]
fn every_demo_scene_is_played_or_covered() {
    let walk: BTreeSet<&str> = WALK.iter().flat_map(|g| g.iter().copied()).collect();
    assert_eq!(
        walk.len(),
        WALK.iter().map(|g| g.len()).sum::<usize>(),
        "a scene is in WALK twice"
    );
    let listed = listed(SCENES);
    let all: BTreeSet<String> = Scene::all().into_iter().collect();
    let mut faults = Vec::new();
    for s in &all {
        match (walk.contains(s.as_str()), listed.contains_key(s)) {
            (false, false) => faults.push(format!("{s}: in neither WALK nor the list")),
            (true, true) => faults.push(format!("{s}: in WALK and the list")),
            _ => {}
        }
    }
    for s in walk
        .iter()
        .map(|s| s.to_string())
        .chain(listed.keys().cloned())
    {
        if !all.contains(&s) {
            faults.push(format!("{s}: no such scene"));
        }
    }
    for (s, why) in &listed {
        for by in covered_by(why) {
            if !walk.contains(by) {
                faults.push(format!("{s}: covered by {by}, which the walk doesn't play"));
            }
        }
    }
    assert!(
        faults.is_empty(),
        "demo scenes the hit-target walk doesn't account for. Put a scene \
         with controls of its own in WALK, or list it in \
         fixtures/hig-hit-scenes.txt: {faults:#?}"
    );
}

#[gpui_kit::test]
fn the_writing_scenes_targets_are_20_pt(cx: &mut TestAppContext) {
    part("writing", &played(WALK[0], cx), HELD_IN_SCENES);
}

#[gpui_kit::test]
fn the_reading_scenes_targets_are_20_pt(cx: &mut TestAppContext) {
    part("reading", &played(WALK[1], cx), HELD_IN_SCENES);
}

#[gpui_kit::test]
fn the_blyg_and_setup_scenes_targets_are_20_pt(cx: &mut TestAppContext) {
    part("blyg", &played(WALK[2], cx), HELD_IN_SCENES);
}

#[gpui_kit::test]
fn the_tours_targets_are_20_pt(cx: &mut TestAppContext) {
    part("tours", &played(WALK[3], cx), HELD_IN_SCENES);
}

/// Every demo scene that needs no real blyg; and each listed scene draws
/// only controls that the scenes covering it draw.
#[gpui_kit::test]
#[ignore = "plays all 370 scenes, minutes: run by hand after changing hig-hit-scenes.txt"]
fn every_demo_scene_holds_the_law(cx: &mut TestAppContext) {
    let listed = listed(SCENES);
    let all = Scene::all();
    // The update notice outlives its window here, so its scene is last.
    let scenes: Vec<(&str, Vec<Target>)> = all
        .iter()
        .map(String::as_str)
        .filter(|n| *n != "update")
        .chain(["update"])
        .filter(|n| listed.get(*n).is_none_or(|w| !covered_by(w).is_empty()))
        .map(|n| (n, play(n, cx)))
        .collect();
    let sites: BTreeMap<&str, BTreeSet<&Site>> = scenes
        .iter()
        .map(|(n, ts)| (*n, ts.iter().map(|t| &t.site).collect()))
        .collect();
    let mut faults = Vec::new();
    for (name, why) in &listed {
        let mut left = sites.get(name.as_str()).cloned().unwrap_or_default();
        for by in covered_by(why) {
            left.retain(|s| !sites[by].contains(s));
        }
        if !left.is_empty() {
            faults.push(format!("{name} also draws {left:?}"));
        }
    }
    assert!(faults.is_empty(), "not covered as listed: {faults:#?}");
    assert_big_enough(&scenes, HELD_IN_SCENES);
}

/// Every row of [`HELD_IN_SCENES`] is in a scene the walk plays.
#[test]
fn held_controls_are_in_the_walk() {
    for (scene, id) in HELD_IN_SCENES {
        assert!(
            WALK.iter().any(|g| g.contains(scene)),
            "{id}: {scene} isn't played"
        );
    }
}
