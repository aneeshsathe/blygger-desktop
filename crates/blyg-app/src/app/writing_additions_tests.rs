//! The studio's writing commands Burrow lacked (the parity audit's WP4,
//! blygger-studio v0.83.0, other repo: blygger-studio), in a headless main
//! window on the fake backend:
//!
//! - **Copy + Link** (`authoring.tsx:2602-2604`): the post's text, a blank
//!   line, its permalink.
//! - **Copy [[id]]** (`reading.tsx:674`): `[[id | label]]` for the post in
//!   front, yours or one you're reading.
//! - **Link from Clipboard** (`authoring.tsx:333-341`): the clipboard's URL,
//!   trackers stripped, over the selection or at the caret.
//! - **Clear Reply** (`authoring.tsx:2765-2767`, the studio's "clear stub";
//!   Burrow says reply, never stub, in what you read).
//! - **Mark Selection as Generated** (`authoring.tsx:2818-2849`): the
//!   selection as `[TK]impyrt=…[/TK]`, asking first around a scope.
//! - **Attach Image or Video…** (`authoring.tsx:483-491`): a picked file
//!   goes the way a dropped one does, or is refused in the studio's words.

use std::path::Path;

use blyg_core::{Backend, LocalId, RemoteRef};
use gpui_kit::{ClipboardItem, Entity, TestAppContext, VisualTestContext};

use super::attach::refusal;
use super::clip_link::LinkFromClipboard;
use super::copy_text::{
    CopyIdLink, CopyTextAndLink, Words, own_link_markup, reading_link_markup, words_of,
};
use super::mark_generated::MarkSelectionGenerated;
use super::stub_clear::ClearStub;
use crate::app::MainView;
use crate::app::trails_tests::setup;
use crate::hig_menu_structure_tests::{actions, tree};
use crate::menu_bar::{self, MenuState};
use crate::platform_text::Platform;

/// A published sample fragment, and a draft.
const PUBLISHED: &str = "01J9M2A";
const DRAFT: &str = "01J9QK3";

fn open(view: &Entity<MainView>, id: &LocalId, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| v.open(id, window, cx));
    cx.run_until_parked();
}

/// The draft open, holding `text` with `sel` selected.
fn write(
    view: &Entity<MainView>,
    cx: &mut VisualTestContext,
    text: &str,
    sel: std::ops::Range<usize>,
) {
    open(view, &LocalId(DRAFT.into()), cx);
    view.update_in(cx, |v, window, cx| {
        v.editor.update(cx, |s, cx| {
            s.focus(window, cx);
            s.set_value(text.to_string(), window, cx);
            s.set_selected_range(sel, cx);
        });
    });
    cx.run_until_parked();
}

fn editor_text(view: &Entity<MainView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| v.editor.read(cx).value().to_string())
}

fn toast(view: &Entity<MainView>, cx: &mut VisualTestContext) -> (String, String) {
    view.read_with(cx, |v, _| {
        v.toast
            .as_ref()
            .map(|t| {
                (
                    t.text.to_string(),
                    t.sub.as_ref().map(|s| s.to_string()).unwrap_or_default(),
                )
            })
            .unwrap_or_default()
    })
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|c| c.text())
}

// ------------------------------------------------------------ the menus

/// Each command is a menu item on both platforms, where the studio's
/// placement and the HIG's menus agree: the post's own acts in Post,
/// the editor's in Edit. (action, path, the studio's words.)
const MENU: &[(&str, &str, &str)] = &[
    // authoring.tsx:2603 `label: 'copy + link'`
    ("CopyTextAndLink", "Post › Copy + Link", "copy + link"),
    // reading.tsx:674 `label: 'copy [[id]]'`
    ("CopyIdLink", "Post › Copy [[id]]", "copy [[id]]"),
    // authoring.tsx:2766 `clear stub`: Reply is Burrow's word for a stub
    ("ClearStub", "Post › Clear Reply", "clear stub"),
    // authoring.tsx:2847 `mark selection as generated`
    (
        "MarkSelectionGenerated",
        "Post › Mark Selection as Generated",
        "mark selection as generated",
    ),
    // authoring.tsx:502 `link from clipboard`
    (
        "LinkFromClipboard",
        "Edit › Link from Clipboard",
        "link from clipboard",
    ),
    // authoring.tsx:491 `attach image or video`
    (
        "AttachMedia",
        "Edit › Attach Image or Video…",
        "attach image or video",
    ),
];

