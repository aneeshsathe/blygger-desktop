//! Studio 0.81-0.83 e2e (contracts 7.8.0 to 7.10.0): text generated in the
//! app names its model and sources in the `impyrt` form and the blyg
//! records them (studio#211, decision #125), with what didn't resolve in
//! `unresolvedSources`; video clips (`videoClipMb`, `videoClipsMax`,
//! `videoClipMbCeiling`, an upload's `poster`); and an item dated from its
//! first publish (0.82.3).

use blyg_core::video_clips::ClipSettings;

use super::*;

/// An id in the blyg alphabet that no item has.
const NOBODY: &str = "0000000000000000000000zzzz";

/// Whether this studio records the sources an `impyrt` scope names
/// (studio 0.83, contract 7.10.0): asked of a throwaway draft naming an id
/// no item has, which such a studio lists in the create's
/// `unresolvedSources`; an older one reads the scope as an ordinary one and
/// says nothing. Deleted again.
pub(super) fn names_impyrt_sources() -> bool {
    static ANSWER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ANSWER.get_or_init(|| {
        let e = e2e();
        let text = format!(
            "{}\n\n[TK]impyrt probe ![[{NOBODY}]][=]x[/TK]",
            tag("impyrt-probe")
        );
        let (st, made) = owner(
            "POST",
            &e.url,
            "/api/items",
            Some(json!({ "mode": "blank", "contentMd": text, "kind": "fragment" })),
        );
        assert!(st == 200 || st == 201, "a draft to probe with: {st} {made}");
        let sid = made["id"].as_str().expect("its id").to_string();
        let names = made["unresolvedSources"]
            .as_array()
            .is_some_and(|a| a.iter().any(|n| n == NOBODY));
        let (st, v) = owner(
            "DELETE",
            &e.url,
            &format!("/api/items/{sid}"),
            Some(json!({ "expectedRevision": server_rev(&sid) })),
        );
        assert!((200..300).contains(&st), "deleting the probe: {st} {v}");
        if !names {
            eprintln!("this studio predates impyrt sources (contract 7.10.0)");
        }
        names
    })
}

fn skip_before_083() -> bool {
    if !names_impyrt_sources() {
        eprintln!("skipped: this studio records no impyrt sources (before 0.83)");
        return true;
    }
    false
}

