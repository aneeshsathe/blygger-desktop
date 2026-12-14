//! HIG plan 01:A7 in the main window: what a screen reader is told without
//! the focus moving there (toasts, the publish result, the sync state's
//! news, and the Posts list and the palette, which the keyboard drives
//! from a field), read through the recorder (`a11y_announce_tests.rs`).
//! Its window is `a11y_support_tests`', so it's left out of a `--release` run.
#![cfg(debug_assertions)]

use std::time::Duration;

use blyg_core::{CoreError, SyncStatus};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::MainView;
use crate::a11y::announce_tests::{Recorder, assertive, polite};
use crate::a11y::{COALESCE, COUNT_PAUSE};
use crate::fake::{FakeBackend, Timing};

fn window(cx: &mut TestAppContext) -> (Entity<MainView>, Recorder, &mut VisualTestContext) {
    let (view, cx) = crate::a11y_support_tests::ax_main_window_with(
        cx,
        FakeBackend::with_timing(Timing::instant()),
    );
    let r = cx.update(|_, cx| Recorder::install(cx));
    (view, r, cx)
}

fn pass(cx: &mut VisualTestContext, d: Duration) {
    cx.executor().advance_clock(d);
    cx.run_until_parked();
}

/// A toast is said once as it comes, politely, and not again while it
/// shows (it isn't a live region, so frames don't repeat it); one that
/// waits says how to dismiss it.
#[gpui_kit::test]
fn a_toast_is_said_once_as_it_comes(cx: &mut TestAppContext) {
    let (view, r, cx) = window(cx);
    view.update(cx, |v, cx| {
        v.show_toast("Copied the link", Some("blyg.example.com/p/1".into()), cx)
    });
    crate::test_wait::settle_drawn(cx);
    assert_eq!(r.said(), [polite("Copied the link. blyg.example.com/p/1")]);
    // The same toast again at once is the same news.
    view.update(cx, |v, cx| {
        v.show_toast("Copied the link", Some("blyg.example.com/p/1".into()), cx)
    });
    assert_eq!(r.said().len(), 1, "{:?}", r.texts());
    r.clear();
    view.update(cx, |v, cx| {
        v.show_toast_with(
            "Couldn't publish.",
            Some("Try again later.".into()),
            true,
            crate::a11y::Priority::Polite,
            cx,
        )
    });
    assert_eq!(
        r.said(),
        [polite(
            "Couldn't publish. Try again later. Click or press esc to dismiss"
        )]
    );
}

/// The publish result: a published post is said politely (its toast), a
/// refused one at once (assertive), each once.
#[gpui_kit::test]
fn the_publish_result_is_said_and_a_failure_at_once(cx: &mut TestAppContext) {
    let (view, r, cx) = window(cx);
    let id = view.read_with(cx, |v, _| v.list.results()[0].local_id.clone());
    view.update_in(cx, |v, window, cx| v.start_publish(id, None, window, cx));
    crate::test_wait::until(cx, "the publish to finish", |cx| {
        view.read_with(cx, |v, _| !v.publishing)
    });
    let (text, sub) = view.read_with(cx, |v, _| {
        let t = v.toast.as_ref().expect("the published toast");
        (t.text.to_string(), t.sub.as_ref().map(|s| s.to_string()))
    });
    assert!(text.starts_with("Published v"), "{text}");
    assert_eq!(
        r.said(),
        [polite(&super::toast_said(&text, sub.as_deref(), false))]
    );

    r.clear();
    view.update(cx, |v, cx| v.publish_failed(&CoreError::NotFound, cx));
    assert_eq!(r.said(), [assertive("Publish failed: not found")]);
    // A refusal worded for a person (the notebook's) is urgent too.
    r.clear();
    view.update(cx, |v, cx| {
        v.publish_failed(&CoreError::PrivateWriteRefused { by_default: false }, cx)
    });
    let (head, sub) = crate::app::reading::private::refusal(&CoreError::PrivateWriteRefused {
        by_default: false,
    })
    .expect("a refusal worded for a person");
    assert_eq!(
        r.said(),
        [assertive(&super::toast_said(&head, sub.as_deref(), true))]
    );
}

/// The sync state's news is said as it starts and as it ends, in words
/// (not the status bar's "·"), never at each change of its count while it
/// lasts, nor at every autosave's "saving… syncing… synced".
#[gpui_kit::test]
fn sync_news_is_said_as_it_starts_and_ends(cx: &mut TestAppContext) {
    let (view, r, cx) = window(cx);
    let go = |s: SyncStatus, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| v.sync_changed(s, cx));
    };
    go(SyncStatus::Synced, cx);
    go(SyncStatus::Saving, cx);
    go(SyncStatus::Syncing, cx);
    go(SyncStatus::Synced, cx);
    pass(cx, super::SYNC_RESUMED_AFTER * 2);
    assert!(r.said().is_empty(), "autosave isn't news: {:?}", r.texts());
    go(SyncStatus::Offline { pending: 1 }, cx);
    go(SyncStatus::Offline { pending: 2 }, cx);
    go(SyncStatus::Offline { pending: 3 }, cx);
    assert_eq!(r.said(), [polite("Offline. 1 change waiting.")]);
    go(SyncStatus::Syncing, cx);
    go(SyncStatus::Synced, cx);
    assert_eq!(r.said().len(), 1, "\"resumed\" waits: {:?}", r.texts());
    pass(cx, super::SYNC_RESUMED_AFTER);
    go(SyncStatus::Error, cx);
    go(SyncStatus::Error, cx);
    assert_eq!(
        r.texts(),
        ["Offline. 1 change waiting.", "Sync resumed", "Sync error."]
    );
    assert!(
        r.said()
            .iter()
            .all(|s| s.priority == crate::a11y::Priority::Polite)
    );
}

