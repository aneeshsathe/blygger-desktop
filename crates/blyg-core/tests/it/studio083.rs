//! Studio 0.81-0.83 (contracts 7.8.0 to 7.10.0) in blyg-core: text
//! generated in the app names its model and sources in the `impyrt` form
//! (studio#211, decision #125) and what didn't resolve is kept for the
//! writer (`unresolvedSources`); short video clips (`videoClipMb`,
//! `videoClipsMax`, the read-only `videoClipMbCeiling`, an upload's
//! `poster`). Shapes are the studio's own (`openapi-current.json`); the
//! e2e (`e2e/studio083.rs`) reads them from a real studio.

use blyg_core::api::wire::WireItem;
use blyg_core::impyrt;
use blyg_core::video_clips::{self, ClipSettings, Refusal};
use blyg_core::*;
use serde_json::json;

const SRC: &str = "0abcdefghjkmnpqrstvwxyz123";
const OTHER: &str = "1bcdefghjkmnpqrstvwxyz2345";

fn scope(model: &str, sources: &[&str], pages: &[&str]) -> Option<ScopeProvenance> {
    Some(ScopeProvenance {
        model: model.into(),
        sources: sources
            .iter()
            .map(|s| ProvenanceSource {
                id: s.to_string(),
                ..Default::default()
            })
            .collect(),
        pages: pages
            .iter()
            .map(|u| {
                serde_json::from_value(json!({
                    "url": u,
                    "cited": { "source": "example.org", "url": u, "retrieved": "2026-12-20T00:00:00Z" }
                }))
                .unwrap()
            })
            .collect(),
        ..Default::default()
    })
}

/// A generated scope written by the app is rewritten in the `impyrt` form,
/// naming its model and each source (posts, then pages); a scope written
/// by hand, and one already in the form, stay exactly as they are, and the
/// provenance still lines up with the scopes (one entry each).
#[test]
fn generated_text_names_its_model_and_sources() {
    let md = format!(
        "Intro.\n\n[TK]note to self[=]typed by hand[/TK]\n\n\
         [TK]sum up ![[{SRC}]] and https://example.org/a[=]A short summary.[/TK]\n\nTail."
    );
    let scopes = vec![
        None,
        scope("claude-opus-5", &[SRC], &["https://example.org/a"]),
    ];
    let out = impyrt::disclose(&md, &scopes);
    assert_eq!(
        out,
        format!(
            "Intro.\n\n[TK]note to self[=]typed by hand[/TK]\n\n\
             [TK]impyrt claude-opus-5 ![[{SRC}]] [example.org](https://example.org/a)[=]A short summary.[/TK]\n\nTail."
        )
    );
    assert_eq!(impyrt::disclose(&out, &scopes), out, "once is enough");
    assert_eq!(tk::scope_count(&out), Some(2));
    tk::validate(&out, &scopes).expect("the provenance still fits the text");
    let (s, _) = blyg_render::parse_scopes(&out);
    let i = s[1].imported.as_ref().expect("an impyrt scope");
    assert_eq!(i.model.as_deref(), Some("claude-opus-5"));
    assert_eq!(
        i.named,
        vec![
            blyg_render::Named::Item(SRC.into()),
            blyg_render::Named::Page("https://example.org/a".into())
        ]
    );
    // Malformed TK (mid-typing) is left alone: nothing can be keyed yet.
    let half = format!("{md}\n\n[TK]unfinished");
    assert_eq!(impyrt::disclose(&half, &scopes), half);
    // A model only, no sources: `[TK]impyrt <model>[=]…`, which every
    // contract 7 studio reads.
    let plain = "[TK]continue[=]More words.[/TK]";
    assert_eq!(
        impyrt::disclose(plain, &[scope("gpt-6-astra", &[], &[])]),
        "[TK]impyrt gpt-6-astra[=]More words.[/TK]"
    );
}

/// Whether publishing would leave generated text undisclosed, as the
/// blyg reads the grammar: an `impyrt` scope naming only a model is read
/// by every contract 7 studio; one naming sources only by a studio that
/// records them (from 0.83, seen in its answers); a generated scope in
/// the instruction form never, once a blyg takes no client provenance.
#[test]
fn what_a_blyg_discloses_depends_on_what_it_reads() {
    let named = format!("[TK]impyrt m ![[{SRC}]][=]x[/TK]");
    let model_only = "[TK]impyrt m[=]x[/TK]";
    let instruction = format!("[TK]sum up ![[{SRC}]][=]x[/TK]");
    let gen_named = [scope("m", &[SRC], &[])];
    let gen_plain = [scope("m", &[], &[])];
    assert!(!impyrt::undisclosed(model_only, &gen_plain, false));
    assert!(impyrt::undisclosed(&named, &gen_named, false));
    assert!(!impyrt::undisclosed(&named, &gen_named, true));
    assert!(impyrt::undisclosed(&instruction, &gen_named, true));
    assert!(
        !impyrt::undisclosed(&instruction, &[None], false),
        "a scope written by hand isn't generated text"
    );
}

