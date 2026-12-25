//! HIG plan 01:A2–A5 in the core window: what a screen reader finds in the
//! Posts list, the omnibar, the status bar, the switcher, the palette and
//! the Settings page (`a11y_tests.rs` checks the helpers themselves and the
//! toolbar).
//!
//! Each test switches the window's accessibility on and reads the tree
//! (`debug_a11y_tree_json`), which names a node's element only in debug
//! builds, so they're left out of a `--release` run.

#![cfg(debug_assertions)]

use gpui_kit::{Modifiers, TestAppContext};

use crate::a11y_support_tests::*;

/// The Posts list is a list box of rows named by their titles: where each
/// is in the whole list, and which one is selected.
#[gpui_kit::test]
fn the_posts_list_names_its_rows_and_says_which_is_selected(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    cx.simulate_keystrokes("down");
    crate::test_wait::settle(cx);
    let (titles, selected) = view.read_with(cx, |v, _| {
        let titles: Vec<String> = v.list.results().iter().map(crate::vm::item_title).collect();
        (titles, v.list.selected_index())
    });
    let selected = selected.expect("↓ selects a row");
    assert!(titles.len() > 2, "{titles:?}");
    let t = ax_tree(cx);
    let list = ax(&t, "posts.list");
    assert_eq!(list["role"], "ListBox");
    assert_eq!(list["label"], "Posts");
    let rows = ax_under(&t, "posts.list", "ListBoxOption");
    assert!(!rows.is_empty(), "the drawn rows are in the tree");
    for (_, r) in &rows {
        let at = r["position_in_set"]
            .as_u64()
            .expect("a row says where it is") as usize
            - 1;
        assert_eq!(r["size_of_set"], titles.len(), "{r}");
        // Its title, after its marks when it has some (HIG 01:A8).
        let title = titles[at].as_str();
        assert!(
            r["label"] == title
                || r["label"]
                    .as_str()
                    .is_some_and(|l| l.ends_with(&format!(": {title}"))),
            "row {at}: {r}"
        );
        assert_eq!(r["selected"], at == selected, "row {at}");
        assert!(ax_pressable(r), "a row can be pressed: {r}");
    }
}

/// The omnibar is a text field named by its caption.
#[gpui_kit::test]
fn the_omnibar_is_a_named_field(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    let t = ax_tree(cx);
    let fields = ax_with_role(&t, "TextInput");
    assert!(
        fields
            .iter()
            .any(|(_, f)| f["label"] == "Search or start writing"),
        "{fields:?}"
    );
    // The writing editor is a named multi-line field.
    let editors = ax_with_role(&t, "MultilineTextInput");
    assert!(
        editors.iter().any(|(_, f)| f["label"] == "Post"),
        "{editors:?}"
    );
}

/// The sync dot's meaning is in words: the status bar's sync state is
/// named by the text beside the dot.
#[gpui_kit::test]
fn the_sync_state_is_a_named_status(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    let t = ax_tree(cx);
    let s = ax(&t, "status.sync");
    // Loading or synced: news only when it's offline or failing (below).
    assert_eq!(s["role"], "Group");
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
    let (view, cx) = ax_main_window(cx);
    ax_run(cx, "ShowBlygSwitcher");
    let t = ax_tree(cx);
    let dialogs = ax_with_role(&t, "Dialog");
    assert!(
        dialogs.iter().any(|(_, d)| d["label"] == "Switch blyg"),
        "{dialogs:?}"
    );
    assert_eq!(ax(&t, "switcher.list")["role"], "ListBox");
    let rows = ax_under(&t, "switcher.list", "ListBoxOption");
    assert_eq!(rows.len(), 1, "one blyg: {rows:?}");
    let (key, row) = &rows[0];
    assert_eq!(row["selected"], true);
    assert_eq!(row["size_of_set"], 1);
    assert_eq!(t["active_descendant_focus"].as_str(), Some(key.as_str()));
    assert!(ax_pressable(ax(&t, "switcher.close")));

    cx.simulate_keystrokes("escape");
    crate::test_wait::settle(cx);
    assert!(
        view.read_with(cx, |v, _| !v.sheet.is_open()),
        "esc closes it"
    );
    let t = ax_tree(cx);
    assert!(ax_with_role(&t, "Dialog").is_empty(), "no dialog left");

    // A press where a screen reader's lands (the button's centre) runs it.
    ax_run(cx, "ShowBlygSwitcher");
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
    let (_view, cx) = ax_main_window(cx);
    ax_run(cx, "ShowPalette");
    let t = ax_tree(cx);
    let dialogs = ax_with_role(&t, "Dialog");
    assert!(
        dialogs.iter().any(|(_, d)| d["label"] == "Command palette"),
        "{dialogs:?}"
    );
    assert!(
        ax_with_role(&t, "TextInput")
            .iter()
            .any(|(_, f)| f["label"] == "Search commands"),
    );
    assert_eq!(ax(&t, "palette.list")["role"], "ListBox");
    let rows = ax_under(&t, "palette.list", "ListBoxOption");
    assert!(rows.len() > 3, "{rows:?}");
    let selected: Vec<_> = rows.iter().filter(|(_, r)| r["selected"] == true).collect();
    assert_eq!(selected.len(), 1, "{selected:?}");
    assert_eq!(selected[0].1["position_in_set"], 1);
    // One that can't be run says why, and offers no press.
    let (can, cant): (Vec<_>, Vec<_>) = rows.iter().partition(|(_, r)| ax_pressable(r));
    assert!(can.len() > 3, "{can:?}");
    assert!(cant.iter().any(|(_, r)| r["label"] == "Make Draft"));
    for (_, r) in &cant {
        assert!(r["description"].is_string(), "{r}");
    }
}

