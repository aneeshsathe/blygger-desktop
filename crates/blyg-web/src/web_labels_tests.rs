//! --- parity labels --- The web app says what blygger-studio 0.83 says
//! (other repo: blygger-studio), in the web app's own sentence case, where
//! no recorded decision keeps Burrow's word (Reply for stub, Saved, Agentic
//! feed, the name Burrow, "post" for the studio's "item"; `docs/SPEC.md`,
//! "Plain labels"). The desktop's Blyg › Responses is the screen of
//! responses to your posts; Reading's Mentions source stays Mentions.
//!
//! Each pair is the studio's word and the web's old one, read in the
//! sources the page is drawn from.

use serde_json::{Value, json};

use crate::Burrow;
use crate::parity::filters::PostFilter;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";

const HUB: &str = include_str!("../www/hub.js");
const READING: &str = include_str!("../www/web-reading.js");
const PARITY: &str = include_str!("../www/parity.js");
const DESK: &str = include_str!("../www/desk.js");
const PHONE: &str = include_str!("../www/phone.js");
const KEYS: &str = include_str!("../www/keys.js");
const HTML: &str = include_str!("../www/index.html");
const WRITING: &str = include_str!("../www/writing.js");

const PAGE: &[(&str, &str)] = &[
    ("hub.js", HUB),
    ("web-reading.js", READING),
    ("parity.js", PARITY),
    ("desk.js", DESK),
    ("phone.js", PHONE),
    ("keys.js", KEYS),
    ("index.html", HTML),
    ("writing.js", WRITING),
];

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

fn has(file: &str, src: &str, want: &str) {
    assert!(src.contains(want), "{file} should say {want:?}");
}

fn nowhere(old: &str) {
    for (file, src) in PAGE {
        assert!(!src.contains(old), "{file} still says {old:?}");
    }
}

/// Studio `components.tsx:189` "responses", `catalog.tsx:704` inbound /
/// outbound. The web's "@ Mentions" screen was that screen.
#[test]
fn the_responses_screen_is_called_responses_with_inbound_and_outbound() {
    has("hub.js", HUB, "row('mentions', '↩', 'Responses',");
    has("web-reading.js", READING, "mentions: 'Responses'");
    has(
        "web-reading.js",
        READING,
        r#"<button type="button" data-go="mentions"><span aria-hidden="true">↩</span> Responses</button>"#,
    );
    has(
        "index.html",
        HTML,
        r#"<button type="button" data-go="mentions"><span aria-hidden="true">↩</span> Responses</button>"#,
    );
    has(
        "web-reading.js",
        READING,
        r#"<div class="wr-h">Inbound</div>"#,
    );
    has(
        "web-reading.js",
        READING,
        r#"<div class="wr-h">Outbound</div>"#,
    );
    nowhere("@ Mentions");
    nowhere("Responses to your posts</div>");
    nowhere("What you sent");
    nowhere("'Mentions', 'Responses to your posts");
}

/// Studio `more.tsx:80` "client access", `authorizations.tsx:23-43`.
#[test]
fn client_access_and_its_manual_token_take_the_studios_words() {
    has("hub.js", HUB, "row('access', '🔑', 'Client access',");
    has("parity.js", PARITY, "access: 'Client access'");
    has(
        "parity.js",
        PARITY,
        r#"<div class="wr-h">Authorizations</div>"#,
    );
    has(
        "parity.js",
        PARITY,
        r#"<div class="wr-h">Create a manual token</div>"#,
    );
    has("parity.js", PARITY, ">Create token</button>");
    has("parity.js", PARITY, "'Revoke all client access'");
    nowhere("Access tokens");
    nowhere("Make a token");
    nowhere("Make token");
}

/// Studio `reading.tsx:1645-1652` resync, "resynced · N changed";
/// `reading.tsx:2219` "resync all feeds".
#[test]
fn a_subscription_is_resynced() {
    has("web-reading.js", READING, ">Resync</button>");
    has("web-reading.js", READING, ">Resync all feeds</button>");
    nowhere(">Read again</button>");
    nowhere("Check all now");
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let d = v(b.wr_done(
        "resync",
        r#"{"id":"a"}"#,
        200,
        &json!({ "changed": 3 }).to_string(),
        NOW,
    ));
    assert_eq!(d["toast"], "Resynced · 3 changed");
}