#[test]
fn each_command_is_a_menu_item_in_the_studios_words() {
    for p in [Platform::Mac, Platform::Windows] {
        let bar = actions(&tree(menu_bar::bar(p, &MenuState::default())));
        for (action, path, studio) in MENU {
            let found: Vec<&str> = bar
                .iter()
                .filter(|(_, a)| a == action)
                .map(|(path, _)| path.as_str())
                .collect();
            assert_eq!(
                found,
                vec![*path],
                "{p:?}: {action} should be at {path} (the studio says “{studio}”)"
            );
        }
    }
}

/// None has a key: the studio documents none for them.
#[test]
fn the_commands_have_no_keys_and_are_in_the_palette() {
    let table = crate::keymap::table();
    let entries = crate::app::command_palette::action_entries(&table, true, &|_| None);
    for (action, _, _) in MENU {
        let rows: Vec<_> = table.iter().filter(|k| k.action == *action).collect();
        assert_eq!(rows.len(), 1, "{action}: one row");
        assert_eq!(rows[0].key, "", "{action} has no key");
        assert!(
            entries.iter().any(|e| e.id.ends_with(action)
                || matches!(e.cmd, crate::app::command_palette::Cmd::Action(a) if a == *action)),
            "{action} is in the palette"
        );
    }
}

// ------------------------------------------------------------ Copy + Link

#[gpui_kit::test]
fn copy_and_link_copies_the_text_then_the_permalink(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let id = LocalId(PUBLISHED.into());
    open(&view, &id, cx);
    cx.dispatch_action(CopyTextAndLink);
    cx.run_until_parked();
    let item = Backend::item(&*fake, &id).unwrap();
    let url = item
        .permalink
        .clone()
        .expect("a published post's permalink");
    assert_eq!(
        clipboard(cx).as_deref(),
        Some(format!("{}\n\n{url}", item.content_md).as_str())
    );
    assert_eq!(toast(&view, cx).0, "Copied text + link");
}

#[gpui_kit::test]
fn copy_and_link_on_a_draft_copies_nothing_and_says_why(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    open(&view, &LocalId(DRAFT.into()), cx);
    cx.dispatch_action(CopyTextAndLink);
    cx.run_until_parked();
    assert_eq!(clipboard(cx), None);
    assert_eq!(
        toast(&view, cx),
        (
            "Nothing to copy".into(),
            "Open a published post first".into()
        )
    );
}

/// Unpublished changes aren't what the link shows: a post with them copies
/// its published version's words, read from the blyg (`Backend::version_text`).
#[test]
fn copy_and_link_reads_the_published_words_when_there_are_changes() {
    let fake = crate::fake::FakeBackend::with_timing(crate::fake::Timing::instant());
    let mut item = Backend::item(&fake, &LocalId(PUBLISHED.into())).unwrap();
    assert_eq!(words_of(&item), Words::Here(item.content_md.clone()));
    item.dirty = true;
    assert_eq!(words_of(&item), Words::Version(item.version));
}

// ------------------------------------------------------------ Copy [[id]]

#[gpui_kit::test]
fn copy_id_copies_a_labelled_link_to_your_post(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let id = LocalId("01J9E8B".into());
    open(&view, &id, cx);
    cx.dispatch_action(CopyIdLink);
    cx.run_until_parked();
    let sid = Backend::item(&*fake, &id).unwrap().server_id.unwrap().0;
    let copied = clipboard(cx).expect("a link was copied");
    assert!(
        copied.starts_with(&format!("[[{sid} | “Marginalia were comment")),
        "{copied}"
    );
    assert!(copied.ends_with("”]]"), "{copied}");
    assert_eq!(toast(&view, cx).0, "Copied [[id]]");
}

