//! --- precise changes --- The Posts list kept instead of read again.
//!
//! `CoreEvent::ItemRows` carries the rows that moved with what they were
//! (`blyg_core::row_change`). These tests are about what a consumer can
//! then do with them: keep the list the Posts screen shows
//! (`vm::ListModel`) through a `blyg_ivm` ordered index, and patch a
//! change into it instead of reading the whole list again.
//!
//! Four claims, each its own test, because they fail for different
//! reasons:
//!
//! 1. **The patched list is the list.** What the rows hold after a change
//!    was patched in is what a whole read would have listed — order,
//!    shelf block and selection. The authority is
//!    `ListModel::set_query("", backend.search(""))`, the path the window
//!    takes after a re-pull. Without it the other three are worthless.
//! 2. **A step costs the change, not the collection.** The index's own
//!    account of its work (`blyg_ivm::work::Work`, counted inside
//!    `Ordered` — the type that does the work, never self-reported here)
//!    is the same over twenty-five times the posts.
//! 3. **The window doesn't read the store.** Driven through `MainView`
//!    with the store counting its own work (SQLite VM steps through
//!    `LiveBackend::count_store_work`, a progress handler inside SQLite):
//!    a precise event's steps don't grow with the collection, a coarse
//!    one's do.
//! 4. **Anything else that touches the rows drops the index.** The index
//!    is only right while it holds the rows listed, so every other way
//!    the rows change forgets it and the next event reads the list again.
//!
//! What claim 3 is **not** about: it is run with Quiet writing on, which
//! is what takes the loose-ends summary out of the picture. That summary
//! (`loose_ends.rs`) reads every post on a background thread after every
//! change and is unchanged here — orphan-ness is a join (whether nothing
//! points at post A depends on post B's links). `blyg_ivm` has `Join` and
//! `LeftJoin`, so that summary could be maintained the same way; it was
//! out of scope, not out of reach. So the claim is about the Posts list's
//! own path, not about everything an item change costs the app.

use std::sync::{Arc, Mutex};

use blyg_core::config::MemoryTokenStore;
use blyg_core::store::Store;
use blyg_core::{
    Backend, ConfigStore, CoreEvent, Item, ItemChange, Kind, LiveBackend, LocalId, Promote,
    RemoteRef, Status, SyncOptions,
};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::MainView;
use crate::prefs::Prefs;
use crate::test_wait::settle;
use crate::vm::ListModel;

/// Nothing listens here: every path these tests drive is local.
const NOWHERE: &str = "http://127.0.0.1:9";

// ------------------------------------------------------------------ 1 & 2
// The list and the index, without a window: `ListModel` is GPUI-free, and
// the changes come from a real store through `LiveBackend`, so they are
// the changes the app really gets.

