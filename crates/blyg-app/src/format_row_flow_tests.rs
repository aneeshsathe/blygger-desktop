//! --- format row --- The *Aa* row (studio 0.78), Discard where the writer
//! looks, and the TK position warning, typed in-process: real keystrokes
//! and real actions through GPUI's dispatch, on a zero-latency fake.

use super::*;

use crate::app::format::row::{
    FormatBlockquote, FormatHighlight, FormatLink, FormatStrike, FormatSubscript,
    FormatSuperscript, ImageFull, ImageMedium, ImageSmall, InsertCodeBlock, InsertTable, TaskList,
    ToggleFormatRow,
};

fn type_over(cx: &mut VisualTestContext, text: &str) {
    keys(cx, "cmd-a");
    cx.simulate_input(text);
    cx.run_until_parked();
}

fn selection(view: &Entity<MainView>, cx: &mut VisualTestContext) -> std::ops::Range<usize> {
    view.read_with(cx, |v, cx| v.editor.read(cx).selected_range())
}

fn select_last(cx: &mut VisualTestContext, chars: usize) {
    for _ in 0..chars {
        keys(cx, "shift-left");
    }
}

fn act(cx: &mut VisualTestContext, a: impl gpui_kit::Action) {
    cx.dispatch_action(a);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_aa_row_opens_from_the_menu_and_its_buttons_edit_the_post(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    open(&view, cx, DRAFT);
    let open_now = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.format_row_open())
    };
    assert!(!open_now(&view, cx), "closed until asked for");
    act(cx, ToggleFormatRow);
    assert!(open_now(&view, cx));
    crate::test_wait::settle_drawn(cx);
    let labels = view.read_with(cx, |v, _| v.format_row_labels());
    for want in [
        "strikethrough",
        "superscript",
        "subscript",
        "highlight",
        "task list",
        "table",
        "blockquote",
        "code block",
        "image size: small",
        "image size: medium",
        "image size: full",
    ] {
        assert!(labels.iter().any(|l| l == want), "{want}: {labels:?}");
    }

    // Select the "2" alone: caret after "H", then ⇧→.
    type_over(cx, "H2O");
    keys(cx, "left");
    keys(cx, "left");
    keys(cx, "shift-right");
    act(cx, FormatSubscript);
    assert_eq!(editor_text(&view, cx), "H~2~O");
    act(cx, FormatSubscript);
    assert_eq!(editor_text(&view, cx), "H2O", "again: plain");

    type_over(cx, "x2");
    select_last(cx, 1);
    act(cx, FormatSuperscript);
    assert_eq!(editor_text(&view, cx), "x^2^");

    type_over(cx, "old news");
    select_last(cx, 4);
    act(cx, FormatStrike);
    assert_eq!(editor_text(&view, cx), "old ~~news~~");

    type_over(cx, "mind this");
    select_last(cx, 4);
    act(cx, FormatHighlight);
    assert_eq!(editor_text(&view, cx), "mind ==this==");

    type_over(cx, "see here");
    select_last(cx, 4);
    act(cx, FormatLink);
    assert_eq!(editor_text(&view, cx), "see [here]()");

    type_over(cx, "buy milk");
    act(cx, TaskList);
    assert_eq!(editor_text(&view, cx), "- [ ] buy milk");
    act(cx, TaskList);
    assert_eq!(editor_text(&view, cx), "- [x] buy milk");
    act(cx, TaskList);
    assert_eq!(editor_text(&view, cx), "- buy milk");

    type_over(cx, "Name\tAge\nAda\t36");
    keys(cx, "cmd-a");
    act(cx, InsertTable);
    assert_eq!(
        editor_text(&view, cx),
        "| Name | Age |\n| --- | --- |\n| Ada | 36 |"
    );

    type_over(cx, "![a](x.png)");
    keys(cx, "left");
    act(cx, ImageSmall);
    assert_eq!(editor_text(&view, cx), "![a](x.png){width=33%}");
    act(cx, ImageMedium);
    assert_eq!(editor_text(&view, cx), "![a](x.png){width=66%}");
    act(cx, ImageFull);
    assert_eq!(editor_text(&view, cx), "![a](x.png)");

    // Away from an image, and a superscript over a space: told why.
    type_over(cx, "no image here");
    act(cx, ImageSmall);
    assert_eq!(editor_text(&view, cx), "no image here");
    let toast = view.read_with(cx, |v, _| v.toast.as_ref().map(|t| t.text.to_string()));
    assert_eq!(toast.as_deref(), Some(crate::app::format::text::NO_IMAGE));
    select_last(cx, 7);
    act(cx, FormatSuperscript);
    assert_eq!(editor_text(&view, cx), "no image here");
    let toast = view.read_with(cx, |v, _| v.toast.as_ref().map(|t| t.text.to_string()));
    assert_eq!(
        toast.as_deref(),
        Some("Superscript cannot hold spaces. Select a word or number.")
    );

    act(cx, ToggleFormatRow);
    assert!(!open_now(&view, cx));
}