/// [`client_recorded_provenance_is_disclosed`](super) on a studio that
/// records the sources an `impyrt` scope names: text generated in the app,
/// saved with its provenance, is written in the `impyrt` form, and the
/// blyg records the model and the source from the text itself. A scope
/// typed by hand in front of it, and one removed, leave the record with
/// its scope; published, the item document discloses it with its source,
/// and the HTML wraps exactly the generated span. Burrow never warns
/// before publishing it.
pub(super) fn generated_text_names_its_sources() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    {
        let ev = events.clone();
        b.set_event_sink(Box::new(move |e| ev.lock().unwrap().push(e)));
    }
    let t = tag("impyrt");
    let (_, src) = published(&b, Kind::Fragment, &format!("{t} a source"), None);
    let text =
        format!("{t}\n\n[TK]sum up ![[{src}]][=]A short summary.[/TK]\n\nA hand-written tail.");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    // A wrong-length array is refused locally, before anything is queued.
    assert!(matches!(
        b.save_with_provenance(&id, &text, &[]),
        Err(CoreError::Rejected { status: 400, .. })
    ));
    b.save_with_provenance(&id, &text, &[prov("test-model-1", &[&src])])
        .unwrap();
    let generated = format!("[TK]impyrt test-model-1 ![[{src}]][=]A short summary.[/TK]");
    let written = format!("{t}\n\n{generated}\n\nA hand-written tail.");
    assert_eq!(b.item(&id).unwrap().content_md, written, "the impyrt form");
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    assert_eq!(server_item(&sid)["contentMd"], written.as_str());
    let p = server_provenance(&sid);
    assert_eq!(p.as_array().map(Vec::len), Some(1), "{p}");
    assert_eq!(p[0]["model"], "test-model-1", "{p}");
    assert_eq!(p[0]["sources"][0]["id"], src.as_str(), "{p}");
    assert_eq!(p[0]["sources"][0]["version"], 1, "{p}");
    assert!(b.names_impyrt_sources(), "seen in the save's answer");
    assert!(b.unresolved_sources(&id).is_empty());
    let it = b.item(&id).unwrap();
    assert!(
        !b.publish_would_hide_generated(&it),
        "disclosed: nothing to warn of"
    );
    // Nor while writing: the blyg refused the provenance key, but the text
    // discloses its model and sources itself, so the no-disclosure notice
    // would be false here.
    assert!(
        !events
            .lock()
            .unwrap()
            .iter()
            .any(|e| matches!(e, CoreEvent::ProvenanceUnavailable)),
        "{:?}",
        events.lock().unwrap()
    );

    // A scope typed by hand in front of it: the record stays with its scope.
    let text2 = format!(
        "{t}\n\n[TK]note to self[=]typed by hand[/TK]\n\n{generated}\n\nA hand-written tail."
    );
    b.save(&id, &text2).unwrap();
    b.sync_now().unwrap();
    let p = server_provenance(&sid);
    assert_eq!(p.as_array().map(Vec::len), Some(2), "{p}");
    assert!(
        p[0].is_null(),
        "the hand-written scope isn't disclosed: {p}"
    );
    assert_eq!(p[1]["sources"][0]["id"], src.as_str(), "{p}");

    b.publish(&id, None).unwrap();
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    let disclosed = doc["generated"].as_array().expect("generated").clone();
    assert_eq!(disclosed.len(), 1, "{doc}");
    assert_eq!(disclosed[0]["model"], "test-model-1", "{doc}");
    assert_eq!(disclosed[0]["sources"][0]["id"], src.as_str(), "{doc}");
    let html = doc["content_html"].as_str().unwrap();
    assert_eq!(html.matches("blyg-tk-gen").count(), 1, "{html}");
    let at = html.find("blyg-tk-gen").unwrap();
    assert!(html[at..].contains("A short summary."), "{html}");
    assert!(html.find("typed by hand").unwrap() < at, "{html}");
    assert!(!doc["content_md"].as_str().unwrap().contains("[TK]"));
}

/// A name that resolves to nothing never blocks a save: the text is
/// stored, the scope names what did resolve, and the rest is listed in the
/// save's `unresolvedSources`, which Burrow keeps for the writer's note
/// until a save names only what resolves.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_name_that_resolves_to_nothing_is_a_note_not_a_refusal() {
    if skip_before_083() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("impyrt-missing");
    let (_, src) = published(&b, Kind::Fragment, &format!("{t} a source"), None);
    let page = "https://news.example.com/an-invented-page";
    let text = format!(
        "{t}\n\n[TK]impyrt e2e-model ![[{src}]] ![[{NOBODY}]] [a page]({page})[=]Words.[/TK]"
    );
    let id = b.create_draft(Kind::Fragment, &text).unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    assert_eq!(
        server_item(&sid)["contentMd"],
        text.as_str(),
        "saved as written"
    );
    assert_eq!(b.unresolved_sources(&id), vec![NOBODY.to_string()]);
    let p = server_provenance(&sid);
    let sources = p[0]["sources"].as_array().expect("recorded").clone();
    assert_eq!(sources.len(), 2, "{p}");
    assert_eq!(sources[0]["id"], src.as_str(), "{p}");
    assert_eq!(sources[1]["url"], page, "a page, as named: {p}");
    assert_eq!(
        blyg_core::impyrt::unresolved_note(&b.unresolved_sources(&id)).as_deref(),
        Some(
            "1 source named in generated text didn't resolve, so it isn't recorded: \
             0000000000000000000000zzzz"
        )
    );
    // The missing name taken out: nothing left to note.
    let fixed = text.replace(&format!(" ![[{NOBODY}]]"), "");
    b.save(&id, &fixed).unwrap();
    b.sync_now().unwrap();
    assert!(b.unresolved_sources(&id).is_empty());
    // Straight through the API, as the studio's own editor saves.
    let (st, v) = owner(
        "PATCH",
        &e2e().url,
        &format!("/api/items/{sid}"),
        Some(json!({ "contentMd": text, "expectedRevision": server_rev(&sid) })),
    );
    assert_eq!(st, 200, "{v}");
    assert_eq!(v["unresolvedSources"], json!([NOBODY]), "{v}");
}

