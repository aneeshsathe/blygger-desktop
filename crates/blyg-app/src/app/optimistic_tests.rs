//! --- optimistic overlay --- Deleting a post without waiting for the
//! write, in the window.
//!
//! The overlay itself is proved in `crates/blyg-ivm/src/overlay_tests.rs`
//! — the overlaid view against a from-scratch recompute, the leak law,
//! and what a cycle costs. These are the claims that only the app can
//! make:
//!
//! 1. **The row leaves at once, and the list is not read again.** The
//!    store counts its own work (SQLite VM steps through
//!    `LiveBackend::count_store_work`, a progress handler inside SQLite):
//!    the whole action's store work doesn't grow with the collection,
//!    while the whole read it replaces does.
//! 2. **A refused write puts the row back exactly** — the same rows, in
//!    the same order, with the same selection — and leaves nothing
//!    pending.
//! 3. **Two writes can be one transaction.** Two rows leave the list in
//!    one batch; the authoritative departure of one of them settles that
//!    row alone, and a failure then puts back every row the transaction
//!    still holds and no more. The Posts screen has no multi-row action
//!    today, so this drives `ListModel::propose_deletes` — the door
//!    `propose_delete` is one ask of — with the store's own precise
//!    events, rather than a UI path that does not exist.
//!
//! What these are *not* about: whether the app feels instant. That is a
//! claim about frames, and nothing here measures one. What is measured is
//! that the path from the keystroke to the row leaving the list reads no
//! rows, which is the reason it can be instant.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, CoreEvent, Item, Kind, LocalId, Status};
use gpui_kit::TestAppContext;

use super::posts_index::ListPath;
use super::posts_index_tests::window;
use crate::app::{MainView, Mode};
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn ids(items: &[Item]) -> Vec<LocalId> {
    items.iter().map(|i| i.local_id.clone()).collect()
}

/// Claim 1: the optimistic delete takes the row out of the list without
/// reading it again, so what the action costs the store doesn't grow with
/// the collection — and the whole read it replaces does.
#[gpui_kit::test]
fn a_deleted_post_leaves_the_list_without_the_list_being_read(cx: &mut TestAppContext) {
    let mut optimistic = Vec::new();
    let mut whole_read = Vec::new();
    for seed in [25usize, 400usize] {
        let dir = tempfile::tempdir().unwrap();
        let (view, live, _events, cx) = window(dir.path(), seed, cx);
        let listed = |cx: &mut gpui_kit::VisualTestContext| {
            view.read_with(cx, |v, _| v.list.results().len())
        };
        assert_eq!(listed(cx), seed, "the window listed the seeded posts");

        // Warm: the first step builds the index from the rows already
        // listed, which costs the collection once and is not the figure.
        let warm = live
            .create_scratch(Kind::Fragment, "the step that builds the index")
            .unwrap();
        settle(cx);
        view.update_in(cx, |v, window, cx| {
            v.posts_delete_now(warm.clone(), "note".into(), window, cx);
        });
        settle(cx);
        assert_eq!(listed(cx), seed, "the warm-up note is gone again");

        // The post the user deletes, and the action, counted.
        let id = view.read_with(cx, |v, _| v.list.results()[seed / 2].local_id.clone());
        let work = live.count_store_work();
        work.take();
        view.update_in(cx, |v, window, cx| {
            v.posts_delete_now(id.clone(), "draft".into(), window, cx);
            // The row is out of the list in the same call that asked for
            // the write: nothing is awaited, and nothing is read.
            assert!(
                !v.list.results().iter().any(|i| i.local_id == id),
                "the row is still listed after the keystroke"
            );
        });
        settle(cx);
        optimistic.push(work.take());
        assert_eq!(listed(cx), seed - 1, "and it stayed gone");
        assert!(
            !view.read_with(cx, |v, _| v.list.is_pending(&id)),
            "the write landed, so nothing is pending"
        );
        assert_eq!(
            view.read_with(cx, |v, _| v.list.pending()),
            0,
            "nothing at all is pending"
        );
        assert!(
            live.item(&id).is_none(),
            "and the post really is out of the store"
        );

        // The whole read the old path did after the write, for contrast.
        work.take();
        view.update_in(cx, |v, window, cx| v.requery(window, cx));
        settle(cx);
        whole_read.push(work.take());
    }
    eprintln!("store VM steps: optimistic delete {optimistic:?} · whole read {whole_read:?}");
    assert!(
        whole_read[1] > whole_read[0] * 4,
        "a whole read's work grows with the collection, so the counter reads \
         something: {whole_read:?}"
    );
    assert!(
        optimistic[1] < optimistic[0] * 2,
        "while the optimistic delete's doesn't: {optimistic:?}"
    );
    assert!(
        optimistic[1] * 4 < whole_read[1],
        "and at scale the optimistic path is the cheaper one: {optimistic:?} vs {whole_read:?}"
    );
}

