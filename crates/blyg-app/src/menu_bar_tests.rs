//! The menu bar and the Dock menu as data, one tree per platform
//! (`menu_bar.rs`; the HIG plan's `02:T0`, `T1`–`T3` and `T13`), and
//! `blygger +list-menus`, which prints them.

use gpui_kit::{Menu, MenuItem};

use crate::hig_menu_structure_tests::{Top, actions, paths, tree};
use crate::menu_bar::{self, MenuState};
use crate::platform_text::Platform;

fn bar(p: Platform) -> Vec<Top> {
    tree(menu_bar::bar(p, &MenuState::default()))
}

/// Every menu and item, by path: `Window`, `Window › Zoom`.
fn all_paths(bar: &[Top]) -> Vec<String> {
    let mut out: Vec<String> = bar.iter().map(|t| t.name.clone()).collect();
    out.extend(paths(bar));
    out
}

/// Menus, shortcuts and toolbar buttons all come from `keymap::table()`:
/// every menu item of each platform's bar is a row of that platform's
/// table with the same menu path and action, and every row with a menu is
/// in a menu. gpui-base's standard Edit items (Undo … Select All) are its
/// own actions, not rows.
#[test]
fn menus_match_the_keymap_table() {
    for p in [Platform::Mac, Platform::Windows] {
        let table = crate::keymap::table_for(p);
        let mut shown = Vec::new();
        for (path, action) in actions(&bar(p)) {
            // Blyg › Switch To lists the signed-in blygs, not table rows.
            let gpui_base = path.matches(" › ").count() == 1
                && path.starts_with("Edit › ")
                && !table.iter().any(|k| k.menu == Some(path.as_str()));
            if gpui_base || path.starts_with("Blyg › Switch To › ") {
                continue;
            }
            assert!(
                table
                    .iter()
                    .any(|k| k.menu == Some(path.as_str()) && k.action == action),
                "{p:?}: menu item {path} ({action}) isn't in keymap::table()"
            );
            shown.push(path);
        }
        for k in table.iter().filter_map(|k| k.menu) {
            assert!(
                shown.iter().any(|s| s == k),
                "{p:?}: {k} is in the table but no menu"
            );
        }
    }
}

/// What the Mac's bar has and Windows' doesn't: the app menu, the system's
/// and the window's items (`02:T1`–`T3`, `T7`). On Windows the caption
/// buttons and the system own them.
const MAC_ONLY: &[&str] = &[
    "Burrow",
    "Burrow › Services",
    "Burrow › Hide Burrow",
    "Burrow › Hide Others",
    "Burrow › Show All",
    "File › Close Window",
    "View › Enter Full Screen",
    "Post › Share…",
    "Window",
    "Window › Minimize",
    "Window › Zoom",
    "Window › Bring All to Front",
];

/// Windows' own places for what a Mac's app menu holds (`02:T7`): File's
/// Settings… to Exit, and About last in Help.
const WINDOWS_ONLY: &[&str] = &[
    "File › Settings…",
    "File › Check for Updates…",
    "File › Open Config File",
    "File › Reload Config",
    "File › Exit",
    "Help › About Burrow",
];

#[test]
fn the_macs_bar_has_the_app_and_window_items_and_windows_has_its_own_tree() {
    let mac = all_paths(&bar(Platform::Mac));
    let windows = all_paths(&bar(Platform::Windows));
    for p in MAC_ONLY {
        assert!(mac.iter().any(|m| m == p), "the Mac's bar has no {p}");
        assert!(!windows.iter().any(|w| w == p), "Windows' bar has {p}");
    }
    for p in WINDOWS_ONLY {
        assert!(windows.iter().any(|w| w == p), "Windows' bar has no {p}");
        assert!(!mac.iter().any(|m| m == p), "the Mac's bar has {p}");
    }
    // Everything else is the same on both, in the same order.
    let mac_shared: Vec<&String> = mac
        .iter()
        .filter(|p| !MAC_ONLY.contains(&p.as_str()) && !p.starts_with("Burrow › "))
        .collect();
    let windows_shared: Vec<&String> = windows
        .iter()
        .filter(|p| !WINDOWS_ONLY.contains(&p.as_str()))
        .collect();
    assert_eq!(mac_shared, windows_shared);
}

/// The Mac's standard keys for the new items, and none of them bound on
/// Windows (where Ctrl+H, Ctrl+M and Ctrl+W would land on something else).
#[test]
fn the_window_items_have_the_macs_keys_and_none_on_windows() {
    let mac = crate::keymap::table_for(Platform::Mac);
    for (key, menu) in [
        ("cmd-h", "Burrow › Hide Burrow"),
        ("alt-cmd-h", "Burrow › Hide Others"),
        ("cmd-m", "Window › Minimize"),
        ("cmd-w", "File › Close Window"),
        ("ctrl-cmd-f", "View › Enter Full Screen"),
    ] {
        assert!(
            mac.iter().any(|k| k.key == key && k.menu == Some(menu)),
            "{menu} isn't on {key}"
        );
    }
    for k in crate::keymap::table_for(Platform::Windows) {
        assert!(
            !menu_bar::MAC_ONLY_ACTIONS.contains(&k.action),
            "{} is in Windows' table",
            k.action
        );
    }
}

