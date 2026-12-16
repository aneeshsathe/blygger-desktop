//! What the window tests of HIG 01 read: the accessibility tree a test
//! window builds once accessibility is switched on (what VoiceOver would be
//! sent), its nodes found by the element ids that made them, by role, and
//! whether a screen reader can press one. The tree names a node's element
//! only in debug builds, so this is left out of a `--release` run.
#![cfg(debug_assertions)]

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};

use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

/// The main window on sample data, connected, at 1600×1000 (wide enough
/// that the toolbar draws every button), settled.
pub(crate) fn ax_main_window(
    cx: &mut TestAppContext,
) -> (Entity<MainView>, &mut VisualTestContext) {
    ax_main_window_with(cx, FakeBackend::with_timing(Timing::instant()))
}

/// [`ax_main_window`] on a fake the test set up (`.chronological()`, …).
pub(crate) fn ax_main_window_with(
    cx: &mut TestAppContext,
    fake: FakeBackend,
) -> (Entity<MainView>, &mut VisualTestContext) {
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
    let fake = Arc::new(fake.without_media_cache());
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
    cx.simulate_resize(size(px(1600.), px(1000.)));
    crate::test_wait::settle(cx);
    (view, cx)
}

/// Runs a keymap action by its name, as the menu or the palette would.
pub(crate) fn ax_run(cx: &mut VisualTestContext, action: &str) {
    let make = crate::keymap::table()
        .into_iter()
        .find(|k| k.action == action)
        .and_then(|k| k.new_action)
        .unwrap_or_else(|| panic!("no action {action}"));
    cx.update(|window, cx| window.dispatch_action(make(), cx));
    crate::test_wait::settle(cx);
}

/// The accessibility tree, after switching accessibility on and drawing a
/// frame (HIG 01).
pub(crate) fn ax_tree(cx: &mut VisualTestContext) -> serde_json::Value {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let json = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .expect("accessibility is on, so the window built a tree");
    serde_json::from_str(&json).expect("the tree is JSON")
}

/// The key of the node an element with GPUI id `id` made (the tree names
/// it by the id's `Debug`, in debug builds).
pub(crate) fn ax_key(t: &serde_json::Value, id: impl Into<gpui_kit::ElementId>) -> Option<String> {
    let id = format!("{:?}", id.into());
    t["nodes"]
        .as_object()
        .expect("nodes")
        .iter()
        .find(|(_, n)| n["element_id"].as_str() == Some(id.as_str()))
        .map(|(k, _)| k.clone())
}

pub(crate) fn ax(t: &serde_json::Value, id: impl Into<gpui_kit::ElementId>) -> &serde_json::Value {
    let id = id.into();
    let key = ax_key(t, id.clone()).unwrap_or_else(|| panic!("no node for {id} in {t:#}"));
    &t["nodes"][key]["aria"]
}

/// The (key, aria) of every node whose role is `role`.
pub(crate) fn ax_with_role<'a>(
    t: &'a serde_json::Value,
    role: &str,
) -> Vec<(&'a str, &'a serde_json::Value)> {
    t["nodes"]
        .as_object()
        .expect("nodes")
        .iter()
        .filter(|(_, n)| n["aria"]["role"] == role)
        .map(|(k, n)| (k.as_str(), &n["aria"]))
        .collect()
}

pub(crate) fn ax_pressable(a: &serde_json::Value) -> bool {
    a["on_action"]
        .as_array()
        .is_some_and(|v| v.iter().any(|x| x == "Click"))
}

/// The AccessKit node a built element writes, as the window would build it
/// (no window: where the flags `Ax` sets show).
pub(crate) fn ax_node_of<E: gpui_kit::Element>(el: &E) -> gpui_kit::accesskit::Node {
    let mut node =
        gpui_kit::accesskit::Node::new(el.a11y_role().unwrap_or(gpui_kit::Role::Unknown));
    el.write_a11y_info(&mut node);
    node
}

/// The one node with `role` and `label`, as `(key, aria)`; fails naming
/// the labels that role has.
pub(crate) fn ax_named<'a>(
    t: &'a serde_json::Value,
    role: &str,
    label: &str,
) -> (&'a str, &'a serde_json::Value) {
    let all = ax_with_role(t, role);
    let found: Vec<_> = all
        .iter()
        .filter(|(_, a)| a["label"] == label)
        .copied()
        .collect();
    match found.as_slice() {
        [one] => *one,
        _ => panic!(
            "{} {role} nodes named {label:?}; the {role}s: {:?}",
            found.len(),
            all.iter()
                .map(|(_, a)| a["label"].clone())
                .collect::<Vec<_>>()
        ),
    }
}

/// The keys of every node under the node `key`.
pub(crate) fn ax_descendants(t: &serde_json::Value, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut todo = vec![key.to_string()];
    while let Some(k) = todo.pop() {
        for c in t["nodes"][&k]["children"].as_array().into_iter().flatten() {
            let c = c.as_str().expect("a child key").to_string();
            out.push(c.clone());
            todo.push(c);
        }
    }
    out
}

