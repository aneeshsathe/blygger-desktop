//! --- video clips --- The web composer's "attach image or video"
//! (blygger-studio 0.83 `authoring.tsx:483-491`, other repo:
//! blygger-studio): a clip handed to the picker, a paste or a drop is
//! checked as the desktop checks one (`blyg_core::video_clips`: its type by
//! its bytes, clips on, its size under `videoClipMb`), refused with the
//! studio's words (`clip-check.ts`) before anything is sent, and lands as
//! the studio and the desktop write it: `![](url)`.

use serde_json::{Value, json};

use crate::Burrow;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";
const MB: f64 = 1024.0 * 1024.0;
const DRAFT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaa";

const WRITING: &str = include_str!("../www/writing.js");
const POSTER: &str = include_str!("../www/clip-poster.js");

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

fn live(settings: Value) -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.live_items(
        &json!([{
            "id": DRAFT, "revision": 3, "kind": "fragment", "status": "draft",
            "created": "2026-11-01T10:00:00Z", "updated": "2026-11-05T10:00:00Z",
            "version": 0, "contentMd": "A walk by the sea", "dirty": false,
            "stubOf": null, "forkedFrom": null, "provenance": [],
            "responses": "default", "highlight": "default"
        }])
        .to_string(),
    );
    b.w_set_settings(&settings.to_string());
    b
}

fn on() -> Value {
    json!({ "videoClipMb": 7, "videoClipsMax": 100, "videoClipMbCeiling": 49 })
}

/// An MP4's first bytes: a `ftyp` box.
fn mp4() -> Vec<u8> {
    let mut b = vec![0, 0, 0, 0x18];
    b.extend_from_slice(b"ftypisom\0\0\x02\0isomiso2");
    b
}

/// A WebM's: EBML's magic.
fn webm() -> Vec<u8> {
    vec![0x1a, 0x45, 0xdf, 0xa3, 0x9f, 0x42, 0x86, 0x81, 0x01]
}

fn why(p: &Value) -> &str {
    assert_eq!(p["plan"], "refuse", "{p}");
    p["why"].as_str().unwrap()
}

#[test]
fn the_picker_offers_images_and_clips() {
    let accept = Burrow::w_upload_accept();
    for t in ["image/*", "video/mp4", "video/webm"] {
        assert!(accept.split(',').any(|a| a == t), "{accept} lacks {t}");
    }
    // QuickTime too, looked into once picked (`ut038_tests.rs`).
    assert!(accept.contains("video/quicktime"), "{accept}");
    // The picker, a paste and a drop all take a clip.
    assert!(WRITING.contains("accept: S.B.w_upload_accept()"));
    assert!(WRITING.contains("/^(image|video)\\//"));
}

#[test]
fn an_mp4_or_a_webm_goes_up_when_it_fits() {
    let b = live(on());
    let p = v(b.w_clip_plan("video/mp4", "walk.mp4", 2.0 * MB, &mp4()));
    assert_eq!(p["plan"], "clip", "{p}");
    assert_eq!(p["mime"], "video/mp4");
    assert_eq!(p["ext"], "mp4");
    let p = v(b.w_clip_plan("video/webm", "walk.webm", 1.0 * MB, &webm()));
    assert_eq!(p["mime"], "video/webm");
    assert_eq!(p["ext"], "webm");
    // The bytes decide, as the studio's sniff does: a browser that gave
    // no type still sends an MP4.
    let p = v(b.w_clip_plan("", "walk.mp4", 1.0 * MB, &mp4()));
    assert_eq!(p["mime"], "video/mp4");
    // Exactly the limit fits.
    let p = v(b.w_clip_plan("video/mp4", "walk.mp4", 7.0 * MB, &mp4()));
    assert_eq!(p["plan"], "clip", "{p}");
}

#[test]
fn a_clip_over_the_limit_is_refused_with_the_studios_words() {
    let b = live(on());
    let p = v(b.w_clip_plan("video/mp4", "walk.mp4", 9.2 * MB, &mp4()));
    assert_eq!(
        why(&p),
        "walk.mp4 is 9.2 MB; clips may be at most 7 MB. Trim it, or put it on a video \
         service like YouTube and link to it."
    );
    // The blyg's own setting is the limit.
    let b = live(json!({ "videoClipMb": 20, "videoClipsMax": 100 }));
    let p = v(b.w_clip_plan("video/mp4", "walk.mp4", 21.0 * MB, &mp4()));
    assert!(why(&p).contains("at most 20 MB"), "{p}");
    let p = v(b.w_clip_plan("video/mp4", "walk.mp4", 19.0 * MB, &mp4()));
    assert_eq!(p["plan"], "clip");
}

