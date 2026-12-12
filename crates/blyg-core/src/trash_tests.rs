//! --- trash --- The trash's wire shape and the line each entry shows.

use crate::model::SubscriptionKind;
use crate::trash::*;
use crate::util::parse_ts_ms;

/// A `TrashedSubscription` as `GET /api/subscription-trash` lists it
/// (studio 0.78's `listSubscriptionTrashOperation`), every key named.
fn listed() -> serde_json::Value {
    serde_json::json!({
        "items": [{
            "id": "S1",
            "kind": "blyg",
            "origin": "https://lin.blyg.example.com",
            "feedUrl": "https://lin.blyg.example.com/feed.json",
            "hopperFeedUrl": null,
            "title": "Lin",
            "trashedAt": "2026-12-01T10:00:00.000Z",
            "purgeAfter": "2026-12-31T10:00:00.000Z",
            "kept": { "hopperItems": 2, "signals": 1, "readMarks": 5 }
        }, {
            "id": "S2",
            "kind": "rss",
            "origin": "https://notes.example.com/feed.xml",
            "feedUrl": "https://notes.example.com/feed.xml",
            "hopperFeedUrl": "https://lin.blyg.example.com/h/maps.json",
            "title": "",
            "trashedAt": "2026-12-02T10:00:00.000Z",
            "purgeAfter": "2027-01-01T10:00:00.000Z",
            "kept": { "hopperItems": 0, "signals": 0, "readMarks": 0 }
        }]
    })
}

#[test]
fn a_trashed_subscription_reads_as_the_studio_lists_it() {
    let items: Vec<TrashedSubscription> =
        serde_json::from_value(listed()["items"].clone()).expect("TrashedSubscription");
    let lin = &items[0];
    assert_eq!(lin.id, "S1");
    assert_eq!(lin.kind, SubscriptionKind::Blyg);
    assert_eq!(lin.feed_url, "https://lin.blyg.example.com/feed.json");
    assert_eq!(lin.hopper_feed_url, None);
    assert_eq!(lin.trashed_at, "2026-12-01T10:00:00.000Z");
    assert_eq!(lin.purge_after, "2026-12-31T10:00:00.000Z");
    assert_eq!(
        lin.kept,
        Kept {
            hopper_items: 2,
            signals: 1,
            read_marks: 5
        }
    );
    let feed = &items[1];
    assert_eq!(feed.kind, SubscriptionKind::Rss);
    assert_eq!(
        feed.hopper_feed_url.as_deref(),
        Some("https://lin.blyg.example.com/h/maps.json")
    );
    // No title: it goes by its address.
    assert_eq!(feed.name(), "https://notes.example.com/feed.xml");
}

#[test]
fn each_entry_says_what_it_keeps_and_the_days_left() {
    let items: Vec<TrashedSubscription> =
        serde_json::from_value(listed()["items"].clone()).unwrap();
    let now = parse_ts_ms("2026-12-02T10:00:00.000Z").unwrap();
    assert_eq!(
        items[0].line(now),
        "2 hopper picks · 1 thumb · 5 read · 29 days left"
    );
    assert_eq!(items[1].line(now), "no marks · 30 days left");
    // Rounded up, as the studio counts, and never below zero.
    assert_eq!(items[0].days_left(now + 1), 29);
    let past = parse_ts_ms("2027-02-01T00:00:00.000Z").unwrap();
    assert_eq!(items[0].days_left(past), 0);
    assert_eq!(
        items[0].line(past),
        "2 hopper picks · 1 thumb · 5 read · 0 days left"
    );
}

#[test]
fn an_entry_made_here_is_due_thirty_days_on() {
    let sub = crate::model::Subscription {
        id: "S9".into(),
        kind: SubscriptionKind::Blyg,
        origin: "https://kit.blyg.example.com/".into(),
        feed_url: "https://kit.blyg.example.com/feed.json".into(),
        title: "Kit".into(),
        status: "active".into(),
        in_blogroll: false,
        title_follows_source: true,
        poll: Default::default(),
    };
    let now = parse_ts_ms("2026-12-01T00:00:00.000Z").unwrap();
    let e = TrashedSubscription::here(&sub, now);
    assert_eq!(e.id, "S9");
    assert_eq!(e.trashed_at, "2026-12-01T00:00:00.000Z");
    assert_eq!(e.purge_after, "2026-12-31T00:00:00.000Z");
    assert_eq!(e.days_left(now), TRASH_DAYS);
}

#[test]
fn the_trash_is_newest_first() {
    let mut items: Vec<TrashedSubscription> =
        serde_json::from_value(listed()["items"].clone()).unwrap();
    sort(&mut items);
    assert_eq!(items[0].id, "S2");
    assert_eq!(items[1].id, "S1");
}

/// The operations the trash is gated on are the contract's own names.
#[test]
fn the_trash_asks_for_the_contracts_operations() {
    assert_eq!(LIST_OPERATION, "listSubscriptionTrash");
    assert_eq!(RESTORE_OPERATION, "restoreSubscription");
    assert_eq!(PURGE_OPERATION, "purgeSubscriptionTrash");
}