/// A name keeps the version it was first recorded at: the source
/// republished as v2, the draft edited around the scope, and the record
/// still says v1 (studio#211 law 3).
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_named_source_keeps_its_first_version() {
    if skip_before_083() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("impyrt-version");
    let (src_id, src) = published(&b, Kind::Fragment, &format!("{t} a source"), None);
    let text = format!("{t}\n\n[TK]impyrt e2e-model ![[{src}]][=]Words.[/TK]");
    let id = b.create_draft(Kind::Fragment, &text).unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    assert_eq!(server_provenance(&sid)[0]["sources"][0]["version"], 1);
    b.save(&src_id, &format!("{t} a source, revised")).unwrap();
    b.sync_now().unwrap();
    assert_eq!(b.publish(&src_id, None).unwrap().version, 2);
    b.save(&id, &format!("{text}\n\nMore by hand.")).unwrap();
    b.sync_now().unwrap();
    let p = server_provenance(&sid);
    assert_eq!(p[0]["sources"][0]["version"], 1, "kept at v1: {p}");
}

/// The clip settings (studio 0.81-0.82): read with the rest of the
/// settings; a write is partial (one key moves, the other and every other
/// setting stay); the ceiling is the blyg's alone.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn clip_settings_read_and_write_partially() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    b.sync_now().unwrap();
    let Some(was) = b.video_clip_settings().unwrap() else {
        eprintln!("skipped: this studio has no video clips (before 0.81)");
        return;
    };
    let e = e2e();
    let raw = conforms("GET", &e.url, "/api/settings");
    assert_eq!(raw["videoClipMb"].as_u64(), was.mb.map(u64::from), "{raw}");
    assert_eq!(
        raw["videoClipsMax"].as_u64(),
        was.max.map(u64::from),
        "{raw}"
    );
    assert_eq!(
        raw["videoClipMbCeiling"].as_u64(),
        was.ceiling.map(u64::from),
        "{raw}"
    );
    let ceiling = was.ceiling.expect("0.82 serves the ceiling");
    let title = raw["title"].clone();
    let mb = if was.mb == Some(9) { 8 } else { 9 };
    let saved = b
        .save_video_clip_settings(&ClipSettings {
            mb: Some(mb),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(saved.mb, Some(mb));
    assert_eq!(saved.max, was.max, "the other clip setting stays");
    let after = conforms("GET", &e.url, "/api/settings");
    assert_eq!(after["title"], title, "every other setting stays");
    // Over the ceiling: the studio refuses it, so Burrow doesn't send it.
    let (st, v) = owner(
        "PATCH",
        &e.url,
        "/api/settings",
        Some(json!({ "videoClipMb": ceiling + 1 })),
    );
    assert_eq!(st, 400, "{v}");
    let over = ClipSettings {
        mb: Some(ceiling + 1),
        ceiling: Some(ceiling),
        ..Default::default()
    };
    assert!(
        b.save_video_clip_settings(&over).is_err(),
        "nothing to send"
    );
    b.save_video_clip_settings(&ClipSettings {
        mb: was.mb,
        max: was.max,
        ceiling: None,
    })
    .unwrap();
}

/// A tiny MP4 as the studio sniffs one: an ISO BMFF `ftyp` box.
fn tiny_mp4(t: &str) -> Vec<u8> {
    let mut v = vec![0, 0, 0, 24];
    v.extend_from_slice(b"ftypisom\0\0\x02\0isomiso2");
    v.extend_from_slice(t.as_bytes());
    v
}

/// A tiny JPEG: SOI, then an APP0 marker.
const JPEG: &[u8] = &[
    0xff, 0xd8, 0xff, 0xe0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0, 0xff, 0xd9,
];

/// A clip uploads like an image, with its poster (studio 0.81-0.82):
/// stored at `….p.mp4`, its poster at `….p.jpg`, and a post placing it
/// publishes a player naming the poster. A clip over the size setting is
/// refused here, before any of it is sent.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_clip_uploads_with_its_poster() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    b.sync_now().unwrap();
    let Some(s) = b.video_clip_settings().unwrap() else {
        eprintln!("skipped: this studio has no video clips (before 0.81)");
        return;
    };
    if s.max == Some(0) {
        eprintln!("skipped: clips are turned off on this blyg");
        return;
    }
    let t = tag("clip");
    // `POST /api/media` with the clip as "file" and its "poster" part.
    let m = b
        .upload_clip(tiny_mp4(&t), Some(JPEG.to_vec()))
        .expect("the clip goes up");
    assert_eq!(m.mime, "video/mp4");
    assert!(m.url.ends_with(".p.mp4"), "a clip with a poster: {}", m.url);
    let text = format!("{t}\n\n![a walk]({})", m.url);
    let (_, sid) = published(&b, Kind::Fragment, &text, None);
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    let html = doc["content_html"].as_str().unwrap();
    assert!(html.contains("<video "), "{html}");
    assert!(html.contains(".p.jpg\""), "the poster is named: {html}");
    assert!(html.contains("preload=\"metadata\""), "{html}");
    let poster = public_get(&format!(
        "{}/{}",
        e.url,
        html.split("poster=\"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .unwrap()
            .trim_start_matches(&e.url)
            .trim_start_matches('/')
    ));
    assert_eq!(poster.0, 200, "the poster is served with its clip");

    // Over the setting: refused before it's sent.
    let mb = s.mb.unwrap_or(7) as usize;
    let mut big = tiny_mp4(&t);
    big.resize(mb * 1024 * 1024 + 1, 0);
    match b.upload_clip(big, None) {
        Err(CoreError::Rejected { message, .. }) => {
            assert_eq!(message, format!("a clip may be at most {mb} MB"))
        }
        other => panic!("over the size: {:?}", other.map(|m| m.url)),
    }
}

/// An item is dated from its first publish (studio 0.82.3): a draft
/// started earlier takes the publish's time as its `created`, and Burrow
/// holds the blyg's date once it has synced, so your post sorts and shows
/// where the blyg puts it.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_post_is_dated_from_its_first_publish() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("dated");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    let started = server_item(&sid)["created"].as_str().unwrap().to_string();
    b.publish(&id, None).unwrap();
    let server = server_item(&sid);
    let created = server["created"].as_str().unwrap().to_string();
    if created == started {
        eprintln!("skipped: this studio dates a post from its draft (before 0.82.3)");
        return;
    }
    // Both are the studio's own `…Z` times, so they compare as text.
    assert!(created > started, "{created} after {started}");
    b.sync_now().unwrap();
    assert_eq!(
        b.item(&id).unwrap().created,
        created,
        "held as the blyg dates it"
    );
    // A second version keeps the date.
    b.save(&id, &format!("{t} revised")).unwrap();
    b.sync_now().unwrap();
    b.publish(&id, None).unwrap();
    b.sync_now().unwrap();
    assert_eq!(server_item(&sid)["created"], created.as_str());
    assert_eq!(b.item(&id).unwrap().created, created);
}
