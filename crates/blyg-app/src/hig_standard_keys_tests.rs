//! HIG oracle `02` O2, standard keys: a key the HIG gives a standard command
//! does that command or nothing, a key whose command every app offers is
//! carried by that command's menu item, and ⌘. cancels.
//!
//! The law (HIG *keyboards* › Standard keyboard shortcuts, the whole table
//! as fetched 2026-12-13; *the-menu-bar* › Best practices, "Support the
//! keyboard shortcuts defined for the standard menu items you include"):
//!
//! - every binding of a standard key, in any scope, is that key's standard
//!   command: a row whose menu item is one of the command's (a full path:
//!   `Edit › Find › Find Next`, not any item called Find Next), or an
//!   action listed as doing the command (⌘B is FormatBold in the editor);
//! - a key marked `menu` has a menu item that shows it: a keymap row with
//!   that key on one of the command's items, or, for the keys gpui-base
//!   binds itself (`base`: Undo, Copy, …), the command's item in the bar
//!   with gpui-base's action (and `gpui_base_binds_the_keys_the_bar_relies_on`
//!   checks gpui-base really binds them, on the platform the test runs on);
//! - a key marked `bound` is bound to one of its listed actions (⌘. is
//!   Cancel, the HIG plan's Decisions).
//!
//! Both platforms' tables are read on any machine (`keymap::table_for`),
//! and the bar through `hig_menu_structure_tests::bar`. Keys are compared
//! in one spelling (`canonical`): `alt-cmd-h` and `cmd-alt-h` are one key,
//! and a shifted symbol is its key with shift (`cmd-+` is `cmd-shift-=`).
//!
//! The HIG plan's Decisions return ⌘B, ⌘I, ⌘G, ⇧⌘G, ⌘E, ⌘O, ⌘T, ⌘J, ⇧⌘S
//! and ⌥⌘F to their standard meanings, so none is an exception here:
//! today's uses are in the baseline,
//! `fixtures/hig-standard-keys-baseline.txt`, and go as each moves.

use crate::hig_menu_structure_tests::{actions, bar, tag};
use crate::keymap;
use crate::platform_text::Platform;

const BASELINE: &str = include_str!("../fixtures/hig-standard-keys-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-standard-keys-baseline.txt";

/// A standard key and the command the HIG gives it.
#[derive(Clone, Copy)]
pub(crate) struct Std {
    /// Keymap spelling.
    pub key: &'static str,
    /// The command, in the HIG's words.
    pub job: &'static str,
    /// Every app with this command offers it in a menu, with this key.
    pub menu: bool,
    /// gpui-base binds the key to the menu item's action itself.
    pub base: bool,
    /// Something must be bound to the key (one of `actions`).
    pub bound: bool,
    /// Menu items that are the command, by full path.
    pub items: &'static [&'static str],
    /// Actions that do the command (with or without a menu item).
    pub actions: &'static [&'static str],
}

const fn std(key: &'static str, job: &'static str, items: &'static [&'static str]) -> Std {
    Std {
        key,
        job,
        menu: false,
        base: false,
        bound: false,
        items,
        actions: &[],
    }
}

/// A system or text-field key: nothing of Burrow's may hold it.
const fn none(key: &'static str, job: &'static str) -> Std {
    std(key, job, &[])
}

const fn menu(s: Std) -> Std {
    Std { menu: true, ..s }
}

const fn base(s: Std) -> Std {
    Std {
        menu: true,
        base: true,
        ..s
    }
}

const fn doing(s: Std, actions: &'static [&'static str]) -> Std {
    Std { actions, ..s }
}

const fn bound(s: Std) -> Std {
    Std { bound: true, ..s }
}

const BOLD: &[&str] = &["Format › Bold", "Edit › Format › Bold"];
const ITALIC: &[&str] = &["Format › Italic", "Edit › Format › Italic"];
const UNDERLINE: &[&str] = &["Format › Underline", "Edit › Format › Underline"];
const NEW: &[&str] = &["File › New Post", "Post › New Post"];