/// A save's answer says whether the blyg read the names: a record on the
/// named scope, or a name listed in `unresolvedSources`. A studio before
/// 0.83 reads `impyrt m ![[id]]` as an ordinary scope and records nothing.
#[test]
fn a_saves_answer_says_whether_the_names_were_read() {
    let md = format!("A.\n\n[TK]impyrt m ![[{SRC}]] ![[{OTHER}]][=]x[/TK]");
    let read = json!([{ "model": "m", "sources": [{ "id": SRC, "version": 1 }] }]);
    let w = |provenance: serde_json::Value, unresolved: Option<serde_json::Value>| -> WireItem {
        let mut v = json!({
            "id": "i1", "revision": 3, "kind": "fragment", "status": "draft",
            "contentMd": md, "provenance": provenance,
        });
        if let Some(u) = unresolved {
            v["unresolvedSources"] = u;
        }
        serde_json::from_value(v).unwrap()
    };
    let both = w(read.clone(), Some(json!([OTHER])));
    assert_eq!(both.unresolved_sources, vec![OTHER.to_string()]);
    assert_eq!(impyrt::names_read(&md, &both), Some(true));
    let none = w(json!([null]), Some(json!([SRC, OTHER])));
    assert_eq!(impyrt::names_read(&md, &none), Some(true), "all unresolved");
    let old = w(json!([null]), None);
    assert_eq!(old.unresolved_sources, Vec::<String>::new());
    assert_eq!(impyrt::names_read(&md, &old), Some(false));
    let plain = w(json!([null]), None);
    assert_eq!(
        impyrt::names_read("[TK]impyrt m[=]x[/TK]", &plain),
        None,
        "a text that names nothing says nothing"
    );
}

/// What the writer is told about names that resolved to nothing: a quiet
/// note under the draft, never a refusal.
#[test]
fn unresolved_names_are_a_quiet_note() {
    assert_eq!(impyrt::unresolved_note(&[]), None);
    assert_eq!(
        impyrt::unresolved_note(&[SRC.into()]).as_deref(),
        Some(
            "1 source named in generated text didn't resolve, so it isn't recorded: \
             0abcdefghjkmnpqrstvwxyz123"
        )
    );
    assert_eq!(
        impyrt::unresolved_note(&[SRC.into(), "https://example.org/x".into()]).as_deref(),
        Some(
            "2 sources named in generated text didn't resolve, so they aren't recorded: \
             0abcdefghjkmnpqrstvwxyz123, https://example.org/x"
        )
    );
}

/// `videoClipMb`, `videoClipsMax` and the read-only `videoClipMbCeiling`
/// (studio 0.81-0.82): read from `GET /settings`, written partially, and
/// the ceiling never sent.
#[test]
fn clip_settings_are_written_partially() {
    let read = ClipSettings::from_settings(&json!({
        "title": "A blyg", "videoClipMb": 7, "videoClipsMax": 100, "videoClipMbCeiling": 49
    }))
    .expect("served");
    assert_eq!(read.mb, Some(7));
    assert_eq!(read.max, Some(100));
    assert_eq!(read.ceiling, Some(49));
    assert_eq!(
        ClipSettings::from_settings(&json!({ "title": "old" })),
        None
    );
    let write = ClipSettings {
        mb: Some(20),
        ..Default::default()
    };
    assert_eq!(write.to_json(), json!({ "videoClipMb": 20 }));
    let all = ClipSettings {
        mb: Some(12),
        max: Some(0),
        ceiling: Some(49),
    };
    assert_eq!(
        all.to_json(),
        json!({ "videoClipMb": 12, "videoClipsMax": 0 }),
        "the ceiling is the blyg's to say"
    );
    // Over the ceiling, or off the contract's range: left out, not sent to
    // be refused by the whole-body check.
    let over = ClipSettings {
        mb: Some(60),
        max: Some(200_000),
        ceiling: Some(49),
    };
    assert_eq!(over.to_json(), json!({}));
    assert_eq!(read.ceiling_mb(), 49);
    assert_eq!(ClipSettings::default().ceiling_mb(), 500);
}

