//! --- writing additions --- A QuickTime `.mov` (an iPhone's clip) on the
//! desktop, as the studio's `planUpload` takes one (blygger-studio v0.83.0,
//! other repo: blygger-studio: `src/ui/clip-check.ts:94-106`): its boxes
//! are walked (`blyg_core::video_clips::quicktime`), an H.264 one goes up as
//! an MP4, and HEVC or a codec the studio can't read is refused in the
//! studio's words. The same for Edit › Attach Image or Video…
//! (`attach_paths`) and a drop or a pasted file (`upload_paths`).

use std::path::Path;

use blyg_core::{Backend, LocalId};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::attach;
use crate::app::MainView;
use crate::app::trails_tests::setup;

/// A draft in the sample blyg.
const DRAFT: &str = "01J9QK3";

/// A box: its 32-bit size, its type, its body.
fn qt_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut b = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    b.extend_from_slice(kind);
    b.extend_from_slice(body);
    b
}

/// A QuickTime file as an iPhone writes one: `ftyp qt  `, the media data,
/// then `moov` with one video track whose first sample entry is `codec`.
fn mov(codec: &[u8; 4]) -> Vec<u8> {
    let mut hdlr = vec![0u8; 8];
    hdlr.extend_from_slice(b"vide");
    hdlr.extend_from_slice(&[0u8; 12]);
    let mut stsd = vec![0, 0, 0, 0, 0, 0, 0, 1];
    stsd.extend_from_slice(&qt_box(codec, &[0u8; 8]));
    let minf = qt_box(b"minf", &qt_box(b"stbl", &qt_box(b"stsd", &stsd)));
    let mdia = qt_box(b"mdia", &[qt_box(b"hdlr", &hdlr), minf].concat());
    let moov = qt_box(b"moov", &qt_box(b"trak", &mdia));
    [
        qt_box(b"ftyp", b"qt  \0\0\0\0qt  "),
        qt_box(b"mdat", &[0u8; 64]),
        moov,
    ]
    .concat()
}

fn clips_on(fake: &crate::fake::FakeBackend) {
    fake.set_clip_settings(Some(blyg_core::video_clips::ClipSettings {
        mb: Some(7),
        max: Some(100),
        ceiling: Some(49),
    }));
}

fn open(view: &Entity<MainView>, id: &LocalId, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| v.open(id, window, cx));
    cx.run_until_parked();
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

#[test]
fn a_mov_is_judged_by_its_bytes_not_refused_by_its_name() {
    assert_eq!(attach::refusal(Path::new("/tmp/IMG_0001.MOV")), None);
    assert_eq!(attach::refusal(Path::new("/tmp/walk.mov")), None);
    assert_eq!(
        attach::quicktime_refusal(Path::new("/tmp/walk.mov"), &mov(b"avc1")),
        None,
        "H.264 goes up"
    );
    assert_eq!(
        attach::quicktime_refusal(Path::new("/tmp/IMG_0002.MOV"), &mov(b"hvc1")).as_deref(),
        Some(
            "IMG_0002.MOV is HEVC (\"High Efficiency\") video, which most browsers outside \
             Safari can't play. Record with Camera → Formats → Most Compatible, or convert it \
             to MP4 first."
        )
    );
    assert_eq!(
        attach::quicktime_refusal(Path::new("/tmp/odd.mov"), b"not boxes").as_deref(),
        Some(
            "odd.mov is a QuickTime file whose video the studio can't read. Convert it to MP4 first."
        )
    );
}

#[gpui_kit::test]
fn an_attached_h264_mov_goes_up_as_an_mp4(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    clips_on(&fake);
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("IMG_0001.MOV");
    std::fs::write(&clip, mov(b"avc1")).unwrap();
    let id = LocalId(DRAFT.into());
    let uploads = fake.upload_count();
    open(&view, &id, cx);
    view.update_in(cx, |v, window, cx| v.attach_paths(vec![clip], window, cx));
    crate::test_wait::until(cx, "the clip to land", |_| {
        Backend::item(&*fake, &id).is_some_and(|i| i.content_md.contains("/media/"))
    });
    let body = Backend::item(&*fake, &id).unwrap().content_md;
    assert!(body.trim_end().ends_with(".mp4)"), "sent as an MP4: {body}");
    assert_eq!(fake.upload_count(), uploads + 1);
}

/// A drop and a pasted file go through `upload_paths`: an H.264 `.mov`
/// goes up there too.
#[gpui_kit::test]
fn a_dropped_h264_mov_goes_up_as_an_mp4(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    clips_on(&fake);
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("walk.mov");
    std::fs::write(&clip, mov(b"avc3")).unwrap();
    let id = LocalId(DRAFT.into());
    open(&view, &id, cx);
    view.update_in(cx, |v, window, cx| v.upload_paths(vec![clip], window, cx));
    crate::test_wait::until(cx, "the clip to land", |_| {
        Backend::item(&*fake, &id).is_some_and(|i| i.content_md.contains("/media/"))
    });
    let body = Backend::item(&*fake, &id).unwrap().content_md;
    assert!(body.trim_end().ends_with(".mp4)"), "{body}");
}

#[gpui_kit::test]
fn an_hevc_mov_is_refused_in_the_studios_words(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    clips_on(&fake);
    let dir = tempfile::tempdir().unwrap();
    let hevc = dir.path().join("IMG_0002.MOV");
    std::fs::write(&hevc, mov(b"hvc1")).unwrap();
    let id = LocalId(DRAFT.into());
    let before = Backend::item(&*fake, &id).unwrap().content_md;
    let uploads = fake.upload_count();
    open(&view, &id, cx);
    // Attached, then dropped: refused both ways, nothing sent.
    for dropped in [false, true] {
        view.update_in(cx, |v, window, cx| {
            v.toast = None;
            if dropped {
                v.upload_paths(vec![hevc.clone()], window, cx)
            } else {
                v.attach_paths(vec![hevc.clone()], window, cx)
            }
        });
        cx.run_until_parked();
        let (title, sub) = toast(&view, cx);
        assert_eq!(title, "Can't attach that", "dropped: {dropped}");
        assert!(sub.starts_with("IMG_0002.MOV is HEVC"), "{sub}");
        assert!(sub.contains("Most Compatible"), "{sub}");
    }
    assert_eq!(fake.upload_count(), uploads, "nothing was sent");
    assert_eq!(Backend::item(&*fake, &id).unwrap().content_md, before);
}
