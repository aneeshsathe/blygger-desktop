//! --- web reading --- The studio's reading screens the web lacked (parity
//! audit against studio 0.83, WP7), driven as their `www/*.js` panels drive
//! them, with the blyg's answers written out by hand in contract 7.10.0's
//! shapes: Catch up, Signals, the Address book, Count an entry as read, a
//! post's own choice of responses and its "Linked from" notices, and the
//! Agentic feed's prompt.

use serde_json::{Value, json};

use super::tests::{NOW, own, v};
use crate::Burrow;

const BASE: &str = "https://blyg.example.com";
const RUE: &str = "https://rue.blyg.example.com/";
const ADA: &str = "https://ada.blyg.example.com/";
const LIN: &str = "https://lin.blyg.example.com/";
const R1: &str = "01k2rve0chan0a000000000001";
const A1: &str = "01k2ada0chan0b000000000001";
const L1: &str = "01k211n0chan0c000000000001";
const GONE: &str = "01k2kt00chan0g000000000001";

fn caps(ops: &[&str]) -> String {
    json!({
        "contractVersion": "7.10.0",
        "endpoints": { "publicBase": BASE, "studio": "/studio", "api": "/api", "issuer": BASE, "mcp": "/mcp", "media": "/media" },
        "operations": ops,
        "extensions": [],
    })
    .to_string()
}

/// A `GET /api/reading` row (contract 7.10 `ReadingEntry.imported`, flat
/// as the web reads it) by `who`, on day `day` of October.
fn row(sub: &str, rid: &str, origin: &str, who: &str, day: u32, md: &str, quotes: Value) -> Value {
    json!({
        "subscriptionId": sub, "remoteId": rid, "subscriptionTitle": format!("{who}'s blyg"),
        "origin": origin, "kind": "thread", "version": 1,
        "created": format!("2026-10-{day:02}T09:00:00Z"), "updated": format!("2026-10-{day:02}T09:00:00Z"),
        "observedAt": "2026-11-01T00:00:00Z", "contentMd": md, "contentHtml": "",
        "author": { "name": who }, "readVersion": null, "hoppers": [],
        "transclusions": quotes,
    })
}

/// Rue wrote first; Ada quoted Rue; Lin quoted Ada, and a post Lin's
/// blyg cited but this browser doesn't hold.
fn conversation(ops: &[&str]) -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let rows = json!([
        row("rue", R1, RUE, "Rue", 1, "Tides rise at noon.", json!([])),
        row(
            "ada",
            A1,
            ADA,
            "Ada",
            2,
            &format!("![[{R1}]]\n\nAnd fall by dusk.<script>alert(1)</script>"),
            json!([{ "id": R1, "origin": RUE, "version": 1 }]),
        ),
        row(
            "lin",
            L1,
            LIN,
            "Lin",
            3,
            &format!("![[{A1}]]\n\n![[{GONE}]]\n\nSo the harbour empties."),
            json!([
                { "id": A1, "origin": ADA, "version": 1 },
                { "id": GONE, "origin": "https://kit.blyg.example.com/", "version": 2,
                  "cited": { "author": "Kit", "excerpt": "Boats wait for the tide." } },
            ]),
        ),
    ]);
    b.live_reading(&rows.to_string(), "[]");
    b.wr_loaded("capabilities", &caps(ops));
    b
}

fn key(sub: &str, rid: &str) -> String {
    format!("{sub}|{rid}")
}

// ------------------------------------------------------------ catch up

#[test]
fn catch_up_is_offered_on_a_post_that_draws_on_another() {
    let b = conversation(&[]);
    assert!(b.cu_offered(&key("lin", L1)));
    assert!(b.cu_offered(&key("ada", A1)));
    assert!(!b.cu_offered(&key("rue", R1)), "draws on nothing");
    assert!(!b.cu_offered("nobody|none"));
}