/// A store already holding `seed` posts, behind a backend whose events are
/// collected rather than delivered.
pub(super) fn backend(
    dir: &std::path::Path,
    seed: usize,
) -> (Arc<LiveBackend>, Arc<Mutex<Vec<CoreEvent>>>) {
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
            "posts-index-test",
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

/// One list kept two ways: by patching each change in, and by reading the
/// whole thing again. Every comparison here is between the two, so the
/// authority is the path the window takes after a re-pull
/// (`requery_with`: `reload_shelf`, then `refresh`) rather than anything
/// this test works out itself.
struct Both {
    kept: ListModel,
    read: ListModel,
}

impl Both {
    /// Both primed from one whole read, as the window is after a requery.
    fn primed(b: &dyn Backend) -> Self {
        let mut both = Self {
            kept: ListModel::default(),
            read: ListModel::default(),
        };
        for list in [&mut both.kept, &mut both.read] {
            list.set_shelf(b.shelf());
            list.set_query("", b.search(""));
        }
        both
    }

    /// The whole read the window would have done, on the shadow only.
    fn reread(&mut self, b: &dyn Backend) {
        self.read.set_shelf(b.shelf());
        self.read.refresh(b.search(""));
    }

    fn agree(&self, what: &str) {
        assert_eq!(ids(&self.kept), ids(&self.read), "{what}: the rows");
        assert_eq!(
            self.kept.shelf_len(),
            self.read.shelf_len(),
            "{what}: the shelf block"
        );
        assert_eq!(
            self.kept.selected(),
            self.read.selected(),
            "{what}: the selection"
        );
    }
}

fn ids(list: &ListModel) -> Vec<LocalId> {
    list.results().iter().map(|i| i.local_id.clone()).collect()
}

/// Every precise change the collected events carried. An event asking for
/// a re-pull is a failure here: these paths know what moved.
pub(super) fn changes(events: &Mutex<Vec<CoreEvent>>) -> Vec<ItemChange> {
    let batch = std::mem::take(&mut *events.lock().unwrap());
    let mut rows = Vec::new();
    for e in batch {
        match e {
            CoreEvent::ItemRows(r) => rows.extend(r),
            e => assert!(
                e.coarse().is_none(),
                "this path should know what changed, not ask for a re-pull: {e:?}"
            ),
        }
    }
    rows
}

/// The millisecond the clock reads. The store stamps `updated` from
/// `now_iso()`, which counts milliseconds, so this is the granularity
/// two writes can tell each other apart at.
fn clock_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Writes in a millisecond of their own, so the order the list ends up in
/// is the order the test wrote.
///
/// **Why a test has to do this.** The Posts list is ordered by `updated`
/// first (`Place`, from `blyg_core::order::own_cmp`) and the store stamps
/// it from the clock, to the millisecond. Two writes inside one
/// millisecond therefore tie and fall through to the local id instead, so
/// whether `promote` moved a row at all — and how far — depended on how
/// fast the machine was running. That changed how many rows the index
/// touched: `a_step_costs_the_change_and_not_the_collection` printed
/// `[26, 30]` on a loaded machine against `[30, 30]` on an idle one, and
/// failed. It is the same defect `tests/ivm_events.rs` took the clock out
/// of its own sort key for; here the key is the production one and the
/// test cannot change it, so what it fixes instead is its own data. The
/// wait is for a condition, never a fixed pause
/// (`crate::test_wait::poll`), and it fails naming the clock if the
/// millisecond never passes.
struct Apart(i64);

impl Apart {
    fn new() -> Self {
        Self(clock_ms())
    }

    /// One write, stamped strictly later than the one before it.
    fn write<T>(&mut self, write: impl FnOnce() -> T) -> T {
        let was = self.0;
        crate::test_wait::poll("the clock to leave the last write's millisecond", || {
            clock_ms() > was
        });
        let out = write();
        self.0 = clock_ms();
        out
    }
}

/// Drive every precise emitter that works offline, patching the events
/// into one list and reading the other again after each, and checking
/// that the two agree. Returns how many changes the events carried.
///
/// Four of the eight precise emitters aren't driven here, and all four
/// for the same reason: they need the blyg. `fork` fetches the post it
/// forks; `withdraw` wants a published post; `set_responses` and
/// `set_highlight` want a server id. Offline each is an error before it
/// reaches the store. Every one of the eight builds its event through the
/// same `LiveBackend::item_moved`, so what they would carry is an
/// arrival, an update or a departure of one row — the three cases driven
/// below — and `crates/blyg-core/tests/it/e2e/` is where a real blyg is.
fn drive(b: &LiveBackend, events: &Mutex<Vec<CoreEvent>>, both: &mut Both) -> usize {
    let mut carried = 0usize;
    // Each write below in its own millisecond: see [`Apart`].
    let mut apart = Apart::new();
    let mut take = |both: &mut Both, what: &str| {
        for change in changes(events) {
            carried += 1;
            assert!(
                both.kept.step(&change),
                "{what}: the list could not place the row"
            );
        }
        both.reread(b);
        both.agree(what);
    };

    // An arrival.
    let note = apart.write(|| {
        b.create_scratch(Kind::Fragment, "a half-thought about tide tables")
            .unwrap()
    });
    take(both, "a scratch note arrived");

    // Another, which will leave again.
    let drop_me = apart.write(|| b.create_scratch(Kind::Thread, "a thought to drop").unwrap());
    take(both, "a second scratch note arrived");

    // A stub of someone else's post.
    apart.write(|| {
        b.create_stub(
            &RemoteRef {
                origin: "https://else.example/".into(),
                id: "X".repeat(26),
                version: 2,
                cited: None,
            },
            "a reply about tide tables",
        )
        .unwrap()
    });
    take(both, "a stub arrived");

    // An update: the scratch note becomes a draft, and its new stamp moves
    // it to the head of the list past the two rows written after it.
    apart.write(|| b.promote(&note, Promote::Draft).unwrap());
    take(both, "a scratch note became a draft");

    // A departure from the middle of the list, not from its ends.
    let rows = ids(&both.kept);
    apart.write(|| b.delete_draft(&rows[rows.len() / 2]).unwrap());
    take(both, "a post in the middle was deleted");

    // And a departure of the row the selection is on.
    let selected = both.kept.selected().cloned().expect("a row is selected");
    apart.write(|| b.delete_draft(&selected).unwrap());
    take(both, "the selected post was deleted");

    // A departure from the head of the list.
    apart.write(|| b.delete_draft(&drop_me).unwrap());
    take(both, "a scratch note was deleted");

    carried
}

/// Claim 1, the law: the rows the list holds, having been shown only
/// the changes, are the rows a whole read would have listed.
#[test]
fn a_patched_list_is_what_a_whole_read_would_list() {
    let dir = tempfile::tempdir().unwrap();
    let (b, events) = backend(dir.path(), 20);
    let mut both = Both::primed(b.as_ref());
    events.lock().unwrap().clear();
    let rows_at_start = both.kept.results().len();

    let carried = drive(&b, &events, &mut both);

    assert_eq!(carried, 7, "one change per mutation: {carried}");
    assert_eq!(
        both.kept.results().len(),
        rows_at_start,
        "three posts arrived; three left (one of them, and two seeded)"
    );
    assert_eq!(rows_at_start, 20, "and the run really had a list to move");
    // Nothing in the run fell back to a whole read.
    assert!(both.kept.is_kept(), "the index survived the whole run");
}

/// Claim 1 again, with a shelf: shelved rows come first in the shelf's
/// own order, and a row patched in has to land after them.
#[test]
fn a_patched_list_keeps_the_shelf_block() {
    let dir = tempfile::tempdir().unwrap();
    let (b, events) = backend(dir.path(), 20);
    for id in b.items().iter().take(3).map(|i| i.local_id.clone()) {
        b.set_on_shelf(&id, true).unwrap();
    }
    let mut both = Both::primed(b.as_ref());
    assert_eq!(both.kept.shelf_len(), 3, "three posts are on the shelf");
    events.lock().unwrap().clear();

    drive(&b, &events, &mut both);
    assert!(both.kept.is_kept());
}

/// Claim 2: the index's work on a step is the size of the change, not
/// of the collection — twenty-five times the posts, the same count.
///
/// The figure is `Ordered`'s own (`blyg_ivm::work::Work`), counted inside
/// the operator that does the filing — not reported by `ListModel`, whose
/// patch is what is under test here. Its blind spot is stated in
/// `blyg_ivm::ops::Ordered`'s docs and holds here too: a sorted `Vec`
/// shifts its tail on an insert, and that `memmove` neither compares nor
/// clones, so neither this count nor a clone count sees it.
#[test]
fn a_step_costs_the_change_and_not_the_collection() {
    let mut carried = Vec::new();
    let mut worked = Vec::new();
    for seed in [20, 500] {
        let dir = tempfile::tempdir().unwrap();
        let (b, events) = backend(dir.path(), seed);
        let mut both = Both::primed(b.as_ref());
        events.lock().unwrap().clear();
        // Warm: the first step builds the index from the rows already
        // listed, which costs the collection once, and is the figure this
        // test is not about. What is measured is every step after it, as
        // a run of changes really arrives.
        let warm = b
            .create_scratch(Kind::Fragment, "the step that builds the index")
            .unwrap();
        for change in changes(&events) {
            assert!(both.kept.step(&change));
        }
        b.delete_draft(&warm).unwrap();
        for change in changes(&events) {
            assert!(both.kept.step(&change));
        }
        both.reread(b.as_ref());
        both.agree("the warm-up");
        let before = both.kept.kept_work().expect("the index is kept").rows();

        carried.push(drive(&b, &events, &mut both));
        worked.push(both.kept.kept_work().expect("still kept").rows() - before);
    }
    eprintln!("index rows touched over {carried:?} changes: {worked:?}");
    assert_eq!(
        carried[0], carried[1],
        "twenty-five times the posts, the same changes: {carried:?}"
    );
    assert_eq!(
        worked[0], worked[1],
        "and the index's work on them doesn't grow either: {worked:?}"
    );
}

// ---------------------------------------------------------------------- 4

fn post(id: &str, updated: &str) -> Item {
    Item {
        local_id: LocalId(id.into()),
        server_id: None,
        kind: Kind::Fragment,
        status: Status::Draft,
        version: 0,
        dirty: true,
        content_md: format!("a post, {id}"),
        created: updated.into(),
        updated: updated.into(),
        server_updated: None,
        permalink: None,
        stub_of: None,
        forked_from: None,
        show_responses: false,
        responses_mode: None,
        pending_sync: false,
        conflict: false,
        highlight: false,
        highlight_mode: None,
    }
}

/// Claim 4: the index is only right while it holds the rows listed, so
/// every other way the rows change drops it. A patch onto rows the index
/// no longer describes is the one failure that would be silent, and it is
/// what this guards.
#[test]
fn anything_else_that_changes_the_rows_drops_the_index() {
    let rows = vec![
        post("L30", "2026-03-01T00:00:00.000Z"),
        post("L20", "2026-02-01T00:00:00.000Z"),
        post("L10", "2026-01-01T00:00:00.000Z"),
    ];
    let arrival = ItemChange {
        key: LocalId("L25".into()),
        old: None,
        new: Some(post("L25", "2026-02-15T00:00:00.000Z")),
    };

    // A step lands the row in the middle, where its date puts it.
    let mut list = ListModel::default();
    list.set_query("", rows.clone());
    assert!(list.step(&arrival));
    assert_eq!(
        ids(&list).iter().map(|i| i.0.as_str()).collect::<Vec<_>>(),
        ["L30", "L25", "L20", "L10"],
        "newest first, as blyg_core::order::own_cmp orders them"
    );
    let mut want = rows.clone();
    want.push(post("L25", "2026-02-15T00:00:00.000Z"));
    blyg_core::order::sort_own(&mut want);
    assert_eq!(
        ids(&list),
        want.iter().map(|i| i.local_id.clone()).collect::<Vec<_>>(),
        "and that is the order a from-scratch sort gives"
    );

    // Each of the other ways the rows change forgets the index, so the
    // next event reads the list again instead of patching stale rows.
    let fresh = || {
        let mut l = ListModel::default();
        l.set_query("", rows.clone());
        assert!(l.step(&arrival), "the index is there to begin with");
        assert!(l.is_kept());
        l
    };
    let mut l = fresh();
    l.refresh(rows.clone());
    assert!(!l.is_kept(), "a whole read");
    let mut l = fresh();
    l.update_item(post("L20", "2026-04-01T00:00:00.000Z"));
    assert!(!l.is_kept(), "a row replaced in place");
    let mut l = fresh();
    l.remove(&LocalId("L20".into()));
    assert!(!l.is_kept(), "a row dropped");
    let mut l = fresh();
    l.set_shelf(vec![LocalId("L10".into())]);
    assert!(!l.is_kept(), "the shelf reordered the rows");
    let mut l = fresh();
    l.set_query("tide", rows.clone());
    assert!(
        !l.is_kept(),
        "a typed query is a query the index can't answer"
    );
    assert!(
        !l.step(&arrival),
        "and a step on it says so rather than guessing"
    );
}

// ---------------------------------------------------------------------- 3

const QUIET: &str = "blyg-url = https://blyg.example.com\nquiet-writing = true\n";

/// A window over a real store holding `seed` posts, with its events
/// collected rather than delivered, so each one can be handed over on its
/// own.
/// What `window` hands back: the view, the backend under it, the events
/// it raised, and the context to drive it with.
pub(super) type Window<'a> = (
    Entity<MainView>,
    Arc<LiveBackend>,
    Arc<Mutex<Vec<CoreEvent>>>,
    &'a mut VisualTestContext,
);