/// The full-screen item says what choosing it does (HIG *the-menu-bar* ›
/// View menu): Enter while windowed, Exit while full screen.
#[test]
fn the_full_screen_item_follows_the_window() {
    let items = |full_screen: bool| -> Vec<String> {
        let b = tree(menu_bar::bar(
            Platform::Mac,
            &MenuState {
                full_screen,
                ..MenuState::default()
            },
        ));
        paths(&b)
            .into_iter()
            .filter(|p| p.ends_with("Full Screen"))
            .collect()
    };
    assert_eq!(items(false), ["View › Enter Full Screen"]);
    assert_eq!(items(true), ["View › Exit Full Screen"]);
}

/// The Dock menu (`02:T13`): a few high-value commands, each also in the
/// menu bar with the same action (HIG *dock-menus*). Windows has none.
#[test]
fn the_dock_menu_offers_what_the_bar_does() {
    let dock = tree(vec![Menu {
        name: "Dock".into(),
        items: menu_bar::dock(Platform::Mac),
        disabled: false,
    }]);
    let items = actions(&dock);
    let labels: Vec<&str> = items
        .iter()
        .map(|(p, _)| p.trim_start_matches("Dock › "))
        .collect();
    assert_eq!(
        labels,
        [
            "New Post",
            "Quick Capture",
            "Reading",
            "Check All Feeds Now"
        ]
    );
    let in_bar = actions(&bar(Platform::Mac));
    for (path, action) in &items {
        let label = path.trim_start_matches("Dock › ");
        assert!(
            in_bar
                .iter()
                .any(|(p, a)| a == action && p.ends_with(&format!(" › {label}"))),
            "{label} ({action}) is in the Dock menu but not the bar"
        );
    }
    assert!(menu_bar::dock(Platform::Windows).is_empty());
    assert!(
        menu_bar::dock(Platform::Mac)
            .iter()
            .all(|i| matches!(i, MenuItem::Action { .. }))
    );
}

fn list(args: &[&str]) -> crate::cli::Outcome {
    crate::cli::exec("+list-menus", args, &mut || {
        blyg_core::ConfigStore::in_memory("")
    })
}

/// `blygger +list-menus [mac|windows]` prints a platform's bar as an
/// indented tree with each item's key as that platform spells it, then the
/// Dock menu where there is one.
#[test]
fn list_menus_prints_each_platforms_tree() {
    let mac = list(&["mac"]);
    assert_eq!(mac.code, 0, "{}", mac.stderr);
    let lines: Vec<&str> = mac.stdout.lines().collect();
    let tops: Vec<&str> = lines
        .iter()
        .copied()
        .take_while(|l| !l.is_empty())
        .filter(|l| !l.starts_with(' '))
        .collect();
    let names: Vec<String> = bar(Platform::Mac).into_iter().map(|t| t.name).collect();
    assert_eq!(tops, names);
    for want in [
        "  Quit Burrow  ⌘Q",
        "Format",
        "  Bold  ⌘B",
        "  Find ›",
        "    Find…  ⌘F",
        "  Burrow Help  ⌘?",
        "  Hide Burrow  ⌘H",
        "  Services (the system's)",
        "  ----",
        "Dock menu",
        "  Check All Feeds Now",
    ] {
        assert!(lines.contains(&want), "no `{want}` in\n{}", mac.stdout);
    }

    let windows = list(&["windows"]);
    assert_eq!(windows.code, 0, "{}", windows.stderr);
    let lines: Vec<&str> = windows.stdout.lines().collect();
    for want in ["  Exit  Ctrl+Q", "  Bold  Ctrl+B", "  Burrow Help  F1"] {
        assert!(lines.contains(&want), "no `{want}` in\n{}", windows.stdout);
    }
    for gone in ["Burrow", "Window", "Dock menu", "  Hide Burrow  ⌘H"] {
        assert!(!lines.contains(&gone), "`{gone}` in\n{}", windows.stdout);
    }

    let here = match Platform::HERE {
        Platform::Mac => "mac",
        Platform::Windows => "windows",
    };
    assert_eq!(list(&[]), list(&[here]));
    let bad = list(&["linux"]);
    assert_eq!(bad.code, 2);
    assert!(bad.stderr.contains("usage: blygger +list-menus"), "{bad:?}");
}