/// The HIG's standard keys (*keyboards*), as a Mac binds them.
pub(crate) const MAC: &[Std] = &[
    // Tab order (HIG 01:A9): ⌃⇥ is also how the editor, which keeps ⇥, is
    // left, so it moves on to the next pane as ⇥ does.
    doing(
        none("shift-tab", "Move back through controls"),
        &["FocusPrevious"],
    ),
    doing(
        none("ctrl-tab", "Move to the next group of controls"),
        &["FocusNext"],
    ),
    doing(
        none("ctrl-shift-tab", "Move to the previous group of controls"),
        &["FocusPrevious"],
    ),
    // Esc cancels: the sticky notice's dismiss (which hands the key back to
    // the sheets) and a macro sheet's cancel are that.
    doing(none("escape", "Cancel"), &["DismissToast", "MacroCancel"]),
    none("alt-cmd-escape", "Force Quit"),
    none("ctrl-f1", "Full keyboard access"),
    none("ctrl-f2", "Move focus to the menu bar"),
    none("ctrl-f3", "Move focus to the Dock"),
    none("ctrl-f4", "Move focus to the active window"),
    none("ctrl-shift-f4", "Move focus to the previous window"),
    none("ctrl-f5", "Move focus to the toolbar"),
    none("cmd-f5", "VoiceOver"),
    none("ctrl-f6", "Move focus to the next panel"),
    none("ctrl-shift-f6", "Move focus to the previous panel"),
    none("ctrl-f7", "Keyboard access mode"),
    none("f11", "Show desktop"),
    none("f12", "Dashboard"),
    none("cmd-`", "Next window"),
    none("cmd-shift-`", "Previous window"),
    none("alt-cmd-`", "Window drawer"),
    doing(std("cmd--", "Smaller", &[]), &["FontSmaller"]),
    none("alt-cmd--", "Zoom out"),
    // The mirror's "Left bracket ({)" and "Pipe (|)": AppKit's Align Left,
    // Align Right and Center are the shifted keys.
    std("cmd-{", "Align Left", &["Format › Text › Align Left"]),
    std("cmd-}", "Align Right", &["Format › Text › Align Right"]),
    std("cmd-|", "Center", &["Format › Text › Center"]),
    std(
        "cmd-:",
        "Show Spelling and Grammar",
        &["Edit › Spelling and Grammar › Show Spelling and Grammar"],
    ),
    std(
        "cmd-;",
        "Check Document Now",
        &["Edit › Spelling and Grammar › Check Document Now"],
    ),
    doing(
        menu(std("cmd-,", "Settings", &["Burrow › Settings…"])),
        &["OpenSettings"],
    ),
    none("ctrl-alt-cmd-,", "Decrease contrast"),
    // Cancel in every sheet (the HIG plan's Decisions).
    bound(doing(none("cmd-.", "Cancel"), &["Cancel", "Escape"])),
    none("ctrl-alt-cmd-.", "Increase contrast"),
    menu(std("cmd-?", "Help", &["Help › Burrow Help"])),
    none("alt-cmd-/", "Font smoothing"),
    doing(std("cmd-shift-=", "Bigger", &[]), &["FontBigger"]),
    none("alt-cmd-=", "Zoom in"),
    none("cmd-shift-3", "Screenshot"),
    none("ctrl-cmd-shift-3", "Screenshot"),
    none("cmd-shift-4", "Screenshot"),
    none("ctrl-cmd-shift-4", "Screenshot"),
    none("alt-cmd-8", "Screen zoom"),
    none("ctrl-alt-cmd-8", "Invert colors"),
    // In the Reader the list's own select all picks every post.
    doing(
        base(std("cmd-a", "Select All", &["Edit › Select All"])),
        &["PickAll"],
    ),
    std("cmd-shift-a", "Deselect All", &["Edit › Deselect All"]),
    doing(std("cmd-b", "Bold", BOLD), &["FormatBold"]),
    base(std("cmd-c", "Copy", &["Edit › Copy"])),
    std("cmd-shift-c", "Show Colors", &["Format › Show Colors"]),
    std("alt-cmd-c", "Copy Style", &["Format › Copy Style"]),
    none("ctrl-cmd-c", "Copy formatting"),
    none("alt-cmd-d", "Show or hide the Dock"),
    none("ctrl-cmd-d", "Look Up"),
    menu(std(
        "cmd-e",
        "Use Selection for Find",
        &["Edit › Find › Use Selection for Find"],
    )),
    menu(std("cmd-f", "Find", &["Edit › Find › Find…"])),
    // "Jump to the search field control": the omnibar is the search field.
    doing(
        none("alt-cmd-f", "Jump to the search field"),
        &["FocusSearch"],
    ),
    menu(std(
        "ctrl-cmd-f",
        "Enter Full Screen",
        &["View › Enter Full Screen", "View › Exit Full Screen"],
    )),
    menu(std("cmd-g", "Find Next", &["Edit › Find › Find Next"])),
    menu(std(
        "cmd-shift-g",
        "Find Previous",
        &["Edit › Find › Find Previous"],
    )),
    menu(std("cmd-h", "Hide Burrow", &["Burrow › Hide Burrow"])),
    menu(std("alt-cmd-h", "Hide Others", &["Burrow › Hide Others"])),
    doing(std("cmd-i", "Italic", ITALIC), &["FormatItalic"]),
    std("alt-cmd-i", "Show Inspector", &["View › Show Inspector"]),
    std(
        "cmd-j",
        "Jump to Selection",
        &["Edit › Find › Jump to Selection"],
    ),
    menu(std("cmd-m", "Minimize", &["Window › Minimize"])),
    std("alt-cmd-m", "Minimize All", &["Window › Minimize All"]),
    doing(menu(std("cmd-n", "New", NEW)), &["NewDraft"]),
    std("cmd-o", "Open", &["File › Open…"]),
    std("cmd-p", "Print", &["File › Print…"]),
    std("cmd-shift-p", "Page Setup", &["File › Page Setup…"]),
    doing(
        menu(std("cmd-q", "Quit", &["Burrow › Quit Burrow"])),
        &["Quit"],
    ),
    none("cmd-shift-q", "Log Out"),
    none("alt-cmd-shift-q", "Log Out"),
    // Quick capture's keep is its save.
    doing(std("cmd-s", "Save", &["File › Save"]), &["KeepCapture"]),
    std(
        "cmd-shift-s",
        "Duplicate or Save As",
        &["File › Duplicate", "File › Save As…"],
    ),
    std("cmd-t", "Show Fonts", &["Format › Show Fonts"]),
    std(
        "alt-cmd-t",
        "Show or Hide Toolbar",
        &["View › Show Toolbar", "View › Hide Toolbar"],
    ),
    std("cmd-u", "Underline", UNDERLINE),
    base(std("cmd-v", "Paste", &["Edit › Paste"])),
    none("cmd-shift-v", "Paste as"),
    std("alt-cmd-v", "Paste Style", &["Format › Paste Style"]),
    std(
        "alt-shift-cmd-v",
        "Paste and Match Style",
        &["Edit › Paste and Match Style"],
    ),
    none("ctrl-cmd-v", "Apply formatting"),
    // The About window's own close.
    doing(
        menu(std(
            "cmd-w",
            "Close Window",
            &["File › Close Window", "File › Close"],
        )),
        &["CloseAbout"],
    ),
    std("cmd-shift-w", "Close File", &["File › Close File"]),
    std("alt-cmd-w", "Close All", &["File › Close All"]),
    base(std("cmd-x", "Cut", &["Edit › Cut"])),
    base(std("cmd-z", "Undo", &["Edit › Undo"])),
    base(std("cmd-shift-z", "Redo", &["Edit › Redo"])),
    // Moving and extending the selection: the text fields' own keys.
    none("cmd-left", "Keyboard layout"),
    none("cmd-right", "Keyboard layout"),
    none("cmd-shift-left", "Extend selection"),
    none("cmd-shift-right", "Extend selection"),
    none("cmd-shift-up", "Extend selection"),
    none("cmd-shift-down", "Extend selection"),
    none("shift-left", "Extend selection"),
    none("shift-right", "Extend selection"),
    none("shift-up", "Extend selection"),
    none("shift-down", "Extend selection"),
    none("alt-shift-left", "Extend selection"),
    none("alt-shift-right", "Extend selection"),
    none("alt-shift-up", "Extend selection"),
    none("alt-shift-down", "Extend selection"),
    none("ctrl-left", "Move focus within a view"),
    none("ctrl-right", "Move focus within a view"),
    none("ctrl-up", "Move focus within a view"),
    none("ctrl-down", "Move focus within a view"),
];