/// Claim 1b: the authoritative departure that follows the write is a
/// no-op — the list is not read again, and not a row moves.
///
/// This is the claim `blyg_ivm::overlay`'s `MapValue` makes, driven by
/// the event `blyg_core::live`'s `delete_draft` really emits. It is also
/// what says the row the list holds and the row the event carries as
/// `old` are the same row: one comes from `Backend::search` and the other
/// from the store, and if they differed in any field the overlay would
/// refuse the change and the window would read the list again — which is
/// safe, and would quietly cost exactly what this feature saves.
///
/// It drives `ListModel::propose_delete` rather than `posts_delete_now`
/// so the event can be handed over before the write's own answer; both
/// are the production functions, and the last two lines are the write's
/// answer arriving second.
#[gpui_kit::test]
fn the_authoritative_departure_is_a_no_op(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, live, events, cx) = window(dir.path(), 12, cx);
    // Warm: the first step builds the index from the rows listed.
    live.create_scratch(Kind::Fragment, "a note about tide tables")
        .unwrap();
    for ev in std::mem::take(&mut *events.lock().unwrap()) {
        view.update_in(cx, |v, window, cx| v.on_core_event(ev, window, cx));
    }
    settle(cx);

    let id = view.read_with(cx, |v, _| v.list.results()[5].local_id.clone());
    let ticket = view
        .update_in(cx, |v, _, _| v.list.propose_delete(&id))
        .expect("a listed row off the shelf takes a proposal");
    let shown = view.read_with(cx, |v, _| v.list.results().to_vec());
    assert!(!shown.iter().any(|i| i.local_id == id), "the row left");

    // The write, and the precise event it really emits.
    events.lock().unwrap().clear();
    live.delete_draft(&id).unwrap();
    let raised = std::mem::take(&mut *events.lock().unwrap());
    let precise: Vec<CoreEvent> = raised
        .iter()
        .filter(|e| matches!(e, CoreEvent::ItemRows(_)))
        .cloned()
        .collect();
    assert_eq!(
        precise.len(),
        1,
        "delete_draft emitted its precise departure: {raised:?}"
    );
    for ev in precise {
        let path = view.update_in(cx, |v, window, cx| v.posts_for_core_event(&ev, window, cx));
        assert_eq!(
            path,
            ListPath::Stepped,
            "the confirmation made the window read the list again"
        );
    }
    settle(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.list.results().to_vec()),
        shown,
        "a confirmation moved a row"
    );
    assert_eq!(
        view.read_with(cx, |v, _| v.list.pending()),
        0,
        "and retired the pending change"
    );

    // The write's own answer, arriving second, finds a stale ticket and
    // changes nothing.
    assert!(view.update_in(cx, |v, _, _| v.list.settled(&ticket, None)));
    assert_eq!(view.read_with(cx, |v, _| v.list.results().to_vec()), shown);
    assert_eq!(view.read_with(cx, |v, _| v.list.pending()), 0);
}

/// Claim 2: a write the backend refuses puts the row back exactly where
/// it was, and leaves nothing pending.
///
/// The refusal is the real one: `FakeBackend::set_fail_deletes` makes
/// `Backend::delete_draft` answer `Err`, and the production outcome
/// handler is what reads it.
#[gpui_kit::test]
fn a_refused_delete_puts_the_row_back_where_it_was(cx: &mut TestAppContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(CONNECTED),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
    });
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    fake.set_fail_deletes(true);
    let backend: Arc<dyn Backend> = fake.clone();
    let f2 = fake.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(
            backend,
            Some(f2),
            prefs,
            std::time::Instant::now(),
            window,
            cx,
        )
    });
    settle(cx);

    // A draft of the sample data, and the list as it stands.
    // Off the shelf: a shelved row's place in the block is not one the
    // index can give back, so `propose_delete` refuses it on purpose.
    let id = view.read_with(cx, |v, _| {
        v.list
            .results()
            .iter()
            .find(|i| {
                matches!(i.status, Status::Draft | Status::Scratch)
                    && !v.list.is_on_shelf(&i.local_id)
            })
            .map(|i| i.local_id.clone())
            .expect("the sample data has a draft off the shelf")
    });
    let before = view.read_with(cx, |v, _| v.list.results().to_vec());

    // The row leaves at once…
    view.update_in(cx, |v, window, cx| {
        v.posts_delete_now(id.clone(), "draft".into(), window, cx);
        assert!(
            !v.list.results().iter().any(|i| i.local_id == id),
            "the row is still listed after the keystroke"
        );
        assert!(v.list.is_pending(&id), "and the change is pending");
    });
    // …and the refusal puts it back, value for value.
    settle(cx);
    let after = view.read_with(cx, |v, _| v.list.results().to_vec());
    assert_eq!(
        ids(&after),
        ids(&before),
        "the rows are not the ones the list had before the refused delete"
    );
    assert_eq!(after, before, "and not even their values are the same");
    // The rows are an exact undo; the selection is a choice, and it
    // lands on the row that came back (see `posts_delete_now`).
    assert_eq!(
        view.read_with(cx, |v, _| v.list.selected().cloned()),
        Some(id.clone()),
        "the list isn't pointing at the post that wouldn't go"
    );
    assert_eq!(
        view.read_with(cx, |v, _| v.list.pending()),
        0,
        "the refused change is still pending"
    );
    assert_eq!(
        view.read_with(cx, |v, _| v.mode),
        Mode::Search,
        "a delete leaves the omnibar focused either way"
    );
}

