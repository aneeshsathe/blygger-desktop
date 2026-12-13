//! --- web lists (0.33) --- The web's lists in the studio's order, driven
//! as the page drives them, with the blyg's answers written out by hand:
//! the Feed's pace-layered order is the blyg's rank (F5), a hopper lists
//! in the order its posts went in (F3), Mentions and Private follow the
//! Feed (F6), the Mentions screen is the studio's order (F11), an
//! unread-only view keeps what you just read (F10), the order control
//! says what the studio says (F7), and a reload doesn't read the whole
//! list again when its head is as held (F12).
//!
//! The rank's rule (`web_feed::ranked_arrange`) is judged by laws over
//! generated histories, against a model built apart from it (R0–R2). This
//! crate has no proptest, so the histories come from a seeded generator
//! here: fixed seeds 1, 2 and 3, and a random one; a failure prints the
//! `BLYG_LAW_SEED=… cargo test` line that replays it.

use std::collections::HashSet;

use blyg_core::Mention;
use serde_json::{Value, json};

use crate::Burrow;
use crate::web_feed::{Ranked, ranked_arrange};
use crate::web_reading::mention_order;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

fn row(sub: &str, rid: &str, updated: &str) -> Value {
    json!({
        "subscriptionId": sub, "remoteId": rid, "subscriptionTitle": format!("Sub {sub}"),
        "origin": format!("https://{sub}.example.com"), "kind": "fragment", "version": 1,
        "created": updated, "updated": updated,
        "observedAt": updated, "contentMd": format!("Invented note {rid}"),
        "contentHtml": format!("<p>Invented note {rid}</p>"), "readVersion": null, "hoppers": []
    })
}

fn at(day: u32) -> String {
    format!("2026-11-{day:02}T09:00:00Z")
}

/// A `GET /api/reading` entry for a reading key `sub|remoteId`.
fn entry(key: &str) -> Value {
    let (sub, rid) = key.split_once('|').unwrap();
    if sub == blyg_core::OWN_SUBSCRIPTION {
        return json!({ "key": format!("own:{rid}"), "source": "own", "own": { "id": rid } });
    }
    json!({ "key": format!("imported:[\"{sub}\",\"{rid}\"]"), "source": "imported", "imported": { "subscriptionId": sub, "remoteId": rid } })
}

fn entries(keys: &[&str]) -> String {
    Value::Array(keys.iter().map(|k| entry(k)).collect()).to_string()
}

/// A live blyg that keeps the reader order (studio 0.68+), pace-layered,
/// reading four posts from two blygs, dated a1 (oldest) … b2 (newest).
fn live() -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.w_set_settings(&json!({ "readerOrder": "pace-layered" }).to_string());
    let rows = json!([
        row("a", "a1", &at(1)),
        row("b", "b1", &at(2)),
        row("a", "a2", &at(3)),
        row("b", "b2", &at(4))
    ]);
    b.live_reading(&rows.to_string(), "[]");
    b
}

