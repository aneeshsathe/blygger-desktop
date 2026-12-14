//! HIG plan 01:A2–A5 in the core window: what a screen reader finds in the
//! Posts list, the omnibar, the status bar, the switcher, the palette and
//! the Settings page (`a11y_tests.rs` checks the helpers themselves and the
//! toolbar).
//!
//! Each test switches the window's accessibility on and reads the tree
//! (`debug_a11y_tree_json`), which names a node's element only in debug
//! builds, so they're left out of a `--release` run.

#![cfg(debug_assertions)]

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{ElementId, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use serde_json::Value;

use super::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn main_window(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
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
    cx.simulate_resize(size(px(1600.), px(1000.)));
    crate::test_wait::settle(cx);
    (view, cx)
}

/// The tree, after switching accessibility on and drawing a frame.
fn tree(cx: &mut VisualTestContext) -> Value {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let json = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .expect("accessibility is on, so the window built a tree");
    serde_json::from_str(&json).expect("the tree is JSON")
}

fn nodes(t: &Value) -> impl Iterator<Item = (&String, &Value)> {
    t["nodes"].as_object().expect("nodes").iter()
}

/// The key of the node an element with GPUI id `id` made.
fn key_of(t: &Value, id: impl Into<ElementId>) -> Option<String> {
    let id = format!("{:?}", id.into());
    nodes(t)
        .find(|(_, n)| n["element_id"].as_str() == Some(id.as_str()))
        .map(|(k, _)| k.clone())
}

fn aria(t: &Value, id: impl Into<ElementId>) -> &Value {
    let id = id.into();
    let key = key_of(t, id.clone()).unwrap_or_else(|| panic!("no node for {id} in {t:#}"));
    &t["nodes"][key]["aria"]
}

/// Every node with this role: `(key, aria)`.
fn with_role<'a>(t: &'a Value, role: &str) -> Vec<(&'a String, &'a Value)> {
    nodes(t)
        .filter(|(_, n)| n["aria"]["role"] == role)
        .map(|(k, n)| (k, &n["aria"]))
        .collect()
}

/// The nodes under the element with GPUI id `id` with this role.
fn under<'a>(t: &'a Value, id: impl Into<ElementId>, role: &str) -> Vec<(String, &'a Value)> {
    let id = id.into();
    let mut todo = vec![key_of(t, id.clone()).unwrap_or_else(|| panic!("no node for {id}"))];
    let mut out = Vec::new();
    while let Some(k) = todo.pop() {
        let n = &t["nodes"][&k];
        if n["aria"]["role"] == role {
            out.push((k.clone(), &n["aria"]));
        }
        for c in n["children"].as_array().into_iter().flatten() {
            todo.push(c.as_str().expect("a child's key").to_string());
        }
    }
    out.sort_by_key(|(_, a)| a["position_in_set"].as_u64());
    out
}

fn has_click(a: &Value) -> bool {
    a["on_action"]
        .as_array()
        .is_some_and(|v| v.iter().any(|x| x == "Click"))
}

/// Runs a keymap action by its name, as the menu or the palette would.
fn run(cx: &mut VisualTestContext, action: &str) {
    let make = crate::keymap::table()
        .into_iter()
        .find(|k| k.action == action)
        .and_then(|k| k.new_action)
        .unwrap_or_else(|| panic!("no action {action}"));
    cx.update(|window, cx| window.dispatch_action(make(), cx));
    crate::test_wait::settle(cx);
}

/// The Posts list is a list box of rows named by their titles: where each
/// is in the whole list, and which one is selected.
#[gpui_kit::test]
fn the_posts_list_names_its_rows_and_says_which_is_selected(cx: &mut TestAppContext) {
    let (view, cx) = main_window(cx);
    cx.simulate_keystrokes("down");
    crate::test_wait::settle(cx);
    let (titles, selected) = view.read_with(cx, |v, _| {
        let titles: Vec<String> = v.list.results().iter().map(crate::vm::item_title).collect();
        (titles, v.list.selected_index())
    });
    let selected = selected.expect("↓ selects a row");
    assert!(titles.len() > 2, "{titles:?}");
    let t = tree(cx);
    let list = aria(&t, "posts.list");
    assert_eq!(list["role"], "ListBox");
    assert_eq!(list["label"], "Posts");
    let rows = under(&t, "posts.list", "ListBoxOption");
    assert!(!rows.is_empty(), "the drawn rows are in the tree");
    for (_, r) in &rows {
        let at = r["position_in_set"]
            .as_u64()
            .expect("a row says where it is") as usize
            - 1;
        assert_eq!(r["size_of_set"], titles.len(), "{r}");
        assert_eq!(r["label"], titles[at].as_str(), "row {at}");
        assert_eq!(r["selected"], at == selected, "row {at}");
        assert!(has_click(r), "a row can be pressed: {r}");
    }
}

