//! What the window tests of HIG 01 read: the accessibility tree a test
//! window builds once accessibility is switched on (what VoiceOver would be
//! sent), its nodes found by the element ids that made them, by role, and
//! whether a screen reader can press one. The tree names a node's element
//! only in debug builds, so this is left out of a `--release` run.
#![cfg(debug_assertions)]

use gpui_kit::VisualTestContext;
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
