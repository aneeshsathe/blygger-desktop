//! --- in response to --- A stub's target found among what's held
//! (`store/in_response_to.rs`): another subscription's post, one of your
//! own, or nothing; and what finding it costs.

use std::collections::{HashMap, HashSet};

use super::Store;
use crate::api::Prune;
use crate::model::*;

const LIN: &str = "https://lin.blyg.example.com/";
const TARGET: &str = "01k211n0bench0000000000001";

fn store() -> Store {
    let s = Store::open_in_memory().unwrap();
    s.set_lists_prune(Prune::Allowed);
    s
}

fn sub(id: &str, origin: &str) -> Subscription {
    Subscription {
        id: id.into(),
        kind: SubscriptionKind::Blyg,
        origin: origin.into(),
        feed_url: format!("{origin}feed.json"),
        title: id.to_uppercase(),
        status: "active".into(),
        in_blogroll: false,
        title_follows_source: true,
        poll: Default::default(),
    }
}

fn row(sub: &str, origin: &str, rid: &str, html: &str) -> ReadingItem {
    ReadingItem {
        subscription_id: sub.into(),
        remote_id: rid.into(),
        subscription_title: sub.into(),
        origin: origin.into(),
        kind: Kind::Thread,
        state: "current".into(),
        version: 1,
        created: None,
        updated: None,
        observed_at: "2026-12-01T10:00:00.000Z".into(),
        content_md: format!("Post {rid}."),
        content_html: html.into(),
        author: None,
        page: None,
        thumb: None,
        hoppers: vec![],
        pinned_version_retained: None,
        read_version: None,
        stub_of: None,
        forked_from: None,
        transclusions: vec![],
        lineage_known: true,
        source_url: None,
        generated: None,
        background: None,
    }
}

fn stub_of(origin: Option<&str>, id: &str) -> Option<StubOf> {
    Some(StubOf {
        origin: origin.map(str::to_string),
        id: Some(id.into()),
        version: Some(1),
        url: None,
        cited: None,
    })
}

/// Hold `rows`, under the subscriptions they name.
fn hold(s: &Store, subs: &[Subscription], rows: &[ReadingItem]) {
    s.take_served_subscriptions(subs, Prune::Allowed).unwrap();
    let kinds: HashMap<SubId, SubscriptionKind> = subs
        .iter()
        .map(|s| (s.id.clone(), SubscriptionKind::Blyg))
        .collect();
    let keys: HashSet<(SubId, RemoteId)> = rows
        .iter()
        .map(|r| (r.subscription_id.clone(), r.remote_id.clone()))
        .collect();
    s.merge_reading_rows(rows, &keys, &kinds).unwrap();
}

/// An unquoted reply to a held post: the target's heading and opening,
/// and where it reads here. A quoting reply: the label alone.
#[test]
fn a_reply_to_a_held_post_is_labelled_from_it() {
    let s = store();
    let subs = [
        sub("s-lin", LIN),
        sub("s-rue", "https://rue.blyg.example.com/"),
    ];
    let target = row(
        "s-lin",
        LIN,
        TARGET,
        "<h1>On benches</h1><p>A bench under the pear tree.</p>",
    );
    let mut reply = row(
        "s-rue",
        "https://rue.blyg.example.com/",
        "reply1",
        "<p>Yes.</p>",
    );
    reply.stub_of = stub_of(Some("https://LIN.blyg.example.com"), &TARGET.to_uppercase());
    let mut quoting = row(
        "s-rue",
        "https://rue.blyg.example.com/",
        "reply2",
        "<blockquote>A bench</blockquote><p>Yes.</p>",
    );
    quoting.stub_of = stub_of(Some(LIN), TARGET);
    hold(&s, &subs, &[target, reply.clone(), quoting.clone()]);

    let a = s.in_response_to(&reply).expect("a stub");
    assert_eq!(a.label.as_deref(), Some("On benches"));
    assert_eq!(a.excerpt.as_deref(), Some("A bench under the pear tree."));
    assert_eq!(a.sub, Some(SubId::from("s-lin")));
    assert!(!a.quoted);
    let q = s.in_response_to(&quoting).expect("a stub");
    assert!(q.quoted, "a blockquote of its own");
    assert_eq!(q.label.as_deref(), Some("On benches"));
    assert_eq!(q.excerpt, None);
    // Not a stub: nothing.
    assert_eq!(s.in_response_to(&row("s-lin", LIN, "x", "")), None);
}

