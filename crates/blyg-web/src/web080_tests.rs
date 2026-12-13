//! --- web 0.80 --- Studio 0.79/0.80 in Reading, driven as the page drives
//! it: what a stub answers ("↩ in response to …", contract 7.6.0's
//! `inResponseTo`, worked out from the copies held here as the desktop
//! does), excerpts as written (0.80.0: quoted blocks left out, a quote-only
//! post keeps its quote), and a passage stub made by the blyg (`createItem`
//! `{mode: "response", selection}`), falling back to the whole post.

use serde_json::{Value, json};

use crate::Burrow;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";
const TIDES: &str = "01txdes0000000000000000000";
const REPLY: &str = "01repxy0000000000000000000";

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

fn row(sub: &str, rid: &str, kind: &str, md: &str, html: &str, stub_of: Value) -> Value {
    json!({
        "subscriptionId": sub, "remoteId": rid, "subscriptionTitle": format!("Sample {sub}"),
        "origin": format!("https://{sub}.blyg.example.com"), "kind": kind, "version": 1,
        "created": "2026-11-04T09:00:00Z", "updated": "2026-11-04T09:00:00Z",
        "observedAt": "2026-11-04T09:05:00Z", "contentMd": md, "contentHtml": html,
        "readVersion": null, "hoppers": [], "stubOf": stub_of,
    })
}

fn stub_of(sub: &str, id: &str) -> Value {
    json!({ "origin": format!("https://{sub}.blyg.example.com/"), "id": id, "version": 1 })
}

/// `a` holds a thread on tides; `b` holds a one-line stub answering it.
fn reading(reply_md: &str, reply_html: &str, target: Value) -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let rows = json!([
        row(
            "a",
            TIDES,
            "thread",
            "# Tide tables\n\nThe *spring* tide runs high this week.",
            "<h1>Tide tables</h1><p>The <em>spring</em> tide runs high this week.</p>",
            Value::Null,
        ),
        row("b", REPLY, "fragment", reply_md, reply_html, target),
    ]);
    b.live_reading(&rows.to_string(), "[]");
    b
}