/// Law 1 through the editor itself: each button is one undo step, and
/// undo gives back the text exactly. The editor's undo puts back the
/// selection the splice replaced, so the user's own selection comes back
/// only where the edit covered it (a mark, a link); a task box or a table
/// is spliced in at the line's start and undo leaves the caret there.
#[gpui_kit::test]
fn each_format_button_is_one_undo_step(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    open(&view, cx, DRAFT);
    type Run = Box<dyn Fn(&mut VisualTestContext)>;
    let actions: Vec<(&str, bool, Run)> = vec![
        ("strike", true, Box::new(|cx| act(cx, FormatStrike))),
        (
            "superscript",
            true,
            Box::new(|cx| act(cx, FormatSuperscript)),
        ),
        ("subscript", true, Box::new(|cx| act(cx, FormatSubscript))),
        ("highlight", true, Box::new(|cx| act(cx, FormatHighlight))),
        ("link", true, Box::new(|cx| act(cx, FormatLink))),
        ("task", false, Box::new(|cx| act(cx, TaskList))),
        ("table", false, Box::new(|cx| act(cx, InsertTable))),
        (
            "blockquote",
            false,
            Box::new(|cx| act(cx, FormatBlockquote)),
        ),
        ("code block", true, Box::new(|cx| act(cx, InsertCodeBlock))),
    ];
    for (name, covers, run) in &actions {
        type_over(cx, "one two three");
        select_last(cx, 5);
        let (text, sel) = (editor_text(&view, cx), selection(&view, cx));
        run(cx);
        assert_ne!(editor_text(&view, cx), text, "{name} changed nothing");
        keys(cx, "cmd-z");
        assert_eq!(
            editor_text(&view, cx),
            text,
            "{name}: one undo gives the text back"
        );
        if *covers {
            assert_eq!(selection(&view, cx), sel, "{name}: and the selection");
        }
    }
    type_over(cx, "![a](x.png)");
    keys(cx, "left");
    let (text, sel) = (editor_text(&view, cx), selection(&view, cx));
    act(cx, ImageSmall);
    assert_ne!(editor_text(&view, cx), text, "image size changed nothing");
    keys(cx, "cmd-z");
    assert_eq!(editor_text(&view, cx), text, "image size: one undo");
    // The size is spliced in after the image, so undo leaves the caret
    // where the size was, beside the one it had.
    assert!(selection(&view, cx).start.abs_diff(sel.start) <= 1);
}

/// The row's state is this device's (a file in the data dir), not the blyg's.
#[test]
fn the_rows_state_is_kept_on_this_device() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!crate::app::format::row::remembered(Some(dir.path())));
    crate::app::format::row::remember(Some(dir.path()), true);
    assert!(crate::app::format::row::remembered(Some(dir.path())));
    crate::app::format::row::remember(Some(dir.path()), false);
    assert!(!crate::app::format::row::remembered(Some(dir.path())));
}

/// The palette finds the row's actions by their everyday names.
#[gpui_kit::test]
fn the_palette_finds_the_rows_actions(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    open(&view, cx, DRAFT);
    for (q, want) in [
        ("strikethrough", "Strikethrough"),
        ("superscript", "Superscript"),
        ("subscript", "Subscript"),
        ("highlight", "Highlight"),
        ("checkbox", "Task List"),
        ("table", "Table"),
        ("blockquote", "Blockquote"),
        ("code block", "Code Block"),
        ("image size", "Image"),
        ("formatting", "Formatting Buttons"),
    ] {
        keys(cx, "ctrl-cmd-p");
        cx.simulate_input(q);
        cx.run_until_parked();
        let rows = shown(&view, cx);
        assert!(
            rows.iter().take(3).any(|r| r.0.contains(want)),
            "{q}: {rows:?}"
        );
        keys(cx, "escape");
    }
}

/// Discard shows in the toolbar on studio's condition: a published post
/// with unpublished changes (studio's "discard changes"); a draft shows
/// Delete in its place (studio's "discard draft").
#[gpui_kit::test]
fn discard_shows_where_studio_offers_it(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    let discard_shown = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            v.toolbar_buttons(cx)
                .iter()
                .any(|b| b.action == "DiscardChanges")
        })
    };
    let delete_shown = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            v.toolbar_buttons(cx)
                .iter()
                .any(|b| b.action == "DeleteDraft")
        })
    };
    open(&view, cx, PUBLIC);
    assert!(
        !discard_shown(&view, cx),
        "a clean published post: nothing to discard"
    );
    let text = editor_text(&view, cx);
    type_over(cx, &format!("{text} edited"));
    assert!(discard_shown(&view, cx), "edited: discard changes");
    open(&view, cx, DRAFT);
    assert!(!discard_shown(&view, cx));
    assert!(delete_shown(&view, cx), "a draft: discard (delete) draft");
}