/// Windows' standard keys, as Windows apps bind them.
pub(crate) const WINDOWS: &[Std] = &[
    doing(
        base(std("ctrl-a", "Select All", &["Edit › Select All"])),
        &["PickAll"],
    ),
    doing(std("ctrl-b", "Bold", BOLD), &["FormatBold"]),
    base(std("ctrl-c", "Copy", &["Edit › Copy"])),
    menu(std("ctrl-f", "Find", &["Edit › Find › Find…"])),
    std("f3", "Find Next", &["Edit › Find › Find Next"]),
    std(
        "shift-f3",
        "Find Previous",
        &["Edit › Find › Find Previous"],
    ),
    doing(std("ctrl-i", "Italic", ITALIC), &["FormatItalic"]),
    doing(menu(std("ctrl-n", "New", NEW)), &["NewDraft"]),
    std("ctrl-o", "Open", &["File › Open…"]),
    std("ctrl-p", "Print", &["File › Print…"]),
    doing(std("ctrl-s", "Save", &["File › Save"]), &["KeepCapture"]),
    std("ctrl-u", "Underline", UNDERLINE),
    base(std("ctrl-v", "Paste", &["Edit › Paste"])),
    doing(
        std("ctrl-w", "Close", &["File › Close Window", "File › Close"]),
        &["CloseAbout"],
    ),
    none("alt-f4", "Close the window or Exit"),
    std("f11", "Full screen", &["View › Full Screen"]),
    base(std("ctrl-x", "Cut", &["Edit › Cut"])),
    base(std("ctrl-y", "Redo", &["Edit › Redo"])),
    base(std("ctrl-z", "Undo", &["Edit › Undo"])),
    doing(
        menu(std(
            "ctrl-,",
            "Settings",
            &["File › Settings…", "Edit › Settings…"],
        )),
        &["OpenSettings"],
    ),
    menu(std("f1", "Help", &["Help › Burrow Help"])),
];

