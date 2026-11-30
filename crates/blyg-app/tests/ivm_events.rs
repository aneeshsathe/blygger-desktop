//! A `blyg-ivm` pipeline driven from nothing but `CoreEvent`s, checked
//! against a from-scratch recompute of the same query.
//!
//! This is what says the precise change payloads are *sufficient*. Fields
//! on an event prove nothing on their own: the claim is that a consumer
//! can keep a view from them without re-reading the collection, and the
//! only way to show it is to keep one and compare it with the answer a
//! re-read would give.
//!
//! # Why this test lives in blyg-app
//!
//! `blyg-core` may not depend on `blyg-ivm`, in any dependency kind:
//! `crates/blyg-core/tests/it/crate_graph.rs` allows blyg-core
//! `blyg-core` and `blyg-render` and counts dev-dependencies the same as
//! the rest. `blyg-ivm` may depend on nothing. So the one crate the graph
//! lets see both sides is `blyg-app` (`*`). The alternative was to widen
//! the graph rules, which is a bigger decision than a test's address.
//!
//! blyg-app depends on blyg-ivm for real now: the Posts list is kept as
//! an ordered index and a precise change is patched into it rather than
//! read again (`crates/blyg-app/src/vm.rs`'s `ListModel::step`, decided
//! in `crates/blyg-app/src/app/posts_index.rs`, measured in
//! `crates/blyg-app/src/app/posts_index_tests.rs`). This test stays, and
//! stays at this level: it is the one that says the event payloads are
//! sufficient for *any* pipeline, with no `ListModel` and no window in
//! the way.
//!
//! # What the events do and don't cover
//!
//! Only the emitters that hold the changed row are precise. `create_draft`
//! and `save` emit nothing at all (the caller that made the change
//! refreshes itself), and a pull says only `ItemsChanged`, so a consumer
//! driven by events alone would drift on those paths. That is why the
//! pipeline here is *primed* from one whole read of `Backend::items`, the
//! way a consumer would at start-up, and only the changes after it come
//! from events.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use blyg_core::store::Store;
use blyg_core::{
    Backend, CoreEvent, Item, ItemChange, Kind, LiveBackend, LocalId, Promote, RemoteRef, Status,
    SyncOptions,
};
use blyg_ivm::delta::{Batch, Delta};
use blyg_ivm::ops::{CountBy, Filter, Ordered};

/// Nothing listens here: every path this test drives is local.
const NOWHERE: &str = "http://127.0.0.1:9";

/// The query: notes and drafts (never a withdrawn post), ordered by status
/// and then by content. `Ordered` sorts ascending by `(sort_key, key)`, and
/// the key inside the tuple makes ties impossible.
///
/// **The clock is deliberately not in this key.** It used to be
/// `Reverse((updated, local_id))`, and `Store::create_draft` stamps `updated`
/// from `now_iso()`, so how many of the seeded posts shared a timestamp
/// depended on how fast the seeding loop ran. That changed where a mutated
/// row landed, and so changed how many rows `Ordered` touched: the work
/// counts below came out equal on this machine and 22 against 20 on a loaded
/// CI runner, which failed `main`. Status and content are fixed by the test,
/// so the counts are now reproducible and the assertion can stay an equality
/// rather than being widened into a bound that would catch less.
type SortKey = Reverse<(&'static str, String, LocalId)>;

fn keep(it: &Item) -> bool {
    it.status != Status::Withdrawn
}

/// The group each row is counted in. `Status` is not `Ord`, so the group key
/// is its name — the one spelling of it (`api::wire::status_str`, which is
/// what the store writes), so a status added later needs no edit here and
/// this test's strings can't drift from the blyg's. Nothing about the model
/// changes for a test.
fn status_name(it: &Item) -> &'static str {
    blyg_core::api::wire::status_str(it.status)
}

fn sort_key(it: &Item) -> SortKey {
    // Status first so `promote` moves a row, content next so every row's
    // place is decided by what the test wrote, `local_id` last for ties.
    Reverse((status_name(it), it.content_md.clone(), it.local_id.clone()))
}