/// A connection that flaps says so once: "resumed" waits a moment and is
/// dropped if the news comes back, and the same news again soon after it
/// ended isn't said again (nor its end).
#[gpui_kit::test]
fn flapping_sync_news_is_said_once(cx: &mut TestAppContext) {
    let (view, r, cx) = window(cx);
    let go = |s: SyncStatus, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| v.sync_changed(s, cx));
    };
    go(SyncStatus::Offline { pending: 1 }, cx);
    go(SyncStatus::Syncing, cx);
    pass(cx, super::SYNC_RESUMED_AFTER - Duration::from_millis(1));
    go(SyncStatus::Offline { pending: 1 }, cx);
    pass(cx, super::SYNC_RESUMED_AFTER * 2);
    assert_eq!(r.texts(), ["Offline. 1 change waiting."]);
    // Back for good: said once the pause has passed.
    go(SyncStatus::Synced, cx);
    pass(cx, super::SYNC_RESUMED_AFTER);
    assert_eq!(r.texts(), ["Offline. 1 change waiting.", "Sync resumed"]);
    // Offline again a moment later: the same news, so quiet, and so is its end.
    go(SyncStatus::Offline { pending: 2 }, cx);
    go(SyncStatus::Synced, cx);
    pass(cx, super::SYNC_RESUMED_AFTER * 2);
    assert_eq!(r.said().len(), 2, "{:?}", r.texts());
    // Other news isn't held back by it.
    go(SyncStatus::Error, cx);
    assert_eq!(r.texts().last().unwrap(), "Sync error.");
    go(SyncStatus::Synced, cx);
    pass(cx, super::SYNC_RESUMED_AFTER);
    // Long after it last ended, offline is news again.
    pass(cx, super::SYNC_NEWS_QUIET);
    r.clear();
    go(SyncStatus::Offline { pending: 2 }, cx);
    assert_eq!(r.texts(), ["Offline. 2 changes waiting."]);
}

/// The Posts list is driven from the omnibar, which keeps the keyboard:
/// ↓ says the row it reached and where, once per move.
#[gpui_kit::test]
fn the_arrow_keys_say_the_posts_row_they_reach(cx: &mut TestAppContext) {
    let (view, r, cx) = window(cx);
    let mut want = Vec::new();
    for _ in 0..2 {
        cx.simulate_keystrokes("down");
        crate::test_wait::settle(cx);
        let row = view.read_with(cx, |v, _| {
            let rows = v.list.results();
            let ix = v.list.selected_index().expect("a row is selected");
            let title = crate::vm::item_title(&rows[ix]);
            format!("{title}, {} of {}", ix + 1, rows.len())
        });
        want.push(polite(&row));
    }
    assert_ne!(want[0], want[1], "↓ moved");
    assert_eq!(r.said(), want);
}

/// Typing in the omnibar says how many posts it found once typing pauses,
/// not at each key.
#[gpui_kit::test]
fn typing_in_the_omnibar_says_the_count_once_it_pauses(cx: &mut TestAppContext) {
    let (view, r, cx) = window(cx);
    // A query no sample post matches: its count differs from any before.
    cx.simulate_input("zqxj");
    crate::test_wait::until(cx, "the search to land", |cx| {
        view.read_with(cx, |v, _| v.list.query() == "zqxj")
    });
    assert!(r.said().is_empty(), "said while typing: {:?}", r.texts());
    pass(cx, COUNT_PAUSE);
    assert_eq!(view.read_with(cx, |v, _| v.list.results().len()), 0);
    assert_eq!(r.said(), [polite("No posts")]);
    pass(cx, COALESCE);
    assert_eq!(r.said().len(), 1, "said once: {:?}", r.texts());
}

