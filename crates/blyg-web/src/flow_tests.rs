//! The 0.29 flow pass over Burrow web (`scripts/browser-web-flow-pass.sh`,
//! a real local studio, 300+ posts): how the journeys FEEL. What the pass
//! measured as lost, jumpy or chattier than the studio, driven as
//! `www/*.js` drives it; the page's own files are read where the fault was
//! in them. The pass itself holds the timing and shift budgets
//! (`scripts/web-flow-budgets.json`).

use serde_json::{Value, json};

use crate::Burrow;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

fn wire(id: &str, md: &str, status: &str, version: u32) -> Value {
    json!({
        "id": id, "revision": 3, "kind": "thread", "status": status,
        "created": "2026-11-01T10:00:00Z", "updated": "2026-11-05T10:00:00Z",
        "version": version, "contentMd": md, "dirty": false, "stubOf": null,
        "forkedFrom": null, "provenance": [], "responses": "default", "highlight": "default"
    })
}

fn row(rid: &str, kind: &str, md: &str) -> Value {
    json!({
        "subscriptionId": "s1", "remoteId": rid, "subscriptionTitle": "Sample notes",
        "origin": "https://b.blyg.example.com", "kind": kind, "version": 1,
        "created": "2026-11-04T09:00:00Z", "updated": "2026-11-04T09:00:00Z",
        "observedAt": "2026-11-04T09:05:00Z", "contentMd": md, "contentHtml": "",
        "readVersion": null, "hoppers": []
    })
}

/// The www file `name`, as served.
fn www(name: &str) -> String {
    std::fs::read_to_string(format!("{}/www/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

const DRAFT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaa";

fn live_with_a_draft() -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.live_items(&json!([wire(DRAFT, "A draft about tides", "draft", 0)]).to_string());
    b
}

// ------------------------------------------------------------ typing and sync

/// A check of the blyg while you type (the tab shown again, a poll) sent
/// the post being typed once per keystroke burst: 18 saves for one
/// sentence in the pass. The page's own save waits for typing to stop; a
/// background send leaves that post alone until then, and still sends the
/// rest of the outbox.
#[test]
fn a_background_send_leaves_the_post_being_typed_until_typing_stops() {
    let mut b = live_with_a_draft();
    b.open(DRAFT);
    assert!(b.edit("A draft about tides, still", NOW));
    // Mid-word: nothing to send yet.
    assert_eq!(b.outbox_next_settled("[]", NOW + 100.0), "null");
    // Once typing has stopped, it goes.
    let n = v(b.outbox_next_settled("[]", NOW + 900.0));
    assert_eq!(n["op"], "save");
    assert_eq!(n["req"]["body"]["contentMd"], "A draft about tides, still");
    // Publishing sends everything at once (the plain outbox).
    assert_eq!(v(b.outbox_next("[]"))["op"], "save");
}

#[test]
fn a_background_send_still_sends_read_marks_while_you_type() {
    let mut b = live_with_a_draft();
    b.live_reading(
        &json!([row("01R1", "fragment", "A note")]).to_string(),
        "[]",
    );
    let key = v(b.reading_view(NOW, "", false))["rows"][0]["key"]
        .as_str()
        .unwrap()
        .to_string();
    b.open_reading(&key, NOW);
    b.open(DRAFT);
    b.edit("A draft about tides, typing", NOW);
    let n = v(b.outbox_next_settled("[]", NOW + 50.0));
    assert_eq!(n["op"], "read", "the read mark goes; the typed post waits");
}

// ------------------------------------------------------------ loading, not empty

/// On a first start the stream drew "Nothing here" (the source's empty
/// note) for a moment before the first page arrived: an empty state
/// flashing before data. Until the reading list has been read once, the
/// view says it's loading, and has no empty note.
#[test]
fn the_stream_is_loading_not_empty_until_the_list_first_arrives() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let r = v(b.reading_page(NOW, "", false, 40));
    assert_eq!(r["loading"], true);
    assert_eq!(r["empty"], Value::Null, "no empty note while loading");
    b.live_reading("[]", "[]");
    let r = v(b.reading_page(NOW, "", false, 40));
    assert_eq!(r["loading"], false);
    assert!(r["empty"].is_string(), "read, and empty: say so");
    // The demo has its list from the start.
    let d = Burrow::new(NOW, None);
    assert_eq!(v(d.reading_page(NOW, "", false, 40))["loading"], false);
}

#[test]
fn a_held_reading_list_is_not_loading() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.live_reading(
        &json!([row("01R1", "fragment", "A note")]).to_string(),
        "[]",
    );
    let held = b.reading_json();
    let again = Burrow::new_live(NOW, None, Some(held), BASE);
    assert_eq!(v(again.reading_page(NOW, "", false, 40))["loading"], false);
}

