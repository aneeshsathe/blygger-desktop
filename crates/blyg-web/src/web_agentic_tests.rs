//! --- web-agentic --- The Agentic feed in a browser, at studio 0.75's
//! (contract 7.3.0): who writes it (`agenticDriver`), how often the
//! built-in digest does (`agenticFrequency`), hiding the tab while it's off
//! (`agenticHidden`), Regenerate now, the three empty states, and the
//! digest's entries from outside what the reader holds (a verified mention,
//! a blyg it met). Driven as the page drives it, with the blyg's answers
//! written out by hand.

use serde_json::{Value, json};

use crate::Burrow;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

fn caps(ops: &[&str]) -> String {
    json!({ "contractVersion": "7.3.0", "operations": ops }).to_string()
}

fn reading_row(rid: &str) -> Value {
    json!({
        "subscriptionId": "sub1", "remoteId": rid, "subscriptionTitle": "Sample notes",
        "origin": "https://notes.example.com", "kind": "fragment", "version": 1,
        "created": "2026-11-04T09:00:00Z", "updated": "2026-11-04T09:00:00Z",
        "observedAt": "2026-11-04T09:05:00Z", "contentMd": format!("Note {rid}\n\nThe words of {rid}."),
        "contentHtml": format!("<p>Note {rid}</p>"), "readVersion": null, "hoppers": []
    })
}

/// A live Burrow on a studio 0.75 blyg whose settings are `settings`.
fn live(settings: Value) -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.wr_loaded(
        "capabilities",
        &caps(&[
            "getAgentic",
            "listAgenticFeeds",
            "putAgentic",
            "regenerateAgentic",
        ]),
    );
    b.ag_set_settings(&settings.to_string());
    let rows = json!([reading_row("r1"), reading_row("r2")]).to_string();
    b.live_reading(&rows, "[]");
    b
}

fn resident() -> Burrow {
    live(json!({
        "agenticDriver": "resident", "agenticFrequency": "daily", "agenticHidden": false
    }))
}

/// An edition as the studio serves it: a held post, a verified mention of
/// one of your posts, and the latest on a blyg the digest met.
fn edition() -> String {
    json!({
        "revision": 3, "updatedAt": "2026-11-21T07:30:00Z", "mode": "sections",
        "layout": {
            "title": "Morning", "lede": "A quiet week.",
            "agent": { "name": "resident", "model": "invented-model-1" },
            "generatedAt": "2026-11-21T07:30:00Z",
            "sections": [
                { "title": "Lead", "kind": "lead", "entries": [
                    { "sub": "sub1", "remoteId": "r1", "headline": "A long look at the harbour" }
                ] },
                { "title": "From outside", "kind": "section", "entries": [
                    { "mention": "m1", "receipt": {
                        "sourcePage": "https://wren.blyg.example.com/f/tide-notes",
                        "sourceOrigin": "https://wren.blyg.example.com",
                        "relation": "stub", "verifiedAt": "2026-11-20T12:00:00Z",
                        "targetItemId": "srv-mine"
                    } },
                    { "remote": { "origin": "https://heron.blyg.example.com", "id": "estuary-1" },
                      "site": { "title": "Heron's estuary", "listed": true },
                      "reason": "A blyg newly active this week" }
                ] }
            ]
        },
        "draft": null
    })
    .to_string()
}