#[test]
fn catch_up_lays_the_conversation_out_oldest_first() {
    let b = conversation(&[]);
    let c = v(b.cu_view(&key("lin", L1), false));
    assert_eq!(c["found"], true);
    let e = c["entries"].as_array().unwrap();
    let who: Vec<&str> = e.iter().map(|e| e["who"].as_str().unwrap()).collect();
    // The post not held has no date: before the dated ones, as the desktop
    // orders it (`blyg_core::catchup::build`); the starting post last.
    assert_eq!(who, ["Kit", "Rue", "Ada", "Lin"]);
    assert_eq!(c["span"], "Kit → Lin");
    assert_eq!(e[3]["start"], true);
    assert_eq!(e[3]["link"], "you're here");
    assert_eq!(e[1]["link"], "quoted by Ada");
    assert_eq!(e[1]["day"], "2026-10-01");
    // Each card its own words: Ada's quote of Rue is a marker, not Rue
    // again; the HTML is cleaned (someone else's words become innerHTML).
    assert_eq!(e[2]["kind"], "own");
    let ada = e[2]["html"].as_str().unwrap();
    assert!(ada.contains("↪ quotes Rue"), "{ada}");
    assert!(ada.contains("And fall by dusk."), "{ada}");
    assert!(!ada.contains("<script"), "{ada}");
    assert!(!ada.contains("Tides rise"), "{ada}");
    // A held post opens in the reader; Kit's, not held, shows what Lin's
    // post cited of it, as text.
    assert_eq!(e[2]["key"], key("ada", A1));
    assert_eq!(e[0]["kind"], "cited");
    assert_eq!(e[0]["text"], "Boats wait for the tide.");
    assert!(e[0]["key"].is_null());
    assert_eq!(c["truncated"], false);
}

#[test]
fn catch_up_on_a_post_not_held_says_so() {
    let b = conversation(&[]);
    assert_eq!(v(b.cu_view("nobody|none", false))["found"], false);
}

#[test]
fn catch_ups_summary_is_the_blygs_where_it_offers_one() {
    let b = conversation(&[]);
    let k = key("lin", L1);
    assert_eq!(v(b.cu_view(&k, false))["summary"]["offered"], false);
    assert!(v(b.cu_summary_request(&k))["error"].is_string());

    let mut b = conversation(&["summarizeCatchUp"]);
    assert_eq!(v(b.cu_view(&k, false))["summary"]["offered"], true);
    // Not for the whole conversation: the blyg summarizes what the post quotes.
    assert_eq!(v(b.cu_view(&k, true))["summary"]["offered"], false);
    let r = v(b.cu_summary_request(&k));
    assert_eq!(r["req"]["method"], "POST");
    assert_eq!(r["req"]["path"], "/api/helpers/catch-up-summary");
    assert_eq!(r["req"]["body"], json!({ "sub": "lin", "remoteId": L1 }));
    let answer = json!({
        "summary": "Rue saw the tide rise; Ada and Lin followed it out.",
        "model": "sample-model", "at": "2026-11-06T12:00:00Z",
        "sources": [{ "id": R1, "version": 1, "origin": RUE }], "cached": true,
    });
    let out = v(b.cu_summary_answer(&k, 200, &answer.to_string()));
    assert!(out["error"].is_null(), "{out}");
    let s = &v(b.cu_view(&k, false))["summary"];
    assert_eq!(s["state"], "done");
    assert_eq!(
        s["text"],
        "Rue saw the tide rise; Ada and Lin followed it out."
    );
    let foot = s["foot"].as_str().unwrap();
    assert!(foot.contains("sample-model"), "{foot}");
    assert!(foot.contains("kept from before"), "{foot}");
    // Refused: said, and asked again next time.
    let mut b = conversation(&["summarizeCatchUp"]);
    let out = v(b.cu_summary_answer(
        &k,
        409,
        r#"{"code":"conflict","message":"Nothing to summarize"}"#,
    ));
    assert!(out["error"].is_string());
    assert_eq!(v(b.cu_view(&k, false))["summary"]["state"], "failed");
}