#[gpui_kit::test]
fn copy_id_refuses_a_draft(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open(&view, &LocalId(DRAFT.into()), cx);
    cx.dispatch_action(CopyIdLink);
    cx.run_until_parked();
    assert_eq!(clipboard(cx), None);
    assert_eq!(toast(&view, cx).0, "Nothing to copy");
    let draft = Backend::item(&*fake, &LocalId(DRAFT.into())).unwrap();
    assert_eq!(own_link_markup(&draft), None);
}

/// A reading post: a blyg's post links (a withdrawn one only while its pin
/// is held); a plain feed's entry (the studio's l0) has no id to link.
#[test]
fn a_reading_post_links_as_the_studio_says() {
    let fake = crate::fake::FakeBackend::with_timing(crate::fake::Timing::instant());
    let rows = Backend::reading(&fake);
    let row = rows
        .iter()
        .find(|r| r.state == "current" && !r.content_html.is_empty())
        .expect("a held blyg post")
        .clone();
    let markup = reading_link_markup(&row, false).expect("a link");
    assert!(
        markup.starts_with(&format!("[[{} | ", row.remote_id)),
        "{markup}"
    );
    assert!(markup.ends_with("]]"), "{markup}");
    assert_eq!(
        reading_link_markup(&row, true),
        None,
        "a plain feed's entry"
    );
    let mut gone = row.clone();
    gone.state = "tombstone".into();
    gone.pinned_version_retained = None;
    assert_eq!(reading_link_markup(&gone, false), None, "withdrawn");
    gone.pinned_version_retained = Some(1);
    assert!(
        reading_link_markup(&gone, false).is_some(),
        "its pin is held"
    );
}

// ------------------------------------------------------------ Link from Clipboard

#[gpui_kit::test]
fn link_from_clipboard_links_the_selection_without_trackers(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, "Read this.", 5..9);
    cx.write_to_clipboard(ClipboardItem::new_string(
        "https://blyg.example.com/a?id=7&utm_source=news".into(),
    ));
    cx.dispatch_action(LinkFromClipboard);
    cx.run_until_parked();
    assert_eq!(
        editor_text(&view, cx),
        "Read [this](https://blyg.example.com/a?id=7)."
    );
    assert_eq!(toast(&view, cx).0, "Linked selection · 1 tracker removed");
}

#[gpui_kit::test]
fn link_from_clipboard_with_nothing_selected_inserts_the_address(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, "See ", 4..4);
    cx.write_to_clipboard(ClipboardItem::new_string(
        "https://blyg.example.com/b".into(),
    ));
    cx.dispatch_action(LinkFromClipboard);
    cx.run_until_parked();
    assert_eq!(editor_text(&view, cx), "See <https://blyg.example.com/b>");
    assert_eq!(toast(&view, cx).0, "Inserted link");
}

#[gpui_kit::test]
fn link_from_clipboard_without_a_url_changes_nothing(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, "Read this.", 5..9);
    cx.write_to_clipboard(ClipboardItem::new_string("just some words".into()));
    cx.dispatch_action(LinkFromClipboard);
    cx.run_until_parked();
    assert_eq!(editor_text(&view, cx), "Read this.");
    assert_eq!(toast(&view, cx).0, "The clipboard doesn't hold a URL");
}

// ------------------------------------------------------------ Clear Reply

#[gpui_kit::test]
fn clear_reply_makes_the_post_not_a_reply_and_keeps_its_text(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let of = RemoteRef {
        origin: "https://lin.blyg.example.com/".into(),
        id: "01k2target00000000000000001".into(),
        version: 1,
        cited: None,
    };
    let text = "![[01k2target00000000000000001]]\n\nNot a reply after all.";
    let id = Backend::create_stub(&*fake, &of, text).unwrap();
    open(&view, &id, cx);
    cx.dispatch_action(ClearStub);
    crate::test_wait::until(cx, "the reply to be cleared", |_| {
        Backend::item(&*fake, &id).is_some_and(|i| i.stub_of.is_none())
    });
    assert_eq!(Backend::item(&*fake, &id).unwrap().content_md, text);
    let shown = view.read_with(cx, |v, _| v.current.as_ref().map(|c| c.stub_of.clone()));
    assert_eq!(shown, Some(None), "the open post says so too");
    assert_eq!(toast(&view, cx).0, "Reply cleared");
}

