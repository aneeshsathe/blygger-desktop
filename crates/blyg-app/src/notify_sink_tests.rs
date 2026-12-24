//! The sink's own parts (HIG plan 04:T5): which responses are news, the
//! kept opt-in, and where a click goes. The policy itself is held by
//! `blyg-core/tests/it/hig_notifications.rs`.

use std::collections::HashSet;

use blyg_core::notify::{Event, Of, Target};
use blyg_core::{Backend, Item, Mention, ServerId, Status};

use crate::deeplink::Route;
use crate::fake::{FakeBackend, Timing};
use crate::notify_sink::{responses, route_for};

fn mention(id: &str, target: &str, status: &str) -> Mention {
    Mention {
        id: id.into(),
        target_item_id: target.into(),
        status: status.into(),
        relation: None,
        source: "https://other.example.com/t/x/".into(),
        source_origin: Some("https://other.example.com/".into()),
        source_id: None,
        source_kind: None,
        source_version: None,
        source_author: None,
        first_seen: "2026-12-20T10:00:00Z".into(),
        verified_at: None,
        hidden: false,
    }
}

/// Two posts of the sample blyg, published and draft, with server ids.
fn posts() -> Vec<Item> {
    let fake = FakeBackend::with_timing(Timing::instant()).without_media_cache();
    let mut items = fake.items();
    items.truncate(2);
    items[0].status = Status::Public;
    items[0].server_id = Some(ServerId("01PUBLISHED".into()));
    items[1].status = Status::Draft;
    items[1].server_id = Some(ServerId("01DRAFT".into()));
    items
}

#[test]
fn the_first_read_only_learns_what_is_there() {
    let items = posts();
    let ms = [mention("m1", "01published", "verified")];
    let mut known = None;
    assert_eq!(responses(&mut known, &ms, &items), vec![]);
    assert_eq!(known, Some(HashSet::from(["m1".to_string()])));
    // Read again: nothing new.
    assert_eq!(responses(&mut known, &ms, &items), vec![]);
}

#[test]
fn a_new_verified_response_is_an_event_about_its_post() {
    let items = posts();
    let mut known = Some(HashSet::new());
    let ms = [
        mention("m1", "01PUBLISHED", "verified"),
        mention("m2", "01draft", "verified"),
        mention("m3", "01published", "pending"),
        mention("m4", "01NOTOURS", "verified"),
    ];
    let ev = responses(&mut known, &ms, &items);
    assert_eq!(
        ev,
        vec![
            Event::Response {
                item: "01PUBLISHED".into(),
                of: Of::Published,
                title: items[0].title(),
                who: "other.example.com".into(),
            },
            Event::Response {
                item: "01draft".into(),
                of: Of::Draft,
                title: items[1].title(),
                who: "other.example.com".into(),
            },
        ]
    );
    // The pending one counts once it's verified, and only then.
    let later = [mention("m3", "01published", "verified")];
    assert_eq!(responses(&mut known, &later, &items).len(), 1);
    assert_eq!(responses(&mut known, &later, &items).len(), 0);
}

#[test]
fn a_hidden_response_is_no_news() {
    let items = posts();
    let mut known = Some(HashSet::new());
    let mut m = mention("m1", "01published", "verified");
    m.hidden = true;
    assert_eq!(responses(&mut known, &[m], &items), vec![]);
}

#[test]
fn the_opt_in_is_a_config_key_that_starts_off() {
    use blyg_core::ConfigStore;
    use blyg_core::config::keys::{ValueKind, spec};
    let key = spec("notifications").expect("a `notifications` key");
    assert_eq!(key.kind, ValueKind::Bool);
    assert_eq!(key.default, Some("false"), "off until turned on");
    assert!(!ConfigStore::in_memory("").config().notifications());
    assert!(
        ConfigStore::in_memory("notifications = true\n")
            .config()
            .notifications()
    );
    assert!(
        !ConfigStore::in_memory("notifications = false\n")
            .config()
            .notifications()
    );
}

#[test]
fn a_click_opens_the_post_or_reading() {
    assert_eq!(
        route_for(Target::Item("01ABC".into())),
        Route::Open("01ABC".into())
    );
    assert_eq!(route_for(Target::Reading), Route::Reading);
}
