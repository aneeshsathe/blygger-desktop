//! HIG plan 01:A3–A5 and A13 in the reading area, read off the tree a
//! screen reader is sent (`debug_a11y_tree_json`, after
//! `simulate_accessibility_activation`): the Reader's list and the Stream
//! are lists of rows named by their posts, the sources pane is a tree of
//! named items with its folders' state, the view switcher is a row of
//! tabs, the reading sheets are dialogs with their titles and named
//! fields, and a folder's triangle takes a 20-point press.
//!
//! The tree names a node's element only in debug builds, and the nodes
//! here are found by role and name, so the module is left out of a
//! `--release` run (as `a11y_tests`' window tests are).

#![cfg(debug_assertions)]

use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext, px};
use serde_json::Value;

use super::RSheet;
use super::sources_vm::{Pane, Smart, Source};
use super::stream_vm::ReadMode;
use crate::a11y_support_tests::*;
use crate::app::MainView;
use crate::fake::reading_seed::*;
use crate::fake::{FakeBackend, Timing};
use crate::test_wait::settle;

/// A row's name is its title, after its state when it has one ("Unread:
/// …", HIG 01:A8).
fn names(label: &Value, title: &str) -> bool {
    label == title
        || label
            .as_str()
            .is_some_and(|l| l.ends_with(&format!(": {title}")))
}

/// The main window on the reading sample, in `mode`.
fn setup(cx: &mut TestAppContext, mode: ReadMode) -> (Entity<MainView>, &mut VisualTestContext) {
    let (view, cx) = ax_main_window_with(
        cx,
        FakeBackend::with_timing(Timing::instant()).chronological(),
    );
    view.update_in(cx, |v, window, cx| v.set_read_mode(mode, window, cx));
    settle(cx);
    (view, cx)
}

/// The Reader's list: a list box whose rows are named by their posts'
/// titles, say where they are, and which one is selected; while the list
/// holds the keys, its cursor row is the accessibility focus, and while
/// the sources pane holds them, its selected source is.
#[gpui_kit::test]
fn the_reader_list_is_a_list_of_rows_named_by_their_posts(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Reader);
    view.update_in(cx, |v, window, cx| window.focus(&v.reading.focus, cx));
    settle(cx);
    cx.simulate_keystrokes("down");
    settle(cx);
    let (titles, sel) = view.read_with(cx, |v, _| {
        assert_eq!(v.reading.pane, Pane::List);
        let titles: Vec<String> = v.reading.shown_rows().map(super::vm::row_title).collect();
        let sel = v
            .reading
            .shown_rows()
            .position(|r| Some(super::vm::key(r)) == v.reading.sel)
            .expect("a row is selected");
        (titles, sel)
    });
    assert!(titles.len() > 3, "{titles:?}");
    let t = ax_tree(cx);
    let (list, _) = ax_named(&t, "ListBox", "Reading list");
    let under = ax_descendants(&t, list);
    let rows: Vec<&Value> = under
        .iter()
        .map(|k| &t["nodes"][k]["aria"])
        .filter(|a| a["role"] == "ListBoxOption")
        .collect();
    assert!(!rows.is_empty(), "the list has rows");
    for r in &rows {
        let pos = r["position_in_set"].as_u64().expect("a position") as usize;
        assert_eq!(r["size_of_set"], titles.len(), "{r}");
        assert!(names(&r["label"], &titles[pos - 1]), "{r}");
        assert_eq!(r["selected"], pos - 1 == sel, "{r}");
        assert!(ax_pressable(r), "a row can be pressed: {r}");
    }
    let cursor = t["active_descendant_focus"].as_str().expect("a cursor row");
    assert!(names(&t["nodes"][cursor]["aria"]["label"], &titles[sel]));
    assert_eq!(t["nodes"][cursor]["aria"]["role"], "ListBoxOption");

    // ← gives the sources pane the keys: its selected source is the
    // cursor now, and no row of the list is.
    cx.simulate_keystrokes("left");
    settle(cx);
    assert_eq!(view.read_with(cx, |v, _| v.reading.pane), Pane::Sources);
    let t = ax_tree(cx);
    let cursor = t["active_descendant_focus"]
        .as_str()
        .expect("a cursor item");
    assert_eq!(t["nodes"][cursor]["aria"]["role"], "TreeItem");
    assert_eq!(t["nodes"][cursor]["aria"]["selected"], true);
}