// ------------------------------------------------------------ signals

fn thumb(rid: &str, t: i8, label: Option<&str>, sub: Option<&str>) -> Value {
    json!({ "thumb": t, "at": "2026-11-05T10:00:00Z", "origin": RUE, "remoteId": rid,
            "subscriptionId": sub, "label": label, "labelHtml": label.map(|l| format!("<em>{l}</em>")) })
}

#[test]
fn signals_follow_the_operations_the_blyg_lists() {
    let b = conversation(&[]);
    assert_eq!(v(b.sig_view("liked"))["state"], "unsupported");
    let b = conversation(&["listThumbs", "listInteractions", "getSignalSummary"]);
    assert_eq!(v(b.sig_view("liked"))["state"], "loading");
    // The demo has no blyg to keep them.
    assert_eq!(v(Burrow::new(NOW, None).sig_view("liked"))["state"], "demo");
}

#[test]
fn signals_list_your_thumbs_a_page_at_a_time() {
    let mut b = conversation(&["listThumbs", "listInteractions", "getSignalSummary"]);
    let r = v(b.sig_request("liked", false));
    assert_eq!(r["req"]["method"], "GET");
    assert_eq!(r["req"]["path"], "/api/thumbs?thumb=1&limit=50");
    assert_eq!(
        v(b.sig_request("disliked", false))["req"]["path"],
        "/api/thumbs?thumb=-1&limit=50"
    );
    let page = json!({ "items": [thumb(R1, 1, Some("Tides rise"), Some("rue")), thumb(A1, 1, None, None)],
                       "page": { "limit": 50, "nextCursor": "c2" } });
    assert_eq!(
        v(b.sig_loaded("liked", false, 200, &page.to_string()))["n"],
        2
    );
    let view = v(b.sig_view("liked"));
    assert_eq!(view["state"], "ready");
    assert_eq!(view["more"], true);
    let rows = view["rows"].as_array().unwrap();
    assert_eq!(rows[0]["label"], "Tides rise");
    assert_eq!(rows[0]["sub"], "rue", "still followed: it opens the source");
    assert_eq!(rows[0]["host"], "rue.blyg.example.com");
    assert_eq!(rows[0]["when"], "5 Nov 2026");
    // No label: host · the id's start, as the studio and the desktop say it.
    assert_eq!(rows[1]["label"], "rue.blyg.example.com · 01k2ada0");
    assert!(rows[1]["sub"].is_null());
    // The plain label only: labelHtml is the target's markup.
    assert!(!b.sig_view("liked").contains("<em>"));
    // The next page goes on from the cursor and adds to the list.
    assert_eq!(
        v(b.sig_request("liked", true))["req"]["path"],
        "/api/thumbs?thumb=1&limit=50&cursor=c2"
    );
    let last = json!({ "items": [thumb(L1, 1, Some("Harbour"), Some("lin"))],
                       "page": { "limit": 50, "nextCursor": null } });
    b.sig_loaded("liked", true, 200, &last.to_string());
    let view = v(b.sig_view("liked"));
    assert_eq!(view["rows"].as_array().unwrap().len(), 3);
    assert_eq!(view["more"], false);
    // A first page again starts the list over.
    b.sig_loaded("liked", false, 200, &last.to_string());
    assert_eq!(v(b.sig_view("liked"))["rows"].as_array().unwrap().len(), 1);
    // Nothing yet: the studio's words.
    b.sig_loaded(
        "disliked",
        false,
        200,
        r#"{"items":[],"page":{"limit":50,"nextCursor":null}}"#,
    );
    let empty = v(b.sig_view("disliked"));
    assert_eq!(
        empty["empty"],
        "Nothing marked less like this yet. Use Less like this (👎) on a post you’re reading."
    );
}