pub(super) fn window<'a>(
    dir: &std::path::Path,
    seed: usize,
    cx: &'a mut TestAppContext,
) -> Window<'a> {
    let (live, events) = backend(dir, seed);
    let prefs = Prefs::from_config(ConfigStore::in_memory(QUIET).config());
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(QUIET),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
    });
    let backend: Arc<dyn Backend> = live.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(backend, None, prefs, std::time::Instant::now(), window, cx)
    });
    settle(cx);
    // The window set its own sink when it was built; take it back, so the
    // events this test drives arrive one at a time and nowhere else.
    let sink = events.clone();
    live.set_event_sink(Box::new(move |e| sink.lock().unwrap().push(e)));
    (view, live, events, cx)
}

/// Claim 3: a precise event updates the window's Posts list without the
/// store being read; a coarse one reads it, and that read grows with the
/// collection.
///
/// The counter is SQLite's own progress handler
/// (`LiveBackend::count_store_work`), inside the thing that would do the
/// reading. Quiet writing is on, which is what leaves the loose-ends
/// summary out: that one reads every post and stays that way (see this
/// module's note).
#[gpui_kit::test]
fn a_precise_event_updates_the_list_without_reading_the_store(cx: &mut TestAppContext) {
    let mut precise = Vec::new();
    let mut coarse = Vec::new();
    for seed in [25, 400] {
        let dir = tempfile::tempdir().unwrap();
        let (view, live, events, cx) = window(dir.path(), seed, cx);
        let listed = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.list.results().len());
        assert_eq!(listed(cx), seed, "the window listed the seeded posts");

        // One precise event through the window, with the index already
        // built (the first step builds it: see the work test).
        for i in 0..2 {
            let id = live
                .create_scratch(Kind::Fragment, &format!("a note, {i}"))
                .unwrap();
            let batch = std::mem::take(&mut *events.lock().unwrap());
            let work = live.count_store_work();
            work.take();
            for ev in batch {
                view.update_in(cx, |v, window, cx| v.on_core_event(ev, window, cx));
            }
            settle(cx);
            let steps = work.take();
            assert_eq!(listed(cx), seed + i + 1, "the note was patched in");
            assert_eq!(
                view.read_with(cx, |v, _| v.list.results()[0].local_id.clone()),
                id,
                "newest first"
            );
            if i == 1 {
                precise.push(steps);
            }
        }

        // The same change, announced coarsely: the window reads the list.
        let id = live
            .create_scratch(Kind::Fragment, "a coarse note")
            .unwrap();
        events.lock().unwrap().clear();
        let work = live.count_store_work();
        work.take();
        view.update_in(cx, |v, window, cx| {
            v.on_core_event(CoreEvent::ItemsChanged, window, cx)
        });
        settle(cx);
        coarse.push(work.take());
        assert_eq!(listed(cx), seed + 3);
        assert_eq!(
            view.read_with(cx, |v, _| v.list.results()[0].local_id.clone()),
            id
        );
    }
    eprintln!("store VM steps an event: precise {precise:?} · coarse {coarse:?}");
    assert_eq!(
        precise[0], precise[1],
        "a precise event's store work doesn't grow with the collection: {precise:?}"
    );
    assert!(
        coarse[1] > coarse[0] * 4,
        "while a coarse one's does, so the counter is reading something: {coarse:?}"
    );
    assert!(
        precise[1] * 4 < coarse[1],
        "and the precise path is the cheaper one at scale: {precise:?} vs {coarse:?}"
    );
}