/// The sources pane: a tree whose items are named, at their level, with
/// a folder's state on its item and on its triangle, and the triangle's
/// press folds it. The triangle's target is 20 points each way (A13).
#[gpui_kit::test]
fn the_sources_pane_is_a_tree_with_its_folders_state(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Reader);
    let t = ax_tree(cx);
    let (tree_key, _) = ax_named(&t, "Tree", "Sources");
    let under = ax_descendants(&t, tree_key);
    let items: Vec<&Value> = under
        .iter()
        .map(|k| &t["nodes"][k]["aria"])
        .filter(|a| a["role"] == "TreeItem")
        .collect();
    let all = Smart::All.label();
    let first = items
        .iter()
        .find(|a| a["label"] == all)
        .unwrap_or_else(|| panic!("no {all} item: {items:?}"));
    assert_eq!(first["selected"], true);
    assert_eq!(first["level"], 1);
    let (_, friends) = ax_named(&t, "TreeItem", "Friends");
    assert_eq!(friends["expanded"], true);
    assert_eq!(friends["level"], 1);
    assert!(ax_pressable(friends));
    // A subscription filed in a folder sits a level down.
    assert!(
        items.iter().any(|a| a["level"] == 2),
        "a filed subscription at level 2: {items:?}"
    );
    let (_, tri) = ax_named(&t, "DisclosureTriangle", "Friends");
    assert_eq!(tri["expanded"], true);
    assert!(ax_pressable(tri));

    let b = crate::test_wait::still(cx, "src-disclose-fld-friends");
    assert!(f32::from(b.size.width) >= crate::a11y::MIN_HIT, "{b:?}");
    assert!(f32::from(b.size.height) >= crate::a11y::MIN_HIT, "{b:?}");
    cx.simulate_click(b.center(), Modifiers::none());
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.reading.collapsed.contains(FOLDER_FRIENDS)));
    let t = ax_tree(cx);
    assert_eq!(ax_named(&t, "TreeItem", "Friends").1["expanded"], false);
    assert_eq!(
        ax_named(&t, "DisclosureTriangle", "Friends").1["expanded"],
        false
    );
    // The press folded the folder and selected nothing else.
    assert_eq!(
        view.read_with(cx, |v, _| v.reading.source.clone()),
        Source::Smart(Smart::All)
    );
}

/// The Stream: a list box of the posts, named by their titles (a
/// fragment by how it starts: its words come next), the selected one the cursor.
#[gpui_kit::test]
fn the_stream_is_a_list_of_posts(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Stream);
    view.update_in(cx, |v, window, cx| window.focus(&v.reading.focus, cx));
    settle(cx);
    cx.simulate_keystrokes("j");
    settle(cx);
    let (titles, sel) = view.read_with(cx, |v, _| {
        let titles: Vec<String> = v
            .reading
            .shown_rows()
            .map(super::stream::card_name)
            .collect();
        let sel = v
            .reading
            .shown_rows()
            .position(|r| Some(super::vm::key(r)) == v.reading.sel)
            .expect("a post is selected");
        (titles, sel)
    });
    let t = ax_tree(cx);
    let (list, _) = ax_named(&t, "ListBox", "Stream");
    let rows: Vec<&Value> = ax_descendants(&t, list)
        .iter()
        .map(|k| &t["nodes"][k]["aria"])
        .filter(|a| a["role"] == "ListItem")
        .collect();
    assert!(!rows.is_empty());
    for r in &rows {
        let pos = r["position_in_set"].as_u64().expect("a position") as usize;
        assert_eq!(r["size_of_set"], titles.len(), "{r}");
        assert!(names(&r["label"], &titles[pos - 1]), "{r}");
    }
    let cursor = t["active_descendant_focus"]
        .as_str()
        .expect("a cursor post");
    assert!(names(&t["nodes"][cursor]["aria"]["label"], &titles[sel]));
    // The header's Stream | Reader pair are one choice: radios, Stream on.
    ax_one_chosen_radio(&t, "reading.mode");
    assert_eq!(ax_named(&t, "RadioButton", "Stream").1["toggled"], "True");
    assert_eq!(ax_named(&t, "RadioButton", "Reader").1["toggled"], "False");
}