fn keys(b: &Burrow) -> Vec<String> {
    v(b.reading_view(NOW, "", false))["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap().to_string())
        .collect()
}

// ------------------------------------------------------------ F5: the rank

#[test]
fn the_pace_layered_feed_is_the_blygs_rank() {
    let mut b = live();
    // The studio ranks with facts the page lacks (changelogs, pins): its
    // order stands, whatever the dates say.
    let rank = ["a|a1", "b|b2", "a|a2", "b|b1"];
    b.wr_rank_loaded(&entries(&rank), true);
    assert_eq!(keys(&b), rank);
    // A subscription keeps the rank's order among its rows.
    b.wr_set_source("sub:a");
    assert_eq!(keys(&b), ["a|a1", "a|a2"]);
}

#[test]
fn chronological_is_still_sorted_here() {
    let mut b = live();
    b.wr_rank_loaded(&entries(&["a|a1", "b|b2", "a|a2", "b|b1"]), true);
    b.wr_set_reader_order("newest");
    assert_eq!(keys(&b), ["b|b2", "a|a2", "b|b1", "a|a1"]);
    assert_eq!(
        b.wr_rank_plan(100),
        "null",
        "no rank is read for chronological"
    );
}

#[test]
fn a_post_that_came_in_since_the_rank_goes_on_top_and_moves_nothing() {
    let mut b = live();
    b.wr_rank_loaded(&entries(&["a|a1", "b|b2", "a|a2", "b|b1"]), true);
    // An older post, read in after the rank: on top all the same.
    let rows = json!([
        row("a", "a1", &at(1)),
        row("b", "b1", &at(2)),
        row("a", "a2", &at(3)),
        row("b", "b2", &at(4)),
        row("a", "a0", "2026-10-01T09:00:00Z")
    ]);
    b.live_reading(&rows.to_string(), "[]");
    assert_eq!(keys(&b), ["a|a0", "a|a1", "b|b2", "a|a2", "b|b1"]);
    // And the rank is read again (the list moved).
    assert_ne!(b.wr_rank_plan(100), "null");
}

#[test]
fn the_rank_is_read_when_missing_stale_or_short() {
    let mut b = live();
    let plan = v(b.wr_rank_plan(100));
    assert_eq!(plan["path"], "/api/reading");
    assert_eq!(plan["query"], "order=pace-layered");
    assert_eq!(plan["limit"], 50, "the studio's page holds at most 50");
    assert_eq!(plan["rows"], 100);
    b.wr_rank_loaded(&entries(&["a|a1", "b|b2"]), false);
    assert_eq!(b.wr_rank_plan(2), "null", "two ranked, two shown");
    assert_ne!(
        b.wr_rank_plan(150),
        "null",
        "the list shows more than the pages read"
    );
    assert_eq!(v(b.wr_rank_plan(150))["rows"], 150);
    b.wr_rank_loaded(&entries(&["a|a1", "b|b2", "a|a2", "b|b1"]), true);
    assert_eq!(b.wr_rank_plan(150), "null", "the whole list is ranked");
    // The demo, and a blyg without the setting, read none.
    let demo = Burrow::new(NOW, None);
    assert_eq!(demo.wr_rank_plan(100), "null");
    let mut old = Burrow::new_live(NOW, None, None, BASE);
    old.w_set_settings(&json!({}).to_string());
    assert_eq!(old.wr_rank_plan(100), "null");
}

/// Subscribing, or a sync while reading, drew the Feed twice in 40-80 ms
/// (flow pass 0.33 and 0.34: 25-30 cards removed and put back at
/// subscribe's confirm, 3 at sync-reading's arrival): what came in went on
/// top and pushed the list's last cards off its page, then the rank read
/// right after put both back. When the list moved under a rank already
/// drawn, the plan says to keep what's drawn until the rank is in
/// (`hold`, web-reading.js `rankEnsure`); a first rank, or one read only
/// deeper, holds nothing.
#[test]
fn the_list_that_moved_waits_for_its_rank() {
    let mut b = live();
    let first = v(b.wr_rank_plan(100));
    assert_eq!(first["hold"], false, "no rank drawn yet: nothing to keep");
    b.wr_rank_loaded(&entries(&["a|a1", "b|b2"]), false);
    assert_eq!(
        v(b.wr_rank_plan(150))["hold"],
        false,
        "read deeper only: the rows shown stay as they are"
    );
    let rows = json!([
        row("a", "a1", &at(1)),
        row("b", "b1", &at(2)),
        row("a", "a2", &at(3)),
        row("b", "b2", &at(4)),
        row("c", "c1", &at(5))
    ]);
    b.live_reading(&rows.to_string(), "[]");
    let plan = v(b.wr_rank_plan(100));
    assert_eq!(plan["hold"], true, "the list moved: draw it once, ranked");
    b.wr_rank_loaded(&entries(&["a|a1", "c|c1", "b|b2"]), false);
    assert_eq!(b.wr_rank_plan(3), "null", "and then nothing is held");
}

/// Opening on Reading spent ~190 ms of a 200-290 ms long task in
/// `reading_page`, ~160 of it working out excerpts (each renders the
/// post's Markdown, linkify and all), and a sync that read the list again
/// worked every shown excerpt out again: the install threw the excerpts
/// away, though each is kept by its row's version. A list read again works
/// out only the excerpts of rows that are new or changed.
#[test]
fn a_list_read_again_works_out_only_the_new_excerpts() {
    let made = || crate::read_api::EXCERPTS_MADE.with(std::cell::Cell::get);
    let mut b = live();
    let rows = |n: u32| {
        Value::Array(
            (1..=n)
                .map(|i| {
                    row(
                        "a",
                        &format!("a{i}"),
                        &format!("2026-10-{:02}T09:00:00Z", i),
                    )
                })
                .collect(),
        )
        .to_string()
    };
    b.live_reading(&rows(20), "[]");
    let _ = b.reading_page(NOW, "", false, 100);
    let first = made();
    b.live_reading(&rows(21), "[]");
    let _ = b.reading_page(NOW, "", false, 100);
    assert_eq!(made() - first, 1, "one row came in: one excerpt worked out");
    // A row whose text changed is worked out again, whatever its version.
    let mut changed: Value = serde_json::from_str(&rows(21)).unwrap();
    changed[0]["contentMd"] = json!("Invented note a1\n\nA rewritten line.");
    changed[0]["contentHtml"] = json!("<p>Invented note a1</p>\n<p>A rewritten line.</p>");
    b.live_reading(&changed.to_string(), "[]");
    let page = v(b.reading_page(NOW, "", false, 100));
    assert_eq!(made() - first, 2, "the changed row's excerpt is new");
    assert!(
        page["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["excerpt"].as_str().unwrap_or("").contains("rewritten")),
        "and shown"
    );
}

/// A sync while reading on the phone still drew the Feed twice (flow pass,
/// after the hold: 3 cards gone for 12 ms): a rank read already under way
/// when the list came in landed after it, said the rank was fresh, and the
/// list was drawn with the arrivals on top, then moved. A rank read that
/// began before the list last came in leaves the rank to be read again,
/// and the list held till then.
#[test]
fn a_rank_read_from_before_the_list_came_in_is_read_again() {
    let mut b = live();
    b.wr_rank_loaded(&entries(&["a|a1", "b|b2", "a|a2", "b|b1"]), true);
    b.live_reading(
        &json!([
            row("a", "a1", &at(1)),
            row("b", "b1", &at(2)),
            row("a", "a2", &at(3)),
            row("b", "b2", &at(4))
        ])
        .to_string(),
        "[]",
    );
    let plan = v(b.wr_rank_plan(4));
    let asked = plan["gen"]
        .as_f64()
        .expect("the plan says which list it ranks");
    // The list comes in again while that read is under way.
    b.live_reading(
        &json!([
            row("a", "a1", &at(1)),
            row("b", "b1", &at(2)),
            row("a", "a2", &at(3)),
            row("b", "b2", &at(4)),
            row("c", "c1", &at(5))
        ])
        .to_string(),
        "[]",
    );
    b.wr_rank_loaded_at(&entries(&["a|a1", "b|b2", "a|a2", "b|b1"]), true, asked);
    let again = v(b.wr_rank_plan(5));
    assert_eq!(again["hold"], true, "read before c1 came in: not its rank");
    b.wr_rank_loaded_at(
        &entries(&["a|a1", "c|c1", "b|b2", "a|a2", "b|b1"]),
        true,
        again["gen"].as_f64().unwrap(),
    );
    assert_eq!(b.wr_rank_plan(5), "null", "read after: the rank stands");
}

#[test]
fn rows_below_the_pages_read_follow_them() {
    let mut b = live();
    // Two pages' worth read, of a longer list: the rest after the ranked.
    b.wr_rank_loaded(&entries(&["a|a1", "b|b1"]), false);
    let k = keys(&b);
    assert_eq!(&k[..2], ["a|a1", "b|b1"]);
    assert_eq!(k.len(), 4);
}

#[test]
fn the_rank_is_kept_with_the_reading_list() {
    let mut b = live();
    let rank = ["a|a1", "b|b2", "a|a2", "b|b1"];
    b.wr_rank_loaded(&entries(&rank), true);
    let reading = b.reading_json();
    let mut again = Burrow::new_live(NOW, None, Some(reading), BASE);
    again.w_set_settings(&json!({ "readerOrder": "pace-layered" }).to_string());
    assert_eq!(keys(&again), rank, "a reload draws the rank it held");
    assert_eq!(
        again.wr_rank_plan(4),
        "null",
        "and reads it again only when the list moves"
    );
}

#[test]
fn background_takes_the_order_its_lens_was_read_in() {
    let b = live();
    assert!(
        v(b.wr_list("background"))["query"]
            .as_str()
            .unwrap()
            .contains("order=pace-layered"),
        "the Background lens is read in the Feed's order"
    );
    let mut b = b;
    b.wr_set_reader_order("newest");
    assert!(
        !v(b.wr_list("background"))["query"]
            .as_str()
            .unwrap()
            .contains("order=pace-layered")
    );
}

// ------------------------------------------------------------ F6: Mentions and Private

#[test]
fn mentions_follow_the_feeds_order() {
    let mut b = live();
    b.wr_loaded("lens", &entries(&["a|a1", "b|b2", "b|b1"]));
    b.wr_rank_loaded(&entries(&["b|b1", "a|a2", "a|a1", "b|b2"]), true);
    b.wr_set_source("mentions");
    assert_eq!(keys(&b), ["b|b1", "a|a1", "b|b2"]);
}

fn wire(id: &str, md: &str, status: &str, updated: &str) -> Value {
    json!({
        "id": id, "revision": 3, "kind": "fragment", "status": status,
        "created": updated, "updated": updated,
        "version": 0, "contentMd": md, "dirty": false, "stubOf": null,
        "forkedFrom": null, "provenance": [], "responses": "default", "highlight": "default"
    })
}

#[test]
fn private_follows_the_feeds_order() {
    let mut b = live();
    b.live_items(
        &json!([
            wire("p1", "An invented private note", "private", &at(1)),
            wire("p2", "Another invented private note", "private", &at(2))
        ])
        .to_string(),
    );
    let own = |id: &str| format!("{}|{id}", blyg_core::OWN_SUBSCRIPTION);
    b.wr_set_source("private");
    assert_eq!(
        keys(&b),
        [own("p2"), own("p1")],
        "chronological without a rank"
    );
    let rank = [own("p1"), "a|a1".into(), own("p2")];
    b.wr_rank_loaded(
        &entries(&rank.iter().map(String::as_str).collect::<Vec<_>>()),
        true,
    );
    assert_eq!(keys(&b), [own("p1"), own("p2")]);
}

// ------------------------------------------------------------ F3: hoppers

#[test]
fn a_hopper_lists_in_the_order_its_posts_went_in() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let mut rows = vec![
        row("a", "old", &at(1)),
        row("a", "new", &at(4)),
        row("a", "mid", &at(2)),
    ];
    for r in &mut rows {
        r["hoppers"] = json!(["h1"]);
    }
    b.live_reading(
        &Value::Array(rows).to_string(),
        &json!([{ "id": "h1", "name": "Kelp", "slug": null, "public": false }]).to_string(),
    );
    b.wr_set_source("hopper:h1");
    let want = v(b.wr_hopper_wants("h1"));
    assert_eq!(want["path"], "/api/hoppers/h1/memberships");
    // Put in oldest post first, then the newest, then the middle one.
    let m = |rid: &str, when: &str| json!({ "hopperId": "h1", "subscriptionId": "a", "remoteId": rid, "addedAt": when });
    b.wr_hopper_members(
        "h1",
        &json!([
            m("old", "2026-11-05T10:00:00.000Z"),
            m("new", "2026-11-05T10:00:02.000Z"),
            m("mid", "2026-11-05T10:00:04.000Z")
        ])
        .to_string(),
    );
    assert_eq!(keys(&b), ["a|mid", "a|new", "a|old"]);
    assert_eq!(b.wr_hopper_wants("h1"), "null", "read once a session");
    // Taken out and put back here: on top.
    b.toggle_hopper("a|old", "h1");
    b.toggle_hopper("a|old", "h1");
    assert_eq!(keys(&b)[0], "a|old");
}

#[test]
fn a_hoppers_order_comes_with_the_memberships_a_refresh_reads() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.live_reading(
        &json!([row("a", "x", &at(1)), row("a", "y", &at(3))]).to_string(),
        "[]",
    );
    let hoppers =
        json!([{ "id": "h1", "name": "Kelp", "slug": null, "public": false }]).to_string();
    let m = |rid: &str, when: &str| json!({ "hopperId": "h1", "subscriptionId": "a", "remoteId": rid, "addedAt": when });
    b.live_hoppers(
        &hoppers,
        &json!({ "h1": [m("x", "2026-11-05T10:00:09Z"), m("y", "2026-11-05T10:00:01Z")] })
            .to_string(),
    );
    b.wr_set_source("hopper:h1");
    assert_eq!(keys(&b), ["a|x", "a|y"]);
    assert_eq!(b.wr_hopper_wants("h1"), "null");
}

