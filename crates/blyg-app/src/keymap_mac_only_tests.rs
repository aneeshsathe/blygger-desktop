//! The keymap tests Windows doesn't compile (`keymap::mac_only`), in one
//! place: it binds other keys and spells them another way, so these read the
//! macOS table and the macOS glyphs.
//!
//! Windows can't run them, so `scripts/check.sh wording` is the only run that
//! ever reads their text in Windows' spelling, and it names this module on its
//! command line (`crates/blyg-core/tests/it/wording_scan.rs` fails when a test
//! Windows never runs isn't named there). A new macOS-only keymap test belongs
//! here rather than in `keymap::tests`, so the pass keeps covering it with no
//! command to edit.

use super::*;

#[test]
fn planned_keys_are_reserved() {
    assert!(table().iter().any(|k| k.key == "cmd-l"));
    // ⌘Y graduated from planned to the version browser.
    assert!(
        table()
            .iter()
            .any(|k| k.key == "cmd-y" && k.action == "ShowVersions")
    );
    // ⌘. was pressed by a tester expecting something: it's Cancel, what
    // esc does, in the window and in its fields (the HIG plan's Decisions).
    let cancel: Vec<_> = table().into_iter().filter(|k| k.key == "cmd-.").collect();
    assert!(!cancel.is_empty() && cancel.iter().all(|k| k.action == "Cancel"));
    assert!(cancel.iter().any(|k| k.scope == Scope::MainInput));
}

#[test]
fn glyphs_and_listing() {
    // The macOS spelling (in Windows' wording `glyphs` gives the Windows
    // label: `a_menus_key_column_follows_the_spelling`).
    crate::platform_text::spelled_as(crate::platform_text::Platform::Mac, mac_glyphs_and_listing);
}

fn mac_glyphs_and_listing() {
    assert_eq!(glyphs("cmd-shift-,"), "⇧⌘,");
    assert_eq!(glyphs("cmd-enter"), "⌘⏎");
    assert_eq!(glyphs("ctrl-alt-cmd-o"), "⌃⌥⌘O");
    assert_eq!(glyphs("cmd--"), "⌘-");
    assert_eq!(glyphs("cmd-shift-backspace"), "⇧⌘⌫");
    let l = list();
    assert!(l.contains("⌘⏎") && l.contains("Publish"), "{l}");
    assert_eq!(
        normalize("ctrl+alt+B"),
        (vec!["alt", "ctrl"], "b".to_string())
    );
    assert_eq!(normalize("cmd--"), (vec!["cmd"], "-".to_string()));
}

/// The native menu shows the first binding of an action whose context
/// isn't its default one (gpui-pre-macos `create_menu_item`), and turns
/// its key into a key equivalent verbatim: "enter" became the letter e
/// (⌘E on Publish). The first Publish binding must be the ⌘↩ shim.
#[test]
fn the_publish_menu_shows_cmd_return() {
    let cx = gpui_kit::TestAppContext::single();
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx);
        let km = cx.key_bindings();
        let km = km.borrow();
        let first = km.bindings_for_action(&Publish).next().expect("bound");
        let ks = first.keystrokes();
        assert_eq!(ks.len(), 1);
        assert_eq!(ks[0].key(), "↩");
        assert!(ks[0].modifiers().platform);
        // And no binding of any action puts a multi-letter key first
        // where the menu would read only its first letter.
        for k in table()
            .iter()
            .filter(|k| k.menu.is_some() && !k.key.is_empty())
        {
            let key = k.menu_key.unwrap_or(k.key);
            let last = normalize(key).1;
            assert!(
                last.chars().count() == 1
                    || k.menu_key.is_some()
                    || NATIVE_MENU_KEYS.contains(&last.as_str()),
                "{} ({}) would show as ⌘{} in the menu; give it a menu_key",
                k.key,
                k.action,
                last.chars().next().unwrap_or(' ').to_uppercase()
            );
        }
    });
}