/// The view switcher is a row of tabs, the shown view selected, and a
/// press on a tab shows its view.
#[gpui_kit::test]
fn the_view_switcher_is_a_row_of_tabs(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Reader);
    let t = ax_tree(cx);
    let (bar, _) = ax_named(&t, "TabList", "Views");
    let tabs: Vec<&Value> = ax_descendants(&t, bar)
        .iter()
        .map(|k| &t["nodes"][k]["aria"])
        .filter(|a| a["role"] == "Tab")
        .collect();
    let labels: Vec<&str> = tabs.iter().filter_map(|a| a["label"].as_str()).collect();
    assert_eq!(labels, ["Posts", "Reading", "Responses", "Subscriptions"]);
    for (i, a) in tabs.iter().enumerate() {
        assert_eq!(a["selected"], i == 1, "{a}");
        assert_eq!(a["position_in_set"], i + 1);
        assert_eq!(a["size_of_set"], 4);
    }
    let at = crate::test_wait::still(cx, "view-tab-Subscriptions").center();
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.reading.view),
        super::View::Subscriptions
    );
    let t = ax_tree(cx);
    assert_eq!(ax_named(&t, "Tab", "Subscriptions").1["selected"], true);
}

/// A reading sheet is a modal dialog named by its title, its field is
/// named by its caption, and Escape closes it.
#[gpui_kit::test]
fn a_reading_sheet_is_a_dialog_with_a_named_field(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Reader);
    view.update_in(cx, |v, window, cx| {
        v.open_folder_sheet(None, None, window, cx)
    });
    settle(cx);
    let t = ax_tree(cx);
    let (dialog, _) = ax_named(&t, "Dialog", "New Folder");
    let fields: Vec<&Value> = ax_descendants(&t, dialog)
        .iter()
        .map(|k| &t["nodes"][k]["aria"])
        .filter(|a| a["role"] == "TextInput")
        .collect();
    assert_eq!(fields.len(), 1, "{fields:?}");
    assert_eq!(fields[0]["label"], "Folder name");
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.reading.sheet.is_none()));

    // The subscribe sheet's address field, and its title.
    view.update_in(cx, |v, window, cx| v.open_subscribe(window, cx));
    settle(cx);
    assert!(view.read_with(cx, |v, _| matches!(
        v.reading.sheet,
        Some(RSheet::Subscribe { .. })
    )));
    let t = ax_tree(cx);
    let (dialog, _) = ax_named(&t, "Dialog", "Subscribe");
    assert!(
        ax_descendants(&t, dialog)
            .iter()
            .any(|k| t["nodes"][k]["aria"]["role"] == "TextInput"
                && t["nodes"][k]["aria"]["label"] == "Blyg or feed address"),
        "the address field is named"
    );
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.reading.sheet.is_none()));
}

/// The reading list's search field is named.
#[gpui_kit::test]
fn the_reading_search_field_is_named(cx: &mut TestAppContext) {
    let (_view, cx) = setup(cx, ReadMode::Reader);
    let t = ax_tree(cx);
    ax_named(&t, "TextInput", "Search reading");
}