/// The palette's field keeps the keyboard too: ↓ says the row, and
/// typing says how many commands are left once it pauses.
#[gpui_kit::test]
fn the_palette_says_its_row_and_its_count(cx: &mut TestAppContext) {
    let (view, r, cx) = window(cx);
    crate::a11y_support_tests::ax_run(cx, "ShowPalette");
    assert!(r.said().is_empty(), "opening says nothing: {:?}", r.texts());
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    let (label, n) = view.read_with(cx, |v, _| {
        let o = v.cmd_palette.open.as_ref().expect("open");
        (o.entries[o.shown[1]].label.clone(), o.shown.len())
    });
    assert_eq!(r.said(), [polite(&format!("{label}, 2 of {n}"))]);
    r.clear();
    cx.simulate_input("theme");
    cx.run_until_parked();
    assert!(r.said().is_empty(), "said while typing: {:?}", r.texts());
    pass(cx, COUNT_PAUSE);
    let n = view.read_with(cx, |v, _| v.cmd_palette.open.as_ref().unwrap().shown.len());
    assert_eq!(
        r.said(),
        [polite(&crate::a11y::FieldList::PALETTE.count_text(n))]
    );
}

/// Enter after typing acts on what was typed: the count still waiting is
/// no news by then, and isn't said.
#[gpui_kit::test]
fn enter_drops_the_omnibars_waiting_count(cx: &mut TestAppContext) {
    let (view, r, cx) = window(cx);
    let title = view.read_with(cx, |v, _| crate::vm::item_title(&v.list.results()[0]));
    let word: String = title.split_whitespace().next().unwrap_or("a").into();
    cx.simulate_input(&word);
    cx.simulate_keystrokes("enter");
    crate::test_wait::settle(cx);
    pass(cx, COUNT_PAUSE * 2);
    assert!(
        r.texts()
            .iter()
            .all(|t| !t.ends_with("posts") && !t.ends_with(" post")),
        "{:?}",
        r.texts()
    );
}

/// Off macOS the words go to a live node, one per message, drawn whether
/// a toast is up or not: two said in one frame are both there, each with
/// its own id (a new node is announced as it's added), and each leaves the
/// tree after [`REGION_LIFE`], so a screen reader's scan doesn't find
/// stale news.
#[gpui_kit::test]
fn the_live_region_draws_each_message_then_clears_it(cx: &mut TestAppContext) {
    use crate::a11y::{LiveRegion, REGION_LIFE, keyed};
    use crate::a11y_support_tests::{ax, ax_key, ax_tree};
    let (view, _, cx) = window(cx);
    cx.update(|_, cx| crate::a11y::set_sink(LiveRegion::default(), cx));
    assert!(view.read_with(cx, |v, _| v.toast.is_none()), "no toast up");
    cx.update(|_, cx| {
        crate::a11y::announce("Saved", crate::a11y::Priority::Polite, cx);
        crate::a11y::announce("Removed", crate::a11y::Priority::Assertive, cx);
    });
    let t = ax_tree(cx);
    assert_eq!(ax(&t, keyed("a11y.announce", 0))["label"], "Saved");
    assert_eq!(ax(&t, keyed("a11y.announce", 1))["label"], "Removed");
    assert_eq!(ax(&t, keyed("a11y.announce", 1))["role"], "Status");
    // With a toast up, its words get the next node.
    view.update(cx, |v, cx| v.show_toast("Copied the link", None, cx));
    let t = ax_tree(cx);
    assert_eq!(
        ax(&t, keyed("a11y.announce", 2))["label"],
        "Copied the link"
    );
    pass(cx, REGION_LIFE);
    let t = ax_tree(cx);
    for n in 0..3 {
        assert!(
            ax_key(&t, keyed("a11y.announce", n)).is_none(),
            "{n} cleared"
        );
    }
}

/// The Posts cursor says the row's name as the row has it: its state
/// first (`ax_marks::post_state`), so a post with unpublished edits reads
/// "Unpublished edits: <title>, n of m" as the arrows reach it.
#[gpui_kit::test]
fn the_posts_cursor_says_the_rows_state(cx: &mut TestAppContext) {
    let (view, r, cx) = window(cx);
    // 01J9PX1 is published: edit it, so it has unpublished edits.
    let id = blyg_core::LocalId("01J9PX1".into());
    view.update_in(cx, |v, window, cx| v.open(&id, window, cx));
    crate::test_wait::settle(cx);
    view.update_in(cx, |v, window, cx| {
        v.editor.update(cx, |s, cx| {
            let end = s.value().len();
            s.focus(window, cx);
            s.set_selected_range(end..end, cx);
        })
    });
    cx.simulate_input(" Nobody noticed.");
    crate::test_wait::settle(cx);
    r.clear();
    let want = view.update_in(cx, |v, window, cx| {
        let rows = v.list.results();
        let ix = rows.iter().position(|i| i.local_id == id).expect("listed");
        let (from, step) = if ix == 0 { (1, -1) } else { (ix - 1, 1) };
        let item = rows[ix].clone();
        let n = rows.len();
        assert!(crate::vm::has_unpublished_edits(&item));
        let from_id = rows[from].local_id.clone();
        v.list.select(&from_id);
        v.move_selection(step, window, cx);
        assert_eq!(v.list.selected_index(), Some(ix));
        format!(
            "Unpublished edits: {}, {} of {n}",
            crate::vm::item_title(&item),
            ix + 1
        )
    });
    assert_eq!(r.said(), [polite(&want)]);
}
