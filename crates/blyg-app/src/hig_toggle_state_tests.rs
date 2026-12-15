//! HIG oracle `02` O3, toggle state: a menu item that turns something on
//! and off shows which it is (HIG *menus* › Toggled items; *the-menu-bar* ›
//! View menu, "each show/hide item title reflects the current state").
//!
//! The law: for each toggle in `TOGGLES`, build the bar with every toggle
//! off, then with only that one on (`build`). The two bars have the same
//! shape (the same menus, items and actions in the same places), the
//! toggle's own items differ (by check mark or by label: Show Notes / Hide
//! Notes), and no other item does. So a toggle whose state never reaches
//! its item fails, and so does one wired to another item's state. Every
//! `Toggle…` action in the bar is listed in `TOGGLES` or `NOT_TOGGLES`, so a
//! new toggle can't go unchecked.
//!
//! What this covers, and what it doesn't:
//! - It covers the menu builder: whether each toggle's state reaches its
//!   own item and only that. Today `menu_bar::MenuState` holds only the
//!   spell checker's and full screen's states, so `build` can turn on only
//!   those; when it holds the rest (the HIG plan's `02:T5`), `build` passes
//!   them. It reads the Mac's bar, which has every toggle.
//! - It doesn't run the app: that the state passed in is the one the view
//!   draws from, and that the bar is rebuilt when it changes, needs a GPUI
//!   test once there's a state to pass.
//! - Windows: `windows_menu.rs` is compiled only for Windows, so the check
//!   here reads its source: the item arm must bind `checked` and use it,
//!   comments aside. It doesn't see what's drawn.
//! - Choices (Write / Split / Full Editor, Stream / Reader) show their
//!   current choice with a check too; they aren't toggles, so this doesn't
//!   cover them yet.
//!
//! Today's violations are in `fixtures/hig-toggle-state-baseline.txt`.

use gpui_kit::Menu;

use crate::hig_menu_structure_tests::{Node, Top, tree};