/// The sources pane's ⋯ menu: a menu of named items, each pressable.
#[gpui_kit::test]
fn the_sources_menu_is_a_menu_of_named_items(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Reader);
    view.update(cx, |v, cx| {
        v.open_source_menu(
            super::sources::MenuTarget::Folder(FOLDER_FRIENDS.into()),
            gpui_kit::point(px(200.), px(200.)),
            false,
            cx,
        )
    });
    settle(cx);
    let labels: Vec<String> = view.read_with(cx, |v, _| {
        v.menu_items()
            .into_iter()
            .filter(|(_, cmd, _)| cmd.is_some())
            .map(|(l, _, _)| l)
            .collect()
    });
    let t = ax_tree(cx);
    let (menu, _) = ax_named(&t, "Menu", "Folder actions");
    let items: Vec<&Value> = ax_descendants(&t, menu)
        .iter()
        .map(|k| &t["nodes"][k]["aria"])
        .filter(|a| a["role"] == "MenuItem")
        .collect();
    let got: Vec<&str> = items.iter().filter_map(|a| a["label"].as_str()).collect();
    assert_eq!(got, labels);
    assert!(items.iter().all(|a| ax_pressable(a)));
}

/// The triangle's 20-point box only pads the glyph: a right-click there
/// opens the folder's menu, and a folder dragged from one triangle and
/// dropped on another lands where the row would take it (review of
/// HIG 01:A13: `min_hit_target`'s mouse block un-hovered the row).
#[gpui_kit::test]
fn the_folder_triangle_passes_right_clicks_and_drops_to_its_row(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Reader);
    let friends = crate::test_wait::still(cx, "src-disclose-fld-friends").center();
    cx.simulate_mouse_down(friends, gpui_kit::MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(friends, gpui_kit::MouseButton::Right, Modifiers::none());
    settle(cx);
    let target = view.read_with(cx, |v, _| {
        v.reading.src_menu.as_ref().map(|m| m.target.clone())
    });
    assert!(
        matches!(&target, Some(super::sources::MenuTarget::Folder(f)) if f == FOLDER_FRIENDS),
        "a right-click on the triangle opens its folder's menu: {target:?}"
    );
    view.update(cx, |v, cx| {
        v.reading.src_menu = None;
        cx.notify()
    });
    settle(cx);

    let order = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            v.reading
                .folders
                .iter()
                .map(|f| f.id.clone())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(order(&view, cx), [FOLDER_FRIENDS, FOLDER_GARDENS]);
    let gardens = crate::test_wait::still(cx, "src-disclose-fld-gardens").center();
    let friends = crate::test_wait::still(cx, "src-disclose-fld-friends").center();
    cx.simulate_mouse_down(gardens, gpui_kit::MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(
        friends,
        Some(gpui_kit::MouseButton::Left),
        Modifiers::none(),
    );
    cx.simulate_mouse_move(
        friends,
        Some(gpui_kit::MouseButton::Left),
        Modifiers::none(),
    );
    cx.simulate_mouse_up(friends, gpui_kit::MouseButton::Left, Modifiers::none());
    settle(cx);
    assert_eq!(
        order(&view, cx),
        [FOLDER_GARDENS, FOLDER_FRIENDS],
        "a folder dragged from its triangle and dropped on another's moves"
    );
}

/// A folder's tree item says its state in words too, and offers the
/// press that changes it: Collapse while open, Expand while shut.
#[gpui_kit::test]
fn a_folder_item_offers_expand_and_collapse(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Reader);
    let t = ax_tree(cx);
    let (_, friends) = ax_named(&t, "TreeItem", "Friends");
    assert_eq!(friends["description"], "expanded", "{friends}");
    let acts = friends["on_action"].to_string();
    assert!(
        acts.contains("Collapse") && !acts.contains("Expand"),
        "{acts}"
    );
    view.update(cx, |v, cx| {
        v.reading.collapsed.insert(FOLDER_FRIENDS.into());
        cx.notify()
    });
    settle(cx);
    let t = ax_tree(cx);
    let (_, friends) = ax_named(&t, "TreeItem", "Friends");
    assert_eq!(friends["description"], "collapsed", "{friends}");
    let acts = friends["on_action"].to_string();
    assert!(
        acts.contains("Expand") && !acts.contains("Collapse"),
        "{acts}"
    );
}