/// A reply to one of your own public posts reads it from your posts; a
/// target held nowhere keeps its id and blyg.
#[test]
fn a_reply_to_your_own_post_or_to_nothing_held() {
    let s = store();
    let id = s
        .create_draft(Kind::Fragment, "# My gate\n\nThe gate was green.", 0)
        .unwrap();
    s.conn()
        .execute(
            "UPDATE items SET server_id = ?2 WHERE local_id = ?1",
            rusqlite::params![id.0, "01own0gate000000000000001"],
        )
        .unwrap();
    s.after_publish(
        &id,
        1,
        "https://blyg.example.com/f/x",
        "# My gate\n\nThe gate was green.",
    )
    .unwrap();
    let subs = [sub("s-rue", "https://rue.blyg.example.com/")];
    let mut reply = row(
        "s-rue",
        "https://rue.blyg.example.com/",
        "r1",
        "<p>Agreed.</p>",
    );
    reply.stub_of = stub_of(
        Some("https://blyg.example.com/"),
        "01own0gate000000000000001",
    );
    let mut lost = row("s-rue", "https://rue.blyg.example.com/", "r2", "<p>Hm.</p>");
    lost.stub_of = stub_of(Some(LIN), "01k2nowhere000000000000001");
    hold(&s, &subs, &[reply.clone(), lost.clone()]);

    let mine = s.in_response_to(&reply).expect("a stub");
    assert_eq!(mine.sub, Some(SubId::from(OWN_SUBSCRIPTION)));
    assert_eq!(mine.label.as_deref(), Some("My gate"));
    assert_eq!(mine.excerpt.as_deref(), Some("The gate was green."));
    let none = s.in_response_to(&lost).expect("a stub");
    assert_eq!(none.label, None);
    assert_eq!(none.sub, None);
    assert_eq!(none.id.as_deref(), Some("01k2nowhere000000000000001"));
}

/// Labelling a reply costs a lookup, not a walk of the reading list:
/// counted in SQLite's VM steps inside the store (`Store::count_work`), it
/// stays put while the list grows twentyfold. Without the `reading_remote`
/// index (schema v26) the lookup scans `reading` and the count grows with it.
#[test]
fn labelling_a_reply_costs_the_target_not_the_list() {
    let steps = |others: usize| {
        let s = store();
        let subs = [
            sub("s-lin", LIN),
            sub("s-rue", "https://rue.blyg.example.com/"),
        ];
        // The others sort before the target in the table's own order
        // (`01k0…` < `01k2…`), so a walk in that order can't stop early.
        let mut rows: Vec<ReadingItem> = (0..others)
            .map(|i| row("s-lin", LIN, &format!("01k0other{i:017}"), "<p>x</p>"))
            .collect();
        rows.push(row(
            "s-lin",
            LIN,
            TARGET,
            "<h1>On benches</h1><p>A bench.</p>",
        ));
        let mut reply = row(
            "s-rue",
            "https://rue.blyg.example.com/",
            "reply1",
            "<p>Yes.</p>",
        );
        reply.stub_of = stub_of(Some(LIN), TARGET);
        rows.push(reply.clone());
        hold(&s, &subs, &rows);
        let work = s.count_work();
        let a = s.in_response_to(&reply).expect("a stub");
        assert_eq!(a.label.as_deref(), Some("On benches"));
        work.take()
    };
    let small = steps(100);
    let large = steps(2_000);
    assert!(
        large * 10 < small * 13,
        "labelling one reply cost {small} steps beside 100 rows and {large} beside 2,000: it \
         should cost the target, not the list"
    );
}