/// A clip's type is read from its bytes, as the studio checks it; a clip
/// over the size or while clips are off is refused before it's sent; a
/// poster is a JPEG of at most 256 KB.
#[test]
fn a_clip_is_checked_before_it_goes_up() {
    let mut mp4 = vec![0, 0, 0, 24];
    mp4.extend_from_slice(b"ftypisom");
    mp4.extend_from_slice(&[0; 20]);
    let webm = [0x1a, 0x45, 0xdf, 0xa3, 1, 2, 3, 4];
    assert_eq!(video_clips::sniff(&mp4), Some("video/mp4"));
    assert_eq!(video_clips::sniff(&webm), Some("video/webm"));
    assert_eq!(video_clips::sniff(b"\x89PNG\r\n\x1a\n...."), None);
    assert_eq!(video_clips::mime_for_ext("MP4"), Some("video/mp4"));
    assert_eq!(video_clips::mime_for_ext("webm"), Some("video/webm"));
    assert_eq!(video_clips::mime_for_ext("mov"), None);

    let s = ClipSettings {
        mb: Some(7),
        max: Some(100),
        ceiling: Some(49),
    };
    assert_eq!(video_clips::check(&mp4, 0, &s), Ok("video/mp4"));
    let big = 7 * 1024 * 1024 + 1;
    assert_eq!(
        video_clips::check(&mp4, big - mp4.len(), &s),
        Err(Refusal::TooBig { mb: 7 })
    );
    assert_eq!(
        Refusal::TooBig { mb: 7 }.message(),
        "a clip may be at most 7 MB"
    );
    let off = ClipSettings {
        max: Some(0),
        ..s.clone()
    };
    assert_eq!(video_clips::check(&mp4, 0, &off), Err(Refusal::Off));
    assert_eq!(
        Refusal::Off.message(),
        "video clips are turned off in Settings"
    );
    assert_eq!(
        video_clips::check(&mp4, 0, &ClipSettings::default()),
        Err(Refusal::NotServed),
        "a blyg before 0.81 takes no clips"
    );
    assert_eq!(
        video_clips::check(b"not a clip", 0, &s),
        Err(Refusal::NotAClip)
    );
    // The web app checks a file by its first bytes and its length, the same
    // rule: a clip one byte over is refused without reading it whole.
    let head = &mp4[..12];
    assert_eq!(
        video_clips::check_head(head, 7 * 1024 * 1024, 0, &s),
        Ok("video/mp4")
    );
    assert_eq!(
        video_clips::check_head(head, 7 * 1024 * 1024, 1, &s),
        Err(Refusal::TooBig { mb: 7 }),
        "the poster counts"
    );
    assert_eq!(
        video_clips::fits(7 * 1024 * 1024 + 1, 0, &s),
        Err(Refusal::TooBig { mb: 7 })
    );

    let jpeg = [0xff, 0xd8, 0xff, 0xe0, 0, 16];
    assert!(video_clips::poster_ok(&jpeg));
    assert!(!video_clips::poster_ok(b"\x89PNG"));
    let mut huge = jpeg.to_vec();
    huge.resize(video_clips::POSTER_MAX_BYTES + 1, 0);
    assert!(!video_clips::poster_ok(&huge));
}

/// A clip's poster is a JPEG beside it with the same name (`clip.mp4`,
/// `clip.jpg`): what the composer sends with it when there is one.
#[test]
fn a_poster_is_the_jpeg_beside_the_clip() {
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("walk.mp4");
    std::fs::write(&clip, b"x").unwrap();
    assert_eq!(video_clips::poster_beside(&clip), None);
    let jpg = dir.path().join("walk.JPG");
    std::fs::write(&jpg, [0xff, 0xd8, 0xff, 0xe0]).unwrap();
    let found = video_clips::poster_beside(&clip).expect("found");
    assert_eq!(found, vec![0xff, 0xd8, 0xff, 0xe0]);
    std::fs::write(&jpg, b"not a jpeg").unwrap();
    assert_eq!(video_clips::poster_beside(&clip), None, "not a JPEG: none");
}

/// The private reading signal (stored as thumbs) in words, as the studio
/// says it since 0.81: "more like this", "less like this".
#[test]
fn thumbs_are_more_or_less_like_this() {
    assert_eq!(upkeep::signal_label(1), "More like this");
    assert_eq!(upkeep::signal_label(-1), "Less like this");
    use upkeep::InteractionKind as K;
    assert_eq!(K::ThumbUp.label(), "more like this");
    assert_eq!(K::ThumbDown.label(), "less like this");
    assert_eq!(K::ThumbClear.label(), "cleared more / less like this");
}

