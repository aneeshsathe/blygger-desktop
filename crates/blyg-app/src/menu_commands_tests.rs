//! The menu bar's commands, typed (the HIG plan's `02:T4`–`T8`): the find
//! bar over the post (Edit › Find), ⌘. Cancel, Paste and Match Style, the
//! Help menu's pages, and the toggles' state reaching the bar.

use super::*;

use crate::menu_bar;

/// The editor holds `text`, the caret at its end.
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

fn selected(view: &Entity<MainView>, cx: &mut VisualTestContext) -> std::ops::Range<usize> {
    view.read_with(cx, |v, cx| v.editor.read(cx).selected_range())
}

fn find_open(view: &Entity<MainView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |v, _| v.find.is_open())
}

fn editor_has_keys(view: &Entity<MainView>, cx: &mut VisualTestContext) -> bool {
    view.update_in(cx, |v, window, cx| {
        v.editor.read(cx).focus_handle(cx).is_focused(window)
    })
}

const TEXT: &str = "alpha beta alpha gamma alpha";

/// ⌘F opens the bar; what's typed there is marked in the post; ⏎ and ⌘G
/// go forward, ⇧⌘G back, each match selected; esc closes it, the marks
/// go, and the keyboard is back in the post.
#[gpui_kit::test]
fn the_find_bar_marks_steps_through_and_closes(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, TEXT);
    keys(cx, "cmd-f");
    assert!(find_open(&view, cx), "⌘F opens the find bar");
    assert!(!editor_has_keys(&view, cx), "the bar's field has the keys");
    cx.simulate_input("alpha");
    cx.run_until_parked();
    let (active, found) = view.read_with(cx, |v, cx| {
        let s = v.editor.read(cx).search_session();
        (s.is_active(), s.matcher.len())
    });
    assert!(active, "the matches are marked");
    assert_eq!(found, 3);
    let mut seen = Vec::new();
    keys(cx, "enter");
    seen.push(selected(&view, cx));
    keys(cx, "cmd-g");
    seen.push(selected(&view, cx));
    keys(cx, "cmd-g");
    seen.push(selected(&view, cx));
    for r in &seen {
        assert_eq!(&TEXT[r.clone()], "alpha", "{seen:?}");
    }
    seen.sort_by_key(|r| r.start);
    seen.dedup();
    assert_eq!(seen.len(), 3, "⏎ and ⌘G visit every match: {seen:?}");
    let at = selected(&view, cx);
    keys(cx, "cmd-shift-g");
    let back = selected(&view, cx);
    assert_ne!(back, at, "⇧⌘G goes back");
    assert_eq!(&TEXT[back.clone()], "alpha");
    keys(cx, "escape");
    assert!(!find_open(&view, cx), "esc closes the bar");
    assert!(editor_has_keys(&view, cx), "and the post has the keys");
    assert_eq!(selected(&view, cx), back, "with the match selected");
    let active = view.read_with(cx, |v, cx| v.editor.read(cx).search_session().is_active());
    assert!(!active, "the marks are gone");
}

/// ⌘F finds the selection; ⌘E takes it for the next Find without
/// opening the bar.
#[gpui_kit::test]
fn find_starts_from_the_selection(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, TEXT);
    view.update_in(cx, |v, _, cx| {
        v.editor.update(cx, |s, cx| s.set_selected_range(6..10, cx))
    });
    keys(cx, "cmd-e");
    assert!(!find_open(&view, cx), "⌘E doesn't open the bar");
    keys(cx, "cmd-f");
    let field = view.read_with(cx, |v, cx| {
        v.find.field_text(cx).expect("the bar has its field")
    });
    assert_eq!(field, "beta");
    keys(cx, "escape");
    view.update_in(cx, |v, _, cx| {
        v.editor
            .update(cx, |s, cx| s.set_selected_range(23..28, cx))
    });
    keys(cx, "cmd-f");
    let field = view.read_with(cx, |v, cx| v.find.field_text(cx));
    assert_eq!(field.as_deref(), Some("alpha"));
}