/// Claim 3: two deletes as **one transaction** — both rows leave in one
/// batch, one of the two writes is answered by the store's own precise
/// event, and the failure of the other puts back every row the
/// transaction still holds and no more.
///
/// GPUI-free on purpose: `ListModel` is, and the changes come from a real
/// store through `LiveBackend`, so the authoritative departure is the
/// event `blyg_core::live` really emits — one row at a time. There is no
/// precise event about a transaction, which is the reason the overlay
/// settles each row on its own (`blyg_ivm::overlay`'s module docs argue
/// it).
///
/// **No multi-row action is wired.** Nothing in the Posts screen asks to
/// delete more than one post, so nothing in the window calls this; the
/// production door it drives is the one `ListModel::propose_delete` is a
/// single ask of.
#[test]
fn two_deletes_as_one_transaction_go_and_come_back_together() {
    let dir = tempfile::tempdir().unwrap();
    let (b, events) = super::posts_index_tests::backend(dir.path(), 20);
    let mut list = crate::vm::ListModel::default();
    list.set_shelf(b.shelf());
    list.set_query("", b.search(""));
    // Warm: the first step builds the index from the rows already listed,
    // which is what the optimistic path patches instead of reading.
    let warm = b
        .create_scratch(Kind::Fragment, "the step that builds the index")
        .unwrap();
    for change in super::posts_index_tests::changes(&events) {
        assert!(list.step(&change), "the warm-up arrival");
    }
    b.delete_draft(&warm).unwrap();
    for change in super::posts_index_tests::changes(&events) {
        assert!(list.step(&change), "the warm-up departure");
    }
    let before = list.results().to_vec();
    assert_eq!(before.len(), 20, "the list has rows to move");

    // Two rows, deleted as one transaction: both are out of the list in
    // the one call that asked for the writes.
    let gone = before[4].local_id.clone();
    let kept = before[9].local_id.clone();
    let txn = list
        .propose_deletes(&[gone.clone(), kept.clone()])
        .expect("two listed rows off the shelf take a transaction");
    assert_eq!(list.pending(), 2, "both rows are pending");
    assert_eq!(list.results().len(), 18, "and both left the list");
    assert!(list.is_pending(&gone) && list.is_pending(&kept));

    // The first write lands, and the store's precise departure settles
    // that row alone.
    b.delete_draft(&gone).unwrap();
    let carried = super::posts_index_tests::changes(&events);
    assert_eq!(carried.len(), 1, "one precise departure: {carried:?}");
    for change in carried {
        assert!(list.step(&change), "the confirmation read the list again");
    }
    assert!(!list.is_pending(&gone), "its row was answered");
    assert!(
        list.is_pending(&kept),
        "the other row's write is still out, so it is still pending"
    );
    assert_eq!(list.results().len(), 18, "and a confirmation moved no row");

    // Then the other write fails. The transaction goes as a unit: the row
    // still pending comes back exactly where it was, and the row the
    // store really deleted stays gone.
    let ticket = txn
        .tickets()
        .find(|t| t.key() == &kept)
        .expect("a ticket per row");
    assert!(list.rolled_back(&ticket), "the undo had to read the list");
    let mut want = before.clone();
    want.retain(|i| i.local_id != gone);
    assert_eq!(
        list.results(),
        want,
        "the rollback did not restore the rows still held, or put back one the store has not got"
    );
    assert_eq!(list.pending(), 0, "and left nothing pending");
    assert!(list.is_kept(), "the index survived the whole run");
}
