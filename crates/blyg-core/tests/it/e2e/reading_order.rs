//! Studio 0.78 e2e: Burrow lists Reading in the order the studio's own
//! `GET /api/reading` does, chronological (`order=newest`) and
//! pace-layered (`order=pace-layered`): posts from `b` published within
//! one second (ties), your own drafts made first and published after them,
//! and one of yours whose working copy is saved again after publishing.
//!
//! Burrow's list is built as every client builds it: the store's rows in
//! list order with yours merged in (`own::merge`), the studio's Background
//! left out; the pace-layered places from `pace::positions` over every row
//! held, with the changelogs cached here.

use std::collections::{HashMap, HashSet};

use super::*;

type K = (SubId, RemoteId);

/// Posts `b` publishes back to back, and drafts of yours published after.
const THEIRS: usize = 24;
const DRAFTS: usize = 4;

/// The studio's foreground Reading in `order`, every page: `(sub, id)`
/// keys, yours as `("~own", id)`.
fn studio_order(base: &str, order: &str) -> Vec<K> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let mut path = format!("/api/reading?order={order}&limit=50");
        if let Some(c) = &cursor {
            path.push_str(&format!("&cursor={}", query_escape(c)));
        }
        let page = conforms("GET", base, &path);
        for e in page["items"].as_array().unwrap() {
            let (key, _) = blyg_core::background::parse_entry(e).expect("an entry with a key");
            out.push(key);
        }
        match page["page"]["nextCursor"].as_str() {
            Some(c) => cursor = Some(c.to_string()),
            None => return out,
        }
    }
}

/// Every row Burrow holds: theirs in list order with yours merged in, the
/// withdrawn ones too, annotated with the studio's Background.
fn burrow_rows(me: &LiveBackend) -> Vec<ReadingItem> {
    let mut theirs = me.reading();
    let mut seen: HashSet<K> = theirs
        .iter()
        .map(|r| (r.subscription_id.clone(), r.remote_id.clone()))
        .collect();
    theirs.extend(
        me.background_reading()
            .into_iter()
            .filter(|r| seen.insert((r.subscription_id.clone(), r.remote_id.clone()))),
    );
    blyg_core::order::sort_reading(&mut theirs);
    let origin = me.base_url().expect("connected");
    let items = me.items();
    let mut own = blyg_core::own::reading_rows(&items, &origin);
    own.extend(
        items
            .iter()
            .filter_map(|i| blyg_core::own::withdrawn_row(i, &origin)),
    );
    let mut rows = blyg_core::own::merge(theirs, own);
    if let Some(set) = me.background_set() {
        set.annotate(&mut rows);
    }
    rows
}

fn key(r: &ReadingItem) -> K {
    (r.subscription_id.clone(), r.remote_id.clone())
}

/// Burrow's foreground in chronological order.
fn burrow_newest(rows: &[ReadingItem]) -> Vec<K> {
    rows.iter()
        .filter(|r| !r.is_background())
        .map(key)
        .collect()
}

/// Burrow's foreground in pace-layered order: each row's place over every
/// row held, a row without one (none here) on top.
fn burrow_pace(me: &LiveBackend, rows: &[ReadingItem]) -> Vec<K> {
    let rss: HashSet<SubId> = me
        .subscriptions()
        .into_iter()
        .filter(|s| s.kind == SubscriptionKind::Rss)
        .map(|s| s.id)
        .collect();
    let facts = rows
        .iter()
        .map(|r| blyg_core::pace::RowFacts::of(r, rss.contains(&r.subscription_id)))
        .collect();
    let places = blyg_core::pace::positions(facts, &me.cached_changelogs());
    let mut fg: Vec<&ReadingItem> = rows.iter().filter(|r| !r.is_background()).collect();
    fg.sort_by_key(|r| places.get(&key(r)).map_or(0, |p| p + 1));
    fg.into_iter().map(key).collect()
}