#[gpui_kit::test]
fn clear_reply_on_a_post_that_isnt_one_says_so(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    open(&view, &LocalId(DRAFT.into()), cx);
    cx.dispatch_action(ClearStub);
    cx.run_until_parked();
    assert_eq!(toast(&view, cx).0, "This post isn't a reply");
}

// ------------------------------------------------------------ Mark Selection as Generated

#[gpui_kit::test]
fn mark_selection_wraps_it_as_generated(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, "Pasted words here.", 0..12);
    cx.dispatch_action(MarkSelectionGenerated);
    cx.run_until_parked();
    assert_eq!(editor_text(&view, cx), "[TK]impyrt=Pasted words[/TK] here.");
}

#[gpui_kit::test]
fn mark_selection_with_nothing_selected_says_how(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, "Pasted words here.", 3..3);
    cx.dispatch_action(MarkSelectionGenerated);
    cx.run_until_parked();
    assert_eq!(editor_text(&view, cx), "Pasted words here.");
    assert_eq!(
        toast(&view, cx).0,
        "Select the pasted generated text first, then mark it."
    );
}

/// Scopes don't nest (studio#184): around one, it asks, and only a yes
/// changes the text.
#[gpui_kit::test]
fn mark_selection_around_a_scope_asks_first(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    let text = "a [TK]x[=]y[/TK] b";
    write(&view, cx, text, 0..text.len());
    cx.dispatch_action(MarkSelectionGenerated);
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "it asks first");
    assert_eq!(
        editor_text(&view, cx),
        text,
        "nothing changes while it asks"
    );
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(editor_text(&view, cx), text, "no means no");

    view.update_in(cx, |v, _, cx| {
        v.editor
            .update(cx, |s, cx| s.set_selected_range(0..text.len(), cx))
    });
    cx.dispatch_action(MarkSelectionGenerated);
    cx.run_until_parked();
    cx.simulate_prompt_answer("Mark the Text Around It");
    cx.run_until_parked();
    assert_eq!(
        editor_text(&view, cx),
        "[TK]impyrt=a[/TK] [TK]x[=]y[/TK] [TK]impyrt=b[/TK]"
    );
}

// ------------------------------------------------------------ Attach Image or Video…

#[test]
fn a_file_the_blyg_doesnt_take_is_refused_in_the_studios_words() {
    // A QuickTime file is judged by its bytes (`attach_mov_tests.rs`).
    assert_eq!(refusal(Path::new("/tmp/walk.mov")), None);
    let r = refusal(Path::new("/tmp/notes.txt")).expect("refused");
    assert!(
        r.starts_with("notes.txt can't be attached (.txt): images ("),
        "{r}"
    );
    assert!(r.ends_with("and MP4 or WebM clips can."), "{r}");
    assert_eq!(refusal(Path::new("/tmp/tide.png")), None);
    assert_eq!(refusal(Path::new("/tmp/walk.MP4")), None);
}

/// The smallest bytes the studio sniffs as an MP4: a `ftyp` box.
fn mp4(len: usize) -> Vec<u8> {
    let mut b = vec![
        0, 0, 0, 0x18, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm',
    ];
    b.resize(len.max(b.len()), 0);
    b
}

#[gpui_kit::test]
fn an_attached_clip_goes_the_way_a_dropped_one_does(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.set_clip_settings(Some(blyg_core::video_clips::ClipSettings {
        mb: Some(7),
        max: Some(100),
        ceiling: Some(49),
    }));
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("walk.mp4");
    std::fs::write(&clip, mp4(4096)).unwrap();
    let id = LocalId(DRAFT.into());
    open(&view, &id, cx);
    view.update_in(cx, |v, window, cx| v.attach_paths(vec![clip], window, cx));
    crate::test_wait::until(cx, "the clip to land", |_| {
        Backend::item(&*fake, &id).is_some_and(|i| i.content_md.contains("/media/"))
    });
}