/// A keymap row, as this oracle reads it.
pub(crate) struct Row {
    pub key: String,
    pub action: String,
    pub menu: Option<String>,
}

pub(crate) fn rows(p: Platform) -> Vec<Row> {
    keymap::table_for(p)
        .into_iter()
        .filter(|k| !k.key.is_empty())
        .map(|k| Row {
            key: canonical(k.key),
            action: k.action.to_string(),
            menu: k.menu.map(str::to_string),
        })
        .collect()
}

/// A shifted symbol as its key with shift held (US layout, as GPUI's keymap
/// spells keys).
const SHIFTED: &[(&str, &str)] = &[
    ("+", "="),
    ("?", "/"),
    (":", ";"),
    ("{", "["),
    ("}", "]"),
    ("|", "\\"),
    ("_", "-"),
    ("<", ","),
    (">", "."),
    ("~", "`"),
    ("\"", "'"),
];

/// One spelling per key: modifiers sorted (`alt cmd ctrl shift`), a
/// shifted symbol as shift and its key, letters in lower case.
pub(crate) fn canonical(key: &str) -> String {
    let key = key.trim();
    let (body, last) = if let Some(b) = key.strip_suffix("--") {
        (b, "-")
    } else {
        key.rsplit_once('-').unwrap_or(("", key))
    };
    let mut mods: Vec<&str> = body
        .split('-')
        .filter(|m| !m.is_empty())
        .map(|m| match m {
            "control" => "ctrl",
            "option" | "opt" => "alt",
            "command" | "super" | "meta" => "cmd",
            m => m,
        })
        .collect();
    let mut last = last.to_ascii_lowercase();
    if let Some((_, plain)) = SHIFTED.iter().find(|(s, _)| *s == last) {
        mods.push("shift");
        last = plain.to_string();
    }
    mods.sort_unstable();
    mods.dedup();
    mods.push(&last);
    mods.join("-")
}