/// The Settings page is a dialog, and its on/off rows are checkboxes or
/// switches with names.
#[gpui_kit::test]
fn the_settings_page_is_a_dialog_of_named_checkboxes(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    ax_run(cx, "OpenSettings");
    // A window of its own (HIG 02:T10): its page is a group named Settings,
    // not a dialog over another window.
    let t = ax_tree(&mut crate::app::settings_window::test_cx(cx));
    assert_eq!(ax(&t, "settings.page")["label"], "Settings");
    let boxes: Vec<_> = ax_with_role(&t, "CheckBox")
        .into_iter()
        .chain(ax_with_role(&t, "Switch"))
        .collect();
    assert!(boxes.len() > 3, "{boxes:?}");
    for (_, b) in &boxes {
        assert!(b["toggled"].is_string(), "{b}");
        assert!(ax_pressable(b), "{b}");
    }
}

/// Two pages on the lineage strip's lists have no post id (a `{url}` stub
/// is keyed by nothing else): each still gets its own node.
#[gpui_kit::test]
fn two_pages_on_the_lineage_strip_are_two_nodes(cx: &mut TestAppContext) {
    use crate::app::lineage_strip::{Entry, Strip};
    use blyg_core::profile::Relation;
    let (view, cx) = ax_main_window(cx);
    view.update_in(cx, |v, window, cx| {
        v.open(&blyg_core::LocalId("01J9M2A".into()), window, cx)
    });
    crate::test_wait::settle(cx);
    let page = |host: &str| Entry {
        origin: format!("https://{host}/story"),
        id: String::new(),
        title: format!("A page on {host}"),
        who: host.to_string(),
        relation: Some(Relation::Stubs),
        partial: false,
        own: false,
    };
    let unheld = Entry {
        origin: String::new(),
        id: "01jaaaaaaaaaaaaaaaaaaaaaaa".into(),
        title: "A post not held on this Mac".into(),
        who: String::new(),
        relation: None,
        partial: false,
        own: false,
    };
    let strip = Strip {
        draws_on: vec![page("news.example"), page("other.example")],
        links: vec![unheld.clone(), unheld],
        ..Strip::default()
    };
    view.update(cx, |v, cx| {
        v.lineage_strip_pin(strip, cx);
        v.lineage_strip.open = true;
        cx.notify();
    });
    let t = ax_tree(cx);
    // (An element id is unique among its siblings, which is what GPUI
    // keys a node by: compare the lists' own rows.)
    let ids: Vec<String> = ax_element_ids(&t)
        .into_iter()
        .filter(|id| id.contains("lineage.up") || id.contains("lineage.link"))
        .collect();
    let mut once = ids.clone();
    once.dedup();
    assert_eq!(ids.len(), 4, "two pages and two links: {ids:?}");
    assert_eq!(ids, once, "no row's id twice");
    let links = ax_with_role(&t, "Link");
    for title in ["A page on news.example", "A page on other.example"] {
        assert!(
            links.iter().any(|(_, l)| l["label"] == title),
            "{title}: {links:?}"
        );
    }
    let unheld = links
        .iter()
        .filter(|(_, l)| l["label"] == "A post not held on this Mac")
        .count();
    assert_eq!(unheld, 2, "{links:?}");
}

/// A toast is a named status; one that waits is a button that dismisses
/// it, its name one sentence after another (no doubled full stop).
#[gpui_kit::test]
fn a_toast_is_a_status_and_a_sticky_one_a_dismiss_button(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    view.update(cx, |v, cx| v.show_toast("Copied the link", None, cx));
    let t = ax_tree(cx);
    let s = ax(&t, "toast.status");
    assert_eq!(s["role"], "Status");
    assert_eq!(s["label"], "Copied the link");

    view.update(cx, |v, cx| {
        v.show_toast_with(
            "Couldn't publish.",
            Some("Try again later.".into()),
            true,
            crate::a11y::Priority::Polite,
            cx,
        )
    });
    let t = ax_tree(cx);
    let b = ax(&t, "toast.dismiss");
    assert_eq!(b["role"], "Button");
    assert_eq!(b["label"], "Couldn't publish. Try again later. Dismiss");
    assert!(ax_pressable(b));
}

