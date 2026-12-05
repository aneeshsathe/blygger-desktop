//! --- private items --- What the store holds for a private item: the blyg's
//! word that it is private, how far its private history has got, whether its
//! working copy is marked, and the history itself (p1, p2, …).
//!
//! A private item's `Item.status` reads as `Draft` (contract 7's fifth status
//! has no local variant: `model::PrivateState`), so everything the UI asks
//! about privacy is asked here, in one place.

use super::Store;
use crate::api::wire::{PRIVATE_STATUS, WireItem};
use crate::api::{Held, Prune};
use crate::model::*;

fn store() -> Store {
    let s = Store::open_in_memory().unwrap();
    s.set_lists_prune(Prune::Allowed);
    s
}

/// An item as the blyg serves it.
fn wire(id: &str, status: &str, md: &str) -> WireItem {
    WireItem {
        id: id.into(),
        revision: 2,
        kind: "fragment".into(),
        status: status.into(),
        version: u32::from(status == "public"),
        content_md: md.into(),
        created: "2026-11-20T09:00:00Z".into(),
        updated: "2026-11-20T09:00:00Z".into(),
        ..Default::default()
    }
}

/// A never-published draft as the blyg serves it. It exists so the status
/// word is written once, here, rather than quoted beside the private mark in
/// each test: contract_coverage.rs reads two such words a few lines apart as
/// a test of a reader field Burrow doesn't read, and would then call that
/// field's honest exemption stale.
fn draft(id: &str, md: &str) -> WireItem {
    wire(id, "draft", md)
}

fn pv(item: &str, version: u32, note: Option<&str>) -> PrivateVersion {
    PrivateVersion {
        item_id: item.into(),
        version,
        note: note.map(str::to_string),
        published_at: format!("2026-11-2{version}T09:00:00Z"),
        content_md: format!("thought {version}"),
        content_html: format!("<p>thought {version}</p>"),
    }
}

#[test]
fn a_served_private_item_is_held_as_private_not_as_a_draft() {
    let s = store();
    // The status is the one spelling of it (`PRIVATE_STATUS`), never a
    // literal here: see `draft` above for why the words are kept apart.
    s.merge_all(&[
        wire("S-private", PRIVATE_STATUS, "a thought"),
        wire("S-draft", "draft", "half a post"),
        wire("S-public", "public", "out in the world"),
    ])
    .unwrap();
    let id = |sid: &str| s.local_id_for_server(sid).expect("the item came in");

    assert!(
        s.private_state(&id("S-private")).is_private(),
        "the blyg's `status: private` is what says so"
    );
    assert!(!s.private_state(&id("S-draft")).is_private());
    assert!(!s.private_state(&id("S-public")).is_private());
    assert_eq!(
        s.item(&id("S-private")).expect("the item").status,
        Status::Private,
        "the blyg's own word, read where the item enters (`parse_status`); \
         what a status cannot carry is `private_state`'s p-counter and taint"
    );

    // The notebook's own list, for the private tab.
    let listed: Vec<String> = s
        .private_items()
        .into_iter()
        .filter_map(|i| i.server_id.map(|x| x.0))
        .collect();
    assert_eq!(
        listed,
        ["S-private"],
        "a draft is not a private item, and nor is a public one"
    );
}

#[test]
fn the_private_history_is_held_for_the_panel_and_prunes_like_a_list() {
    let s = store();
    let id = s.create_draft(Kind::Fragment, "a thought", 0).unwrap();
    assert!(s.private_versions(&id).is_empty());

    s.put_private_versions(
        &id,
        &[
            pv("S1", 1, None),
            pv("S1", 2, Some("slept on it")),
            pv("S1", 3, None),
        ],
    )
    .unwrap();
    let held = s.private_versions(&id);
    assert_eq!(
        held.iter().map(|v| v.version).collect::<Vec<_>>(),
        [1, 2, 3],
        "oldest first, as the history panel reads them"
    );
    assert_eq!(held[1].note.as_deref(), Some("slept on it"));
    assert_eq!(held[2].content_md, "thought 3");
    assert_eq!(held[2].content_html, "<p>thought 3</p>");
    assert_eq!(
        s.private_state(&id).version,
        Some(3),
        "the newest private version held is p3"
    );

    // A sign-in that cannot see private items reads a short list; nothing goes.
    s.set_lists_prune(Prune::Withheld(Held::HiddenItems));
    s.put_private_versions(&id, &[pv("S1", 1, None)]).unwrap();
    assert_eq!(
        s.private_versions(&id).len(),
        3,
        "a list this access may be reading short removes nothing"
    );

    // With the scope, a list read whole is the truth again.
    s.set_lists_prune(Prune::Allowed);
    s.put_private_versions(&id, &[pv("S1", 1, None), pv("S1", 2, None)])
        .unwrap();
    assert_eq!(
        s.private_versions(&id)
            .iter()
            .map(|v| v.version)
            .collect::<Vec<_>>(),
        [1, 2]
    );
}

#[test]
fn a_private_publish_is_recorded_without_a_public_version() {
    let s = store();
    let id = s.create_draft(Kind::Fragment, "a thought", 0).unwrap();
    s.after_private_publish(&id, 1, "a thought").unwrap();
    let it = s.item(&id).expect("the item");
    assert_eq!(
        it.version, 0,
        "the public counter stays 0: no public route serves it"
    );
    assert!(
        !it.dirty,
        "the private version is what the working copy says"
    );
    assert_eq!(it.permalink, None, "a private item has no public address");
    let st = s.private_state(&id);
    assert!(st.is_private());
    assert_eq!(st.version, Some(1));
    assert_eq!(st.latest_label().as_deref(), Some("p1"));

    // A second private publish is p2, of text that has moved on since p1.
    s.save(&id, "a thought, longer", 0).unwrap();
    s.after_private_publish(&id, 2, "a thought, longer")
        .unwrap();
    assert_eq!(s.private_state(&id).version, Some(2));
    assert!(!s.item(&id).expect("the item").dirty);
}

#[test]
fn the_private_taint_follows_what_the_blyg_served_and_bars_a_public_publish() {
    let s = store();
    s.merge_all(&[WireItem {
        provenance: Some(vec![Some(serde_json::json!({
            "model": "a-model", "sources": [], "private": true
        }))]),
        ..draft("S1", "[TK]x[=]y[/TK]")
    }])
    .unwrap();
    let id = s.local_id_for_server("S1").expect("the item came in");
    let st = s.private_state(&id);
    assert!(st.tainted, "the blyg marked the scope private");
    assert!(
        !st.publishes_publicly(),
        "so this working copy may publish only privately"
    );

    // A studio that serves no `provenance` member at all says *nothing*
    // about the mark, which is unknown and not "no": the mark stays. Reading
    // an absent member as a clearance would let tainted words go public.
    s.merge_all(&[draft("S1", "[TK]x[=]y[/TK]")]).unwrap();
    assert!(
        s.private_state(&id).tainted,
        "an item with no provenance member is unknown, not unmarked"
    );

    // The blyg says the mark is gone (the author replaced the text): so is it.
    s.merge_all(&[WireItem {
        provenance: Some(vec![None]),
        ..draft("S1", "plain words now")
    }])
    .unwrap();
    assert!(!s.private_state(&id).tainted);
}
