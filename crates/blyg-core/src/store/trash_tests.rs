//! --- trash --- The unsubscribe trash as held here (`store/trash.rs`):
//! what unsubscribing keeps, what a restore brings back, what the blyg's
//! trash list may remove, and what moving a source costs.

use std::collections::{HashMap, HashSet};

use super::Store;
use crate::api::{Held, Prune};
use crate::model::*;
use crate::trash::{Kept, TrashedSubscription};

const NOW: i64 = 1_796_000_000_000;

fn store() -> Store {
    let s = Store::open_in_memory().unwrap();
    s.set_lists_prune(Prune::Allowed);
    s
}

fn sub(id: &str) -> Subscription {
    Subscription {
        id: id.into(),
        kind: SubscriptionKind::Blyg,
        origin: format!("https://{id}.blyg.example.com/"),
        feed_url: format!("https://{id}.blyg.example.com/feed.json"),
        title: id.to_uppercase(),
        status: "active".into(),
        in_blogroll: false,
        title_follows_source: true,
        poll: Default::default(),
    }
}

fn row(sub: &str, rid: &str) -> ReadingItem {
    ReadingItem {
        subscription_id: sub.into(),
        remote_id: rid.into(),
        subscription_title: sub.into(),
        origin: format!("https://{sub}.blyg.example.com/"),
        kind: Kind::Fragment,
        state: "current".into(),
        version: 1,
        created: None,
        updated: None,
        observed_at: "2026-12-01T10:00:00.000Z".into(),
        content_md: format!("Post {rid} of {sub}."),
        content_html: String::new(),
        author: None,
        page: Some(format!("https://{sub}.blyg.example.com/f/{rid}")),
        thumb: None,
        hoppers: vec![],
        pinned_version_retained: None,
        read_version: None,
        stub_of: None,
        forked_from: None,
        transclusions: vec![],
        lineage_known: false,
        source_url: None,
        generated: None,
        background: None,
    }
}

/// `subs`, each with `n` rows, held as a sync would leave them.
fn seeded(subs: &[&str], n: usize) -> Store {
    let s = store();
    let all: Vec<Subscription> = subs.iter().map(|id| sub(id)).collect();
    s.take_served_subscriptions(&all, Prune::Allowed).unwrap();
    let kinds: HashMap<SubId, SubscriptionKind> = all
        .iter()
        .map(|s| (s.id.clone(), SubscriptionKind::Blyg))
        .collect();
    let rows: Vec<ReadingItem> = subs
        .iter()
        .flat_map(|id| (0..n).map(move |i| row(id, &format!("{id}-r{i}"))))
        .collect();
    let keys: HashSet<(SubId, RemoteId)> = rows
        .iter()
        .map(|r| (r.subscription_id.clone(), r.remote_id.clone()))
        .collect();
    s.merge_reading_rows(&rows, &keys, &kinds).unwrap();
    s
}

fn shown(s: &Store, id: &str) -> usize {
    s.reading()
        .iter()
        .filter(|r| r.subscription_id == id)
        .count()
}

fn trashed(s: &Store, id: &str) -> TrashedSubscription {
    TrashedSubscription::here(
        &s.subscriptions()
            .into_iter()
            .find(|x| x.id == id)
            .expect("held"),
        NOW,
    )
}

/// The table each trash table copies rows from, column for column.
#[test]
fn trash_tables_mirror_their_sources() {
    let s = store();
    let c = s.conn();
    let cols = |t: &str| -> Vec<(String, String)> {
        let mut st = c.prepare(&format!("PRAGMA table_info({t})")).unwrap();
        st.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
            .unwrap()
            .map(|r| r.unwrap())
            .collect()
    };
    for (trash, source) in [
        ("trash_reading", "reading"),
        ("trash_hopper_items", "hopper_items"),
    ] {
        let names = |v: Vec<(String, String)>| v.into_iter().map(|(n, _)| n).collect::<Vec<_>>();
        assert_eq!(
            names(cols(trash)),
            names(cols(source)),
            "{trash} must have {source}'s columns in order: a migration that adds one to \
             {source} adds it to {trash} too"
        );
    }
}

/// Unsubscribing on a blyg with a trash keeps the source's rows, read
/// marks, thumbs and hopper picks; Reading and Sources no longer show it.
#[test]
fn unsubscribing_keeps_the_marks_in_the_trash() {
    let s = seeded(&["lin", "ada"], 3);
    s.mark_read(&"lin".into(), &"lin-r0".into()).unwrap();
    s.set_thumb(&"lin".into(), &"lin-r1".into(), Some(1))
        .unwrap();
    s.conn()
        .execute(
            "INSERT INTO hoppers (id, json, position) VALUES ('h1', '{}', 0)",
            [],
        )
        .unwrap();
    s.conn()
        .execute(
            "INSERT INTO hopper_items (hopper_id, subscription_id, remote_id, added_at) \
             VALUES ('h1', 'lin', 'lin-r2', '2026-12-01T10:00:00.000Z')",
            [],
        )
        .unwrap();

    assert!(s.unsubscribed(&"lin".into(), true, NOW).unwrap());
    assert_eq!(shown(&s, "lin"), 0, "Reading shows nothing of it");
    assert!(
        !s.subscriptions().iter().any(|x| x.id == "lin"),
        "nor Sources"
    );
    assert_eq!(shown(&s, "ada"), 3, "the others stay");
    assert!(s.hopper_members().keys().all(|(sub, _)| sub != "lin"));

    let t = s.trash();
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].id, "lin");
    assert_eq!(
        t[0].kept,
        Kept {
            hopper_items: 1,
            signals: 1,
            read_marks: 1
        }
    );
    let kept = s.trashed_rows(&"lin".into());
    assert_eq!(kept.len(), 3);
    assert_eq!(kept[0].read_version, Some(1));
    assert_eq!(kept[1].thumb, Some(1));
    assert_eq!(
        s.trashed_picks(&"lin".into()),
        vec![("h1".into(), "lin-r2".into())]
    );

    // Restore: the same rows, marks and picks, under the same id.
    assert!(s.restore_trashed(&sub("lin")).unwrap());
    assert!(s.trash().is_empty());
    assert_eq!(shown(&s, "lin"), 3);
    let back: HashMap<String, ReadingItem> = s
        .reading()
        .into_iter()
        .filter(|r| r.subscription_id == "lin")
        .map(|r| (r.remote_id.to_string(), r))
        .collect();
    assert_eq!(back["lin-r0"].read_version, Some(1));
    assert_eq!(back["lin-r1"].thumb, Some(1));
    assert!(s.subscriptions().iter().any(|x| x.id == "lin"));
    assert!(
        s.hopper_members()
            .contains_key(&("lin".into(), "lin-r2".into()))
    );
    assert!(s.trashed_rows(&"lin".into()).is_empty());
}