fn card(b: &Burrow, key: &str) -> Value {
    v(b.reading_view(NOW, "", false))["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == key)
        .cloned()
        .unwrap_or_else(|| panic!("no card {key}"))
}

// ------------------------------------------------------------ in response to

/// A reply that quotes nothing leads with what it answers: the target's
/// heading, and its opening as written (formatting kept), on the card and
/// in the full view, opening the held copy.
#[test]
fn a_stub_that_quotes_nothing_leads_with_what_it_answers() {
    let mut b = reading("Agreed.", "<p>Agreed.</p>", stub_of("a", TIDES));
    let key = format!("b|{REPLY}");
    let irt = card(&b, &key)["irt"].clone();
    assert_eq!(irt["text"], "↩ in response to Tide tables", "{irt}");
    assert_eq!(irt["label"], "Tide tables");
    assert_eq!(irt["quoted"], false);
    assert_eq!(irt["excerpt"], "The spring tide runs high this week.");
    let html = irt["excerptHtml"].as_str().unwrap();
    assert!(html.contains("<em>spring</em>"), "as written: {html}");
    assert!(
        !html.contains("Tide tables"),
        "the heading is the label: {html}"
    );
    assert_eq!(irt["key"], format!("a|{TIDES}"), "opens the held copy");
    assert_eq!(irt["peek"], Value::Null);
    // The full view leads with it too.
    let post = v(b.open_reading(&key, NOW));
    assert_eq!(post["irt"]["text"], "↩ in response to Tide tables");
    // A post that isn't a stub has none.
    assert_eq!(card(&b, &format!("a|{TIDES}"))["irt"], Value::Null);
}

/// A reply that quotes its target (a transclusion of it, or any
/// blockquote) keeps just the link.
#[test]
fn a_stub_that_quotes_its_target_keeps_just_the_link() {
    let b = reading(
        "> The spring tide runs high\n\nAgreed.",
        "<blockquote><p>The spring tide runs high</p></blockquote><p>Agreed.</p>",
        stub_of("a", TIDES),
    );
    let irt = card(&b, &format!("b|{REPLY}"))["irt"].clone();
    assert_eq!(irt["quoted"], true);
    assert_eq!(irt["excerpt"], Value::Null);
    assert_eq!(irt["excerptHtml"], Value::Null);
    assert_eq!(irt["key"], format!("a|{TIDES}"));
}

/// A target this browser doesn't hold is named by its id and blyg, and
/// opens on the peek page (read from its own blyg).
#[test]
fn an_unheld_target_is_named_by_id_and_blyg_and_peeks() {
    let b = reading(
        "Agreed.",
        "<p>Agreed.</p>",
        stub_of("c", "01e1sewhere000000000000000"),
    );
    let irt = card(&b, &format!("b|{REPLY}"))["irt"].clone();
    assert_eq!(irt["key"], Value::Null);
    assert_eq!(irt["peek"]["origin"], "https://c.blyg.example.com/");
    assert_eq!(irt["peek"]["id"], "01e1sewhere000000000000000");
    let text = irt["text"].as_str().unwrap();
    assert!(text.starts_with("↩ in response to "), "{text}");
    assert!(
        text.contains("c.blyg.example.com"),
        "names its blyg: {text}"
    );
    assert_eq!(irt["excerptHtml"], Value::Null);
}

/// The excerpt is someone else's words drawn as HTML: only through
/// `sanitize_at`.
#[test]
fn an_in_response_to_excerpt_is_sanitized() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let rows = json!([
        row(
            "a",
            TIDES,
            "fragment",
            "Low <img src=x onerror=alert(1)> tide <script>alert(2)</script> [here](javascript:alert(3)) ![a gull](javascript:alert(4))",
            "",
            Value::Null,
        ),
        row(
            "b",
            REPLY,
            "fragment",
            "Agreed.",
            "<p>Agreed.</p>",
            stub_of("a", TIDES)
        ),
    ]);
    b.live_reading(&rows.to_string(), "[]");
    let irt = card(&b, &format!("b|{REPLY}"))["irt"].clone();
    let html = irt["excerptHtml"].as_str().expect("an excerpt");
    for bad in [
        "<img src=x",
        "<script",
        "href=\"javascript:",
        "src=\"javascript:",
    ] {
        assert!(!html.contains(bad), "{bad} in {html}");
    }
}

// ------------------------------------------------------------ excerpts as written