/// The pipeline, and the from-scratch answer to compare it with.
struct View {
    filter: Filter<fn(&Item) -> bool>,
    order: Ordered<LocalId, Item, SortKey, fn(&Item) -> SortKey>,
    by_status: CountBy<&'static str, fn(&LocalId, &Item) -> &'static str>,
}

impl View {
    fn new() -> Self {
        Self {
            filter: Filter::new(keep as fn(&Item) -> bool),
            order: Ordered::new(sort_key as fn(&Item) -> SortKey),
            by_status: CountBy::new(
                (|_: &LocalId, it: &Item| status_name(it)) as fn(&LocalId, &Item) -> &'static str,
            ),
        }
    }

    /// One batch of changes through the whole pipeline.
    fn step(&mut self, batch: &Batch<LocalId, Item>) {
        let kept = self.filter.step(batch);
        self.order.step(&kept).expect("a legal batch");
        self.by_status.step(&kept).expect("a legal batch");
    }

    /// The rows the pipeline holds, in its order.
    fn rows(&self) -> Vec<(LocalId, Item)> {
        self.order.range(0..self.order.len())
    }

    /// The counts the pipeline holds.
    fn counts(&self) -> BTreeMap<&'static str, u64> {
        ["draft", "public", "withdrawn", "scratch"]
            .into_iter()
            .filter_map(|g| self.by_status.count(&g).map(|n| (g, n)))
            .collect()
    }
}

/// The same query, recomputed over the whole collection: the authority.
fn from_scratch(backend: &dyn Backend) -> (Vec<(LocalId, Item)>, BTreeMap<&'static str, u64>) {
    let mut rows: Vec<Item> = backend.items().into_iter().filter(keep).collect();
    rows.sort_by_key(sort_key);
    let mut counts: BTreeMap<&'static str, u64> = BTreeMap::new();
    for it in &rows {
        *counts.entry(status_name(it)).or_default() += 1;
    }
    (
        rows.into_iter()
            .map(|it| (it.local_id.clone(), it))
            .collect(),
        counts,
    )
}

/// `blyg_ivm`'s delta from one changed row, field for field: this is the
/// whole of the mapping a consumer needs, and the reason the event carries
/// `old`.
fn delta(change: ItemChange) -> Delta<LocalId, Item> {
    Delta::new(change.key, change.old, change.new).expect("an event never says nothing")
}

/// Every precise change in a batch of events, and whether any event in it
/// said only "re-pull" (which a real consumer answers with a full read).
fn changes(events: Vec<CoreEvent>) -> (Vec<ItemChange>, bool) {
    let mut rows = Vec::new();
    let mut coarse = false;
    for e in events {
        match e {
            CoreEvent::ItemRows(r) => rows.extend(r),
            e if e.coarse().is_some() => coarse = true,
            _ => {}
        }
    }
    (rows, coarse)
}

/// A backend over a store already holding `seed` posts, with the events it
/// emits collected.
fn backend(dir: &std::path::Path, seed: usize) -> (Arc<LiveBackend>, Arc<Mutex<Vec<CoreEvent>>>) {
    {
        let store = Store::open(&dir.join("blygger.db")).unwrap();
        for i in 0..seed {
            store
                .create_draft(
                    Kind::Fragment,
                    &format!("a post about tide tables, no {i}"),
                    0,
                )
                .unwrap();
        }
    }
    let live = Arc::new(
        LiveBackend::open_with(
            dir,
            NOWHERE,
            "ivm-test",
            SyncOptions {
                start_worker: false,
                ..SyncOptions::default()
            },
        )
        .unwrap(),
    );
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    live.set_event_sink(Box::new(move |e| sink.lock().unwrap().push(e)));
    (live, events)
}