#[gpui_kit::test]
fn an_attached_file_it_cant_take_sends_nothing(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    // Clips on: what's inside is read only then (`clip-check.ts:90-102`).
    fake.set_clip_settings(Some(blyg_core::video_clips::ClipSettings {
        mb: Some(7),
        max: Some(100),
        ceiling: Some(49),
    }));
    let dir = tempfile::tempdir().unwrap();
    let mov = dir.path().join("walk.mov");
    std::fs::write(&mov, mp4(4096)).unwrap();
    let id = LocalId(DRAFT.into());
    let before = Backend::item(&*fake, &id).unwrap().content_md;
    let uploads = fake.upload_count();
    open(&view, &id, cx);
    view.update_in(cx, |v, window, cx| v.attach_paths(vec![mov], window, cx));
    cx.run_until_parked();
    assert_eq!(fake.upload_count(), uploads, "nothing was sent");
    assert_eq!(Backend::item(&*fake, &id).unwrap().content_md, before);
    let (title, sub) = toast(&view, cx);
    assert_eq!(title, "Can't attach that");
    assert!(sub.contains("is a QuickTime file"), "{sub}");
}

// ------------------------------------------------------------ 0.38 user test

/// The Reading screen with someone else's post open.
fn reading_someone_elses(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    cx.dispatch_action(crate::app::reading::ShowReading);
    cx.run_until_parked();
    let key = view.read_with(cx, |v, _| {
        v.reading_rows()
            .iter()
            .find(|r| r.remote_id == crate::fake::reading_seed::RUE_TRUST)
            .map(crate::app::reading::vm::key)
            .expect("Rue's post is listed")
    });
    view.update_in(cx, |v, window, cx| v.open_reading(key, window, cx));
    cx.run_until_parked();
}

/// I7: Copy + Link on a post you're reading says it is for your own posts.
#[gpui_kit::test]
fn copy_and_link_on_someone_elses_post_says_it_is_for_yours(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    reading_someone_elses(&view, cx);
    cx.dispatch_action(CopyTextAndLink);
    cx.run_until_parked();
    assert_eq!(clipboard(cx), None);
    assert_eq!(
        toast(&view, cx),
        (
            "Nothing to copy".into(),
            "Copy + Link is for your own published posts".into()
        )
    );
}

/// I8: a post with unpublished changes links under its published label,
/// as the link will read, not the editor's.
#[gpui_kit::test]
fn copy_id_labels_the_link_with_the_published_words(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let id = LocalId(PUBLISHED.into());
    open(&view, &id, cx);
    let item = Backend::item(&*fake, &id).unwrap();
    let published = own_link_markup(&item).expect("published and public");
    view.update_in(cx, |v, window, cx| {
        v.editor.update(cx, |s, cx| {
            s.set_value("# A new title\n\nNot out yet.".to_string(), window, cx)
        });
        v.after_edit(cx);
    });
    cx.run_until_parked();
    assert!(
        Backend::item(&*fake, &id).unwrap().dirty,
        "unpublished changes"
    );
    cx.dispatch_action(CopyIdLink);
    cx.run_until_parked();
    let copied = clipboard(cx).expect("a link was copied");
    assert!(!copied.contains("A new title"), "{copied}");
    assert_eq!(copied, published);
}

/// I9: marking says so, politely (a toast, which a screen reader hears).
#[gpui_kit::test]
fn mark_selection_says_it_marked(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, "Pasted words here.", 0..12);
    cx.dispatch_action(MarkSelectionGenerated);
    cx.run_until_parked();
    assert_eq!(toast(&view, cx).0, "Marked as generated");
}

/// I9: a selection of only spaces is refused with a reason (the studio
/// marks it; Burrow doesn't wrap nothing in a disclosure).
#[gpui_kit::test]
fn mark_selection_refuses_only_spaces(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    write(&view, cx, "a   \n  b", 1..7);
    cx.dispatch_action(MarkSelectionGenerated);
    cx.run_until_parked();
    assert_eq!(editor_text(&view, cx), "a   \n  b");
    assert_eq!(
        toast(&view, cx).0,
        "The selection is only spaces: select the generated text itself"
    );
}