/// Studio 0.80.0: blocks quoted from other items are left out of an
/// excerpt (someone else's words); a post that is nothing but a quote
/// keeps its quote. From the published HTML, and from Markdown alone.
#[test]
fn an_excerpt_leaves_quoted_blocks_out_but_a_quote_only_post_keeps_its_quote() {
    let quote = "<blockquote class=\"blyg-transclusion\" data-id=\"X\"><p>Their words on gulls.</p></blockquote>";
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let rows = json!([
        row(
            "a",
            "01A0",
            "fragment",
            "",
            &format!("<p>My words.</p>{quote}"),
            Value::Null
        ),
        row("a", "01A1", "fragment", "", quote, Value::Null),
        row(
            "a",
            "01A2",
            "fragment",
            &format!("![[{TIDES}]]\n> a passage on tides\n\nMine on tides."),
            "",
            Value::Null,
        ),
        row(
            "a",
            "01A3",
            "fragment",
            &format!("![[{TIDES}]]\n> a passage on tides"),
            "",
            Value::Null,
        ),
        row(
            "a",
            "01A4",
            "fragment",
            "",
            "<p>Specs are for <del>insects</del> agents</p>",
            Value::Null
        ),
    ]);
    b.live_reading(&rows.to_string(), "[]");
    let ex = |rid: &str| {
        card(&b, &format!("a|{rid}"))["excerpt"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(ex("01A0"), "My words.");
    assert!(
        ex("01A1").contains("Their words on gulls."),
        "{}",
        ex("01A1")
    );
    assert_eq!(ex("01A2"), "Mine on tides.");
    assert!(ex("01A3").contains("a passage on tides"), "{}", ex("01A3"));
    assert!(!ex("01A3").contains("![["), "{}", ex("01A3"));
    // Struck text stays visible, as the studio spells it.
    assert_eq!(ex("01A4"), "Specs are for ~~insects~~ agents");
}

// ------------------------------------------------------------ passage stubs

/// Studio 0.80.0: a passage selected in a post, then stub, asks the blyg
/// for a stub quoting just that passage (`createItem {mode: "response",
/// source, selection}`), so it is checked against the snapshot publish
/// will check. With nothing selected, or in the demo, the stub is made
/// here as before.
#[test]
fn a_passage_stub_asks_the_blyg_to_quote_just_the_passage() {
    let mut b = reading("Agreed.", "<p>Agreed.</p>", Value::Null);
    let key = format!("a|{TIDES}");
    let r = v(b.rd_stub_request(&key, "  spring tide runs high "));
    assert_eq!(r["req"]["method"], "POST");
    assert_eq!(r["req"]["path"], "/api/items");
    assert_eq!(
        r["req"]["body"],
        json!({
            "mode": "response",
            "source": { "subscriptionId": "a", "remoteId": TIDES },
            "selection": "spring tide runs high",
        })
    );
    // The fallback: the whole post, and studio's words for why.
    let w = v(b.rd_stub_whole_request(&key));
    assert_eq!(
        w["req"]["body"],
        json!({ "mode": "response", "source": { "subscriptionId": "a", "remoteId": TIDES } })
    );
    assert!(
        w["toast"]
            .as_str()
            .unwrap()
            .starts_with("That passage could not be matched to the version this node holds"),
        "{w}"
    );
    // The blyg's draft opens here.
    let made = json!({
        "id": "01stvb00000000000000000000", "revision": 1, "kind": "thread", "status": "draft",
        "created": "2026-11-06T12:00:00Z", "updated": "2026-11-06T12:00:00Z", "version": 0,
        "contentMd": format!("![[{TIDES}]]\n> spring tide runs high\n\n"), "dirty": true,
        "stubOf": { "origin": "https://a.blyg.example.com/", "id": TIDES, "version": 1 },
        "forkedFrom": null, "provenance": [], "responses": "default", "highlight": "default"
    });
    let a = v(b.rd_stub_answer(201, &made.to_string()));
    assert!(a["id"].is_string(), "{a}");
    let cur = v(b.view(NOW))["current"].clone();
    assert!(
        cur["content"]
            .as_str()
            .unwrap()
            .contains("> spring tide runs high")
    );
    // Nothing selected: made here, as before.
    assert_eq!(v(b.rd_stub_request(&key, " "))["local"], true);
    // The demo has no blyg.
    let demo = Burrow::new(NOW, None);
    let any = v(demo.reading_view(NOW, "", false))["rows"][0]["key"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(v(demo.rd_stub_request(&any, "a passage"))["local"], true);
}

/// Studio 0.79.0: every entry has a full view, a short post as a long
/// one. Each card opens, a one-word fragment included.
#[test]
fn every_entry_opens_in_full_a_short_one_too() {
    let mut b = reading("Yes.", "<p>Yes.</p>", Value::Null);
    let keys: Vec<String> = v(b.reading_view(NOW, "", false))["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(keys.len(), 2);
    for k in keys {
        let post = v(b.open_reading(&k, NOW));
        assert!(!post["html"].as_str().unwrap().is_empty(), "{k} opens");
        assert!(
            post.get("irt").is_some(),
            "{k}: the full view says what it answers, or null"
        );
    }
}
