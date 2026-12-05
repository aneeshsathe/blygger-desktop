//! The defects the 0.29.x user-testing pass left in Burrow web: what a
//! cold start costs the blyg, a refresh that says nothing about what came
//! in, a thread card that reads its title twice, and a studio message
//! spliced into a toast mid-sentence. Driven as `www/*.js` drives it; the
//! page's own files are read where the fault is in them, as
//! `flow_tests.rs` does.

use serde_json::{Value, json};

use crate::Burrow;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

/// The www file `name`, as served.
fn www(name: &str) -> String {
    std::fs::read_to_string(format!("{}/www/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// A file of this crate, beside `www/`.
fn crate_file(name: &str) -> String {
    std::fs::read_to_string(format!("{}/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// One row of someone else's blyg, unread.
fn row(rid: &str, md: &str) -> Value {
    json!({
        "subscriptionId": "s1", "remoteId": rid, "subscriptionTitle": "Sample notes",
        "origin": "https://b.blyg.example.com", "kind": "thread", "version": 1,
        "created": "2026-11-04T09:00:00Z", "updated": "2026-11-04T09:00:00Z",
        "observedAt": "2026-11-04T09:05:00Z", "contentMd": md, "contentHtml": "",
        "readVersion": null, "hoppers": []
    })
}

/// One of your own posts, as `GET /api/items` sends it. Published, so it
/// is a row of Reading too (`blyg_core::own::rows`) — a draft is not, and
/// would make "your own post is not news" pass for the wrong reason.
fn wire(id: &str, md: &str) -> Value {
    json!({
        "id": id, "revision": 3, "kind": "thread", "status": "public",
        "created": "2026-11-01T10:00:00Z", "updated": "2026-11-05T10:00:00Z",
        "version": 1, "contentMd": md, "dirty": false, "stubOf": null,
        "forkedFrom": null, "provenance": [], "responses": "default", "highlight": "default"
    })
}

/// A server id of the shape the blyg sends (26 characters).
const OWN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaa";

// ------------------------------------------------------- a card's title, once

/// A thread's card reads `<i>title</i> excerpt`, so the excerpt must not
/// start with the title again. `excerpt` skipped the first line only when
/// it was that line *as written*, so a heading with any Markdown in it
/// ("# A *third* view", a labelled link, inline code) didn't match the
/// title (which is the line's plain text) and was read out twice.
#[test]
fn a_thread_card_does_not_repeat_a_title_written_with_markdown() {
    for md in [
        "# A *third* view on tide pools\n\nQuoting the reply, then the third view.",
        "# A `third` view on tide pools\n\nQuoting the reply, then the third view.",
        "# A **third** view on tide pools\n\nQuoting the reply, then the third view.",
    ] {
        let mut b = Burrow::new_live(NOW, None, None, BASE);
        b.live_reading(&json!([row("01T1", md)]).to_string(), "[]");
        let r = &v(b.reading_view(NOW, "", false))["rows"][0];
        assert_eq!(r["title"], "A third view on tide pools", "{md}");
        let ex = r["excerpt"].as_str().unwrap();
        assert!(
            ex.starts_with("Quoting the reply"),
            "the title again in the excerpt: {ex:?} ({md})"
        );
    }
}

// --------------------------------------------------- what came in, said once

/// Sync brings posts in and the page said nothing: the desktop tells you
/// what there is to read. A refresh says how many came in since this
/// browser was last here, and counts from there once it has said so.
#[test]
fn a_refresh_says_how_many_reading_rows_came_in_since_the_last_visit() {
    let mut first = Burrow::new_live(NOW, None, None, BASE);
    // A browser that held nothing has no news: the start's own fill is
    // not "47 new".
    let out = v(first.live_reading(&json!([row("r1", "# One\n\nBody.")]).to_string(), "[]"));
    assert_eq!(out["new"], 0, "{out}");
    assert!(out["toast"].is_null(), "a first fill is not news: {out}");
    first.reading_news_seen();
    let cache = first.reading_json();

    // Opened again on what it held: what came in on top of it is news.
    let mut b = Burrow::new_live(NOW, None, Some(cache), BASE);
    let rows = json!([row("r2", "# Two\n\nBody."), row("r1", "# One\n\nBody.")]);
    let out = v(b.live_reading(&rows.to_string(), "[]"));
    assert_eq!(out["new"], 1, "{out}");
    assert_eq!(out["toast"], "1 new to read");

    // Said once: the same list again is no news.
    b.reading_news_seen();
    let out = v(b.live_reading(&rows.to_string(), "[]"));
    assert_eq!(out["new"], 0, "{out}");
    assert!(out["toast"].is_null(), "{out}");

    // And it counts, in the list's words.
    let more = json!([
        row("r4", "# Four\n\nBody."),
        row("r3", "# Three\n\nBody."),
        row("r2", "# Two\n\nBody."),
        row("r1", "# One\n\nBody."),
    ]);
    let out = v(b.live_reading(&more.to_string(), "[]"));
    assert_eq!(out["toast"], "2 new to read");
}

/// Your own posts are rows of the reading list too, and a post you have
/// read is not something to read: neither is news.
#[test]
fn the_new_notice_leaves_out_your_posts_and_what_you_have_read() {
    let mut first = Burrow::new_live(NOW, None, None, BASE);
    first.live_reading(&json!([row("r1", "# One\n\nBody.")]).to_string(), "[]");
    first.reading_news_seen();
    let cache = first.reading_json();

    let mut b = Burrow::new_live(NOW, None, Some(cache), BASE);
    // A post of yours comes in (it is a row of Reading): no news.
    b.live_items(&json!([wire(OWN, "# Mine\n\nBody.")]).to_string());
    let rows = json!([row("r1", "# One\n\nBody.")]);
    let out = v(b.live_reading(&rows.to_string(), "[]"));
    assert_eq!(out["new"], 0, "your own post is not news: {out}");

    // A row that arrives already read is not something to read.
    let mut read = row("r5", "# Five\n\nBody.");
    read["readVersion"] = json!(1);
    let out = v(b.live_reading(
        &json!([read, row("r1", "# One\n\nBody.")]).to_string(),
        "[]",
    ));
    assert_eq!(out["new"], 0, "a read row is not news: {out}");
}

/// The page says it: the install's answer is read, not dropped, and a
/// finished refresh counts from there.
#[test]
fn the_page_says_the_new_notice_and_counts_from_there() {
    let live = www("live.js");
    assert!(
        live.contains("function news("),
        "live.js says what an install brought in"
    );
    assert_eq!(
        live.matches("news(S.B.live_reading(").count(),
        2,
        "both installs (the first page, and the whole list) go through it"
    );
    assert!(
        live.contains("S.B.reading_news_seen();"),
        "a finished refresh counts from there"
    );
}

// ------------------------------------------------- a studio message, as a line

/// The studio writes its messages lowercase ("invalid url"). Spliced after
/// a full stop, a toast read "Your blyg refused that address. invalid
/// url", which looks like a glitch. `ApiError::message` capitalises them
/// (`flow_tests.rs`); the copies-elsewhere answers didn't.
#[test]
fn a_studio_message_in_a_copies_toast_starts_with_a_capital() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let text = |s: String| v(s)["error"]["text"].as_str().unwrap().to_string();
    assert_eq!(
        text(b.w_copies_answer("x", 1.0, 422, r#"{"error":{"message":"invalid url"}}"#)),
        "Your blyg refused that address. Invalid url"
    );
    assert_eq!(
        text(b.w_copies_answer("x", 1.0, 409, r#"{"error":{"message":"too many entries"}}"#)),
        "Your blyg didn't take that. Too many entries"
    );
    // No message of its own: a sentence, not a dangling space.
    assert_eq!(
        text(b.w_copies_answer("x", 1.0, 422, "{}")),
        "Your blyg refused that address."
    );
}

// --------------------------------------------- what an open costs the blyg

/// What a cold live start asks the blyg's host for, besides the reading
/// list's own pages (which `scripts/browser-web-perf-check.sh` counts
/// apart): the page itself, its stylesheets, its modules and the
/// WebAssembly, the ET Book faces, the icon and the manifest, the service
/// worker, and the owner-API reads a start makes. The 0.29.x pass counted
/// 32–34 on open, over the perf check's budget of 30; five of them were
/// stylesheets. Lowered when a change beats it, never raised.
const COLD_START_REQUESTS: usize = 28;

#[test]
fn a_cold_start_stays_within_its_request_budget() {
    let html = www("index.html");
    let net = www("net.js");
    let n = |hay: &str, pat: &str| hay.matches(pat).count();

    let sheets = n(&html, r#"rel="stylesheet""#);
    let modules = n(&html, r#"rel="modulepreload""#) + n(&html, r#"<script type="module" async"#);
    let marks = n(&html, r#"rel="icon""#)
        + n(&html, r#"rel="apple-touch-icon""#)
        + n(&html, r#"rel="manifest""#);
    // The faces the page draws with, fetched as it draws them.
    let faces = n(&www("style.css"), "@font-face");
    // net.js's early reads, and the first page of each list it reads on a
    // first start. The reading list's own pages are counted apart.
    let early = n(&net, "prefetch('/api/");
    let firsts = net
        .lines()
        .find(|l| l.contains("FIRST_PAGES ="))
        .expect("net.js names the first pages a start reads");
    let first_pages = n(firsts, "'/api/") - n(firsts, "'/api/reading");
    // And the shelf, which the first refresh reads (live.js `syncShelf`).
    let api = early + first_pages + 1;

    let total = 1 + sheets + modules + marks + faces + 1 + 1 + api;
    assert!(
        total <= COLD_START_REQUESTS,
        "a cold start asks for {total} (budget {COLD_START_REQUESTS}): \
         the page 1, stylesheets {sheets}, modules {modules}, marks {marks}, \
         faces {faces}, the wasm 1, the service worker 1, owner API {api}"
    );
}

/// The stylesheets were five files, every one of them in front of the
/// first paint. The page links one, which `serve.sh` builds from the five
/// sources in the cascade's order.
#[test]
fn the_page_links_one_stylesheet_built_from_the_area_sources() {
    let html = www("index.html");
    assert_eq!(
        html.matches(r#"rel="stylesheet""#).count(),
        1,
        "one stylesheet in front of the first paint"
    );
    assert!(
        html.contains(r#"<link rel="stylesheet" href="burrow.css">"#),
        "index.html links burrow.css"
    );
    let sh = crate_file("serve.sh");
    // In the order the five <link>s had, so the cascade is unchanged.
    let order = [
        "style.css",
        "phone.css",
        "web-reading.css",
        "writing.css",
        "hub.css",
        "agentic.css",
    ];
    let at: Vec<usize> = order
        .iter()
        .map(|f| {
            sh.find(&format!("www/{f}"))
                .unwrap_or_else(|| panic!("serve.sh builds burrow.css from www/{f}"))
        })
        .collect();
    assert!(
        at.windows(2).all(|w| w[0] < w[1]),
        "serve.sh must name the stylesheets in the cascade's order: {order:?}"
    );
    assert!(sh.contains("burrow.css"), "serve.sh writes dist/burrow.css");
}

/// The Background lens is `GET /api/reading?background=true`, read page by
/// page. The studio works it out from the reading list, the subscriptions
/// and the settings, never from your own posts (docs/SPEC.md,
/// `BACKGROUND_DEPS`: "not `items`"), but a browser marked it stale on
/// every own-posts install — so it read the whole lens again on every
/// start, and again after every publish, restore, withdraw or draft
/// delete. `/api/reading` is a read the studio does not short-circuit on a
/// 304, so each one costs it a full scan.
#[test]
fn your_own_posts_do_not_make_the_background_lens_stale() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let caps = json!({
        "contractVersion": "6.2.0",
        "operations": [blyg_core::background::OPERATION],
        "extensions": [],
    });
    b.wr_loaded("capabilities", &caps.to_string());
    b.live_reading(&json!([row("r1", "# One\n\nBody.")]).to_string(), "[]");
    assert!(b.wr_bg_wanted(), "the lens has never been read");
    b.wr_loaded("background", "[]");
    assert!(!b.wr_bg_wanted(), "the lens was just read");

    // Your posts come in (a start, or your own publish): the lens is
    // worked out from none of them.
    b.live_items(&json!([wire(OWN, "# Mine\n\nBody.")]).to_string());
    assert!(
        !b.wr_bg_wanted(),
        "an own-posts install read the whole Background lens again"
    );

    // The reading list moves: the lens is worked out from that, so it is
    // stale, as native sync has it.
    b.live_reading(&json!([row("r2", "# Two\n\nBody.")]).to_string(), "[]");
    assert!(
        b.wr_bg_wanted(),
        "a reading install leaves the lens to be read again"
    );
}