/// `got` restricted to what both list, and how many of the first 100 of
/// `want` sit where `got` has them.
fn agreement(got: &[K], want: &[K]) -> (Vec<K>, Vec<K>, usize) {
    let g: HashSet<&K> = got.iter().collect();
    let w: HashSet<&K> = want.iter().collect();
    let both = |v: &[K], other: &HashSet<&K>| {
        v.iter()
            .filter(|k| other.contains(k))
            .cloned()
            .collect::<Vec<_>>()
    };
    let same = got
        .iter()
        .zip(want)
        .take(100)
        .filter(|(a, b)| a == b)
        .count();
    (both(got, &w), both(want, &g), same)
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn reading_lists_in_the_studios_order() {
    let e = e2e();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let _superseded = superseded_off(&me);
    let source = backend_at(d2.path(), &url_b(), cred_b(), false);
    let t = tag("order");

    // Your drafts, made before anything else here.
    let drafts: Vec<LocalId> = (0..DRAFTS)
        .map(|n| {
            me.create_draft(Kind::Fragment, &format!("{t} own draft {n}"))
                .unwrap()
        })
        .collect();
    me.sync_now().unwrap();
    // Posts on b, published as fast as b takes them: several share a
    // second, so the tie rule decides their order.
    let mut theirs = Vec::new();
    for n in 0..THEIRS {
        let (_, rid) = published(&source, Kind::Fragment, &format!("{t} theirs {n}"), None);
        theirs.push(rid);
    }
    let sub = me.subscribe(&url_b(), Some("Order neighbour")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    let held: Vec<&str> = theirs.iter().map(String::as_str).collect();
    sync_until_held(&me, &held);
    // The drafts published now, after b's posts: they take their places
    // by when they were published, not when they were made.
    wait::wall_clock(Duration::from_millis(1100));
    for id in &drafts {
        me.publish(id, None).expect("publish");
    }
    // One of yours saved again after publishing: the studio's `updated`
    // stays, and so does its place.
    me.save(
        &drafts[0],
        &format!("{t} own draft 0, edited after publishing"),
    )
    .unwrap();
    me.sync_now().unwrap();
    assert!(
        me.item(&drafts[0]).unwrap().dirty,
        "the edit is unpublished"
    );

    let mine: HashSet<K> = drafts
        .iter()
        .map(|id| {
            (
                SubId::from(OWN_SUBSCRIPTION),
                RemoteId::from(sid_of(&me, id)),
            )
        })
        .chain(
            theirs
                .iter()
                .map(|r| (sub.id.clone(), RemoteId::from(r.as_str()))),
        )
        .collect();
    let rows = burrow_rows(&me);
    let ours = |v: &[K]| {
        v.iter()
            .filter(|k| mine.contains(k))
            .cloned()
            .collect::<Vec<_>>()
    };

    // Both orders measured first, then held to the studio's.
    let newest = (burrow_newest(&rows), studio_order(&e.url, "newest"));
    let pace = (
        burrow_pace(&me, &rows),
        studio_order(&e.url, "pace-layered"),
    );
    let mut checks = Vec::new();
    for (name, (burrow, studio)) in [("chronological", &newest), ("pace-layered", &pace)] {
        let (got, want, same) = agreement(burrow, studio);
        eprintln!(
            "{name}: {same} of the first {} positions agree with the studio's ({} listed by both, {} of this test's)",
            studio.len().min(100),
            got.len(),
            ours(&got).len()
        );
        checks.push((name, got, want));
    }
    for (name, got, _) in &checks {
        for k in &mine {
            assert!(got.contains(k), "{name}: {k:?} listed by both");
        }
    }
    let (_, got, want) = &checks[0];
    assert_eq!(
        got, want,
        "chronological: everything both list, in the studio's order"
    );
    // Pace-layered: the studio replays its own times, which the wire gives
    // only to the second (your versions' `published_at` to the millisecond,
    // and the imported rows' listing order within a second, are not on
    // it). So this test's posts are held to the studio's order second by
    // second: each one's entry second, in the order each lists them.
    let entered: HashMap<K, i64> = rows
        .iter()
        .filter(|r| mine.contains(&key(r)))
        .map(|r| {
            let first = blyg_core::pace::row_versions(r, None, false)[0].at;
            (key(r), first.div_euclid(1000))
        })
        .collect();
    let (_, got, want) = &checks[1];
    let seconds = |v: &[K]| ours(v).iter().map(|k| entered[k]).collect::<Vec<_>>();
    let (g, w) = (seconds(got), seconds(want));
    let same = ours(got)
        .iter()
        .zip(ours(want))
        .filter(|(a, b)| *a == b)
        .count();
    eprintln!(
        "pace-layered: this test's {} posts, {same} in the studio's position, entry seconds {}",
        g.len(),
        if g == w {
            "in the studio's order"
        } else {
            "out of order"
        }
    );
    assert_eq!(
        g, w,
        "pace-layered: this test's posts enter in the studio's order, second by second"
    );
    // Yours, published last, entered last: on top of this test's posts.
    for (name, _, want) in &checks {
        let lead: HashSet<SubId> = ours(want).into_iter().take(DRAFTS).map(|k| k.0).collect();
        assert_eq!(
            lead,
            HashSet::from([SubId::from(OWN_SUBSCRIPTION)]),
            "{name}: your posts, published last, lead this test's posts"
        );
    }
}
