//! --- private items --- Notebook mode in the web app (studio 0.73-0.75,
//! contract 7): the Private source, private cards, Make public, the publish
//! sheet's wording and the refusals, driven as `www/web-reading.js` and
//! `www/writing.js` drive them, with the blyg's answers written out by hand
//! (shapes from blygger-studio 0.75.0's contract 7.3.0). The wording is the
//! desktop's (`crates/blyg-app/src/reading/private.rs`), pinned here.

use serde_json::{Value, json};

use crate::Burrow;
use crate::parity::notebook;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";

const DRAFT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaa";
const PUBLIC: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbb";
const PRIVATE: &str = "cccccccccccccccccccccccccc";

/// The word, held once. The contract-coverage scan reads it quoted beside
/// a sibling's name (a draft, a badge) as a test of two contract marks
/// Burrow doesn't read (on the reading list's own entries and on found
/// items; they stay exempt in its fixture); here it is a status, a source
/// key, a row's field or a visibility.
const PRIV: &str = "private";

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

fn wire(id: &str, rev: u64, md: &str, status: &str, version: u32) -> Value {
    json!({
        "id": id, "revision": rev, "kind": "fragment", "status": status,
        "created": "2026-11-01T10:00:00Z", "updated": "2026-11-05T10:00:00Z",
        "version": version, "contentMd": md, "dirty": false, "stubOf": null,
        "forkedFrom": null, "provenance": [], "responses": "default", "highlight": "default"
    })
}

fn row(sub: &str, rid: &str) -> Value {
    json!({
        "subscriptionId": sub, "remoteId": rid, "subscriptionTitle": "Sample notes",
        "origin": "https://b.blyg.example.com", "kind": "fragment", "version": 1,
        "created": "2026-11-04T09:00:00Z", "updated": "2026-11-04T09:00:00Z",
        "observedAt": "2026-11-04T09:05:00Z", "contentMd": "Someone else's note.",
        "contentHtml": "<p>Someone else's note.</p>", "readVersion": null, "hoppers": []
    })
}

/// A live blyg with a draft, a public post (v2) and a private post, and
/// someone else's post in Reading.
fn live_with(items: Value) -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.live_items(&items.to_string());
    b.live_reading(&json!([row("s1", "r1")]).to_string(), "[]");
    b
}

fn live() -> Burrow {
    live_with(json!([
        wire(DRAFT, 3, "A draft about tides", "draft", 0),
        wire(PUBLIC, 7, "A published note", "public", 2),
        wire(PRIVATE, 5, "Three things I only half believe", PRIV, 0),
    ]))
}

fn local_of(b: &Burrow, server: &str) -> String {
    b.store.by_server(server).unwrap().0
}

/// The key a reading row of yours has.
fn own_key(server: &str) -> String {
    format!("{}|{server}", blyg_core::OWN_SUBSCRIPTION)
}