/// A blyg without a trash: unsubscribing deletes at once, as it always did.
#[test]
fn without_a_trash_unsubscribing_deletes() {
    let s = seeded(&["lin"], 2);
    s.unsubscribed(&"lin".into(), false, NOW).unwrap();
    assert_eq!(shown(&s, "lin"), 0);
    assert!(s.trash().is_empty());
    assert!(s.trashed_rows(&"lin".into()).is_empty());
}

#[test]
fn delete_now_takes_it_and_its_marks_for_good() {
    let s = seeded(&["lin"], 2);
    s.mark_read(&"lin".into(), &"lin-r0".into()).unwrap();
    s.trash_subscription(&trashed(&s, "lin")).unwrap();
    assert!(s.purge_trashed(&"lin".into()).unwrap());
    assert!(s.trash().is_empty());
    assert!(s.trashed_rows(&"lin".into()).is_empty());
    assert_eq!(shown(&s, "lin"), 0);
    // Restoring it now brings nothing back but the subscription.
    s.restore_trashed(&sub("lin")).unwrap();
    assert_eq!(shown(&s, "lin"), 0);
}

/// The blyg's trash list: an entry unsubscribed elsewhere moves its rows
/// here; one restored elsewhere brings them back; one gone there goes,
/// but only on a list that may remove.
#[test]
fn the_blygs_trash_list_moves_restores_and_removes() {
    let s = seeded(&["lin", "ada", "kit"], 2);
    s.mark_read(&"ada".into(), &"ada-r1".into()).unwrap();
    let ada = trashed(&s, "ada");
    let kit = trashed(&s, "kit");
    // `ada` unsubscribed elsewhere: its list drops it, its trash names it.
    s.take_served_subscriptions(&[sub("lin"), sub("kit")], Prune::Allowed)
        .unwrap();
    assert!(
        s.hold_trash(std::slice::from_ref(&ada), Prune::Allowed)
            .unwrap()
    );
    assert_eq!(shown(&s, "ada"), 0, "its rows wait in the trash");
    assert_eq!(s.trashed_rows(&"ada".into())[1].read_version, Some(1));

    // Unsubscribed here too: `kit`. The next list names both, with the
    // blyg's own dates.
    s.trash_subscription(&kit).unwrap();
    let mut kit_there = kit.clone();
    kit_there.trashed_at = "2026-12-01T09:00:00.000Z".into();
    s.hold_trash(&[ada.clone(), kit_there.clone()], Prune::Allowed)
        .unwrap();
    assert_eq!(
        s.trash().iter().find(|t| t.id == "kit").unwrap().trashed_at,
        "2026-12-01T09:00:00.000Z"
    );

    // `ada` restored elsewhere (listed again), `kit` deleted there.
    s.take_served_subscriptions(&[sub("lin"), sub("ada")], Prune::Allowed)
        .unwrap();
    // On a newer contract, the list removes nothing: `kit` stays.
    s.hold_trash(&[], Prune::Withheld(Held::NewerContract))
        .unwrap();
    assert_eq!(shown(&s, "ada"), 2, "restored elsewhere: its rows are back");
    assert!(s.trash().iter().any(|t| t.id == "kit"), "nothing removed");
    // A list that may remove: `kit` goes for good.
    s.hold_trash(&[], Prune::Allowed).unwrap();
    assert!(s.trash().is_empty());
    assert!(s.trashed_rows(&"kit".into()).is_empty());
}

/// Moving a source into the trash and back costs that source's rows, not
/// the reading list's: counted in SQLite's VM steps (`Store::count_work`),
/// inside the store. A move that scanned `reading` (as `drop_subscription_rows`
/// does) grows with the list ten times over; this stays within a sliver.
#[test]
fn trashing_costs_the_sources_rows_not_the_list() {
    let steps = |others: usize| {
        let mut subs: Vec<String> = (0..others).map(|i| format!("o{i}")).collect();
        subs.push("lin".into());
        let ids: Vec<&str> = subs.iter().map(String::as_str).collect();
        let s = seeded(&ids, 10);
        let entry = trashed(&s, "lin");
        let work = s.count_work();
        s.trash_subscription(&entry).unwrap();
        s.restore_trashed(&sub("lin")).unwrap();
        work.take()
    };
    let small = steps(10);
    let large = steps(100);
    assert!(
        large * 10 < small * 13,
        "moving one source's 10 rows cost {small} steps beside 100 rows and {large} beside \
         1,000: it should cost the source, not the list"
    );
}
