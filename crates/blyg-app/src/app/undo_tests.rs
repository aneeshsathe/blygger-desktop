//! HIG plan `02:T11`, app-level undo (HIG *undo-and-redo*; *alerts* ›
//! "Avoid displaying alerts for common, undoable actions"): the commands
//! that change what you read or keep go on one stack, Edit › Undo (⌘Z,
//! Ctrl+Z) takes the last one back and Edit › Redo (⇧⌘Z, Ctrl+Shift+Z) does
//! it again, the menu names it ("Undo Mark All Read"), and the editor's own
//! text undo still wins while the editor has the keys.
//!
//! The law each test holds (O5 (a)): do the command, undo, redo; the store
//! the backend shows is the before state after the undo and the after state
//! after the redo. Mark All Read no longer asks first: it is undoable now.
//! Every test drives the keys the app answers, on the zero-latency fake.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, RemoteId, SubId};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use crate::app::MainView;
use crate::app::reading::sources_vm::{self, Source};
use crate::app::reading::stream_vm::ReadMode;
use crate::app::reading::{View, vm::Key};
use crate::app::undo::Marked;
use crate::fake::reading_seed::*;
use crate::fake::{FakeBackend, Timing};
use crate::keymap::keys;
use crate::prefs::Prefs;
use crate::test_wait::settle_drawn as settle;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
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
    let f2 = fake.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(
            backend,
            Some(f2),
            prefs,
            std::time::Instant::now(),
            window,
            cx,
        )
    });
    cx.run_until_parked();
    view.update_in(cx, |v, window, cx| {
        if v.reading.view != View::Reading {
            v.show_view(View::Reading, window, cx);
        }
        v.set_read_mode(ReadMode::Reader, window, cx);
        window.focus(&v.reading.focus, cx);
    });
    settle(cx);
    (view, fake, cx)
}

fn to_read_in(view: &Entity<MainView>, sub: &str, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |v, _| {
        v.reading
            .rows
            .iter()
            .filter(|r| r.subscription_id == sub && sources_vm::needs_reading(r))
            .count()
    })
}

fn open(view: &Entity<MainView>, key: (&str, &str), cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| {
        v.open_reading((SubId::from(key.0), RemoteId::from(key.1)), window, cx);
        window.focus(&v.reading.focus, cx);
    });
    settle(cx);
}

fn key(sub: &str, id: &str) -> Key {
    (SubId::from(sub), RemoteId::from(id))
}

fn undo(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(&keys("cmd-z"));
    settle(cx);
}

fn redo(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(crate::platform_text::redo_keys());
    settle(cx);
}

/// What Edit › Undo and Edit › Redo name now (`None`: nothing to name).
fn names(cx: &mut VisualTestContext) -> (Option<String>, Option<String>) {
    cx.update(|_, cx| crate::app::undo::names(cx))
}

#[gpui_kit::test]
fn mark_all_read_marks_at_once_and_undo_brings_the_posts_back(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    view.update(cx, |v, cx| {
        v.select_source(Source::Sub("sub-rue".into()), cx)
    });
    settle(cx);
    let n = to_read_in(&view, "sub-rue", cx);
    assert!(n > 0, "Rue has posts to read");
    let unread = fake.unread_count();
    cx.simulate_keystrokes("shift-r");
    settle(cx);
    assert!(
        view.read_with(cx, |v, _| v.reading.sheet.is_none()),
        "it doesn't ask first: it can be undone"
    );
    assert_eq!(to_read_in(&view, "sub-rue", cx), 0, "marked at once");
    assert_eq!(names(cx), (Some("Mark All Read".into()), None));

    undo(cx);
    assert_eq!(to_read_in(&view, "sub-rue", cx), n, "undo: unread again");
    assert_eq!(fake.unread_count(), unread);
    assert_eq!(names(cx), (None, Some("Mark All Read".into())));
    // It shows what it restored: the first of them chosen and marked.
    let (sel, marked) = view.read_with(cx, |v, _| (v.reading.sel.clone(), v.undo_marked()));
    let Some(Marked::Rows(rows)) = marked else {
        panic!("the restored rows are marked: {marked:?}");
    };
    assert_eq!(rows.len(), n);
    assert_eq!(sel.as_ref(), rows.first(), "the list goes to them");

    redo(cx);
    assert_eq!(to_read_in(&view, "sub-rue", cx), 0, "redo: read again");
    assert_eq!(names(cx), (Some("Mark All Read".into()), None));
}