/// The phone's Read tab and the desk's stream draw a placeholder while
/// loading, not the empty note.
#[test]
fn the_page_draws_a_placeholder_while_the_stream_loads() {
    for f in ["desk.js", "phone.js"] {
        assert!(www(f).contains("R.loading"), "{f} draws R.loading");
    }
    assert!(www("style.css").contains(".stream-loading"));
}

// ------------------------------------------------------------ leftovers of the last pass

/// A thread's card repeated its title as the start of its excerpt ("A
/// third view on tide pools A third view on tide pools Quoting…"): the
/// heading line wasn't recognised as the title.
#[test]
fn a_thread_card_does_not_repeat_its_title_in_the_excerpt() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let md = "# A third view on tide pools\n\nQuoting the reply, then the third view.";
    b.live_reading(&json!([row("01T1", "thread", md)]).to_string(), "[]");
    let r = &v(b.reading_view(NOW, "", false))["rows"][0];
    assert_eq!(r["title"], "A third view on tide pools");
    let ex = r["excerpt"].as_str().unwrap();
    assert!(ex.starts_with("Quoting the reply"), "excerpt: {ex}");
}

/// The studio's messages start lowercase ("invalid url"); shown as they
/// came, a toast read "invalid url". They're capitalised for display.
#[test]
fn studio_messages_are_shown_with_a_capital() {
    let e = crate::api::read(
        422,
        r#"{"code":"validation","message":"invalid url"}"#,
        None,
    )
    .unwrap_err();
    assert_eq!(e.message(), "Invalid url");
    let e = crate::api::read(
        403,
        r#"{"code":"forbidden","message":"cross-origin owner request denied"}"#,
        None,
    )
    .unwrap_err();
    assert!(
        e.message().ends_with("Cross-origin owner request denied"),
        "{}",
        e.message()
    );
}

/// The Agentic feed's empty state named a version ("comes in Burrow
/// 0.29"); it now names where the setting is.
#[test]
fn the_agentic_feed_names_burrow_desktops_setting() {
    let t = crate::web_reading::AGENTIC_EMPTY;
    assert!(
        t.contains("Burrow desktop can write editions: Settings › Agentic feed"),
        "{t}"
    );
    assert!(!t.contains("0.29"), "{t}");
}

// ------------------------------------------------------------ one tap, kept place

/// Switching between Feed, the Agentic feed, Saved, Background and Raw on
/// the phone took two taps each (☰ Sources, then the source) and a sheet;
/// the studio's is one tap on a row of named buttons. The Read screen has
/// that row.
#[test]
fn the_phone_switches_smart_sources_in_one_tap() {
    let html = www("index.html");
    let strip = html
        .find("id=\"p-srcStrip\"")
        .map(|i| &html[i..i + html[i..].find("</div>").unwrap()])
        .expect("a source strip on the Read screen");
    for s in [
        "smart:all",
        "smart:agentic",
        "smart:shelf",
        "smart:background",
        "smart:raw",
    ] {
        assert!(
            strip.contains(&format!("data-src=\"{s}\"")),
            "{s} in the strip"
        );
    }
}