/// Only news is a status: the sync state is one when it's offline or
/// failing (and is said once as that starts, `announce_tests.rs`), and a
/// plain named group at every autosave's "syncing… synced", so it doesn't
/// talk over typing.
#[gpui_kit::test]
fn the_sync_state_is_a_status_only_when_its_news(cx: &mut TestAppContext) {
    use blyg_core::SyncStatus;
    let (view, cx) = ax_main_window(cx);
    for (state, news) in [
        (SyncStatus::Synced, false),
        (SyncStatus::Syncing, false),
        (SyncStatus::Saving, false),
        (SyncStatus::Offline { pending: 2 }, true),
        (SyncStatus::Error, true),
        (
            SyncStatus::Unavailable {
                pending: 0,
                quota: false,
            },
            true,
        ),
    ] {
        view.update(cx, |v, cx| {
            v.loading = false;
            v.sync = state;
            cx.notify();
        });
        let t = ax_tree(cx);
        let s = ax(&t, "status.sync");
        let want = if news { "Status" } else { "Group" };
        assert_eq!(s["role"], want, "{state:?}: {s}");
        let label = s["label"].as_str().expect("named");
        assert!(crate::a11y::names_something(label), "{label:?}");
    }
}

/// With the omnibar holding the keyboard, no Posts row claims the
/// accessibility focus (a field is no ancestor of the list).
#[gpui_kit::test]
fn with_the_omnibar_focused_no_posts_row_is_the_focus(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    view.update_in(cx, |v, window, cx| {
        v.omni.update(cx, |s, cx| s.focus(window, cx))
    });
    cx.simulate_keystrokes("down");
    crate::test_wait::settle(cx);
    let t = ax_tree(cx);
    assert!(
        t["active_descendant_focus"].is_null(),
        "{}",
        t["active_descendant_focus"]
    );
}

/// No secret reaches the tree: the Connect sheet's token and Client
/// access's password are named fields with no value.
#[gpui_kit::test]
fn a_typed_token_or_password_has_no_value_in_the_tree(cx: &mut TestAppContext) {
    const SECRET: &str = "hunter2-not-a-real-token";
    let (view, cx) = ax_main_window(cx);
    view.update_in(cx, |v, window, cx| {
        v.open_connect(window, cx);
        v.set_connect_way(crate::app::ConnectWay::Token, window, cx);
        let token = v
            .sheet
            .get::<crate::app::ConnectSheet>()
            .expect("open")
            .token
            .clone();
        token.update(cx, |s, cx| s.focus(window, cx));
    });
    cx.simulate_input(SECRET);
    crate::test_wait::settle(cx);
    let t = ax_tree(cx);
    let field = ax_with_role(&t, "TextInput")
        .into_iter()
        .find(|(_, f)| f["label"] == "API token")
        .expect("the token field");
    assert!(field.1["value"].is_null(), "{}", field.1);
    assert!(!t.to_string().contains(SECRET), "the token is nowhere");

    view.update_in(cx, |v, window, cx| {
        v.close_sheet(window, cx);
        v.open_client_access(window, cx);
    });
    cx.simulate_input(SECRET);
    crate::test_wait::settle(cx);
    let t = ax_tree(cx);
    let field = ax_with_role(&t, "TextInput")
        .into_iter()
        .find(|(_, f)| f["label"] == "Studio password")
        .expect("the password field");
    assert!(field.1["value"].is_null(), "{}", field.1);
    assert!(!t.to_string().contains(SECRET), "the password is nowhere");
}

/// Client access's list holds the keyboard once signed in: its cursor
/// row is the accessibility focus.
#[gpui_kit::test]
fn client_accesss_cursor_row_is_the_focus(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    view.update_in(cx, |v, window, cx| v.open_client_access(window, cx));
    cx.simulate_input("studio password");
    cx.simulate_keystrokes("enter");
    crate::test_wait::settle(cx);
    let t = ax_tree(cx);
    let rows = ax_under(&t, "access.list", "ListBoxOption");
    assert!(!rows.is_empty(), "signed in, the list shows");
    let chosen: Vec<_> = rows.iter().filter(|(_, r)| r["selected"] == true).collect();
    assert_eq!(chosen.len(), 1, "{rows:?}");
    assert_eq!(
        t["active_descendant_focus"].as_str(),
        Some(chosen[0].0.as_str())
    );
}

