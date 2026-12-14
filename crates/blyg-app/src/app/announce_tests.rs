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
    let said = r.said();
    let published: Vec<_> = said
        .iter()
        .filter(|s| s.text.starts_with("Published v"))
        .collect();
    assert_eq!(published.len(), 1, "{said:?}");
    assert_eq!(published[0].priority, crate::a11y::Priority::Polite);

    r.clear();
    view.update(cx, |v, cx| v.publish_failed(&CoreError::NotFound, cx));
    assert_eq!(r.said(), [assertive("Publish failed: not found")]);
    // A refusal worded for a person (the notebook's) is urgent too.
    r.clear();
    view.update(cx, |v, cx| {
        v.publish_failed(&CoreError::PrivateWriteRefused { by_default: false }, cx)
    });
    let said = r.said();
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].priority, crate::a11y::Priority::Assertive);
    assert!(said[0].text.contains("Nothing was published"), "{said:?}");
}

/// The sync state's news is said as it starts and as it ends, never at
/// each change of its count while it lasts, nor at every autosave's
/// "saving… syncing… synced".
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
    assert!(r.said().is_empty(), "autosave isn't news: {:?}", r.texts());
    go(SyncStatus::Offline { pending: 1 }, cx);
    go(SyncStatus::Offline { pending: 2 }, cx);
    go(SyncStatus::Offline { pending: 3 }, cx);
    assert_eq!(r.said(), [polite("offline · 1 change waiting")]);
    go(SyncStatus::Syncing, cx);
    go(SyncStatus::Synced, cx);
    go(SyncStatus::Error, cx);
    go(SyncStatus::Error, cx);
    let (error, _) = crate::vm::sync_label(SyncStatus::Error, false);
    assert_eq!(
        r.texts(),
        ["offline · 1 change waiting", "Sync resumed", error.as_str()]
    );
    assert!(
        r.said()
            .iter()
            .all(|s| s.priority == crate::a11y::Priority::Polite)
    );
}

/// The Posts list is driven from the omnibar, which keeps the keyboard:
/// ↓ says the row it reached and where, once per move.
#[gpui_kit::test]
fn the_arrow_keys_say_the_posts_row_they_reach(cx: &mut TestAppContext) {
    let (view, r, cx) = window(cx);
    cx.simulate_keystrokes("down");
    crate::test_wait::settle(cx);
    cx.simulate_keystrokes("down");
    crate::test_wait::settle(cx);
    let (titles, ix) = view.read_with(cx, |v, _| {
        let titles: Vec<String> = v.list.results().iter().map(crate::vm::item_title).collect();
        (titles, v.list.selected_index().expect("a row is selected"))
    });
    let n = titles.len();
    assert!(ix >= 1, "↓↓ moved: {ix}");
    let want = |i: usize| polite(&format!("{}, {} of {n}", titles[i], i + 1));
    let said = r.said();
    assert_eq!(said.last(), Some(&want(ix)), "{said:?}");
    assert!(said.len() <= 2, "one per move: {said:?}");
    assert!(
        said.iter().all(|s| s.text.ends_with(&format!(" of {n}"))),
        "{said:?}"
    );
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
