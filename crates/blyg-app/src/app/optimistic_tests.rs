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
//!
//! What these are *not* about: whether the app feels instant. That is a
//! claim about frames, and nothing here measures one. What is measured is
//! that the path from the keystroke to the row leaving the list reads no
//! rows, which is the reason it can be instant.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, Item, Kind, LocalId, Status};
use gpui_kit::TestAppContext;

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
    let selected = view.read_with(cx, |v, _| v.list.selected().cloned());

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
    assert_eq!(
        view.read_with(cx, |v, _| v.list.selected().cloned()),
        selected,
        "the selection moved"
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