/// A reload put the phone back on Write and the desk back on Posts (the
/// studio keeps its place in the address). The view is kept in the
/// address's fragment and restored on start.
#[test]
fn a_reload_keeps_the_view() {
    let core = www("core.js");
    assert!(
        core.contains("export function keepPlace"),
        "one place that writes the view"
    );
    for f in ["desk.js", "phone.js"] {
        assert!(www(f).contains("keepPlace("), "{f} keeps its view");
    }
    assert!(
        www("app.js").contains("placeOnStart"),
        "and the start reads it back"
    );
}

/// Burrow opened on Posts, so reading took two inputs (the Reading tab,
/// then a post) where the studio takes one; the desktop has opened on
/// Reading since 0.14. A plain load now lands on Reading (the Feed), on a
/// desk and a phone; an address that names a view (a deep link, or the
/// place a reload keeps) still wins, and a change of layout keeps the view
/// it has. The flow pass holds the journey to one input.
#[test]
fn a_plain_load_opens_on_reading() {
    let app = www("app.js");
    assert!(
        app.contains("placeOnStart() ?? 'reading'"),
        "the start falls back to Reading, not to the layout's first view"
    );
    // The phone reads the desk's word for it.
    assert!(www("phone.js").contains("{ reading: 'read', posts: 'write' }"));
    let budgets: Value =
        serde_json::from_str(include_str!("../../../scripts/web-flow-budgets.json")).unwrap();
    for viewport in ["desktop", "phone"] {
        assert_eq!(
            budgets["journeys"]["open-to-read"][viewport]["inputs"], 1,
            "open-to-read on {viewport}: one input, as the studio"
        );
    }
}

/// Opening on Reading read the blyg's rank twice in the first second
/// (flow pass: `GET /api/reading?order=pace-layered` ×2, and the Feed
/// redrawn in between): once for the reading list's first page, again for
/// the whole list. The rank waits while the reading list is being read,
/// and is read once when it's in.
#[test]
fn the_rank_waits_for_the_reading_list() {
    let live = www("live.js");
    assert!(
        live.contains("S.readingIn = false") && live.contains("S.readingIn = true"),
        "the sync says when the reading list is being read"
    );
    assert!(
        www("web-reading.js").contains("S.readingIn === false"),
        "and the rank isn't read until it's in"
    );
}

/// A sync while reading read the blyg's rank twice (flow pass 0.33 and
/// 0.34: `GET /api/reading?order=pace-layered` and its next page, each ×2,
/// in sync-reading on WebKit and on draft-revise's "leave"). The hold
/// began only once the reading list's head had come back moved: a draw
/// while the head was being read (your posts came in, the list was
/// scrolled deeper) read the rank, the list installed after it marked
/// the rank stale, and it was read again. A refresh that may read the
/// reading list holds the rank from before it reads the head.
#[test]
fn the_rank_waits_for_the_reading_lists_head_too() {
    let live = www("live.js");
    let once = live
        .find("async function refreshOnce")
        .expect("live.js refreshOnce");
    let body = &live[once..];
    let hold = body
        .find("if (plan.reading) S.readingIn = false")
        .expect("refreshOnce holds the rank when it may read the reading list");
    let head = body.find("await headMoved(").expect("the head check");
    assert!(hold < head, "the hold starts before the head is read");
}

/// Subscribing drew the Feed twice in 40-80 ms (flow pass 0.33 and 0.34:
/// 25-30 cards removed and put back at subscribe's confirm): the posts
/// that came in went on top for one draw, then the rank read right after
/// moved them. While the rank of a list that moved is being read, the
/// stream keeps what it shows (src/web_feed.rs `wr_rank_plan` `hold`),
/// for at most `RANK_HOLD_MAX_MS`; another list is drawn at once.
#[test]
fn the_stream_keeps_what_it_shows_while_its_rank_is_read() {
    let wr = www("web-reading.js");
    assert!(wr.contains("plan.hold"), "rankEnsure takes the plan's hold");
    assert!(wr.contains("RANK_HOLD_MAX_MS"), "for at most a while");
    for f in ["desk.js", "phone.js"] {
        assert!(
            www(f).contains("if (!rankEnsure("),
            "{f} draws the stream only when the rank doesn't hold it"
        );
    }
}