/// Studio `catalog.tsx:213` "create hopper"; `authoring.tsx:2534,2639`,
/// `reading.tsx:615,970` "add to hopper…".
#[test]
fn hoppers_are_created_and_added_to() {
    has("web-reading.js", READING, ">Create hopper</button>");
    nowhere(r#"class="wr-btn pri">Make</button>"#);
    has(
        "index.html",
        HTML,
        r#"><span aria-hidden="true">⊕</span> Add to hopper…</button>"#,
    );
    has("index.html", HTML, "<h4>⊕ Add to hopper</h4>");
    has("desk.js", DESK, "<h4>⊕ Add to hopper</h4>");
    nowhere("Put it in a hopper");
    nowhere(">⊕ Hopper</button>");
}

/// Studio `reading.tsx:674` "copy [[id]]": the web's "[[ Copy link" put
/// the post's `[[id | label]]` on the clipboard, which is that, not the
/// studio's "copy url" (`reading.tsx:680`, the address).
#[test]
fn the_link_markup_is_copied_as_copy_id() {
    has("index.html", HTML, ">Copy [[id]]</button>");
    has("desk.js", DESK, "'Copied [[id]] · paste it into a post'");
    has("phone.js", PHONE, "'Copied [[id]] · paste it into a post'");
    nowhere("[[ Copy link");
    nowhere("Link copied");
}

/// Studio `discard-offer.ts:10` "discard draft" / "discard changes",
/// `authoring.tsx:2395` "Discard this draft? It was never published."
#[test]
fn a_never_published_draft_is_discarded() {
    has("desk.js", DESK, "'✕ Discard draft…'");
    has("keys.js", KEYS, "'discard draft'");
    has("keys.js", KEYS, "'discard changes'");
    nowhere("Delete draft");
    nowhere("delete draft");
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.live_items(
        &json!([{
            "id": "aaaaaaaaaaaaaaaaaaaaaaaaaa", "revision": 3, "kind": "fragment",
            "status": "draft", "created": "2026-11-01T10:00:00Z",
            "updated": "2026-11-05T10:00:00Z", "version": 0,
            "contentMd": "A draft about tides", "dirty": false, "stubOf": null,
            "forkedFrom": null, "provenance": [], "responses": "default",
            "highlight": "default"
        }])
        .to_string(),
    );
    let id = b
        .store
        .by_server("aaaaaaaaaaaaaaaaaaaaaaaaaa")
        .unwrap()
        .0
        .clone();
    b.open(&id);
    let ask = v(b.delete_check());
    assert_eq!(ask["title"], "Discard this draft? It was never published.");
    let menu = v(b.w_post_menu());
    let labels: Vec<&str> = menu["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["label"].as_str().unwrap())
        .collect();
    assert!(labels.contains(&"Discard draft…"), "{labels:?}");
    // Its confirmation's button names the act, as the studio's does, so
    // it isn't the same "Discard" as Discard changes' sheet.
    assert_eq!(ask["ok"], "Discard draft");
    has("desk.js", DESK, "<kbd>⏎</kbd> ${esc(o.ok.toLowerCase())}");
    has(
        "writing.js",
        WRITING,
        r#"data-x="yes">${esc(o.ok)}</button>"#,
    );
}

/// Studio `authoring.tsx:1093` "unpublished changes".
#[test]
fn the_posts_filter_names_unpublished_changes() {
    assert_eq!(PostFilter::Changes.label(), "Unpublished changes");
    assert_eq!(PostFilter::Changes.key(), "changes", "the key stays");
}

/// Studio `authoring.tsx:2950-2958`: the field is the "edit note".
#[test]
fn the_publish_note_is_the_edit_note() {
    has(
        "desk.js",
        DESK,
        r#"placeholder="What changed? (optional edit note)" aria-label="Edit note""#,
    );
    has(
        "index.html",
        HTML,
        r#"placeholder="What changed? (optional edit note)""#,
    );
    has(
        "parity.js",
        PARITY,
        r#"<label class="wr-field">Edit note <input name="updnote""#,
    );
    nowhere("Version note");
    nowhere("A note for this version (optional)");
}