#[gpui_kit::test]
fn a_read_mark_undoes(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let unread = fake.unread_count();
    cx.simulate_keystrokes("j r");
    settle(cx);
    assert_eq!(fake.unread_count(), unread - 1);
    assert_eq!(names(cx).0.as_deref(), Some("Mark Read"));
    undo(cx);
    assert_eq!(fake.unread_count(), unread);
    redo(cx);
    assert_eq!(fake.unread_count(), unread - 1);
    let _ = view;
}

#[gpui_kit::test]
fn saving_a_post_undoes(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx);
    open(&view, ("sub-omar", OMAR_YEAR), cx);
    let saved = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            v.reading.shelved.contains(&key("sub-omar", OMAR_YEAR))
        })
    };
    assert!(!saved(&view, cx));
    cx.simulate_keystrokes(&keys("alt-cmd-b"));
    settle(cx);
    assert!(saved(&view, cx), "saved");
    assert_eq!(names(cx).0.as_deref(), Some("Save to Saved"));
    undo(cx);
    assert!(!saved(&view, cx), "undo: off Saved");
    redo(cx);
    assert!(saved(&view, cx), "redo: on Saved again");
    // Taking it off is undone the same way.
    cx.simulate_keystrokes(&keys("alt-cmd-b"));
    settle(cx);
    assert!(!saved(&view, cx));
    assert_eq!(names(cx).0.as_deref(), Some("Remove from Saved"));
    undo(cx);
    assert!(saved(&view, cx));
}

#[gpui_kit::test]
fn putting_a_post_in_a_hopper_undoes(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open(&view, ("sub-omar", OMAR_YEAR), cx);
    let members = |fake: &FakeBackend| {
        fake.hopper_members()
            .get(&key("sub-omar", OMAR_YEAR))
            .cloned()
            .unwrap_or_default()
    };
    view.update(cx, |v, cx| {
        v.toggle_hopper(&[key("sub-omar", OMAR_YEAR)], HOPPER_GARDENS, cx)
    });
    settle(cx);
    assert_eq!(members(&fake), [HOPPER_GARDENS]);
    assert_eq!(names(cx).0.as_deref(), Some("Add to Hopper"));
    undo(cx);
    assert!(members(&fake).is_empty(), "undo: out of the hopper");
    redo(cx);
    assert_eq!(members(&fake), [HOPPER_GARDENS], "redo: in again");
}

#[gpui_kit::test]
fn the_tray_adds_and_drops_undo(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx);
    open(&view, ("sub-ada", ADA_TIDES), cx);
    let tray = |view: &Entity<MainView>, cx: &mut VisualTestContext| -> Vec<String> {
        view.read_with(cx, |v, _| {
            v.tray.items.iter().map(|e| e.id.clone()).collect()
        })
    };
    cx.simulate_keystrokes("q");
    settle(cx);
    assert_eq!(tray(&view, cx), [ADA_TIDES]);
    assert_eq!(names(cx).0.as_deref(), Some("Add to Tray"));
    undo(cx);
    assert!(tray(&view, cx).is_empty(), "undo: off the tray");
    redo(cx);
    assert_eq!(tray(&view, cx), [ADA_TIDES], "redo: on it again");
    // Dropping it from the tray (its ×, or ⌫) undoes too.
    view.update(cx, |v, cx| v.drop_from_tray(ADA_TIDES, cx));
    settle(cx);
    assert!(tray(&view, cx).is_empty());
    assert_eq!(names(cx).0.as_deref(), Some("Remove from Tray"));
    undo(cx);
    assert_eq!(tray(&view, cx), [ADA_TIDES]);
}

