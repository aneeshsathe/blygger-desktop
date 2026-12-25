//! --- upload batch --- The 0.39.0 user test's iPhone path: files handed to
//! the editor (dropped, pasted or attached) are judged before anything
//! changes, in the studio's order (blygger-studio v0.83.0, other repo:
//! blygger-studio: `src/ui/clip-check.ts:90-102`: clips on, then the size
//! from the file's metadata, then the codec), go up in the order they were
//! handed in, and whatever can't go is said last, after the uploads settle
//! (`src/ui/authoring.tsx:741-747`), in a notice that stays until it's read.
//! A failed upload leaves the text, and its undo, as they were.

use std::path::Path;

use blyg_core::video_clips::ClipSettings;
use blyg_core::{Backend, LocalId};
use gpui_kit::base::input::Undo;
use gpui_kit::{Entity, Focusable as _, TestAppContext, VisualTestContext};

use crate::app::MainView;
use crate::app::edit::attach;
use crate::app::trails_tests::setup;

/// A draft in the sample blyg.
const DRAFT: &str = "01J9QK3";

/// The smallest bytes the studio sniffs as an MP4: a `ftyp` box.
fn mp4(len: usize) -> Vec<u8> {
    let mut b = vec![
        0, 0, 0, 0x18, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm',
    ];
    b.resize(len.max(b.len()), 0);
    b
}

/// A PNG's signature: enough for the type by name, and left as it is by
/// the resize, which can't read it.
const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0];

fn clips(fake: &crate::fake::FakeBackend, mb: u32, max: u32) {
    fake.set_clip_settings(Some(ClipSettings {
        mb: Some(mb),
        max: Some(max),
        ceiling: Some(49),
    }));
}

fn open(view: &Entity<MainView>, id: &LocalId, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| v.open(id, window, cx));
    crate::test_wait::settle_drawn(cx);
}

fn editor_text(view: &Entity<MainView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| v.editor.read(cx).value().to_string())
}

/// The toast's two lines, and whether it stays until it's dismissed.
fn toast(view: &Entity<MainView>, cx: &mut VisualTestContext) -> (String, String, bool) {
    view.read_with(cx, |v, _| {
        v.toast
            .as_ref()
            .map(|t| {
                (
                    t.text.to_string(),
                    t.sub.as_ref().map(|s| s.to_string()).unwrap_or_default(),
                    v.studio.guards.sticky_toast == Some(t.id),
                )
            })
            .unwrap_or_default()
    })
}

fn body(fake: &crate::fake::FakeBackend, id: &LocalId) -> String {
    Backend::item(fake, id).unwrap().content_md
}

/// B1: a clip over the blyg's size changes nothing at all (not even the
/// blank line a placeholder would have left), sends nothing, and says why
/// in the studio's sentence, under "Can't attach that", with where
/// Burrow's own setting is.
#[gpui_kit::test]
fn a_clip_too_big_changes_nothing_and_says_so_in_the_studios_words(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    clips(&fake, 1, 100);
    let dir = tempfile::tempdir().unwrap();
    let big = dir.path().join("walk.mp4");
    std::fs::write(&big, mp4(5 * 512 * 1024)).unwrap();
    let id = LocalId(DRAFT.into());
    open(&view, &id, cx);
    let before = editor_text(&view, cx);
    let uploads = fake.upload_count();
    view.update_in(cx, |v, window, cx| v.attach_paths(vec![big], window, cx));
    assert_eq!(
        editor_text(&view, cx),
        before,
        "no placeholder before the check"
    );
    crate::test_wait::until(cx, "the refusal", |cx| {
        toast(&view, cx).0 == "Can't attach that"
    });
    assert_eq!(editor_text(&view, cx), before, "the text is as it was");
    assert_eq!(body(&fake, &id), before);
    assert_eq!(fake.upload_count(), uploads, "nothing was sent");
    let (_, sub, sticky) = toast(&view, cx);
    assert!(
        sub.starts_with(
            "walk.mp4 is 2.5 MB; clips may be at most 1 MB. Trim it, or put it on a video \
             service like YouTube and link to it."
        ),
        "{sub}"
    );
    assert!(
        sub.contains("Settings › Video clips › Largest clip"),
        "{sub}"
    );
    assert!(sticky, "a sentence this long stays until it's read");
}