/// Where `rows` and the bar's items (`(path, action)`) break the law for `p`.
pub(crate) fn violations(
    p: Platform,
    stds: &[Std],
    rows: &[Row],
    bar_items: &[(String, String)],
) -> Vec<String> {
    let tag = tag(p);
    let mut out = Vec::new();
    for s in stds {
        let key = canonical(s.key);
        let on_key: Vec<&Row> = rows.iter().filter(|r| r.key == key).collect();
        let is_item = |m: &str| s.items.contains(&m);
        for r in &on_key {
            let standard =
                s.actions.contains(&r.action.as_str()) || r.menu.as_deref().is_some_and(is_item);
            if !standard {
                let menu = r.menu.as_deref().unwrap_or("no menu item");
                out.push(format!(
                    "{tag} {}: {} ({menu}) holds the key of {}",
                    s.key, r.action, s.job
                ));
            }
        }
        if s.menu {
            let by_row = on_key
                .iter()
                .any(|r| r.menu.as_deref().is_some_and(is_item));
            let by_base = s.base
                && bar_items
                    .iter()
                    .any(|(path, action)| is_item(path) && BASE.iter().any(|(_, a)| a == action));
            if !(by_row || by_base) {
                out.push(format!("{tag} {}: no menu item carries {}", s.key, s.job));
            }
        }
        if s.bound
            && !on_key
                .iter()
                .any(|r| s.actions.contains(&r.action.as_str()))
        {
            out.push(format!("{tag} {}: nothing binds it to {}", s.key, s.job));
        }
    }
    out
}

/// gpui-base's text-editing actions the bar's Edit items run, with their
/// standard key in Mac terms.
const BASE: &[(&str, &str)] = &[
    ("cmd-a", "SelectAll"),
    ("cmd-c", "Copy"),
    ("cmd-v", "Paste"),
    ("cmd-x", "Cut"),
    ("cmd-z", "Undo"),
    ("cmd-shift-z", "Redo"),
];

fn today() -> Vec<String> {
    let mut out = Vec::new();
    for (p, stds) in [(Platform::Mac, MAC), (Platform::Windows, WINDOWS)] {
        out.extend(violations(p, stds, &rows(p), &actions(&bar(p))));
    }
    out
}

#[test]
fn standard_keys_do_their_standard_jobs() {
    crate::hig_ratchet_tests::Baseline {
        oracle: "the standard-keys oracle (02 O2)",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: crate::hig_ratchet_tests::Measure::Listed,
    }
    .assert(&crate::hig_ratchet_tests::keys(today()), "");
}

/// The `base` keys are carried by the bar's Edit items only because
/// gpui-base binds them: check it does, on the platform this runs on
/// (Windows' run checks Windows' keys, Ctrl+Y for Redo among them).
#[test]
fn gpui_base_binds_the_keys_the_bar_relies_on() {
    let cx = gpui_kit::TestAppContext::single();
    let bound: Vec<(String, String)> = cx.update(|cx| {
        gpui_kit::init(cx);
        let km = cx.key_bindings();
        let km = km.borrow();
        km.bindings()
            .filter(|b| b.keystrokes().len() == 1)
            .map(|b| {
                let action = b.action().name().rsplit("::").next().unwrap_or_default();
                (
                    action.to_string(),
                    canonical(&b.keystrokes()[0].unparse(cx.platform_info().os)),
                )
            })
            .collect()
    });
    for (mac_key, action) in BASE {
        let key = match Platform::HERE {
            Platform::Mac => mac_key.to_string(),
            Platform::Windows if *action == "Redo" => "ctrl-y".to_string(),
            Platform::Windows => keymap::respell_for_windows(mac_key),
        };
        let key = canonical(&key);
        assert!(
            bound.iter().any(|(a, k)| a == action && *k == key),
            "gpui-base doesn't bind {key} to {action} here: the bar's Edit item shows no key"
        );
    }
}