#[gpui_kit::test]
fn the_edit_menu_names_the_command(cx: &mut TestAppContext) {
    use crate::menu_bar::{MenuState, bar};
    use crate::platform_text::Platform;
    let _ = cx;
    let names_in = |state: &MenuState| -> Vec<String> {
        let menus = bar(Platform::Mac, state);
        let edit = menus
            .iter()
            .find(|m| m.name == "Edit")
            .expect("an Edit menu");
        edit.items
            .iter()
            .filter_map(|i| match i {
                gpui_kit::MenuItem::Action { name, .. } => Some(name.to_string()),
                _ => None,
            })
            .collect()
    };
    let plain = names_in(&MenuState::default());
    assert_eq!(&plain[..2], ["Undo", "Redo"]);
    let named = names_in(&MenuState {
        undo: Some("Mark All Read".into()),
        redo: Some("Save to Saved".into()),
        ..Default::default()
    });
    assert_eq!(&named[..2], ["Undo Mark All Read", "Redo Save to Saved"]);
}

#[gpui_kit::test]
fn the_editor_keeps_its_own_undo(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx);
    // A post open in the editor, which has the keys.
    cx.simulate_keystrokes(&keys("cmd-l"));
    settle(cx);
    let id = view.read_with(cx, |v, _| {
        v.list.results().first().map(|i| i.local_id.clone())
    });
    let id = id.expect("a post");
    view.update_in(cx, |v, window, cx| v.open(&id, window, cx));
    settle(cx);
    let text = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| v.editor.read(cx).value().to_string())
    };
    let before = text(&view, cx);
    cx.simulate_keystrokes(&keys("alt-cmd-b"));
    settle(cx);
    let saved = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.list.is_on_shelf(&id))
    };
    assert!(saved(&view, cx), "saved, while the editor has the keys");
    cx.simulate_input("zz");
    settle(cx);
    assert_ne!(text(&view, cx), before);
    assert_eq!(
        names(cx).0,
        None,
        "while the editor has the keys, Edit › Undo is the text's"
    );
    undo(cx);
    assert_eq!(text(&view, cx), before, "⌘Z undid the typing");
    assert!(saved(&view, cx), "and left Saved alone");
}

/// The toast showing now: its text and its second line.
fn toast(view: &Entity<MainView>, cx: &mut VisualTestContext) -> (String, String) {
    view.read_with(cx, |v, _| {
        let t = v.toast.as_ref().expect("a toast");
        (
            t.text.to_string(),
            t.sub.as_ref().map(|s| s.to_string()).unwrap_or_default(),
        )
    })
}

/// After ⌘Z the toast doesn't still offer ⌘Z: it says the command was
/// undone, and how to do it again; a redo says so the other way round.
#[gpui_kit::test]
fn after_an_undo_the_toast_says_undone(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx);
    view.update(cx, |v, cx| {
        v.select_source(Source::Sub("sub-rue".into()), cx)
    });
    settle(cx);
    cx.simulate_keystrokes("shift-r");
    settle(cx);
    let undo_hint = crate::keymap::hint("⌘Z undoes it").to_string();
    assert!(
        toast(&view, cx).1.contains(&undo_hint),
        "{:?}",
        toast(&view, cx)
    );

    undo(cx);
    let (text, sub) = toast(&view, cx);
    assert_eq!(text, "Undone: Mark All Read");
    assert!(!sub.contains(&undo_hint), "{sub}");
    assert!(sub.contains("does it again"), "{sub}");

    redo(cx);
    let (text, sub) = toast(&view, cx);
    assert_eq!(text, "Redone: Mark All Read");
    assert!(sub.contains(&undo_hint), "{sub}");
}

/// The redo key the toast names is the one each platform binds.
#[test]
fn the_undone_toast_names_each_platforms_redo_key() {
    use crate::platform_text::{Platform, spelled_as};
    spelled_as(Platform::Mac, || {
        assert_eq!(crate::app::undo::UNDONE_SUB.get(), "⇧⌘Z does it again");
    });
    spelled_as(Platform::Windows, || {
        assert_eq!(crate::app::undo::UNDONE_SUB.get(), "Ctrl+Y does it again");
    });
}