/// The Connect sheet's keys are buttons a screen reader can press, on
/// both platforms (on macOS a click on them still does nothing).
#[gpui_kit::test]
fn the_connect_dialog_has_pressable_named_buttons(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    view.update_in(cx, |v, window, cx| v.open_connect(window, cx));
    crate::test_wait::settle(cx);
    let t = ax_tree(cx);
    let buttons = ax_under(&t, "sheet.dialog", "Button");
    for name in ["Next", "Not now"] {
        let b = buttons
            .iter()
            .find(|(_, b)| b["label"] == name)
            .unwrap_or_else(|| panic!("{name}: {buttons:?}"));
        assert!(ax_pressable(b.1), "{name} can be pressed");
    }
}

/// Settings' choices of one among several are radio buttons in named
/// groups, one chosen in each (an on/off option stays a checkbox), and no
/// two of its controls share an id.
#[gpui_kit::test]
fn settings_choices_of_one_are_radio_groups(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    ax_run(cx, "OpenSettings");
    let t = ax_tree(&mut crate::app::settings_window::test_cx(cx));
    for group in [
        "settings.writing-font",
        "settings.ui-font",
        "settings.theme-slot",
        "settings.theme",
        "settings.layout",
        "settings.buttons",
        "settings.quiet-writing",
        "settings.serendipity",
        "settings.sounds",
        "settings.reader-order",
        "settings.author-site",
    ] {
        ax_one_chosen_radio(&t, group);
    }
    // The Agentic feed's providers: a radio group, one per enabled
    // provider (here only the writing default), the chosen one on.
    assert_eq!(
        ax(&t, "settings.agentic-writer-provider")["role"],
        "RadioGroup"
    );
    let providers = ax_under(&t, "settings.agentic-writer-provider", "RadioButton");
    assert_eq!(
        providers
            .iter()
            .filter(|(_, r)| r["toggled"] == "True")
            .count(),
        1,
        "{providers:?}"
    );
    let ids: Vec<String> = ax_element_ids(&t)
        .into_iter()
        .filter(|id| id.contains("settings."))
        .collect();
    let mut once = ids.clone();
    once.dedup();
    assert_eq!(once, ids, "an id used twice");
}

/// The Connect sheet's ways of signing in are one choice: radios, the
/// chosen way on, and a press picks another.
#[gpui_kit::test]
fn the_connect_sheets_ways_are_radios(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    view.update_in(cx, |v, window, cx| v.open_connect(window, cx));
    crate::test_wait::settle(cx);
    let t = ax_tree(cx);
    ax_one_chosen_radio(&t, "connect.ways");
    let token = ax_under(&t, "connect.ways", "RadioButton")
        .into_iter()
        .find(|(_, r)| r["label"] == "API token")
        .expect("the token way");
    assert_eq!(token.1["toggled"], "False", "{}", token.1);
    let at = crate::test_wait::still(cx, "connect-by-token").center();
    cx.simulate_click(at, Modifiers::none());
    crate::test_wait::settle(cx);
    let t = ax_tree(cx);
    ax_one_chosen_radio(&t, "connect.ways");
    let token = ax_under(&t, "connect.ways", "RadioButton")
        .into_iter()
        .find(|(_, r)| r["label"] == "API token")
        .expect("the token way");
    assert_eq!(
        token.1["toggled"], "True",
        "pressed, it's the way: {}",
        token.1
    );
}

/// The status bar's count is text a screen reader can go to. It says the
/// count in words, and typing announces none of it.
#[gpui_kit::test]
fn the_character_count_is_read_not_announced(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    let said = cx.update(|_, cx| crate::a11y::announce_tests::Recorder::install(cx));
    let count = |cx: &mut gpui_kit::VisualTestContext| {
        let t = ax_tree(cx);
        let a = ax(&t, "status.count").clone();
        assert_eq!(a["role"], "Label", "{a}");
        a["value"].as_str().unwrap_or_default().to_string()
    };
    let before = count(cx);
    assert!(before.ends_with(" of 1,000 characters"), "{before}");
    for c in ["o", "n", "e"] {
        view.update_in(cx, |v, window, cx| v.demo_type(c, window, cx));
    }
    crate::test_wait::settle(cx);
    let after = count(cx);
    assert_ne!(before, after);
    assert!(after.ends_with(" of 1,000 characters"), "{after}");
    view.update_in(cx, |v, window, cx| {
        v.demo_type(&"x".repeat(1200), window, cx)
    });
    crate::test_wait::settle(cx);
    let over = count(cx);
    assert!(over.ends_with(" over"), "{over}");
    assert!(
        !said.texts().iter().any(|t| t.contains("characters")),
        "{:?}",
        said.texts()
    );
}