// ------------------------------------------------------------ F11: the Mentions screen

fn mention(id: &str, verified: Option<&str>, first_seen: &str) -> Mention {
    Mention {
        id: id.into(),
        target_item_id: "t".into(),
        status: if verified.is_some() {
            "verified"
        } else {
            "pending"
        }
        .into(),
        relation: None,
        source: format!("https://c.example.com/{id}"),
        source_origin: None,
        source_id: None,
        source_kind: None,
        source_version: None,
        source_author: None,
        first_seen: first_seen.into(),
        verified_at: verified.map(str::to_string),
        hidden: false,
    }
}

#[test]
fn the_mentions_screen_is_verified_newest_then_last_seen_then_id() {
    let last_seen = [
        ("m1", "2026-11-05T10:00:00Z"),
        ("m2", "2026-11-05T12:00:00Z"),
        ("m3", "2026-11-05T12:00:00Z"),
        ("m4", "2026-11-06T00:00:00Z"),
    ]
    .into_iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect();
    let mut ms = [
        mention("m4", None, "2026-11-06T00:00:00Z"),
        mention("m1", Some("2026-11-05T11:00:00Z"), "2026-11-01T00:00:00Z"),
        mention("m3", Some("2026-11-05T09:00:00Z"), "2026-11-04T00:00:00Z"),
        mention("m2", Some("2026-11-05T09:00:00Z"), "2026-11-02T00:00:00Z"),
    ];
    ms.sort_by(|a, b| mention_order(a, b, &last_seen));
    let ids: Vec<&str> = ms.iter().map(|m| m.id.as_str()).collect();
    // Verified newest first (m1), ties by last seen (m2 = m3: by id), the
    // unverified last (m4, though it was seen last).
    assert_eq!(ids, ["m1", "m2", "m3", "m4"]);
}