#[test]
fn clips_off_or_not_served_say_so() {
    let b = live(json!({ "videoClipMb": 7, "videoClipsMax": 0 }));
    let p = v(b.w_clip_plan("video/mp4", "walk.mp4", MB, &mp4()));
    assert_eq!(
        why(&p),
        "walk.mp4 can't be attached: video clips are turned off in Settings."
    );
    // A studio before 0.81 has neither key.
    let b = live(json!({ "title": "A blyg" }));
    let p = v(b.w_clip_plan("video/mp4", "walk.mp4", MB, &mp4()));
    assert!(why(&p).contains("takes no video clips"), "{p}");
}

#[test]
fn only_images_and_clips_can_be_attached() {
    let b = live(on());
    let p = v(b.w_clip_plan("application/pdf", "notes.pdf", 1000.0, b"%PDF-1.7"));
    assert_eq!(
        why(&p),
        "notes.pdf can't be attached (application/pdf): images (PNG, JPEG, GIF, WebP, SVG) \
         and MP4 or WebM clips can."
    );
    // Said to be a clip, but its bytes aren't one.
    let p = v(b.w_clip_plan("video/mp4", "walk.mp4", 1000.0, b"\x89PNG\r\n\x1a\n...."));
    assert_eq!(
        why(&p),
        "walk.mp4 can't be attached: the file is not an MP4 or WebM video."
    );
    // QuickTime is read whole first (`ut038_tests.rs`).
    let p = v(b.w_clip_plan("video/quicktime", "walk.mov", 1000.0, &mp4()));
    assert_eq!(p["plan"], "whole", "{p}");
}

#[test]
fn the_demo_and_offline_say_why() {
    let demo = Burrow::new(NOW, None);
    let p = v(demo.w_clip_plan("video/mp4", "walk.mp4", MB, &mp4()));
    assert!(why(&p).contains("demo"), "{p}");
    let mut b = live(on());
    b.set_offline(true);
    let p = v(b.w_clip_plan("video/mp4", "walk.mp4", MB, &mp4()));
    assert!(why(&p).contains("connection"), "{p}");
}

#[test]
fn a_poster_goes_only_when_it_is_a_small_jpeg_that_still_fits() {
    let b = live(on());
    let jpeg = [0xff, 0xd8, 0xff, 0xe0, 0, 0x10, b'J', b'F', b'I', b'F'];
    assert!(b.w_clip_poster_ok(MB, &jpeg));
    assert!(!b.w_clip_poster_ok(MB, b"\x89PNG\r\n\x1a\n"), "a JPEG only");
    let mut big = jpeg.to_vec();
    big.resize(256 * 1024 + 1, 0);
    assert!(!b.w_clip_poster_ok(MB, &big), "256 KB at most");
    // A clip at the limit has no room for one: it goes without.
    assert!(!b.w_clip_poster_ok(7.0 * MB, &jpeg));
    // The poster is the studio's: a few frames inside the clip, the one
    // with the most going on (`poster-frame.ts`).
    assert!(POSTER.contains("const SHARES = [0.1, 0.25, 0.5];"));
    assert!(POSTER.contains("const MAX_SIDE = 960;"));
    assert!(POSTER.contains("export function frameDetail("));
    assert!(WRITING.contains("S.B.w_clip_poster_ok("));
    assert!(WRITING.contains("fd.append('poster', poster, 'poster.jpg')"));
}

#[test]
fn a_clip_lands_as_the_studio_and_the_desktop_write_it() {
    let mut b = live(on());
    let a = v(b.w_upload_answer(
        201,
        &json!({ "id": "M2", "url": "/media/M2/cd34.p.mp4", "mime": "video/mp4" }).to_string(),
        "",
        "",
    ));
    assert_eq!(a["md"], "![](https://blyg.example.com/media/M2/cd34.p.mp4)");
    // Sent as the studio sends one: same-origin, inline, with its poster.
    assert!(WRITING.contains("call('POST', '/api/media', fd)"));
    assert!(WRITING.contains("fd.append('inline', 'true')"));
}

#[test]
fn the_post_menu_attaches_an_image_or_a_video() {
    let mut b = live(on());
    let id = b.store.by_server(DRAFT).unwrap().0;
    b.open(&id);
    let m = v(b.w_post_menu());
    assert_eq!(m["items"][0]["act"], "image");
    assert_eq!(m["items"][0]["label"], "Attach image or video…");
    assert_eq!(m["items"][0]["icon"], "🖼");
}