#[test]
fn signals_tabs_are_the_studios_with_their_counts() {
    let mut b = conversation(&["listThumbs", "listInteractions", "getSignalSummary"]);
    assert_eq!(
        v(b.sig_request("summary", false))["req"]["path"],
        "/api/signals/summary"
    );
    b.sig_loaded(
        "summary",
        false,
        200,
        r#"{"liked":3,"disliked":1,"activity":7}"#,
    );
    let tabs = v(b.sig_view("disliked"))["tabs"].clone();
    let tabs: Vec<(String, u64, bool)> = tabs
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["label"].as_str().unwrap().to_string(),
                t["n"].as_u64().unwrap(),
                t["on"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        tabs,
        [
            ("More like this".to_string(), 3, false),
            ("Less like this".to_string(), 1, true),
            ("Activity".to_string(), 7, false),
        ]
    );
}

#[test]
fn signals_activity_says_what_you_did() {
    let mut b = conversation(&["listThumbs", "listInteractions", "getSignalSummary"]);
    assert_eq!(
        v(b.sig_request("activity", false))["req"]["path"],
        "/api/interactions?limit=50"
    );
    let page = json!({ "items": [
        { "id": 2, "at": "2026-11-05T10:00:00Z", "kind": "hopper_add", "origin": RUE, "remoteId": R1,
          "version": 1, "ownItemId": null, "ownVersion": null, "hopperId": "h1", "hopperName": "Garden",
          "backfilled": false, "subscriptionId": "rue", "label": "Tides rise", "labelHtml": null },
        { "id": 1, "at": "2026-11-04T10:00:00Z", "kind": "quote", "origin": ADA, "remoteId": A1,
          "version": 1, "ownItemId": "p000000000000000000000000p", "ownVersion": 2, "hopperId": null,
          "hopperName": null, "backfilled": true, "subscriptionId": null, "label": null, "labelHtml": null },
        { "id": 0, "at": "2026-11-03T10:00:00Z", "kind": "something_new", "origin": ADA, "remoteId": A1,
          "version": null, "ownItemId": null, "ownVersion": null, "hopperId": null,
          "hopperName": null, "backfilled": false, "subscriptionId": null, "label": null, "labelHtml": null },
    ], "page": { "limit": 50, "nextCursor": null } });
    assert_eq!(
        v(b.sig_loaded("activity", false, 200, &page.to_string()))["n"],
        3
    );
    let rows = v(b.sig_view("activity"))["rows"].clone();
    assert_eq!(rows[0]["what"], "added to hopper “Garden”");
    assert_eq!(rows[1]["what"], "quoted in your post");
    assert_eq!(rows[1]["own"], "p000000000000000000000000p");
    assert_eq!(rows[1]["note"], "from earlier records");
    assert_eq!(
        rows[2]["what"], "did something",
        "a kind this Burrow doesn't know"
    );
    // Refused: said, nothing kept.
    let mut b = conversation(&["listThumbs", "listInteractions", "getSignalSummary"]);
    assert_eq!(
        v(b.sig_loaded("activity", false, 401, "{}"))["code"],
        "unauthorized"
    );
    assert_eq!(v(b.sig_view("activity"))["state"], "error");
}

// ------------------------------------------------------------ address book

fn contact(id: &str, handle: &str, name: &str, url: &str) -> Value {
    json!({ "id": id, "handle": handle, "name": name, "url": url,
            "ids": [{ "id": "https://social.example.com/@lin", "provenance": "self" },
                    { "id": "https://other.example.com/lin", "provenance": "entered" }],
            "created": "2026-11-01T10:00:00Z", "updated": "2026-11-01T10:00:00Z" })
}

