//! --- video clips --- The composer takes an MP4 or WebM as it takes an
//! image (studio 0.81-0.82): dropped or pasted as a file, uploaded loose
//! with the JPEG beside it as its poster, checked against the blyg's
//! settings first.

use blyg_core::video_clips::ClipSettings;
use blyg_core::{Backend, LocalId};

use crate::app::trails_tests::setup;

/// The smallest bytes the studio sniffs as an MP4: a `ftyp` box.
fn mp4(len: usize) -> Vec<u8> {
    let mut b = vec![
        0, 0, 0, 0x18, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm',
    ];
    b.resize(len.max(b.len()), 0);
    b
}

fn wait_for(
    fake: &crate::fake::FakeBackend,
    id: &LocalId,
    cx: &mut gpui_kit::VisualTestContext,
    what: &str,
) -> String {
    crate::test_wait::until(cx, what, |_| {
        Backend::item(fake, id).is_some_and(|i| !i.content_md.contains("uploading"))
    });
    Backend::item(fake, id).unwrap().content_md
}

#[test]
fn clip_files_are_media() {
    use std::path::Path;
    assert_eq!(
        crate::vm::mime_for_path(Path::new("walk.MP4")),
        Some("video/mp4")
    );
    assert_eq!(
        crate::vm::mime_for_path(Path::new("walk.webm")),
        Some("video/webm")
    );
}

#[gpui_kit::test]
fn a_dropped_clip_uploads_with_the_poster_beside_it(cx: &mut gpui_kit::TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.set_clip_settings(Some(ClipSettings {
        mb: Some(7),
        max: Some(100),
        ceiling: Some(49),
    }));
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("walk.mp4");
    std::fs::write(&clip, mp4(4096)).unwrap();
    std::fs::write(dir.path().join("walk.jpg"), [0xff, 0xd8, 0xff, 0xe0, 0, 0]).unwrap();
    let id = LocalId("01J9QK3".into());
    view.update_in(cx, |v, window, cx| {
        v.open(&id, window, cx);
        v.upload_paths(vec![clip], window, cx);
    });
    let body = wait_for(&fake, &id, cx, "the clip to land");
    assert!(
        body.contains("![](https://blyg.example.com/media/"),
        "{body}"
    );
    assert!(
        body.trim_end().ends_with(".p.mp4)"),
        "a clip with a poster: {body}"
    );
}

#[gpui_kit::test]
fn a_clip_over_the_blygs_size_is_refused_before_it_goes(cx: &mut gpui_kit::TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.set_clip_settings(Some(ClipSettings {
        mb: Some(1),
        max: Some(100),
        ceiling: Some(49),
    }));
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("long.mp4");
    std::fs::write(&clip, mp4(1024 * 1024 + 1)).unwrap();
    let id = LocalId("01J9QK3".into());
    let before = Backend::item(&*fake, &id).unwrap().content_md;
    let uploads = fake.upload_count();
    view.update_in(cx, |v, window, cx| {
        v.open(&id, window, cx);
        v.upload_paths(vec![clip], window, cx);
    });
    let body = wait_for(&fake, &id, cx, "the placeholder to go");
    // The placeholder goes as a failed image's does (its blank line stays).
    assert_eq!(body.trim_end(), before.trim_end(), "nothing was inserted");
    assert_eq!(fake.upload_count(), uploads, "nothing was sent");
}