/// B1: clips turned off is said before the size, as the studio checks.
#[gpui_kit::test]
fn clips_turned_off_are_said_before_the_size(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    clips(&fake, 1, 0);
    let dir = tempfile::tempdir().unwrap();
    let big = dir.path().join("walk.mp4");
    std::fs::write(&big, mp4(5 * 512 * 1024)).unwrap();
    let id = LocalId(DRAFT.into());
    open(&view, &id, cx);
    let before = editor_text(&view, cx);
    view.update_in(cx, |v, window, cx| v.attach_paths(vec![big], window, cx));
    crate::test_wait::until(cx, "the refusal", |cx| {
        toast(&view, cx).0 == "Can't attach that"
    });
    let (_, sub, _) = toast(&view, cx);
    assert!(
        sub.starts_with("walk.mp4 can't be attached: video clips are turned off"),
        "{sub}"
    );
    assert!(!sub.contains(" MB"), "not the size: {sub}");
    assert_eq!(editor_text(&view, cx), before);
}

/// B1: an upload that fails takes its placeholder back with no trace: the
/// text is byte for byte what it was (the spaces before the caret too),
/// and Undo takes back the writer's own last edit, not a placeholder.
#[gpui_kit::test]
fn a_failed_upload_leaves_the_text_and_its_undo_as_they_were(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let id = LocalId(DRAFT.into());
    open(&view, &id, cx);
    let opened = editor_text(&view, cx);
    let typed = format!("{opened}\n\nZq one.   ");
    view.update_in(cx, |v, window, cx| {
        v.splice_editor(&opened, &typed, Some(typed.len()), window, cx)
    });
    crate::test_wait::settle_drawn(cx);
    fake.set_fail_uploads(true);
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("crab.png");
    std::fs::write(&png, PNG).unwrap();
    view.update_in(cx, |v, window, cx| v.upload_paths(vec![png], window, cx));
    crate::test_wait::until(cx, "the upload to fail", |cx| {
        toast(&view, cx).0.starts_with("Upload failed")
    });
    crate::test_wait::settle_drawn(cx);
    assert_eq!(
        editor_text(&view, cx),
        typed,
        "the placeholder went, and the spaces it took came back"
    );
    cx.update(|window, cx| {
        let focus = view.read(cx).editor.read(cx).focus_handle(cx);
        focus.dispatch_action(&Undo, window, cx);
    });
    crate::test_wait::settle_drawn(cx);
    let undone = editor_text(&view, cx);
    assert!(
        !undone.contains("uploading"),
        "no ghost placeholder: {undone:?}"
    );
    assert_eq!(undone, opened, "Undo takes back the writer's own edit");
}

/// B2: what can't go is said last, after the batch's uploads, so an
/// "Image uploaded" doesn't cover it; and it stays until it's read.
#[gpui_kit::test]
fn refusals_are_said_after_the_uploads_and_stay(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    clips(&fake, 1, 100);
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("crab.png");
    std::fs::write(&png, PNG).unwrap();
    let big = dir.path().join("long walk.mp4");
    std::fs::write(&big, mp4(5 * 512 * 1024)).unwrap();
    let id = LocalId(DRAFT.into());
    open(&view, &id, cx);
    view.update_in(cx, |v, window, cx| {
        v.attach_paths(vec![png, big], window, cx)
    });
    crate::test_wait::until(cx, "the image to land", |_| {
        let b = body(&fake, &id);
        b.contains("/media/") && !b.contains("uploading")
    });
    crate::test_wait::settle_drawn(cx);
    let (title, sub, sticky) = toast(&view, cx);
    assert_eq!(title, "Can't attach that", "{sub}");
    assert!(sub.starts_with("long walk.mp4 is 2.5 MB"), "{sub}");
    assert!(sticky);
}