#[test]
fn the_address_book_lists_your_contacts() {
    let mut b = conversation(&["listContacts"]);
    assert_eq!(v(b.ab_view())["state"], "loading");
    let body = json!({ "contacts": [contact("c1", "lin", "Lin Okafor", LIN),
                                    contact("c2", "rue", "Rue", RUE)] });
    assert_eq!(v(b.ab_loaded(200, &body.to_string()))["n"], 2);
    let view = v(b.ab_view());
    assert_eq!(view["state"], "ready");
    assert_eq!(view["rows"][0]["handle"], "lin");
    assert_eq!(view["rows"][0]["name"], "Lin Okafor");
    assert_eq!(view["rows"][0]["url"], LIN);
    assert_eq!(
        view["rows"][0]["checked"], 1,
        "self and bound ids, not entered ones"
    );
    // The @ list while writing reads the same book.
    assert!(b.w_contacts_read());
    // A blyg without one; one that doesn't list it; the demo.
    let mut b = conversation(&["listContacts"]);
    b.ab_loaded(404, "{}");
    assert_eq!(v(b.ab_view())["state"], "unsupported");
    assert_eq!(v(conversation(&[]).ab_view())["state"], "unsupported");
    assert_eq!(v(Burrow::new(NOW, None).ab_view())["state"], "demo");
}