fn cards(view: &Value) -> Vec<Value> {
    view["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["cards"].as_array().unwrap().clone())
        .collect()
}

// ---------------------------------------------------------------- settings

#[test]
fn the_driver_rows_show_only_where_the_blyg_has_them() {
    // An older studio: none of the three keys, so no rows.
    let b = live(json!({ "agenticTitle": "" }));
    let f = v(b.ag_settings_form());
    assert_eq!(f["has"]["driver"], false, "{f}");
    assert_eq!(f["has"]["frequency"], false, "{f}");
    assert_eq!(f["has"]["hidden"], false, "{f}");

    // The built-in digest: who, and how often; no hide switch.
    let f = v(resident().ag_settings_form());
    assert_eq!(f["has"]["driver"], true, "{f}");
    assert_eq!(f["driver"], "resident");
    assert_eq!(f["has"]["frequency"], true, "the digest's frequency: {f}");
    assert_eq!(f["has"]["hidden"], false, "hidden only while off: {f}");
    // The studio's words.
    let drivers: Vec<String> = f["drivers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            format!(
                "{} — {}",
                d["label"].as_str().unwrap(),
                d["hint"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        drivers,
        [
            "The built-in digest — highlights and happening conversations from what you follow, by rule",
            "An external agent — a program of yours, or someone else’s, writes it with a token",
            "Off — no Agentic feed",
        ]
    );
    let freqs: Vec<&str> = f["frequencies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        freqs,
        ["Every hour", "Every day, at 7:00", "Every Monday, at 7:00"]
    );

    // Off: the hide switch, no frequency.
    let f = v(live(json!({
        "agenticDriver": "off", "agenticFrequency": "daily", "agenticHidden": true
    }))
    .ag_settings_form());
    assert_eq!(f["has"]["frequency"], false, "{f}");
    assert_eq!(f["has"]["hidden"], true, "{f}");
    assert_eq!(f["hidden"], true);

    // An external agent: how to give it a token.
    let f = v(live(json!({ "agenticDriver": "external" })).ag_settings_form());
    assert!(
        f["externalHint"]
            .as_str()
            .unwrap()
            .contains("PUT /api/agentic/default"),
        "{f}"
    );
}

#[test]
fn a_save_sends_only_the_keys_that_changed() {
    let mut b = resident();
    let o = v(b.ag_settings_save(
        &json!({ "driver": "off", "frequency": "daily", "hidden": true }).to_string(),
    ));
    assert_eq!(o["req"]["method"], "PATCH", "{o}");
    assert_eq!(o["req"]["path"], "/api/settings");
    assert_eq!(
        o["req"]["body"],
        json!({ "agenticDriver": "off", "agenticHidden": true }),
        "a partial PATCH: the frequency didn't change"
    );
    // The blyg's answer is what holds from then on.
    let a = v(b.ag_settings_answer(
        200,
        &json!({ "agenticDriver": "off", "agenticFrequency": "daily", "agenticHidden": true })
            .to_string(),
    ));
    assert!(a["saved"].is_string(), "{a}");
    assert!(!b.ag_tab_shown());

    // Nothing changed: nothing sent.
    let o = v(b.ag_settings_save(
        &json!({ "driver": "off", "frequency": "daily", "hidden": true }).to_string(),
    ));
    assert!(o["nothing"].is_string(), "{o}");
    // A driver this build doesn't know isn't sent.
    let o = v(b.ag_settings_save(&json!({ "driver": "robot" }).to_string()));
    assert!(o["req"].is_null(), "{o}");
}

// ---------------------------------------------------------------- the tab

fn source_keys(b: &Burrow) -> Vec<String> {
    v(b.wr_sources(NOW))["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_tab_is_hidden_only_while_off_and_hidden() {
    let shown = |s: Value| {
        let b = live(s);
        (
            b.ag_tab_shown(),
            source_keys(&b).iter().any(|k| k == "smart:agentic"),
        )
    };
    assert_eq!(shown(json!({})), (true, true), "an older studio keeps it");
    assert_eq!(
        shown(json!({ "agenticDriver": "resident", "agenticHidden": true })),
        (true, true),
        "hidden means something only while off"
    );
    assert_eq!(
        shown(json!({ "agenticDriver": "off", "agenticHidden": false })),
        (true, true)
    );
    assert_eq!(
        shown(json!({ "agenticDriver": "off", "agenticHidden": true })),
        (false, false)
    );
}

#[test]
fn the_empty_tab_says_who_writes_it() {
    let empty = |s: Value| {
        let b = live(s);
        v(b.ag_view(NOW))
    };
    let r = empty(json!({ "agenticDriver": "resident" }));
    assert_eq!(
        r["empty"],
        "No edition yet. The built-in digest finds nothing to put in it yet: no long new \
         posts, conversations, mentions or newly active blygs."
    );
    assert_eq!(r["regenerate"]["label"], "Regenerate now", "{r}");
    assert_eq!(r["regenerate"]["key"], "⌃⇧E", "{r}");

    let e = empty(json!({ "agenticDriver": "external" }));
    let t = e["empty"].as_str().unwrap();
    assert!(
        t.contains("An external agent with a token writes it (PUT /api/agentic/default)"),
        "{t}"
    );
    assert!(t.contains("choose the built-in digest"), "{t}");
    assert!(
        e["regenerate"].is_null(),
        "only the digest regenerates: {e}"
    );
    assert_eq!(e["settings"], true, "a way to the setting: {e}");

    let o = empty(json!({ "agenticDriver": "off", "agenticHidden": false }));
    let t = o["empty"].as_str().unwrap();
    assert!(
        t.starts_with("The Agentic feed is off. Turn it on, or hide this tab"),
        "{t}"
    );
    assert!(o["regenerate"].is_null());
    assert_eq!(o["settings"], true);
    // Off says so even with an edition held.
    let mut b = live(json!({ "agenticDriver": "off" }));
    b.ag_read_answer(200, &edition());
    let o = v(b.ag_view(NOW));
    assert!(o["sections"].as_array().unwrap().is_empty(), "{o}");
    assert!(o["empty"].as_str().unwrap().contains("is off"), "{o}");
}

#[test]
fn the_edition_is_read_only_where_the_blyg_offers_it() {
    let mut b = resident();
    let r = v(b.ag_read_request(NOW));
    assert_eq!(r["req"]["method"], "GET", "{r}");
    assert_eq!(r["req"]["path"], "/api/agentic/default");
    // One at a time, and not again at once.
    assert!(v(b.ag_read_request(NOW + 10.0)).is_null());
    b.ag_read_answer(200, &edition());
    assert!(v(b.ag_read_request(NOW + 20.0)).is_null(), "fresh");
    assert!(
        !v(b.ag_read_request(NOW + 120_000.0)).is_null(),
        "read again later"
    );

    // A blyg whose capabilities don't list getAgentic is never asked.
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.wr_loaded("capabilities", &caps(&[]));
    b.ag_set_settings(&json!({ "agenticDriver": "resident" }).to_string());
    assert!(v(b.ag_read_request(NOW)).is_null());
}

// ---------------------------------------------------------------- regenerate

#[test]
fn regenerate_asks_the_digest_once_and_shows_what_it_wrote() {
    let mut b = resident();
    let o = v(b.ag_regenerate());
    assert_eq!(o["req"]["method"], "POST", "{o}");
    assert_eq!(o["req"]["path"], "/api/agentic/default/regenerate");
    // Slow: it says so, and a second press asks nothing.
    let r = v(b.ag_view(NOW));
    assert_eq!(r["regenerate"]["label"], "Regenerating…");
    assert_eq!(r["regenerate"]["busy"], true);
    assert!(v(b.ag_regenerate())["req"].is_null());

    let done = v(b.ag_regenerated(200, &edition()));
    assert!(done["failed"].is_null(), "{done}");
    let r = v(b.ag_view(NOW));
    assert_eq!(r["regenerate"]["label"], "Regenerate now");
    assert_eq!(r["masthead"]["title"], "Morning", "{r}");
    assert_eq!(cards(&r).len(), 3, "{r}");
}

#[test]
fn regenerate_where_the_digest_doesnt_write_says_where_to_choose_it() {
    let mut b = resident();
    v(b.ag_regenerate());
    let o = v(b.ag_regenerated(
        409,
        &json!({ "code": "conflict", "message": "the built-in digest does not write this feed" })
            .to_string(),
    ));
    let w = o["failed"].as_str().unwrap();
    assert!(w.contains("doesn't write this feed"), "{w}");
    assert_eq!(o["settings"], true, "the driver may have moved: read again");
    assert_eq!(v(b.ag_view(NOW))["regenerate"]["failed"], w);

    // Not offered (no capability): no request at all.
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.wr_loaded("capabilities", &caps(&["getAgentic"]));
    b.ag_set_settings(&json!({ "agenticDriver": "resident" }).to_string());
    assert!(v(b.ag_view(NOW))["regenerate"].is_null());
    assert!(v(b.ag_regenerate())["req"].is_null());
}

// ---------------------------------------------------------------- cards

#[test]
fn mention_and_remote_cards_say_what_the_studio_says() {
    let mut b = resident();
    b.ag_read_answer(200, &edition());
    let r = v(b.ag_view(NOW));
    let c = cards(&r);

    let held = &c[0];
    assert_eq!(held["kind"], "held");
    assert_eq!(held["key"], "sub1|r1");
    assert_eq!(held["headline"], "A long look at the harbour");
    assert_eq!(held["generated"], true);

    let m = &c[1];
    assert_eq!(m["kind"], "mention");
    assert_eq!(m["headline"], "wren.blyg.example.com answered your post");
    assert_eq!(m["generated"], false);
    assert_eq!(m["page"], "https://wren.blyg.example.com/f/tide-notes");
    let by = m["byline"].as_str().unwrap();
    assert!(
        by.starts_with("wren.blyg.example.com · 20 Nov 2026"),
        "{by}"
    );
    assert_eq!(m["yourPost"]["server"], "srv-mine", "{m}");

    let x = &c[2];
    assert_eq!(x["kind"], "remote");
    assert_eq!(x["headline"], "The latest from Heron's estuary");
    assert_eq!(
        x["byline"],
        "Heron's estuary · in the blygger.com directory"
    );
    assert_eq!(x["origin"], "https://heron.blyg.example.com");
    assert_eq!(x["id"], "estuary-1");
    assert_eq!(x["subscribe"], "https://heron.blyg.example.com");
    assert_eq!(x["reason"], "A blyg newly active this week");
    // The masthead says who wrote it, and marks it as the assistant's.
    let meta = r["masthead"]["meta"].as_str().unwrap();
    assert!(meta.starts_with("by resident (invented-model-1)"), "{meta}");
    assert!(meta.contains("✦ written by your assistant"), "{meta}");
}

#[test]
fn an_outside_entry_with_a_link_that_isnt_http_has_none() {
    let mut b = resident();
    let mut e: Value = serde_json::from_str(&edition()).unwrap();
    e["layout"]["sections"][1]["entries"][0]["receipt"]["sourcePage"] =
        json!("javascript:alert(1)");
    e["layout"]["sections"][1]["entries"][1]["remote"]["origin"] = json!("data:text/html,x");
    b.ag_read_answer(200, &e.to_string());
    let c = cards(&v(b.ag_view(NOW)));
    assert_eq!(
        c.len(),
        2,
        "the remote entry with no http origin is dropped"
    );
    assert!(c[1]["page"].is_null(), "{}", c[1]);
}

#[test]
fn a_blyg_met_in_reading_and_a_post_not_held_say_so() {
    let mut b = resident();
    let mut e: Value = serde_json::from_str(&edition()).unwrap();
    // A blyg the digest met in your reading, not in the directory.
    e["layout"]["sections"][1]["entries"][1]["site"]["listed"] = json!(false);
    b.ag_read_answer(200, &e.to_string());
    let c = cards(&v(b.ag_view(NOW)));
    assert_eq!(c[2]["byline"], "Heron's estuary · met in your reading");
    // Not held: no key, so the page says it isn't here.
    assert!(c[1]["yourPost"]["key"].is_null(), "{}", c[1]);
}

// ---------------------------------------------------------------- the demo

#[test]
fn the_demo_shows_a_digest_edition_with_a_mention_and_a_met_blyg() {
    let mut b = Burrow::new(NOW, None);
    b.wr_demo_lists(NOW);
    assert!(b.ag_tab_shown());
    let r = v(b.ag_view(NOW));
    assert_eq!(r["driver"], "resident", "{r}");
    assert_eq!(r["regenerate"]["label"], "Regenerate now");
    let kinds: Vec<String> = cards(&r)
        .iter()
        .map(|c| c["kind"].as_str().unwrap().to_string())
        .collect();
    assert!(kinds.iter().any(|k| k == "held"), "{kinds:?}");
    assert_eq!(kinds.iter().filter(|k| *k == "mention").count(), 1);
    assert_eq!(kinds.iter().filter(|k| *k == "remote").count(), 1);
    // Regenerate in the demo writes in place; nothing is sent.
    let o = v(b.ag_regenerate());
    assert!(o["req"].is_null() && o["done"].is_string(), "{o}");
    // The demo's settings change in the page only.
    let o = v(b.ag_settings_save(
        &json!({ "driver": "off", "frequency": "daily", "hidden": true }).to_string(),
    ));
    assert!(o["saved"].is_string(), "{o}");
    assert!(!b.ag_tab_shown());
}

// ---------------------------------------------------------------- the page

fn www(name: &str) -> String {
    std::fs::read_to_string(format!("{}/www/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn the_page_opens_outside_cards_as_outside_links_and_draws_text_only() {
    let js = www("web-reading.js");
    assert!(
        js.contains("'noopener,noreferrer'"),
        "a mention's page opens with no opener or referrer"
    );
    // Every remote text is escaped: the cards are built with `esc(`.
    assert!(!js.contains(".innerHTML = c."), "no raw remote HTML");
    // The keys: Regenerate now and Subscribe, in keys.js's table.
    let keys = www("keys.js");
    assert!(keys.contains("regenerate: '⌃⇧E'"), "{keys}");
    assert!(keys.contains("subscribeBlyg: '⌃⇧U'"), "{keys}");
    // Subscribe goes through the panel's own Subscribe screen.
    assert!(js.contains("go('subscribe', { url"), "{js}");
    // The settings are on the Blyg list.
    assert!(www("hub.js").contains("agentic-settings"));
    // The phone's strip hides the tab by the same rule.
    assert!(js.contains("ag_tab_shown()"));
}