// ------------------------------------------------------------ F10: unread only

#[test]
fn an_unread_only_view_keeps_the_post_you_just_read() {
    let mut b = live();
    let unread = |b: &Burrow| -> Vec<String> {
        v(b.reading_view(NOW, "", true))["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["key"].as_str().unwrap().to_string())
            .collect()
    };
    let before = unread(&b);
    assert_eq!(before.len(), 4);
    b.set_read("a|a2", true);
    assert_eq!(unread(&b), before, "read, and still where it was");
    // Leave the view (all posts), come back: it's gone.
    b.reading_view(NOW, "", false);
    assert!(!unread(&b).contains(&"a|a2".to_string()));
}

#[test]
fn all_unread_keeps_the_post_you_just_read() {
    let mut b = live();
    b.wr_set_source("smart:unread");
    assert_eq!(keys(&b).len(), 4);
    b.set_read("b|b1", true);
    assert!(keys(&b).contains(&"b|b1".to_string()));
    b.wr_set_source("smart:all");
    keys(&b);
    b.wr_set_source("smart:unread");
    assert!(!keys(&b).contains(&"b|b1".to_string()));
}

// ------------------------------------------------------------ F7: the order control

#[test]
fn the_order_control_says_what_the_studio_says() {
    let mut b = live();
    let c = v(b.wr_order_control());
    assert_eq!(c["value"], "pace-layered");
    assert_eq!(c["label"], "Pace-layered");
    assert_eq!(c["shown"], true);
    let labels: Vec<&str> = c["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["Pace-layered", "Chronological"]);
    b.wr_set_reader_order("newest");
    let c = v(b.wr_order_control());
    assert_eq!(c["note"], "By when each item or version arrived.");
    assert!(!c["note"].as_str().unwrap().contains("own date"));
    b.wr_set_source("smart:raw");
    assert_eq!(
        v(b.wr_order_control())["shown"],
        false,
        "Raw keeps its own order"
    );
}

#[test]
fn the_page_shows_the_order_on_the_list_and_binds_a_key() {
    let core = include_str!("../www/core.js");
    let desk = include_str!("../www/desk.js");
    let phone = include_str!("../www/phone.js");
    let keys = include_str!("../www/keys.js");
    assert!(
        core.contains("export function orderBarHtml"),
        "one list header, both layouts"
    );
    for (name, src) in [("desk.js", desk), ("phone.js", phone)] {
        assert!(
            src.contains("orderBarHtml("),
            "{name} draws the order on its list"
        );
        assert!(src.contains("drawList("), "{name} keeps the list's place");
        assert!(src.contains("KEYS.order"), "{name} binds the order's key");
    }
    assert!(
        keys.contains("order: '⌃⇧O'"),
        "the key, spelled as the page binds it"
    );
}

// ------------------------------------------------------------ F12: a reload

#[test]
fn a_head_as_held_needs_no_whole_read_after_a_reload() {
    let b = live();
    let page = json!({ "items": [row("b", "b2", &at(4)), row("a", "a2", &at(3))], "page": { "nextCursor": "c1", "limit": 2 } });
    assert!(b.reading_head_same(&page.to_string()));
    let mut moved = page.clone();
    moved["items"][0]["version"] = json!(2);
    assert!(!b.reading_head_same(&moved.to_string()));
    let mut new = page.clone();
    new["items"][0] = row("c", "c1", &at(5));
    assert!(!b.reading_head_same(&new.to_string()));
}

// ------------------------------------------------------------ laws: the rank

/// xorshift64*, for histories that replay from a seed.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn chance(&mut self, p: u64) -> bool {
        self.next() % 100 < p
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// The seeds each law runs: 1, 2, 3 and a random one (or `BLYG_LAW_SEED`).
fn seeds() -> Vec<u64> {
    let random = std::env::var("BLYG_LAW_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(7, |d| d.as_nanos() as u64)
        });
    vec![1, 2, 3, random]
}

/// Run `law` over 300 histories per seed; a failure names its replay.
fn law(test: &str, law: impl Fn(&mut Rng) -> Result<(), String>) {
    for seed in seeds() {
        let mut rng = Rng::new(seed);
        for case in 0..300 {
            if let Err(e) = law(&mut rng) {
                panic!(
                    "{test}, case {case}: {e}\nReplay: BLYG_LAW_SEED={seed} cargo test -p blyg-web {test}"
                );
            }
        }
    }
}

/// A history: a rank (some keys, in an order), the keys held when it was
/// read (the ranked ones and some more), and a list to arrange (some of
/// every key, in some order: the order the page has without a rank).
struct History {
    rank: Ranked,
    shown: Vec<String>,
}

fn history(rng: &mut Rng) -> History {
    let n = 1 + rng.below(30);
    let all: Vec<String> = (0..n).map(|i| format!("s{}|r{i}", i % 3)).collect();
    let mut ranked: Vec<String> = all.iter().filter(|_| rng.chance(50)).cloned().collect();
    rng.shuffle(&mut ranked);
    let known: HashSet<String> = all
        .iter()
        .filter(|k| ranked.contains(k) || rng.chance(60))
        .cloned()
        .collect();
    let mut shown: Vec<String> = all.iter().filter(|_| rng.chance(80)).cloned().collect();
    rng.shuffle(&mut shown);
    History {
        rank: Ranked {
            keys: ranked,
            background: vec![],
            known,
            complete: rng.chance(50),
        },
        shown,
    }
}

fn arrange(shown: &[String], rank: &Ranked) -> Vec<String> {
    ranked_arrange(shown.to_vec(), Clone::clone, rank)
}

/// The model: arrivals (neither ranked nor held then) as they come, then
/// the rank's keys that are shown, in the rank's order, then the rest as
/// they come.
fn model(shown: &[String], rank: &Ranked) -> Vec<String> {
    let ranked: HashSet<&String> = rank.keys.iter().collect();
    let mut out: Vec<String> = shown
        .iter()
        .filter(|k| !ranked.contains(k) && !rank.known.contains(*k))
        .cloned()
        .collect();
    out.extend(rank.keys.iter().filter(|k| shown.contains(k)).cloned());
    out.extend(
        shown
            .iter()
            .filter(|k| !ranked.contains(k) && rank.known.contains(*k))
            .cloned(),
    );
    out
}

#[test]
fn r0_the_feed_is_the_rank_with_arrivals_on_top() {
    law("r0_the_feed_is_the_rank_with_arrivals_on_top", |rng| {
        let h = history(rng);
        let (got, want) = (arrange(&h.shown, &h.rank), model(&h.shown, &h.rank));
        (got == want).then_some(()).ok_or_else(|| {
            format!(
                "rank {:?}, shown {:?}: got {got:?}, the model {want:?}",
                h.rank.keys, h.shown
            )
        })
    });
}

#[test]
fn r1_filtering_keeps_the_relative_order() {
    law("r1_filtering_keeps_the_relative_order", |rng| {
        let h = history(rng);
        // A source: some subscriptions, or every other key.
        let pick = rng.below(4);
        let keep = |k: &String| match pick {
            0 => k.starts_with("s0|"),
            1 => !k.starts_with("s2|"),
            2 => k.len().is_multiple_of(2),
            _ => true,
        };
        let filtered: Vec<String> = h.shown.iter().filter(|k| keep(k)).cloned().collect();
        let a: Vec<String> = arrange(&filtered, &h.rank);
        let b: Vec<String> = arrange(&h.shown, &h.rank)
            .into_iter()
            .filter(keep)
            .collect();
        (a == b)
            .then_some(())
            .ok_or_else(|| format!("filter then arrange {a:?}, arrange then filter {b:?}"))
    });
}

#[test]
fn r2_arrivals_never_move_the_rows_already_shown() {
    law("r2_arrivals_never_move_the_rows_already_shown", |rng| {
        let h = history(rng);
        let before = arrange(&h.shown, &h.rank);
        // Posts that came in since: new keys, anywhere in the list.
        let mut more = h.shown.clone();
        let fresh: Vec<String> = (0..1 + rng.below(4)).map(|i| format!("new|n{i}")).collect();
        for f in &fresh {
            let at = rng.below(more.len() + 1);
            more.insert(at, f.clone());
        }
        let after = arrange(&more, &h.rank);
        let kept: Vec<String> = after
            .iter()
            .filter(|k| !fresh.contains(k))
            .cloned()
            .collect();
        if kept != before {
            return Err(format!("the rows shown moved: {before:?} became {kept:?}"));
        }
        // On top of every row the rank placed (ranked, or held when it was
        // read); among the other arrivals, anywhere.
        let placed = |k: &String| h.rank.known.contains(k) || h.rank.keys.contains(k);
        let first_placed = after.iter().position(placed).unwrap_or(after.len());
        if after.iter().skip(first_placed).any(|k| fresh.contains(k)) {
            return Err(format!("an arrival is under a placed row: {after:?}"));
        }
        Ok(())
    });
}