/// A box: its 32-bit size, its type, its body.
fn qt_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut b = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    b.extend_from_slice(kind);
    b.extend_from_slice(body);
    b
}

/// A QuickTime file as an iPhone writes one: `ftyp qt  `, the media data,
/// then `moov` with one track of `handler` whose first sample entry is
/// `codec` (the studio's `videoCodec` walk: moov → trak → mdia → minf →
/// stbl → stsd).
fn quicktime(handler: &[u8; 4], codec: &[u8; 4]) -> Vec<u8> {
    let mut hdlr = vec![0u8; 8]; // version, flags, pre-defined
    hdlr.extend_from_slice(handler);
    hdlr.extend_from_slice(&[0u8; 12]);
    let mut stsd = vec![0, 0, 0, 0, 0, 0, 0, 1]; // full box, one entry
    stsd.extend_from_slice(&qt_box(codec, &[0u8; 8]));
    let stbl = qt_box(b"stbl", &qt_box(b"stsd", &stsd));
    // QuickTime's minf carries a data handler too ('alis'): not the track's.
    let mut dhdlr = vec![0u8; 8];
    dhdlr.extend_from_slice(b"alis");
    let minf = qt_box(b"minf", &[qt_box(b"hdlr", &dhdlr), stbl].concat());
    let mdia = qt_box(b"mdia", &[qt_box(b"hdlr", &hdlr), minf].concat());
    let moov = qt_box(b"moov", &qt_box(b"trak", &mdia));
    // The codec's name in the media data must not fool the walk.
    let mdat = qt_box(b"mdat", b"hvc1hvc1avc1");
    [qt_box(b"ftyp", b"qt  \0\0\0\0qt  "), mdat, moov].concat()
}

#[test]
fn a_quicktime_clips_codec_is_read_from_its_boxes() {
    assert_eq!(
        video_clips::video_codec(&quicktime(b"vide", b"avc1")).as_deref(),
        Some("avc1")
    );
    assert_eq!(
        video_clips::video_codec(&quicktime(b"vide", b"hvc1")).as_deref(),
        Some("hvc1")
    );
    // A sound track's entry is not the video's codec.
    assert_eq!(video_clips::video_codec(&quicktime(b"soun", b"mp4a")), None);
    // Boxes that don't add up say nothing.
    let mut cut = quicktime(b"vide", b"avc1");
    cut.truncate(cut.len() - 10);
    assert_eq!(video_clips::video_codec(&cut), None);
    assert_eq!(video_clips::video_codec(&[0, 0, 0, 4]), None);
    assert_eq!(video_clips::video_codec(&[]), None);
}

#[test]
fn an_h264_quicktime_goes_up_as_mp4_and_hevc_is_refused() {
    use video_clips::QuickTime;
    assert_eq!(
        video_clips::quicktime(&quicktime(b"vide", b"avc1")),
        QuickTime::Mp4
    );
    assert_eq!(
        video_clips::quicktime(&quicktime(b"vide", b"avc3")),
        QuickTime::Mp4
    );
    assert_eq!(
        video_clips::quicktime(&quicktime(b"vide", b"hev1")),
        QuickTime::Hevc
    );
    assert_eq!(
        video_clips::quicktime(&quicktime(b"vide", b"ap4h")),
        QuickTime::Unreadable(Some("ap4h".into()))
    );
    assert_eq!(
        video_clips::quicktime(b"nonsense"),
        QuickTime::Unreadable(None)
    );
    // The studio's words (`clip-check.ts`).
    assert_eq!(
        QuickTime::Hevc.refusal("IMG_0001.MOV").unwrap(),
        "IMG_0001.MOV is HEVC (\"High Efficiency\") video, which most browsers outside \
         Safari can't play. Record with Camera → Formats → Most Compatible, or convert it \
         to MP4 first."
    );
    assert_eq!(
        QuickTime::Unreadable(Some("ap4h".into()))
            .refusal("a.mov")
            .unwrap(),
        "a.mov is a QuickTime file whose video the studio can't read (ap4h). Convert it to \
         MP4 first."
    );
    assert_eq!(
        QuickTime::Unreadable(None).refusal("a.mov").unwrap(),
        "a.mov is a QuickTime file whose video the studio can't read. Convert it to MP4 first."
    );
    assert_eq!(QuickTime::Mp4.refusal("a.mov"), None);
    // Its new name: `.mov` (any case) becomes `.mp4`.
    assert_eq!(video_clips::mp4_name("IMG_0001.MOV"), "IMG_0001.mp4");
    assert_eq!(video_clips::mp4_name("walk"), "walk.mp4");
}