#[test]
fn shifted_symbols_are_their_key_with_shift() {
    assert_eq!(canonical("cmd-+"), canonical("cmd-shift-="));
    assert_eq!(canonical("cmd-?"), "cmd-shift-/");
    assert_eq!(canonical("cmd-:"), "cmd-shift-;");
    assert_eq!(canonical("cmd-{"), "cmd-shift-[");
    assert_eq!(canonical("cmd-|"), "cmd-shift-\\");
    assert_eq!(canonical("alt-cmd-h"), canonical("cmd-alt-h"));
    assert_eq!(canonical("cmd--"), "cmd--");
    assert_eq!(canonical("ctrl-shift-Y"), "ctrl-shift-y");
    assert_ne!(canonical("cmd-["), canonical("cmd-{"));
}

fn row(key: &str, action: &str, menu: Option<&str>) -> Row {
    Row {
        key: canonical(key),
        action: action.into(),
        menu: menu.map(str::to_string),
    }
}

/// The real instances the oracle landed on, held verbatim so they stay
/// caught after the keys move: rows of Burrow 0.34.0's keymap
/// (`keymap.rs` at `dfbe18b8`) and a cut of its bar. ⌘G is Generate (TK),
/// not Find Next; Find… is ⌘L, so no item carries ⌘F; nothing carries ⌘M,
/// ⌘H or ⌃⌘F; ⌘B opens Saved outside the editor, which Windows spells
/// Ctrl+B; ⇧⌘C clips a page, not Colors; ⌘+ is Bigger; nothing is Cancel
/// on ⌘..
#[test]
fn the_keys_of_0_34_0_are_caught() {
    let rows = [
        row("cmd-l", "FocusSearch", Some("Post › Find…")),
        row("cmd-g", "AiGenerate", Some("Post › Generate (TK)")),
        row(
            "cmd-shift-g",
            "AiShorten",
            Some("Post › Shorten to Fit 1000"),
        ),
        row("cmd-b", "ShowShelf", Some("Post › Saved…")),
        row("cmd-shift-c", "ClipPage", Some("Post › Clip Page to Draft")),
        row("cmd-+", "FontBigger", None),
        row("cmd-w", "CloseAbout", None),
        row("cmd-q", "Quit", Some("Burrow › Quit Burrow")),
    ];
    let items: Vec<(String, String)> = [
        ("Edit › Undo", "Undo"),
        ("Edit › Copy", "Copy"),
        ("Post › Find…", "FocusSearch"),
    ]
    .map(|(p, a)| (p.to_string(), a.to_string()))
    .to_vec();
    let mac = violations(Platform::Mac, MAC, &rows, &items);
    for want in [
        "mac cmd-g: AiGenerate (Post › Generate (TK)) holds the key of Find Next",
        "mac cmd-shift-g: AiShorten (Post › Shorten to Fit 1000) holds the key of Find Previous",
        "mac cmd-b: ShowShelf (Post › Saved…) holds the key of Bold",
        "mac cmd-shift-c: ClipPage (Post › Clip Page to Draft) holds the key of Show Colors",
        "mac cmd-f: no menu item carries Find",
        "mac cmd-m: no menu item carries Minimize",
        "mac cmd-h: no menu item carries Hide Burrow",
        "mac ctrl-cmd-f: no menu item carries Enter Full Screen",
        "mac cmd-w: no menu item carries Close Window",
        "mac cmd-.: nothing binds it to Cancel",
    ] {
        assert!(
            mac.iter().any(|f| f == want),
            "{want} not caught in {mac:#?}"
        );
    }
    // Quit is on its item, Undo is gpui-base's and the bar has it, ⌘+ is
    // Bigger, and ⌘W closing About is the standard job: none is a violation.
    for clean in [
        "mac cmd-q:",
        "mac cmd-z:",
        "mac cmd-shift-=:",
        "mac cmd-w: CloseAbout",
    ] {
        assert!(
            !mac.iter().any(|f| f.starts_with(clean)),
            "{clean} in {mac:#?}"
        );
    }
    let rows = [row("ctrl-b", "ShowShelf", Some("Post › Saved…"))];
    let windows = violations(Platform::Windows, WINDOWS, &rows, &items);
    assert!(
        windows
            .iter()
            .any(|f| f == "windows ctrl-b: ShowShelf (Post › Saved…) holds the key of Bold"),
        "{windows:#?}"
    );
}

