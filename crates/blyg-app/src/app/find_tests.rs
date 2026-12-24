//! Find and Replace in the post's find bar (user testing before 0.36):
//! Replace and Replace All, each one undo step; ⇥ round the bar's fields
//! and then its buttons, esc closing it from any of them; ⌘F keeping the
//! text typed over a selection Find itself left; ⌘G with the bar closed
//! saying when nothing is past the selection; and ⌘G in a TK, with nothing
//! to find, saying once that Generate moved to ⌃⌘G.

use super::*;

use crate::app::find::{Button, FindAndReplace, GENERATE_MOVED, Stop};
use crate::platform_text::{Platform, spelled_as};

const TEXT: &str = "alpha beta alpha gamma alpha";

/// The editor holds `text`, the caret at its end, the keys in it.
fn write(view: &Entity<MainView>, cx: &mut VisualTestContext, text: &str) {
    open(view, cx, DRAFT);
    view.update_in(cx, |v, window, cx| {
        v.editor.update(cx, |s, cx| {
            s.focus(window, cx);
            s.set_value(text.to_string(), window, cx);
            let end = s.text().len();
            s.set_selected_range(end..end, cx);
        });
    });
    cx.run_until_parked();
}

fn select(view: &Entity<MainView>, cx: &mut VisualTestContext, r: std::ops::Range<usize>) {
    view.update_in(cx, |v, _, cx| {
        v.editor.update(cx, |s, cx| s.set_selected_range(r, cx))
    });
    cx.run_until_parked();
}

fn selected(view: &Entity<MainView>, cx: &mut VisualTestContext) -> std::ops::Range<usize> {
    view.read_with(cx, |v, cx| v.editor.read(cx).selected_range())
}

fn stop(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Option<Stop> {
    view.update_in(cx, |v, window, cx| v.find.stop_focused(window, cx))
}

fn toast(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| v.toast.as_ref().map(|t| t.text.to_string()))
}

/// Edit › Find › Find and Replace…, as the menu sends it.
fn find_and_replace(cx: &mut VisualTestContext) {
    cx.dispatch_action(FindAndReplace);
    cx.run_until_parked();
}

/// ⌘Z with the keys in the post.
fn undo_in_the_post(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| {
        v.editor.update(cx, |s, cx| s.focus(window, cx))
    });
    keys(cx, "cmd-z");
}

/// Find and Replace opens the bar with a replace field; ⏎ there puts the
/// replacement over the next match and selects the one after it, and
/// each replacement is one undo step.
#[gpui_kit::test]
fn replace_puts_the_text_over_a_match_and_finds_the_next(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, TEXT);
    find_and_replace(cx);
    assert_eq!(
        stop(&view, cx),
        Some(Stop::Field),
        "the find field has the keys"
    );
    cx.simulate_input("alpha");
    keys(cx, "tab");
    assert_eq!(
        stop(&view, cx),
        Some(Stop::ReplaceField),
        "⇥: the replace field"
    );
    cx.simulate_input("omega");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, cx| v.find.replace_text(cx))
            .as_deref(),
        Some("omega")
    );
    keys(cx, "enter");
    assert_eq!(editor_text(&view, cx), "omega beta alpha gamma alpha");
    assert_eq!(selected(&view, cx), 11..16, "the next match is selected");
    keys(cx, "enter");
    assert_eq!(editor_text(&view, cx), "omega beta omega gamma alpha");
    assert_eq!(selected(&view, cx), 23..28);
    undo_in_the_post(&view, cx);
    assert_eq!(
        editor_text(&view, cx),
        "omega beta alpha gamma alpha",
        "one ⌘Z takes back one replacement"
    );
    undo_in_the_post(&view, cx);
    assert_eq!(editor_text(&view, cx), TEXT);
}

/// Replace All puts the replacement over every match, and one ⌘Z takes
/// all of them back.
#[gpui_kit::test]
fn replace_all_is_one_undo_step(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, TEXT);
    find_and_replace(cx);
    cx.simulate_input("alpha");
    keys(cx, "tab");
    cx.simulate_input("x");
    // The fields, then Previous, Next, Replace and Replace All.
    for _ in 0..4 {
        keys(cx, "tab");
    }
    assert_eq!(stop(&view, cx), Some(Stop::Button(Button::ReplaceAll)));
    keys(cx, "space");
    assert_eq!(editor_text(&view, cx), "x beta x gamma x");
    assert_eq!(toast(&view, cx).as_deref(), Some("Replaced 3 matches"));
    undo_in_the_post(&view, cx);
    assert_eq!(editor_text(&view, cx), TEXT, "one ⌘Z undoes Replace All");
}