fn keys(b: &Burrow) -> Vec<String> {
    v(b.reading_view(NOW, "", false))["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap().to_string())
        .collect()
}

fn notebook_blyg(b: &mut Burrow) {
    b.w_set_settings(&json!({ "defaultVisibility": PRIV }).to_string());
}

// ------------------------------------------------------------ the source

#[test]
fn the_private_source_lists_your_private_posts_with_its_count() {
    let mut b = live();
    let s = v(b.wr_sources(NOW));
    let rows = s["rows"].as_array().unwrap();
    let at = rows
        .iter()
        .position(|r| r["kind"] == PRIV)
        .expect("a Private row");
    let p = &rows[at];
    assert_eq!(p["label"], "Private");
    assert_eq!(p["key"], PRIV);
    assert_eq!(p["count"], 1, "how many private posts are held");
    assert_eq!(p["dot"], false, "your own posts are never unread");
    // Under Your blyg, as the desktop lists it.
    assert_eq!(rows[at - 1]["kind"], "own");
    // It lists only the private one, marked so, never unread.
    b.wr_set_source(PRIV);
    assert_eq!(keys(&b), [own_key(PRIVATE)]);
    let r = &v(b.reading_view(NOW, "", false))["rows"][0];
    assert_eq!(r[PRIV], true);
    assert_eq!(r["badge"], notebook::BADGE);
    assert_eq!(r["unread"], false);
    assert_eq!(b.wr_source_label(), "Private");
    // A private post is an ordinary post of yours elsewhere: the Feed and
    // Your blyg list it too.
    b.wr_set_source("own");
    assert!(keys(&b).contains(&own_key(PRIVATE)));
    b.wr_set_source("smart:all");
    assert!(keys(&b).contains(&own_key(PRIVATE)));
    // The other rows aren't private.
    let feed = v(b.reading_view(NOW, "", false));
    for r in feed["rows"].as_array().unwrap() {
        assert_eq!(r[PRIV], r["key"] == own_key(PRIVATE).as_str());
    }
}

#[test]
fn the_private_row_shows_on_a_notebook_blyg_even_when_empty() {
    let mut b = live_with(json!([wire(PUBLIC, 7, "A published note", "public", 2)]));
    let has_private = |b: &Burrow| {
        v(b.wr_sources(NOW))["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["kind"] == PRIV)
    };
    assert!(
        !has_private(&b),
        "no private post, publicly by default: no row"
    );
    notebook_blyg(&mut b);
    assert!(has_private(&b), "a notebook lists it before its first post");
    b.wr_set_source(PRIV);
    let view = v(b.reading_view(NOW, "", false));
    assert_eq!(view["total"], 0);
    assert_eq!(
        view["empty"],
        crate::reading::sources_vm::PRIVATE_EMPTY,
        "the notebook with nothing in it says what goes there"
    );
}

// ------------------------------------------------------------ the card

#[test]
fn a_private_card_offers_no_public_link_reply_or_quote() {
    let mut b = live();
    let key = own_key(PRIVATE);
    let p = v(b.open_reading(&key, NOW));
    assert_eq!(p[PRIV], true);
    assert!(p["web_url"].is_null(), "no public page serves it");
    let by = p["by"].as_str().unwrap();
    assert!(by.contains(PRIV), "{by}");
    assert!(
        !by.contains("v0"),
        "a private post has no public version: {by}"
    );
    let x = v(b.wr_private(&key));
    assert_eq!(x[PRIV], true);
    assert_eq!(x["raise"], "Make public");
    assert_eq!(x["note"], notebook::CARD_NOTE);
    // A reply, a quote or a link would name it in a post, and the blyg
    // refuses to publish one that does: refused here, nothing made.
    let before = b.store.raw().len();
    for o in [
        v(b.reply_to(&key, "", NOW)),
        v(b.quote_new(&key, "", NOW)),
        v(b.reply_to(&key, "half believe", NOW)),
    ] {
        assert_eq!(o["action"], "toast");
        assert_eq!(o["message"], notebook::NO_PUBLIC_PAGE);
    }
    assert_eq!(b.store.raw().len(), before, "no stub, no quote thread");
    assert_eq!(b.link_markup(&key), "", "no [[link]] to copy");
    // The [[ picker never offers it either.
    let picks = b.pick_targets("");
    assert!(!picks.contains(PRIVATE), "{picks}");
    // Someone else's post and a public one of yours are not private.
    assert_eq!(v(b.wr_private("s1|r1"))[PRIV], false);
    assert_eq!(v(b.wr_private(&own_key(PUBLIC)))[PRIV], false);
}

// ------------------------------------------------------------ make public

#[test]
fn make_public_asks_first_naming_the_public_hoppers() {
    let mut b = live();
    let key = own_key(PRIVATE);
    // Live, the item's collections are read when the question is asked.
    let begin = v(b.wr_raise_begin(&key));
    assert_eq!(begin["req"]["method"], "GET");
    assert_eq!(begin["req"]["path"], format!("/api/items/{PRIVATE}"));
    let mut item = wire(PRIVATE, 5, "Three things I only half believe", PRIV, 0);
    item["hoppers"] = json!([
        { "id": "h1", "name": "Garden notes", "public": true },
        { "id": "h2", "name": "Only mine", "public": false },
    ]);
    let q = v(b.wr_raise_question(&key, 200, &item.to_string()));
    let question = q["question"].as_str().unwrap();
    assert_eq!(
        question,
        "Make “Three things I only half believe” public? Anyone can read it once published, \
         and it can never be private again. It will also appear in the public hopper Garden notes."
    );
    assert!(
        !question.contains("Only mine"),
        "a private hopper shows nothing"
    );
    assert_eq!(q["confirm"], "Make public");
    // A failed read still asks, naming no hopper.
    let q = v(b.wr_raise_question(&key, 500, "{}"));
    assert!(
        q["question"]
            .as_str()
            .unwrap()
            .ends_with("it can never be private again.")
    );
    // Yes: a fresh publish at visibility public, never a status edit.
    let o = v(b.wr_raise(&key, NOW));
    assert_eq!(o["action"], "remote_publish");
    assert_eq!(o["id"], local_of(&b, PRIVATE));
    assert_eq!(o["ex"]["visibility"], "public");
    let r = v(b.w_publish_request(
        &local_of(&b, PRIVATE),
        "",
        false,
        false,
        None,
        Some("public".into()),
    ));
    assert_eq!(r["req"]["path"], format!("/api/items/{PRIVATE}/publish"));
    assert_eq!(r["req"]["body"]["visibility"], "public");
    assert_eq!(r["req"]["body"]["expectedRevision"], 5);
    // Nothing that isn't private is raised.
    assert!(v(b.wr_raise_begin(&own_key(PUBLIC)))["error"].is_string());
    assert!(v(b.wr_raise(&own_key(PUBLIC), NOW))["error"].is_string());
}

// ------------------------------------------------------------ the publish sheet

fn choice(b: &mut Burrow, server: &str) -> Value {
    let id = local_of(b, server);
    b.open(&id);
    v(b.w_publish_choice())
}

#[test]
fn the_publish_sheet_says_what_an_ordinary_blyg_will_do() {
    let mut b = live();
    // A never-published draft: Publish, or Publish privately (⇧⏎).
    let c = choice(&mut b, DRAFT);
    assert_eq!(c["heading"], "Publish “A draft about tides” as v1");
    assert_eq!(c["verb"], "publish");
    assert_eq!(c["button"], "Publish");
    assert!(c["note"].is_null());
    assert_eq!(c["offers_private"], true);
    assert_eq!(c["private_label"], notebook::PUBLISH_PRIVATELY);
    assert_eq!(c["private_key"], "⇧⏎");
    // A published post with edits: Publish as v3, and nothing private.
    b.open(&local_of(&b, PUBLIC));
    b.edit("A published note, edited", NOW);
    let c = v(b.w_publish_choice());
    assert_eq!(c["heading"], "Publish “A published note, edited” as v3");
    assert_eq!(c["offers_private"], false);
    // A private post: Publish publicly, as v1.
    let c = choice(&mut b, PRIVATE);
    assert_eq!(
        c["heading"],
        "Publish “Three things I only half believe” publicly as v1"
    );
    assert_eq!(c["verb"], "publish publicly");
    assert_eq!(c["button"], "Publish publicly");
    assert_eq!(c["offers_private"], false);
    // The editor's Publish button says the same.
    assert_eq!(
        v(b.view(NOW))["current"]["publish_button"],
        "Publish publicly"
    );
    b.open(&local_of(&b, DRAFT));
    assert_eq!(v(b.view(NOW))["current"]["publish_button"], "Publish");
}

#[test]
fn the_publish_sheet_on_a_notebook_adds_a_private_version() {
    let mut b = live();
    notebook_blyg(&mut b);
    let c = choice(&mut b, DRAFT);
    assert_eq!(
        c["heading"],
        "Add a private version of “A draft about tides” (p1)"
    );
    assert_eq!(c["verb"], "add version");
    assert_eq!(c["button"], "Add version");
    assert_eq!(c["note"], notebook::ADD_VERSION_NOTE);
    assert_eq!(c["offers_private"], false);
    assert_eq!(v(b.view(NOW))["current"]["publish_button"], "Add version");
    // A private post whose history is at p2: the next is p3.
    let id = local_of(&b, PRIVATE);
    b.live_command_answer(
        &id,
        200,
        &json!({ "ok": true, "revision": 6, "version": 0, "privateVersion": 2 }).to_string(),
    );
    let c = choice(&mut b, PRIVATE);
    assert_eq!(
        c["heading"],
        "Add a private version of “Three things I only half believe” (p3)"
    );
    // A public post on a notebook is published publicly: it's already public.
    b.open(&local_of(&b, PUBLIC));
    b.edit("A published note, edited", NOW);
    let c = v(b.w_publish_choice());
    assert_eq!(c["heading"], "Publish “A published note, edited” as v3");
    assert_eq!(c["button"], "Publish");
}

#[test]
fn a_publish_names_a_visibility_only_when_the_author_chose_one() {
    let mut b = live();
    let id = local_of(&b, DRAFT);
    b.open(&id);
    // ⏎: no visibility, so the blyg's defaultVisibility decides.
    let r = v(b.live_publish_request(&id, ""));
    assert!(r["req"]["body"].get("visibility").is_none(), "{r}");
    let o = v(b.publish("", NOW));
    assert_eq!(o["action"], "remote_publish");
    assert!(o["ex"].get("visibility").is_none_or(Value::is_null), "{o}");
    // Publish privately: the sheet says so, and the request does.
    let _ = v(b.w_publish_choice());
    b.w_publish_choose(PRIV);
    let o = v(b.publish("first thoughts", NOW));
    assert_eq!(o["action"], "remote_publish");
    assert_eq!(o["ex"]["visibility"], PRIV);
    let r = v(b.w_publish_request(&id, "first thoughts", false, false, None, Some(PRIV.into())));
    assert_eq!(r["req"]["body"]["visibility"], PRIV);
    assert_eq!(r["req"]["body"]["note"], "first thoughts");
    // The choice is the sheet's: opening it again forgets it.
    b.w_publish_choose(PRIV);
    let _ = v(b.w_publish_choice());
    let o = v(b.publish("", NOW));
    assert!(o["ex"].get("visibility").is_none_or(Value::is_null), "{o}");
}

#[test]
fn a_private_publish_says_its_p_number() {
    let mut b = live();
    let id = local_of(&b, DRAFT);
    b.open(&id);
    let a = v(b.live_command_answer(
        &id,
        200,
        &json!({ "ok": true, "revision": 4, "version": 0, "privateVersion": 1 }).to_string(),
    ));
    assert!(a["fetch"].is_string());
    let o = v(b.live_apply_item(
        &id,
        200,
        &wire(DRAFT, 4, "A draft about tides", PRIV, 0).to_string(),
        "",
    ));
    assert_eq!(o["action"], "published");
    assert_eq!(o["private_label"], "p1");
    assert_eq!(o["permalink"], "", "no public page serves it");
    // It is a private post now, in the Private source.
    b.wr_set_source(PRIV);
    assert!(keys(&b).contains(&own_key(DRAFT)));
}

// ------------------------------------------------------------ refusals

fn says(o: &Value) -> String {
    format!(
        "{} {}",
        o["message"].as_str().unwrap_or_default(),
        o["sub"].as_str().unwrap_or_default()
    )
}

#[test]
fn a_published_post_is_never_made_private() {
    let mut b = live();
    b.open(&local_of(&b, PUBLIC));
    b.edit("A published note, edited", NOW);
    let _ = v(b.w_publish_choice());
    b.w_publish_choose(PRIV);
    let o = v(b.publish("", NOW));
    assert_eq!(o["action"], "toast", "refused before anything is sent");
    assert_eq!(
        o["message"],
        "This post is already public, so it can't be made private."
    );
    assert_eq!(
        o["sub"],
        "Withdraw it instead; a withdrawal is public and permanent."
    );
}

#[test]
fn a_403_on_a_private_publish_says_whose_choice_it_was() {
    let forbidden = json!({ "code": "forbidden", "message": "missing scope" }).to_string();
    // The blyg's default made it private.
    let mut b = live();
    notebook_blyg(&mut b);
    let id = local_of(&b, DRAFT);
    b.open(&id);
    let _ = v(b.live_publish_request(&id, ""));
    let a = v(b.live_command_answer(&id, 403, &forbidden));
    let t = a["error"]["text"].as_str().unwrap();
    assert!(
        t.starts_with(
            "This blyg publishes privately by default, and this sign-in can't write private posts."
        ),
        "{t}"
    );
    assert!(t.contains("Nothing was published."), "{t}");
    // The author chose it.
    let mut b = live();
    let id = local_of(&b, DRAFT);
    b.open(&id);
    let _ = v(b.w_publish_request(&id, "", false, false, None, Some(PRIV.into())));
    let a = v(b.live_command_answer(&id, 403, &forbidden));
    let t = a["error"]["text"].as_str().unwrap();
    assert!(
        t.starts_with("That publish was private, and this sign-in can't write private posts."),
        "{t}"
    );
    // Never "publish publicly instead".
    assert!(!t.to_lowercase().contains("publicly"), "{t}");
}

#[test]
fn text_naming_a_private_post_is_refused_by_its_directive() {
    let mut b = live();
    let id = local_of(&b, DRAFT);
    b.open(&id);
    let _ = v(b.live_publish_request(&id, ""));
    let body = json!({
        "code": "invalid-input", "message": "Some directives cannot be resolved",
        "details": { "errors": [{ "directive": format!("![[{PRIVATE}]]"), "reason": "item is private" }] }
    });
    let a = v(b.live_command_answer(&id, 400, &body.to_string()));
    let t = a["error"]["text"].as_str().unwrap();
    assert!(
        t.starts_with(&format!("![[{PRIVATE}]] names a post that is private.")),
        "{t}"
    );
    assert!(t.contains("make that post public first"), "{t}");
}

#[test]
fn words_drawn_from_a_private_post_publish_only_privately() {
    let mut tainted = wire(DRAFT, 3, "A draft about tides", "draft", 0);
    tainted["provenance"] = json!([{ "model": "a-model", "sources": [], PRIV: true }]);
    let mut b = live_with(json!([tainted]));
    let id = local_of(&b, DRAFT);
    b.open(&id);
    let o = v(b.publish("", NOW));
    assert_eq!(o["action"], "toast");
    assert_eq!(
        o["message"],
        "This post holds text drawn from a private post."
    );
    assert_eq!(o["sub"], "Publish it privately, or discard those changes.");
    // Privately is what the mark allows.
    let _ = v(b.w_publish_choice());
    b.w_publish_choose(PRIV);
    assert_eq!(v(b.publish("", NOW))["action"], "remote_publish");
    // Never "publish publicly instead".
    assert!(!says(&o).contains("Publish publicly"), "{}", says(&o));
}

// ------------------------------------------------------------ the demo

#[test]
fn the_demo_publishes_privately_and_raises_to_public() {
    let mut b = Burrow::new(NOW, None);
    let id = b.create_draft("A thought to keep for now", NOW);
    let c = v(b.w_publish_choice());
    assert_eq!(c["offers_private"], true);
    b.w_publish_choose(PRIV);
    let o = v(b.publish("", NOW));
    assert_eq!(o["action"], "published");
    assert_eq!(o["private_label"], "p1");
    let it = b.store.item(&blyg_core::LocalId(id.clone())).unwrap();
    assert_eq!(it.status, blyg_core::Status::Private);
    assert_eq!(it.version, 0);
    // The Private source lists it.
    b.wr_set_source(PRIV);
    let k = keys(&b);
    assert_eq!(k.len(), 1);
    // Make public: asked, then v1.
    let q = v(b.wr_raise_begin(&k[0]));
    assert!(
        q["question"]
            .as_str()
            .unwrap()
            .starts_with("Make “A thought to keep for now” public?")
    );
    let o = v(b.wr_raise(&k[0], NOW));
    assert_eq!(o["action"], "published");
    assert_eq!(o["version"], 1);
    let it = b.store.item(&blyg_core::LocalId(id)).unwrap();
    assert_eq!(it.status, blyg_core::Status::Public);
    assert!(keys(&b).is_empty(), "nothing private is left");
}

// ------------------------------------------------------------ the page

/// The page asks the Rust for every word and decision above: the publish
/// sheet's wording and ⇧⏎, the card's actions and Make public.
#[test]
fn the_page_draws_what_the_rust_decides() {
    let www = |n: &str| {
        std::fs::read_to_string(format!("{}/www/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    };
    let writing = www("writing.js");
    assert!(writing.contains("w_publish_choice"));
    assert!(writing.contains("w_publish_choose"));
    assert!(writing.contains("shiftKey"), "⇧⏎ in the note field");
    let reading = www("web-reading.js");
    assert!(reading.contains("wr_private"));
    assert!(reading.contains("wr_raise_begin"));
    assert!(reading.contains("wr_raise_question"));
    let core = www("core.js");
    assert!(
        core.contains("r.private"),
        "a private card has no Quote or Reply"
    );
    assert!(
        core.contains("publish_button"),
        "the editor's Publish button"
    );
}