/// The nodes with `role` at or under the element with GPUI id `id`, as
/// `(key, aria)`, in their order in the set.
pub(crate) fn ax_under<'a>(
    t: &'a serde_json::Value,
    id: impl Into<gpui_kit::ElementId>,
    role: &str,
) -> Vec<(String, &'a serde_json::Value)> {
    let id = id.into();
    let root = ax_key(t, id.clone()).unwrap_or_else(|| panic!("no node for {id}"));
    let mut out: Vec<(String, &serde_json::Value)> = std::iter::once(root.clone())
        .chain(ax_descendants(t, &root))
        .map(|k| {
            let a = &t["nodes"][&k]["aria"];
            (k, a)
        })
        .filter(|(_, a)| a["role"] == role)
        .collect();
    out.sort_by_key(|(_, a)| a["position_in_set"].as_u64());
    out
}

/// The element id of the node `key` names (its `Debug`).
pub(crate) fn ax_element_id(t: &serde_json::Value, key: &str) -> String {
    t["nodes"][key]["element_id"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// Every node's element id, sorted.
pub(crate) fn ax_element_ids(t: &serde_json::Value) -> Vec<String> {
    let mut ids: Vec<String> = t["nodes"]
        .as_object()
        .expect("nodes")
        .values()
        .filter_map(|n| n["element_id"].as_str().map(str::to_string))
        .collect();
    ids.sort();
    ids
}

/// A hosted sheet says its title once (HIG 01:A4): the host's dialog
/// (`sheet.dialog`) is named `title`, and no other node is.
pub(crate) fn ax_sheet_titled_once(t: &serde_json::Value, title: &str) {
    assert_eq!(ax(t, "sheet.dialog")["label"], title, "the dialog's title");
    let named: Vec<&str> = t["nodes"]
        .as_object()
        .expect("nodes")
        .iter()
        .filter(|(_, n)| n["aria"]["label"] == title)
        .map(|(k, _)| k.as_str())
        .collect();
    assert_eq!(named.len(), 1, "{title:?} is said by {named:?}");
}

/// The radios of the group with GPUI id `group`: a named radio group
/// holding at least two pressable radio buttons, exactly one chosen.
pub(crate) fn ax_one_chosen_radio(t: &serde_json::Value, group: &'static str) {
    let g = ax(t, group);
    assert_eq!(g["role"], "RadioGroup", "{group}: {g}");
    assert!(
        g["label"]
            .as_str()
            .is_some_and(crate::a11y::names_something),
        "{g}"
    );
    let radios = ax_under(t, group, "RadioButton");
    assert!(radios.len() >= 2, "{group}: {radios:?}");
    let on = radios
        .iter()
        .filter(|(_, r)| r["toggled"] == "True")
        .count();
    assert_eq!(on, 1, "{group}: one chosen: {radios:?}");
    for (_, r) in &radios {
        assert!(ax_pressable(r), "{r}");
    }
}

/// Sends `action` to the element with GPUI id `id`, as a screen reader
/// would, which wants it offered. A test window can't be sent one, so this
/// does what GPUI's `Window::handle_a11y_action` would: it runs the
/// element's own handler, or else, for a press, clicks the middle of where
/// the element is laid out, in view or not.
pub(crate) fn ax_send(
    cx: &mut VisualTestContext,
    id: impl Into<gpui_kit::ElementId>,
    action: gpui_kit::accesskit::Action,
) {
    use crate::app::reading::ax_sent;
    let id = id.into();
    let t = ax_tree(cx);
    let node = ax(&t, id.clone());
    let offered = node["on_action"].as_array().into_iter().flatten();
    let offered = offered.into_iter().any(|a| *a == format!("{action:?}"));
    assert!(offered, "{id} doesn't offer {action:?}: {node}");
    if let Some(run) = ax_sent::find(&format!("{id:?}"), action) {
        cx.update(|window, cx| run(window, cx));
    } else {
        assert_eq!(action, gpui_kit::accesskit::Action::Click, "{id}");
        let at = ax_at(cx, id).center();
        cx.update(|window, cx| {
            let down = gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: at,
                click_count: 1,
                ..Default::default()
            };
            let up = gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: at,
                click_count: 1,
                ..Default::default()
            };
            window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
            window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
        });
    }
    crate::test_wait::settle(cx);
}

/// Where the control with GPUI id `id` is laid out, in view or not.
pub(crate) fn ax_at(
    cx: &mut VisualTestContext,
    id: impl Into<gpui_kit::ElementId>,
) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    let id = id.into().to_string();
    let drawn = crate::hig_visual_tests::hit_walk_tests::drawn(cx);
    let found = drawn.into_iter().find(|t| t.id == id);
    found.unwrap_or_else(|| panic!("{id} isn't drawn")).at
}