const BASELINE: &str = include_str!("../fixtures/hig-toggle-state-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-toggle-state-baseline.txt";

/// The Windows Menu button's source (compiled only on Windows).
const WINDOWS_MENU: &str = include_str!("windows_menu.rs");

/// Menu actions that turn a visible state on and off.
const TOGGLES: &[&str] = &[
    "ToggleSpellcheck",
    "ToggleFormatRow",
    "ToggleKind",
    "ToggleShelf",
    "ToggleSources",
    "ToggleBrowseHistory",
    "TogglePreview",
    "ToggleFocus",
    "ToggleQuietWriting",
    "ToggleNearby",
    "ToggleBrowser",
    "ToggleNotes",
    "ToggleFullScreen",
];

/// `Toggle…` actions in the bar that aren't a state (none today).
const NOT_TOGGLES: &[&str] = &[];

/// The bar with the toggles in `on` on and every other off.
fn build(on: &[&str]) -> Vec<Menu> {
    crate::menu_bar::bar(
        crate::platform_text::Platform::Mac,
        &crate::menu_bar::MenuState {
            spellcheck: on.contains(&"ToggleSpellcheck"),
            full_screen: on.contains(&"ToggleFullScreen"),
            ..Default::default()
        },
    )
}

/// The bar's shape: every node with an item's label and check dropped.
fn shape(bar: &[Top]) -> Vec<String> {
    fn walk(prefix: &str, items: &[Node], out: &mut Vec<String>) {
        for (i, n) in items.iter().enumerate() {
            match n {
                Node::Item { action, .. } => out.push(format!("{prefix}/{i} item {action}")),
                Node::Sub { name, items } => {
                    out.push(format!("{prefix}/{i} menu {name}"));
                    walk(&format!("{prefix}/{i}"), items, out);
                }
                Node::System { name } => out.push(format!("{prefix}/{i} system {name}")),
                Node::Separator => out.push(format!("{prefix}/{i} separator")),
            }
        }
    }
    let mut out = Vec::new();
    for t in bar {
        out.push(format!("menu {}", t.name));
        walk(&t.name, &t.items, &mut out);
    }
    out
}

/// Every item with its path, action, label and check.
fn items(bar: &[Top]) -> Vec<(String, String, String, bool)> {
    fn walk(prefix: &str, items: &[Node], out: &mut Vec<(String, String, String, bool)>) {
        for n in items {
            match n {
                Node::Item {
                    label,
                    action,
                    checked,
                } => out.push((
                    format!("{prefix} › {label}"),
                    action.clone(),
                    label.clone(),
                    *checked,
                )),
                Node::Sub { name, items } => walk(&format!("{prefix} › {name}"), items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for t in bar {
        walk(&t.name, &t.items, &mut out);
    }
    out
}

/// What turning `toggle` on (`on`, against all off: `off`) got wrong.
pub(crate) fn flip_violations(toggle: &str, off: &[Top], on: &[Top]) -> Vec<String> {
    if shape(off) != shape(on) {
        return vec![format!("turning {toggle} on changes the bar's shape")];
    }
    let mut out = Vec::new();
    let mut own = Vec::new();
    for ((path, action, label, checked), (_, _, label_on, checked_on)) in
        items(off).into_iter().zip(items(on))
    {
        let changed = label != label_on || checked != checked_on;
        if action == toggle {
            own.push((path, changed));
        } else if changed {
            out.push(format!("turning {toggle} on changes {path} ({action})"));
        }
    }
    for (path, changed) in own {
        if !changed {
            out.push(format!("{path} ({toggle}) shows no state"));
        }
    }
    out
}

/// The Windows Menu button draws an item's check mark, as far as its
/// source can say: the arm that draws an action item binds `checked` and
/// uses it. Comments don't count.
fn windows_menu_violations(src: &str) -> Vec<String> {
    let code: String = src
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let words = |s: &str| -> bool {
        s.split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|w| w == "checked")
    };
    let missing = || {
        vec!["windows: windows_menu.rs draws no check mark (its item arm doesn't bind and use `checked`)".to_string()]
    };
    let Some(at) = code.find("OwnedMenuItem::Action {") else {
        return missing();
    };
    let arm = &code[at..];
    let Some(close) = arm.find('}') else {
        return missing();
    };
    let (fields, body) = arm.split_at(close);
    let body = body.split("OwnedMenuItem::").next().unwrap_or(body);
    if words(fields) && words(body) {
        Vec::new()
    } else {
        missing()
    }
}

fn today() -> Vec<String> {
    let off = tree(build(&[]));
    let mut out = Vec::new();
    for t in TOGGLES {
        out.extend(flip_violations(t, &off, &tree(build(&[*t]))));
    }
    out.extend(windows_menu_violations(WINDOWS_MENU));
    out
}

#[test]
fn toggle_items_show_their_state() {
    crate::hig_ratchet_tests::Baseline {
        oracle: "the toggle-state oracle (02 O3)",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: crate::hig_ratchet_tests::Measure::Listed,
    }
    .assert(&crate::hig_ratchet_tests::keys(today()), "");
}

/// A new `Toggle…` in the bar is either a toggle this oracle checks, or
/// listed as not one.
#[test]
fn every_toggle_in_the_bar_is_listed() {
    let listed: Vec<&str> = TOGGLES.iter().chain(NOT_TOGGLES).copied().collect();
    for (path, action, _, _) in items(&tree(build(&[]))) {
        assert!(
            !action.starts_with("Toggle") || listed.contains(&action.as_str()),
            "{path} ({action}) isn't in TOGGLES or NOT_TOGGLES"
        );
    }
    for t in TOGGLES {
        assert!(
            items(&tree(build(&[]))).iter().any(|(_, a, _, _)| a == t),
            "{t} is in TOGGLES but in no menu"
        );
    }
}

fn view(items: Vec<Node>) -> Vec<Top> {
    vec![Top {
        name: "View".into(),
        items,
    }]
}

fn toggle(label: &str, action: &str, checked: bool) -> Node {
    Node::Item {
        label: label.into(),
        action: action.into(),
        checked,
    }
}

/// The real instances the oracle landed on, held verbatim so they stay
/// caught after the fix: Burrow 0.34.0's View › Preview reads the same on
/// and off, while Edit › Spelling's item follows its state (`menus_with` at
/// `dfbe18b8`); its Windows panel's item arm ignored the check
/// (`windows_menu.rs` at `dfbe18b8`).
#[test]
fn the_toggles_of_0_34_0_are_caught() {
    let bar = |spelling: bool| {
        let mut b = view(vec![
            toggle("Preview", "TogglePreview", false),
            toggle("Show/Hide Browser Pane", "ToggleBrowser", false),
        ]);
        b.push(Top {
            name: "Edit".into(),
            items: vec![Node::Sub {
                name: "Spelling".into(),
                items: vec![toggle(
                    "Check Spelling While Typing",
                    "ToggleSpellcheck",
                    spelling,
                )],
            }],
        });
        b
    };
    // Turning Preview on changes nothing in 0.34.0's bar.
    assert_eq!(
        flip_violations("TogglePreview", &bar(false), &bar(false)),
        vec!["View › Preview (TogglePreview) shows no state"]
    );
    assert!(flip_violations("ToggleSpellcheck", &bar(false), &bar(true)).is_empty());
    let panel_arm = "OwnedMenuItem::Action {\n    name,\n    action,\n    disabled,\n    ..\n} => {\n    // the check: checked\n    list.child(name.clone())\n}";
    assert_eq!(
        windows_menu_violations(panel_arm),
        vec![
            "windows: windows_menu.rs draws no check mark (its item arm doesn't bind and use `checked`)"
        ]
    );
}

/// The law can pass, and catches cross-wiring: a label that follows the
/// state passes as a check does; a toggle that moves another item's check
/// fails; so does one that changes the bar's shape.
#[test]
fn a_label_that_follows_the_state_passes_and_cross_wiring_fails() {
    let bar = |notes: &str, notes_on: bool, preview_on: bool| {
        view(vec![
            toggle(notes, "ToggleNotes", notes_on),
            toggle("Preview", "TogglePreview", preview_on),
        ])
    };
    let off = bar("Show Notes", false, false);
    assert!(flip_violations("ToggleNotes", &off, &bar("Hide Notes", false, false)).is_empty());
    assert!(flip_violations("ToggleNotes", &off, &bar("Show Notes", true, false)).is_empty());
    assert_eq!(
        flip_violations("ToggleNotes", &off, &bar("Show Notes", false, true)),
        vec![
            "turning ToggleNotes on changes View › Preview (TogglePreview)",
            "View › Show Notes (ToggleNotes) shows no state",
        ]
    );
    let mut grown = bar("Show Notes", true, false);
    grown[0].items.push(Node::Separator);
    assert_eq!(
        flip_violations("ToggleNotes", &off, &grown),
        vec!["turning ToggleNotes on changes the bar's shape"]
    );
    assert!(
        windows_menu_violations(
            "OwnedMenuItem::Action { name, checked, .. } => {\n    row(name, *checked)\n}"
        )
        .is_empty()
    );
}