/// ⇥ goes round the bar: its field (and the replace field), then its
/// buttons, back to the field; ⇧⇥ the other way. Esc on a button closes the
/// bar, the keys back in the post.
#[gpui_kit::test]
fn tab_goes_round_the_fields_then_the_buttons(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, TEXT);
    keys(cx, "cmd-f");
    let mut seen = vec![stop(&view, cx)];
    for _ in 0..4 {
        keys(cx, "tab");
        seen.push(stop(&view, cx));
    }
    let b = |b| Some(Stop::Button(b));
    assert_eq!(
        seen,
        [
            Some(Stop::Field),
            b(Button::Previous),
            b(Button::Next),
            b(Button::Done),
            Some(Stop::Field)
        ],
        "Find alone"
    );
    keys(cx, "escape");
    find_and_replace(cx);
    let mut seen = vec![stop(&view, cx)];
    for _ in 0..7 {
        keys(cx, "tab");
        seen.push(stop(&view, cx));
    }
    assert_eq!(
        seen,
        [
            Some(Stop::Field),
            Some(Stop::ReplaceField),
            b(Button::Previous),
            b(Button::Next),
            b(Button::Replace),
            b(Button::ReplaceAll),
            b(Button::Done),
            Some(Stop::Field)
        ],
        "Find and Replace"
    );
    keys(cx, "shift-tab");
    assert_eq!(stop(&view, cx), b(Button::Done), "⇧⇥ goes back");
    keys(cx, "escape");
    assert!(
        !view.read_with(cx, |v, _| v.find.is_open()),
        "esc closes it"
    );
    assert!(
        view.update_in(cx, |v, window, cx| v
            .editor
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)),
        "the post has the keys"
    );
}

/// ⌘F takes the selection only when it was made after Find last left
/// one: the text typed in the bar isn't lost to a selection that was
/// there before.
#[gpui_kit::test]
fn find_keeps_the_typed_text_over_a_stale_selection(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, TEXT);
    select(&view, cx, 6..10);
    keys(cx, "cmd-f");
    let field = |cx: &mut VisualTestContext| view.read_with(cx, |v, cx| v.find.field_text(cx));
    assert_eq!(field(cx).as_deref(), Some("beta"), "a fresh selection");
    cx.simulate_input("gamma");
    cx.run_until_parked();
    keys(cx, "escape");
    assert_eq!(
        selected(&view, cx),
        6..10,
        "the old selection is still there"
    );
    keys(cx, "cmd-f");
    assert_eq!(field(cx).as_deref(), Some("gamma"), "the typed text stays");
    keys(cx, "escape");
    select(&view, cx, 23..28);
    keys(cx, "cmd-f");
    assert_eq!(
        field(cx).as_deref(),
        Some("alpha"),
        "a new selection is taken"
    );
}

/// With the bar closed, ⌘G past the last match says it went back to the
/// first, and ⌘G for a text the post doesn't have says there's none.
#[gpui_kit::test]
fn find_next_with_the_bar_closed_says_when_nothing_is_past(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, "alpha beta alpha");
    keys(cx, "cmd-f");
    cx.simulate_input("alpha");
    cx.run_until_parked();
    keys(cx, "escape");
    view.update_in(cx, |v, _, _| v.toast = None);
    keys(cx, "cmd-g");
    assert_eq!(selected(&view, cx), 0..5);
    assert_eq!(
        toast(&view, cx).as_deref(),
        Some("No more matches: back to the first")
    );
    view.update_in(cx, |v, _, _| v.toast = None);
    keys(cx, "cmd-g");
    assert_eq!(selected(&view, cx), 11..16);
    assert_eq!(
        toast(&view, cx),
        None,
        "a match past the selection is quiet"
    );
    keys(cx, "cmd-f");
    cx.simulate_input("zzz");
    cx.run_until_parked();
    keys(cx, "escape");
    keys(cx, "cmd-g");
    assert_eq!(
        toast(&view, cx).as_deref(),
        Some("No more matches for “zzz”")
    );
}

/// ⌘G was Generate before it was Find Next: in a TK, with nothing to find,
/// it says so once a session, in this platform's keys.
#[gpui_kit::test]
fn find_next_in_a_tk_says_once_that_generate_moved(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, "Weather again. [TK]say why[/TK]");
    select(&view, cx, 20..20);
    keys(cx, "cmd-g");
    assert_eq!(toast(&view, cx).as_deref(), Some(GENERATE_MOVED.get()));
    view.update_in(cx, |v, _, _| v.toast = None);
    keys(cx, "cmd-g");
    assert_eq!(toast(&view, cx), None, "once a session");
    assert_eq!(
        spelled_as(Platform::Mac, || GENERATE_MOVED.get()),
        "Generate is now ⌃⌘G (⌘G is Find Next)"
    );
    assert_eq!(
        spelled_as(Platform::Windows, || GENERATE_MOVED.get()),
        "Generate is now Ctrl+G (F3 is Find Next)"
    );
}

/// Outside a TK, ⌘G with nothing to find says nothing.
#[gpui_kit::test]
fn find_next_outside_a_tk_with_nothing_to_find_is_quiet(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, "Weather again. [TK]say why[/TK]");
    select(&view, cx, 3..3);
    keys(cx, "cmd-g");
    assert_eq!(toast(&view, cx), None);
}

/// Find and Replace is Edit › Find's item on both platforms: Ctrl+H on
/// Windows, no key on a Mac (⌥⌘F is the search field's there).
#[test]
fn find_and_replace_has_ctrl_h_on_windows_and_no_key_on_a_mac() {
    let rows = |p| {
        crate::keymap::table_for(p)
            .into_iter()
            .filter(|k| k.action == "FindAndReplace")
            .map(|k| (k.key.to_string(), k.menu.map(str::to_string)))
            .collect::<Vec<_>>()
    };
    let item = Some("Edit › Find › Find and Replace…".to_string());
    assert_eq!(rows(Platform::Mac), [(String::new(), item.clone())]);
    let windows = rows(Platform::Windows);
    assert!(!windows.is_empty());
    assert!(
        windows
            .iter()
            .all(|r| *r == ("ctrl-h".to_string(), item.clone())),
        "{windows:?}"
    );
}