/// ⌘. is esc: it closes a sheet as esc does. The Mac's alone: Windows binds
/// nothing to Ctrl+. (the keymap's `only` row).
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn cmd_period_cancels_a_sheet(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open(&view, cx, DRAFT);
    view.update_in(cx, |v, window, cx| {
        v.editor.update(cx, |s, cx| s.focus(window, cx))
    });
    keys(cx, "cmd-enter");
    assert!(
        view.read_with(cx, |v, _| v.sheet.is_open()),
        "the publish sheet"
    );
    keys(cx, "cmd-.");
    assert!(
        view.read_with(cx, |v, _| !v.sheet.is_open()),
        "⌘. cancels it"
    );
    assert_eq!(
        fake.item(&LocalId(DRAFT.into())).unwrap().status,
        blyg_core::Status::Draft
    );
}

/// Paste and Match Style puts the clipboard's text in as it is: an
/// address pasted plainly stays an address, not a link made of it.
#[gpui_kit::test]
fn paste_and_match_style_pastes_the_text_alone(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, "see ");
    let url = "https://blyg.example.com/posts/one";
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(url.to_string()));
    keys(cx, "alt-shift-cmd-v");
    assert_eq!(editor_text(&view, cx), format!("see {url}"));
}

/// Help's items open the documentation site's pages (the Pages site the
/// release notes are on), and a new issue on GitHub.
#[gpui_kit::test]
fn the_help_menu_opens_the_documentation(cx: &mut TestAppContext) {
    let (_, _, cx) = setup(cx);
    cx.update(|_, cx| menu_bar::init(cx));
    for (action, page) in [
        (
            Box::new(menu_bar::ShowHelp) as Box<dyn gpui_kit::Action>,
            menu_bar::docs_url(""),
        ),
        (
            Box::new(menu_bar::ShowKeyboardShortcuts),
            menu_bar::docs_url("keys.html"),
        ),
        (
            Box::new(menu_bar::ShowReleaseNotes),
            crate::update::RELEASE_NOTES_URL.to_string(),
        ),
        (
            Box::new(menu_bar::ReportIssue),
            format!("{}/issues/new", crate::about::info::repo_url()),
        ),
    ] {
        cx.update(|window, cx| window.dispatch_action(action.boxed_clone(), cx));
        cx.run_until_parked();
        assert_eq!(
            cx.opened_url().as_deref(),
            Some(page.as_str()),
            "{}",
            action.name()
        );
    }
    keys(cx, "cmd-?");
    assert_eq!(cx.opened_url(), Some(menu_bar::docs_url("")), "⌘? is Help");
}

/// What the window shows reaches the bar: a toggle's item changes when
/// the window draws its new state, and the bar is built again.
#[gpui_kit::test]
fn a_toggles_state_reaches_the_menu_bar(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    open(&view, cx, DRAFT);
    crate::test_wait::settle_drawn(cx);
    let toggles = |cx: &mut VisualTestContext| cx.update(|_, cx| menu_bar::toggles(cx));
    let before = toggles(cx);
    let builds = cx.update(|_, cx| menu_bar::builds(cx));
    keys(cx, "ctrl-cmd-e");
    crate::test_wait::settle_drawn(cx);
    let after = toggles(cx);
    assert_ne!(
        before.preview, after.preview,
        "View › Preview follows the window"
    );
    assert_eq!(
        after.preview,
        view.read_with(cx, |v, _| v.studio.view.preview_visible())
    );
    assert!(
        cx.update(|_, cx| menu_bar::builds(cx)) > builds,
        "the bar was built again"
    );
    keys(cx, "ctrl-cmd-t");
    crate::test_wait::settle_drawn(cx);
    assert_ne!(
        toggles(cx).thread,
        after.thread,
        "Post › Thread follows the post"
    );
}