/// The law can pass: the standard command on its key, in its menu, is
/// clean, and an unbound standard key with no menu duty is too.
#[test]
fn a_standard_key_on_its_standard_item_passes() {
    let stds = [
        menu(std("cmd-g", "Find Next", &["Edit › Find › Find Next"])),
        std("cmd-t", "Show Fonts", &["Format › Show Fonts"]),
        base(std("cmd-z", "Undo", &["Edit › Undo"])),
        bound(doing(none("cmd-.", "Cancel"), &["Cancel"])),
    ];
    let rows = [
        row("cmd-g", "FindNext", Some("Edit › Find › Find Next")),
        row("cmd-.", "Cancel", None),
    ];
    let items = vec![("Edit › Undo".to_string(), "Undo".to_string())];
    assert_eq!(
        violations(Platform::Mac, &stds, &rows, &items),
        Vec::<String>::new()
    );
    // The same command outside Edit › Find isn't the standard item, and an
    // Undo item that isn't gpui-base's Undo shows no key.
    let rows = [
        row("cmd-g", "FindNext", Some("Post › Find › Find Next")),
        row("cmd-.", "Cancel", None),
    ];
    let items = vec![("Edit › Undo".to_string(), "UndoHopper".to_string())];
    assert_eq!(
        violations(Platform::Mac, &stds, &rows, &items),
        vec![
            "mac cmd-g: FindNext (Post › Find › Find Next) holds the key of Find Next",
            "mac cmd-g: no menu item carries Find Next",
            "mac cmd-z: no menu item carries Undo",
        ]
    );
}

/// The three commands moved off reserved keys (the HIG plan's Decisions,
/// 2026-12-13): ⇧⌘P was Page Setup's, ⌥⌘T Show/Hide Toolbar's, ⇧⌘C Show
/// Colors'. On a Mac the palette is ⌃⌘P, Publish Trail ⇧⌘T and Clip Page
/// ⌃⌘K (not ⇧⌘X, strikethrough's usual key elsewhere); Windows reserves
/// none of the old keys, so it keeps Ctrl+Shift+P, Ctrl+Alt+T and
/// Ctrl+Shift+C.
#[test]
fn palette_trail_and_clip_left_the_reserved_keys() {
    let key = |p: Platform, action: &str| -> Vec<String> {
        keymap::table_for(p)
            .into_iter()
            .filter(|k| k.action == action && !k.key.is_empty())
            .map(|k| canonical(k.key))
            .collect()
    };
    for (action, mac, windows) in [
        ("ShowPalette", "cmd-ctrl-p", "ctrl-shift-p"),
        ("PublishTrail", "cmd-shift-t", "alt-ctrl-t"),
        ("ClipPage", "cmd-ctrl-k", "ctrl-shift-c"),
    ] {
        assert_eq!(
            key(Platform::Mac, action),
            vec![mac.to_string()],
            "{action} on a Mac"
        );
        assert_eq!(
            key(Platform::Windows, action),
            vec![windows.to_string()],
            "{action} on Windows"
        );
    }
}