/// Drive the paths that emit a precise change, and step the view from the
/// events alone. Returns how many deltas the events carried.
fn drive(b: &LiveBackend, events: &Mutex<Vec<CoreEvent>>, view: &mut View) -> usize {
    let mut deltas = 0;
    let mut take = |view: &mut View| {
        let (rows, coarse) = changes(std::mem::take(&mut *events.lock().unwrap()));
        assert!(
            !coarse,
            "this path should know what changed, not ask for a re-pull"
        );
        deltas += rows.len();
        view.step(&Batch::from_deltas(rows.into_iter().map(delta).collect()));
    };

    // An arrival.
    let note = b
        .create_scratch(Kind::Fragment, "a half-thought about tide tables")
        .unwrap();
    take(view);
    // Another, and a stub: two more arrivals.
    let drop_me = b.create_scratch(Kind::Thread, "a thought to drop").unwrap();
    take(view);
    b.create_stub(
        &RemoteRef {
            origin: "https://else.example/".into(),
            id: "X".repeat(26),
            version: 2,
            cited: None,
        },
        "a reply about tide tables",
    )
    .unwrap();
    take(view);
    // An update: scratch becomes a draft.
    b.promote(&note, Promote::Draft).unwrap();
    take(view);
    // A departure.
    b.delete_draft(&drop_me).unwrap();
    take(view);
    deltas
}

/// The law: what the pipeline holds, having been shown only the changes,
/// is what a from-scratch recompute answers.
#[test]
fn a_pipeline_driven_from_events_agrees_with_a_recompute() {
    let dir = tempfile::tempdir().unwrap();
    let (b, events) = backend(dir.path(), 20);
    let mut view = View::new();

    // Primed from one whole read, as a consumer would be at start-up: the
    // events are the changes *after* that, and nothing re-reads the list.
    let primed: Vec<Delta<LocalId, Item>> = b
        .items()
        .into_iter()
        .map(|it| Delta::arrive(it.local_id.clone(), it))
        .collect();
    let rows_at_start = primed.len();
    view.step(&Batch::from_deltas(primed));
    events.lock().unwrap().clear();

    let (want_rows, want_counts) = from_scratch(b.as_ref());
    assert_eq!(view.rows(), want_rows, "the priming read");
    assert_eq!(view.counts(), want_counts);

    let deltas = drive(&b, &events, &mut view);

    let (want_rows, want_counts) = from_scratch(b.as_ref());
    assert_eq!(
        view.rows(),
        want_rows,
        "the view the events built is the one a recompute answers"
    );
    assert_eq!(view.counts(), want_counts);
    assert_eq!(
        view.rows().len(),
        rows_at_start + 2,
        "two notes and a stub arrived, one of them left again"
    );
    assert_eq!(deltas, 5, "one delta per changed row");
}

/// The payload is the size of the change, not of the collection: the same
/// five mutations over a store twenty-five times larger carry the same
/// five deltas, and the pipeline still agrees with a recompute.
///
/// The figure that matters here is the number of deltas the *events*
/// carried, which is read off the events rather than reported by anything
/// under test. The operators' own `Work` is their account of themselves
/// and is checked only for not growing with the collection.
#[test]
fn the_changes_cost_the_change_and_not_the_collection() {
    let mut carried = Vec::new();
    let mut worked = Vec::new();
    for seed in [20, 500] {
        let dir = tempfile::tempdir().unwrap();
        let (b, events) = backend(dir.path(), seed);
        let mut view = View::new();
        view.step(&Batch::from_deltas(
            b.items()
                .into_iter()
                .map(|it| Delta::arrive(it.local_id.clone(), it))
                .collect(),
        ));
        events.lock().unwrap().clear();
        let before = view.order.work().rows();

        carried.push(drive(&b, &events, &mut view));
        worked.push(view.order.work().rows() - before);

        let (want_rows, want_counts) = from_scratch(b.as_ref());
        assert_eq!(view.rows(), want_rows, "{seed} posts");
        assert_eq!(view.counts(), want_counts, "{seed} posts");
    }
    assert_eq!(
        carried[0], carried[1],
        "twenty-five times the posts, the same deltas: {carried:?}"
    );
    assert_eq!(
        worked[0], worked[1],
        "and the index's own account of its work doesn't grow either: {worked:?}"
    );
}