#[test]
fn adding_a_contact_is_checked_as_the_studio_checks_it() {
    let mut b = conversation(&["listContacts"]);
    b.ab_loaded(200, r#"{"contacts":[]}"#);
    assert!(v(b.ab_add_request("", "Lin", LIN))["error"].is_string());
    assert!(v(b.ab_add_request("-lin", "Lin", LIN))["error"].is_string());
    assert!(v(b.ab_add_request("lin", "Lin", "http://lin.blyg.example.com/"))["error"].is_string());
    let r = v(b.ab_add_request(" @lin ", " Lin Okafor ", LIN));
    assert_eq!(r["req"]["method"], "POST");
    assert_eq!(r["req"]["path"], "/api/contacts");
    assert_eq!(
        r["req"]["body"],
        json!({ "handle": "lin", "name": "Lin Okafor", "url": LIN })
    );
    let made = contact("c1", "lin", "Lin Okafor", LIN);
    let out = v(b.ab_added(200, &made.to_string()));
    assert_eq!(out["toast"], "Added @lin to your address book");
    // Then the studio reads the person's page (best effort).
    assert_eq!(out["resolve"]["method"], "POST");
    assert_eq!(out["resolve"]["path"], "/api/contacts/c1/resolve");
    assert_eq!(v(b.ab_view())["rows"][0]["handle"], "lin");
    // A handle already taken: the studio's refusal, said.
    let taken = v(b.ab_added(
        409,
        r#"{"code":"conflict","message":"@lin is already in your address book"}"#,
    ));
    assert!(taken["error"].as_str().unwrap().contains("@lin"));
    assert_eq!(v(b.ab_view())["rows"].as_array().unwrap().len(), 1);
}

#[test]
fn removing_a_contact_is_asked_first() {
    let mut b = conversation(&["listContacts"]);
    let body = json!({ "contacts": [contact("c1", "lin", "Lin Okafor", LIN)] });
    b.ab_loaded(200, &body.to_string());
    let row = &v(b.ab_view())["rows"][0];
    assert_eq!(row["ask"], "Remove @lin");
    assert_eq!(row["confirm"], "Remove @lin? Press again to remove");
    let r = v(b.ab_remove_request("c1"));
    assert_eq!(r["req"]["method"], "DELETE");
    assert_eq!(r["req"]["path"], "/api/contacts/c1");
    // Refused: kept.
    assert!(v(b.ab_removed("c1", 403, r#"{"message":"no"}"#))["error"].is_string());
    assert_eq!(v(b.ab_view())["rows"].as_array().unwrap().len(), 1);
    let out = v(b.ab_removed("c1", 204, ""));
    assert_eq!(out["toast"], "Removed @lin");
    assert_eq!(out["sub"], "Posts already published keep the link");
    assert_eq!(v(b.ab_view())["rows"], json!([]));
}

// ------------------------------------------------------------ count as read

fn unread(b: &Burrow) -> u64 {
    v(b.reading_view(NOW, "", false))["unread"]
        .as_u64()
        .unwrap()
}

#[test]
fn count_as_read_is_the_blygs_setting() {
    let mut b = conversation(&[]);
    assert_eq!(v(b.cr_view())["known"], false);
    b.wr_loaded(
        "settings",
        r#"{"acceptMentions":true,"readerMarkRead":"opened"}"#,
    );
    let view = v(b.cr_view());
    assert_eq!(view["known"], true);
    assert_eq!(view["served"], true);
    assert_eq!(view["title"], "Count an entry as read");
    let opts: Vec<(String, bool)> = view["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["label"].as_str().unwrap().into(),
                o["on"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        opts,
        [
            ("When I see it".to_string(), false),
            ("When I open it".to_string(), true),
            ("Only when I mark it".to_string(), false),
        ]
    );
    let r = v(b.cr_choose("never"));
    assert_eq!(r["req"]["method"], "PATCH");
    assert_eq!(r["req"]["path"], "/api/settings");
    assert_eq!(r["req"]["body"], json!({ "readerMarkRead": "never" }));
    assert!(v(b.cr_choose("sometimes"))["error"].is_string());
    let out = v(b.cr_answer(200, r#"{"readerMarkRead":"never"}"#));
    assert!(out["saved"].is_string());
    assert_eq!(v(b.cr_view())["value"], "never");
    // Refused: the blyg's word stands.
    assert!(v(b.cr_answer(403, r#"{"message":"no"}"#))["error"].is_string());
    assert_eq!(v(b.cr_view())["value"], "never");
}

#[test]
fn only_when_i_mark_it_leaves_an_opened_post_unread() {
    let mut b = conversation(&[]);
    b.wr_loaded("settings", r#"{"readerMarkRead":"never"}"#);
    let before = unread(&b);
    assert!(before > 0);
    b.open_reading(&key("rue", R1), NOW);
    assert_eq!(unread(&b), before, "opening it doesn't count");
    // When I open it: it does.
    b.wr_loaded("settings", r#"{"readerMarkRead":"opened"}"#);
    b.open_reading(&key("rue", R1), NOW);
    assert_eq!(unread(&b), before - 1);
}

#[test]
fn a_blyg_without_the_setting_isnt_sent_it() {
    let mut b = conversation(&[]);
    b.wr_loaded("settings", r#"{"acceptMentions":true}"#);
    let view = v(b.cr_view());
    assert_eq!(view["known"], true);
    assert_eq!(view["served"], false);
    assert!(v(b.cr_choose("never"))["error"].is_string());
}

// ------------------------------------------------------------ responses

const POST: &str = "p000000000000000000000000p";

fn mention(id: &str, relation: &str, at: &str) -> Value {
    json!({ "id": id, "targetItemId": POST, "status": "verified", "relation": relation,
            "source": format!("https://rue.blyg.example.com/t/{id}"), "sourceOrigin": RUE,
            "firstSeen": at, "hidden": false })
}

#[test]
fn a_posts_links_are_listed_apart_under_linked_from() {
    let mut b = own(&[]);
    b.wr_loaded(
        "mentions",
        &json!([
            mention("m2", "link", "2026-11-06T10:00:00Z"),
            mention("m1", "stub", "2026-11-05T10:00:00Z"),
        ])
        .to_string(),
    );
    let g = &v(b.wr_mentions_view(NOW))["groups"][0];
    let rows = g["rows"].as_array().unwrap();
    assert_eq!(rows[0]["notice"], false);
    assert_eq!(
        rows[1]["notice"], true,
        "a link notice comes after the responses"
    );
    assert_eq!(g["linkedFrom"], "Linked from");
    assert_eq!(g["notices"], "only you see these");
}

#[test]
fn a_post_chooses_its_own_responses() {
    let mut b = own(&[]);
    b.wr_loaded(
        "mentions",
        &json!([mention("m1", "stub", "2026-11-05T10:00:00Z")]).to_string(),
    );
    let g = &v(b.wr_mentions_view(NOW))["groups"][0];
    assert_eq!(g["item"], POST);
    let r = &g["responses"];
    assert_eq!(r["label"], "On the post's page:");
    let opts: Vec<(String, String, bool)> = r["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["label"].as_str().unwrap().into(),
                o["mode"].as_str().unwrap().into(),
                o["on"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(opts[0], ("Show".into(), "show".into(), false));
    assert_eq!(opts[1], ("Hide".into(), "hide".into(), false));
    assert_eq!(opts[2].1, "default");
    assert!(opts[2].0.starts_with("Site default ("), "{}", opts[2].0);
    assert!(opts[2].2, "the post follows the site setting");

    let req = v(b.rs_set_request(POST, "show"));
    assert_eq!(req["req"]["method"], "PATCH");
    assert_eq!(req["req"]["path"], format!("/api/items/{POST}"));
    assert_eq!(
        req["req"]["body"],
        json!({ "expectedRevision": 4, "responses": "show" })
    );
    assert!(v(b.rs_set_request(POST, "sometimes"))["error"].is_string());
    let stored = json!({
        "id": POST, "revision": 5, "kind": "thread", "status": "public",
        "created": "2026-11-01T10:00:00Z", "updated": "2026-11-06T10:00:00Z",
        "version": 2, "contentMd": "Sample public note on harbours", "dirty": false, "stubOf": null,
        "forkedFrom": null, "provenance": [], "responses": "show", "highlight": "default",
        "showsResponses": true
    });
    let out = v(b.rs_set_answer(POST, 200, &stored.to_string()));
    assert_eq!(out["toast"], "Responses show on the post's page");
    let g = &v(b.wr_mentions_view(NOW))["groups"][0];
    assert_eq!(g["responses"]["options"][0]["on"], true);
    // The next change is sent from the revision the blyg answered.
    assert_eq!(
        v(b.rs_set_request(POST, "hide"))["req"]["body"]["expectedRevision"],
        5
    );
    // Refused: said, and the choice is the one the blyg holds.
    let out = v(b.rs_set_answer(POST, 409, r#"{"code":"revision-conflict"}"#));
    assert!(out["error"].is_string());
    assert_eq!(
        v(b.wr_mentions_view(NOW))["groups"][0]["responses"]["options"][0]["on"],
        true
    );
}

// ------------------------------------------------------------ agentic prompt

#[test]
fn the_agentic_feeds_prompt_is_read_and_saved_alone() {
    let mut b = conversation(&[]);
    b.ag_set_settings(
        &json!({ "agenticDriver": "resident", "agenticFrequency": "daily",
                 "feedPrompt": "Tides first." })
        .to_string(),
    );
    let f = v(b.ag_settings_form());
    assert_eq!(f["has"]["prompt"], true);
    assert_eq!(f["prompt"], "Tides first.");
    assert_eq!(
        f["promptLabel"],
        "Agentic feed prompt: how your assistant should organize what you read"
    );
    let o = v(b.ag_settings_save(&json!({ "prompt": "Harbours first." }).to_string()));
    assert_eq!(o["req"]["method"], "PATCH");
    assert_eq!(o["req"]["body"], json!({ "feedPrompt": "Harbours first." }));
    // A blyg without the key is never sent it.
    let mut b = conversation(&[]);
    b.ag_set_settings(&json!({ "agenticDriver": "resident" }).to_string());
    assert_eq!(v(b.ag_settings_form())["has"]["prompt"], false);
    assert!(v(b.ag_settings_save(&json!({ "prompt": "x" }).to_string()))["nothing"].is_string());
}

// ------------------------------------------------------------ the hub

const HUB: &str = include_str!("../../www/hub.js");

#[test]
fn each_screen_is_a_hub_row() {
    for (act, label) in [
        ("catchup", "Catch up"),
        ("signals", "Signals"),
        ("contacts", "Address book"),
        ("countread", "Count as read"),
        ("dictionary", "Dictionary"),
    ] {
        assert!(
            HUB.contains(&format!("row('{act}'")) && HUB.contains(&format!("'{label}'")),
            "hub.js has a {label} row"
        );
    }
}