/// The hopper picker: a list whose rows keep their hoppers' names (a
/// toggled state would take the name's place on macOS), say in words
/// whether the post is in each, are keyed by the hopper, and follow the
/// keyboard's cursor inside a dialog that holds the focus.
#[gpui_kit::test]
fn the_hopper_pickers_rows_are_named_keyed_and_followed(cx: &mut TestAppContext) {
    use blyg_core::{RemoteId, SubId};
    let (view, cx) = setup(cx, ReadMode::Reader);
    view.update_in(cx, |v, window, cx| {
        v.open_hopper_picker_for(
            (SubId::from("sub-ada"), RemoteId::from(ADA_FINISHED)),
            "Finished".into(),
            window,
            cx,
        )
    });
    settle(cx);
    let names: Vec<String> = view.read_with(cx, |v, _| {
        v.reading.hoppers.iter().map(|h| h.name.clone()).collect()
    });
    let slow = view.read_with(cx, |v, _| {
        v.reading
            .hoppers
            .iter()
            .position(|h| h.id == HOPPER_SLOW)
            .expect("the slow hopper")
    });
    let t = ax_tree(cx);
    let (list, _) = ax_named(&t, "ListBox", "Hoppers");
    let rows: Vec<String> = ax_descendants(&t, list)
        .into_iter()
        .filter(|k| t["nodes"][k]["aria"]["role"] == "ListBoxOption")
        .collect();
    assert_eq!(rows.len(), names.len() + 1, "the hoppers and New Hopper…");
    for k in &rows {
        let a = &t["nodes"][k]["aria"];
        assert!(a.get("toggled").is_none(), "no toggled state: {a}");
        let pos = a["position_in_set"].as_u64().expect("a position") as usize - 1;
        if pos < names.len() {
            assert_eq!(a["label"], names[pos], "{a}");
            let held = if pos == slow { "in it" } else { "not in it" };
            assert_eq!(a["description"], held, "{a}");
        }
    }
    let slow_key = rows
        .iter()
        .find(|k| t["nodes"][*k]["aria"]["label"] == names[slow])
        .expect("the slow row");
    assert!(
        ax_element_id(&t, slow_key).contains(HOPPER_SLOW),
        "keyed by the hopper: {}",
        ax_element_id(&t, slow_key)
    );
    let cursor = t["active_descendant_focus"].as_str().expect("a cursor row");
    assert_eq!(t["nodes"][cursor]["aria"]["position_in_set"], 1);
    cx.simulate_keystrokes("down");
    settle(cx);
    let t = ax_tree(cx);
    let cursor = t["active_descendant_focus"].as_str().expect("a cursor row");
    assert_eq!(t["nodes"][cursor]["aria"]["position_in_set"], 2);
}

/// A confirm sheet: the dialog asks its question in its description, and
/// the focus it takes is a node inside it.
#[gpui_kit::test]
fn a_confirm_sheet_asks_in_its_dialog_and_holds_the_focus(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Reader);
    view.update_in(cx, |v, window, cx| {
        v.open_hopper_confirm(
            HOPPER_SLOW.into(),
            super::hoppers::Confirm::Delete,
            window,
            cx,
        )
    });
    settle(cx);
    let t = ax_tree(cx);
    let dialog = ax_with_role(&t, "Dialog");
    let [(key, a)] = dialog.as_slice() else {
        panic!("one dialog: {dialog:?}")
    };
    assert!(
        a["label"]
            .as_str()
            .is_some_and(|l| l.starts_with("Delete the hopper")),
        "{a}"
    );
    assert!(
        a["description"]
            .as_str()
            .is_some_and(|d| d.contains("only the collection goes")),
        "the question is in the dialog: {a}"
    );
    let focus = t["gpui_focus"].as_str().expect("the focus is in the tree");
    assert!(
        ax_descendants(&t, key).iter().any(|k| k == focus),
        "the focus {focus} is inside the dialog"
    );
}

/// The Feed's order in the reading header is one choice: radios.
#[gpui_kit::test]
fn the_feeds_order_is_a_radio_group(cx: &mut TestAppContext) {
    let (_view, cx) = setup(cx, ReadMode::Reader);
    let t = ax_tree(cx);
    ax_one_chosen_radio(&t, "feed.order");
}