/// The omnibar is a text field named by its caption.
#[gpui_kit::test]
fn the_omnibar_is_a_named_field(cx: &mut TestAppContext) {
    let (_view, cx) = main_window(cx);
    let t = tree(cx);
    let fields = with_role(&t, "TextInput");
    assert!(
        fields
            .iter()
            .any(|(_, f)| f["label"] == "Search or start writing"),
        "{fields:?}"
    );
    // The writing editor is a named multi-line field.
    let editors = with_role(&t, "MultilineTextInput");
    assert!(
        editors.iter().any(|(_, f)| f["label"] == "Post"),
        "{editors:?}"
    );
}

/// The sync dot's meaning is in words: the status bar's sync state is a
/// status (a polite live region) named by the text beside the dot.
#[gpui_kit::test]
fn the_sync_state_is_a_named_status(cx: &mut TestAppContext) {
    let (_view, cx) = main_window(cx);
    let t = tree(cx);
    let s = aria(&t, "status.sync");
    assert_eq!(s["role"], "Status");
    let label = s["label"].as_str().expect("named");
    assert!(
        crate::a11y::names_something(label) && label != crate::a11y::UNTITLED,
        "{label:?}"
    );
}

/// The switcher is a dialog titled as it reads; its blygs are a list whose
/// cursor row is the accessibility focus (the sheet holds the keyboard);
/// its close button is pressable; esc closes it.
#[gpui_kit::test]
fn the_switcher_is_a_dialog_with_a_list_and_esc_closes_it(cx: &mut TestAppContext) {
    let (view, cx) = main_window(cx);
    run(cx, "ShowBlygSwitcher");
    let t = tree(cx);
    let dialogs = with_role(&t, "Dialog");
    assert!(
        dialogs.iter().any(|(_, d)| d["label"] == "Switch blyg"),
        "{dialogs:?}"
    );
    assert_eq!(aria(&t, "switcher.list")["role"], "ListBox");
    let rows = under(&t, "switcher.list", "ListBoxOption");
    assert_eq!(rows.len(), 1, "one blyg: {rows:?}");
    let (key, row) = &rows[0];
    assert_eq!(row["selected"], true);
    assert_eq!(row["size_of_set"], 1);
    assert_eq!(t["active_descendant_focus"].as_str(), Some(key.as_str()));
    assert!(has_click(aria(&t, "switcher.close")));

    cx.simulate_keystrokes("escape");
    crate::test_wait::settle(cx);
    assert!(
        view.read_with(cx, |v, _| !v.sheet.is_open()),
        "esc closes it"
    );
    let t = tree(cx);
    assert!(with_role(&t, "Dialog").is_empty(), "no dialog left");

    // A press where a screen reader's lands (the button's centre) runs it.
    run(cx, "ShowBlygSwitcher");
    let at = crate::test_wait::still(cx, "blyg-close").center();
    cx.simulate_click(at, Modifiers::none());
    crate::test_wait::settle(cx);
    assert!(
        view.read_with(cx, |v, _| !v.sheet.is_open()),
        "close closes it"
    );
}

/// The command palette: a dialog with a named field and a list of rows,
/// the highlighted one selected.
#[gpui_kit::test]
fn the_palette_is_a_dialog_with_a_named_field_and_a_list(cx: &mut TestAppContext) {
    let (_view, cx) = main_window(cx);
    run(cx, "ShowPalette");
    let t = tree(cx);
    let dialogs = with_role(&t, "Dialog");
    assert!(
        dialogs.iter().any(|(_, d)| d["label"] == "Command palette"),
        "{dialogs:?}"
    );
    assert!(
        with_role(&t, "TextInput")
            .iter()
            .any(|(_, f)| f["label"] == "Search commands"),
    );
    assert_eq!(aria(&t, "palette.list")["role"], "ListBox");
    let rows = under(&t, "palette.list", "ListBoxOption");
    assert!(rows.len() > 3, "{rows:?}");
    let selected: Vec<_> = rows.iter().filter(|(_, r)| r["selected"] == true).collect();
    assert_eq!(selected.len(), 1, "{selected:?}");
    assert_eq!(selected[0].1["position_in_set"], 1);
    for (_, r) in &rows {
        assert!(has_click(r), "{r}");
    }
}

/// The Settings page is a dialog, and its on/off rows are checkboxes or
/// switches with names.
#[gpui_kit::test]
fn the_settings_page_is_a_dialog_of_named_checkboxes(cx: &mut TestAppContext) {
    let (_view, cx) = main_window(cx);
    run(cx, "OpenSettings");
    let t = tree(cx);
    let dialogs = with_role(&t, "Dialog");
    assert!(
        dialogs.iter().any(|(_, d)| d["label"] == "Settings"),
        "{dialogs:?}"
    );
    let boxes: Vec<_> = with_role(&t, "CheckBox")
        .into_iter()
        .chain(with_role(&t, "Switch"))
        .collect();
    assert!(boxes.len() > 3, "{boxes:?}");
    for (_, b) in &boxes {
        assert!(b["toggled"].is_string(), "{b}");
        assert!(has_click(b), "{b}");
    }
}