/// A list kept deeper for posts that came in above (core.js `keptDepth`)
/// read the rank again from its first page for those few rows (flow pass:
/// sync-reading's arrival, `GET /api/reading?order=pace-layered` and its
/// next page twice). The rank is read as deep as the list was asked for,
/// not for the cards kept on show.
#[test]
fn the_rank_is_not_read_deeper_for_cards_kept_on_show() {
    assert!(www("desk.js").contains("rankEnsure(Math.max(1, rlimit - rgrown))"));
    assert!(www("phone.js").contains("rankEnsure(Math.max(1, streamN - sgrown))"));
}

/// Opening on Reading with nothing held drew the Feed while it filled:
/// your posts, then the list's first page, then the whole list, then the
/// rank, each moving cards that were on show (flow pass: 30-50 cards
/// removed and put back per journey). A first start shows the stream's
/// placeholder until the list and its rank are in, or 1.5 s, whichever
/// is first (a long list still shows its first page soon).
#[test]
fn a_first_start_on_reading_draws_the_feed_once() {
    let live = www("live.js");
    assert!(
        live.contains("S.readingFill = true"),
        "the start holds the stream"
    );
    assert!(
        live.contains("setTimeout(fillDone, FILL_MAX_MS)"),
        "for at most a while"
    );
    assert!(www("core.js").contains("export function fillDone"));
    assert!(
        www("web-reading.js").contains("fillDone()"),
        "the rank ends the hold"
    );
    for f in ["desk.js", "phone.js"] {
        assert!(
            www(f).contains("R.rows.length && !S.readingFill"),
            "{f} shows the placeholder while held"
        );
    }
}

/// "Loading Burrow…" flashed for a few frames on a fast start (a spinner
/// shorter than 150 ms). It appears only when the start is slow.
#[test]
fn the_loading_note_waits_before_it_shows() {
    let css = www("style.css") + &www("phone.css");
    assert!(
        css.contains("--loading-delay"),
        "the loading notes are delayed"
    );
}

/// A failed look-up in Subscribe went by as a toast; the form then looked
/// as if nothing had happened. The reason stays in the form.
#[test]
fn a_failed_subscribe_says_why_in_the_form() {
    let js = www("web-reading.js");
    assert!(
        js.contains("screen.error"),
        "the subscribe screen keeps its error"
    );
    assert!(js.contains("class=\"wr-error\""), "and draws it");
}

/// On a first open the desk's list said "No matches. Press ⏎ to start “”."
/// for a few frames before your posts arrived. Until they first arrive the
/// list says it's loading; with no query there's no "No matches".
#[test]
fn your_posts_are_loading_not_missing_until_they_first_arrive() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    assert_eq!(v(b.view(NOW))["loading"], true);
    b.live_items("[]");
    assert_eq!(v(b.view(NOW))["loading"], false);
    let held = b.to_json();
    let again = Burrow::new_live(NOW, Some(held), None, BASE);
    assert_eq!(
        v(again.view(NOW))["loading"],
        false,
        "held from a last visit"
    );
    assert_eq!(v(Burrow::new(NOW, None).view(NOW))["loading"], false);
    let desk = www("desk.js");
    assert!(desk.contains("V.loading"), "the desk draws it");
    assert!(
        desk.contains("Nothing written yet"),
        "an empty query isn't a search"
    );
}

/// WebKit fetched the WebAssembly twice on every open (4.4 MB, 1.5 MB
/// compressed, twice on a phone): it doesn't hand a `<link rel="preload"
/// as="fetch">` to the app's own fetch. net.js, which runs first, asks for
/// it once and app.js gives that answer to the wasm's init.
#[test]
fn the_wasm_is_fetched_once() {
    let html = www("index.html");
    assert!(
        !html.contains(r#"<link rel="preload" href="pkg/blyg_web_bg.wasm""#),
        "no preload WebKit fetches again"
    );
    assert!(www("net.js").contains("export const WASM = fetch("));
    assert!(www("app.js").contains("init({ module_or_path: WASM })"));
}