/// The TK position warning: a scope typed in front of a generated one
/// warns, naming both; one added after it doesn't.
#[gpui_kit::test]
fn a_scope_in_front_of_a_generated_one_is_warned_about(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let id = LocalId(DRAFT.into());
    fake.save(&id, "[TK]summarise[=]The model's words.[/TK]")
        .unwrap();
    view.update_in(cx, |v, window, cx| {
        v.current = None;
        v.open(&id, window, cx)
    });
    cx.run_until_parked();
    let warning = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| v.tk_position_warning(cx))
    };
    assert_eq!(warning(&view, cx), None);
    type_over(
        cx,
        "[TK]summarise[=]The model's words.[/TK]\n\n[TK]closing[=]By hand.[/TK]",
    );
    assert_eq!(warning(&view, cx), None, "after the generated scope: fine");
    type_over(
        cx,
        "[TK]opening[=]By hand.[/TK]\n\n[TK]summarise[=]The model's words.[/TK]",
    );
    let w = warning(&view, cx).expect("warned");
    assert!(w.contains("TK 1") && w.contains("TK 2"), "{w}");
    // Drawn above the text, not in a dialog: typing goes on.
    crate::test_wait::settle_drawn(cx);
    assert!(!view.read_with(cx, |v, _| v.sheet.is_open()));
    cx.simulate_input(" more");
    cx.run_until_parked();
    assert!(editor_text(&view, cx).ends_with(" more"));
}

/// --- tk records --- On a blyg that keeps each TK record with its scope
/// (studio 0.79.1+, `Backend::tk_records_follow_content`), the same move
/// mislabels nothing, so nothing is said.
#[gpui_kit::test]
fn a_blyg_whose_records_follow_their_scopes_warns_of_nothing(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.set_tk_records_follow_content(true);
    let id = LocalId(DRAFT.into());
    fake.save(&id, "[TK]summarise[=]The model's words.[/TK]")
        .unwrap();
    view.update_in(cx, |v, window, cx| {
        v.current = None;
        v.open(&id, window, cx)
    });
    cx.run_until_parked();
    type_over(
        cx,
        "[TK]opening[=]By hand.[/TK]\n\n[TK]summarise[=]The model's words.[/TK]",
    );
    assert_eq!(
        view.read_with(cx, |v, cx| v.tk_position_warning(cx)),
        None,
        "records follow content: nothing to warn of"
    );
}

/// Keyboard-only: the row's actions have no keys of their own, so the
/// palette is the way in. Select a word, ⌃⌘P, “highlight”, ⏎: the word is
/// marked, and the editor has the keyboard again for the next keystroke.
#[gpui_kit::test]
fn a_rows_action_run_from_the_palette_edits_the_selection(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    open(&view, cx, DRAFT);
    type_over(cx, "mind this");
    select_last(cx, 4);
    keys(cx, "ctrl-cmd-p");
    cx.simulate_input("highlight");
    cx.run_until_parked();
    keys(cx, "enter");
    assert!(!palette_open(&view, cx));
    assert_eq!(editor_text(&view, cx), "mind ==this==");
    let focused = view.update_in(cx, |v, window, cx| {
        v.editor.read(cx).focus_handle(cx).is_focused(window)
    });
    assert!(focused, "the editor has the keyboard again");
}

/// --- editor 0.80 --- The blockquote button (studio 0.80) and the code
/// block button, through the editor: quote the caret's line, unquote it,
/// refuse inside a code block and say why, and fence the selection.
#[gpui_kit::test]
fn the_block_buttons_quote_unquote_refuse_and_fence(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    open(&view, cx, DRAFT);
    let toast = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.toast.as_ref().map(|t| t.text.to_string()))
    };

    // The caret on a line under a transclusion: quoted as its own block.
    type_over(cx, "![[0123456789abcdefghjkmnpqrs]]\nmy own words\nnext");
    keys(cx, "up");
    act(cx, FormatBlockquote);
    assert_eq!(
        editor_text(&view, cx),
        "![[0123456789abcdefghjkmnpqrs]]\n\n> my own words\n\nnext"
    );
    // Again, on what it selected: one level off, the blank lines stay.
    act(cx, FormatBlockquote);
    assert_eq!(
        editor_text(&view, cx),
        "![[0123456789abcdefghjkmnpqrs]]\n\nmy own words\n\nnext"
    );

    // In a code block: refused, in studio's words.
    type_over(cx, "```\nlet x = 1;");
    act(cx, FormatBlockquote);
    assert_eq!(editor_text(&view, cx), "```\nlet x = 1;");
    assert_eq!(
        toast(&view, cx).as_deref(),
        Some(crate::app::format::blocks::QUOTE_IN_CODE)
    );

    // The code block: the selection between fences, still selected.
    type_over(cx, "say\nlet x = 1;");
    select_last(cx, 10);
    act(cx, InsertCodeBlock);
    assert_eq!(editor_text(&view, cx), "say\n\n```\nlet x = 1;\n```");
    let sel = selection(&view, cx);
    assert_eq!(&editor_text(&view, cx)[sel], "let x = 1;");
    // Nothing selected: an empty block with the caret inside.
    keys(cx, "cmd-a");
    keys(cx, "backspace");
    act(cx, InsertCodeBlock);
    assert_eq!(editor_text(&view, cx), "```\n\n```");
    assert_eq!(selection(&view, cx), 4..4);
}