/// B2: a QuickTime file that can't be read is named with the other
/// refusals, in the same notice, by its name and not its folder.
#[gpui_kit::test]
fn an_unreadable_mov_is_said_with_the_other_refusals(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    clips(&fake, 7, 100);
    let dir = tempfile::tempdir().unwrap();
    let broken = dir.path().join("broken.mov");
    std::fs::create_dir(&broken).unwrap();
    let pdf = dir.path().join("notes.pdf");
    std::fs::write(&pdf, b"%PDF").unwrap();
    let id = LocalId(DRAFT.into());
    open(&view, &id, cx);
    view.update_in(cx, |v, window, cx| {
        v.attach_paths(vec![broken, pdf], window, cx)
    });
    crate::test_wait::until(cx, "the refusals", |cx| {
        toast(&view, cx).0 == "Can't attach that"
    });
    crate::test_wait::settle_drawn(cx);
    let (_, sub, _) = toast(&view, cx);
    assert!(sub.contains("Couldn't read broken.mov"), "{sub}");
    assert!(sub.contains("notes.pdf can't be attached"), "{sub}");
    let folder = dir.path().to_string_lossy().into_owned();
    assert!(!sub.contains(&folder), "the name, not the folder: {sub}");
}

/// Files go up in the order they were handed in: an image dropped before
/// a clip is before it in the text.
#[gpui_kit::test]
fn files_go_up_in_the_order_they_were_dropped(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    clips(&fake, 7, 100);
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("first.png");
    std::fs::write(&png, PNG).unwrap();
    let clip = dir.path().join("second.mp4");
    std::fs::write(&clip, mp4(4096)).unwrap();
    let id = LocalId(DRAFT.into());
    open(&view, &id, cx);
    view.update_in(cx, |v, window, cx| {
        v.upload_paths(vec![png, clip], window, cx)
    });
    crate::test_wait::until(cx, "both to land", |_| {
        let b = body(&fake, &id);
        b.matches("/media/").count() == 2 && !b.contains("uploading")
    });
    let b = body(&fake, &id);
    let image = b.find(".png)").expect("the image");
    let clip = b.find(".mp4)").expect("the clip");
    assert!(image < clip, "in the order dropped: {b}");
}

/// The kinds Burrow names are the ones it takes: the blyg takes no HEIC
/// or AVIF, so they're refused by name with the rest.
#[test]
fn the_refusal_names_the_images_burrow_takes() {
    let why = attach::refusal(Path::new("/tmp/notes.pdf")).unwrap();
    assert_eq!(
        why,
        "notes.pdf can't be attached (.pdf): images (PNG, JPEG, GIF, WebP) and MP4 or WebM \
         clips can."
    );
    for name in ["IMG_0001.HEIC", "x.avif"] {
        let why = attach::refusal(&Path::new("/tmp").join(name));
        assert!(
            why.as_deref().is_some_and(|w| w.starts_with(name)),
            "{name}: {why:?}"
        );
    }
    assert!(attach::refusal(Path::new("/tmp/a.webp")).is_none());
}

/// Burrow says what it can't read in its own name, and for an iPhone's
/// Dolby Vision or ProRes video, which Camera setting makes one it can.
#[test]
fn a_mov_burrow_cant_read_says_how_to_record_one_it_can() {
    let odd = attach::quicktime_refusal(Path::new("/tmp/odd.mov"), b"not boxes").unwrap();
    assert_eq!(
        odd,
        "odd.mov is a QuickTime file whose video Burrow can't read. Convert it to MP4 first."
    );
    for code in ["dvh1", "apch"] {
        let why = blyg_core::video_clips::QuickTime::Unreadable(Some(code.into()))
            .refusal_by("IMG_0003.MOV", "Burrow")
            .unwrap();
        assert!(why.contains(&format!("({code})")), "{why}");
        assert!(why.contains("Formats › Most Compatible"), "{why}");
        assert!(why.contains("HDR Video off"), "{why}");
        assert!(why.contains("ProRes off"), "{why}");
    }
}
