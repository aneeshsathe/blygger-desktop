//! --- quote refresh --- Blyg › Stale Refs… (studio 0.79's Stale Refs page)
//! in a headless window against the fake's quote refresh and editorial
//! queue (`fake/quote_refresh_seed.rs`): every row's own refresh, Refresh
//! All that says what it will do and asks, the latest outcome on top, the
//! daemon's schedule and runs, the flags with their word diff, and the
//! standard actions on blocked threads. Each part hides when the blyg
//! doesn't offer it.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::editorial::EditorialAction;
use blyg_core::quote_refresh::{RefreshRun, SkipReason, Skipped, Trigger};
use blyg_core::upkeep::ThreadFreshness;
use blyg_core::{Backend, ConfigStore, LocalId, ServerId, Status};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::refs;
use super::stale::{Confirm, StaleSheet};
use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";
const STALE: &str = crate::fake::upkeep_seed::STALE_THREAD;
const STALE_SID: &str = crate::fake::upkeep_seed::STALE_THREAD_SID;
/// The sample's published post given quotes a republish would fail on.
const BLOCKED: &str = "01J9E8B";

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
    setup_with(cx, |_| {})
}

fn setup_with(
    cx: &mut TestAppContext,
    before: impl FnOnce(&FakeBackend),
) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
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
    before(&fake);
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
    cx.run_until_parked();
    (view, fake, cx)
}

fn id(s: &str) -> LocalId {
    LocalId(s.into())
}

fn open_sheet(cx: &mut VisualTestContext) {
    cx.dispatch_action(super::ShowStaleQuotes);
    cx.run_until_parked();
}

fn sheet<T>(
    view: &Entity<MainView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&StaleSheet) -> T,
) -> T {
    view.read_with(cx, |v, _| match v.sheet.get::<StaleSheet>() {
        Some(s) => f(s),
        None => panic!("the Stale Refs sheet is open"),
    })
}

fn run(threads: u32, quotes: u32) -> RefreshRun {
    RefreshRun {
        id: "r".into(),
        trigger: Trigger::Manual,
        started: "2026-12-11T07:00:00Z".into(),
        finished: "2026-12-11T07:00:03Z".into(),
        threads,
        quotes,
        flags: quotes,
        skipped: Vec::new(),
        deferred: Vec::new(),
        errors: Vec::new(),
        largest_gap_ms: None,
    }
}

// ------------------------------------------------------------ the words

#[test]
fn the_sheet_is_called_stale_refs() {
    assert_eq!(refs::TITLE, "Stale Refs");
    assert!(
        refs::NOTE.contains("Settings › Housekeeping"),
        "{}",
        refs::NOTE
    );
}

/// Studio's `rowOutcome`, word for word.
#[test]
fn a_rows_refresh_says_what_it_did() {
    let done = refs::row_outcome("Tides", &run(1, 2));
    assert_eq!(
        done.text,
        "Refreshed: 2 quotes re-baked and republished, flagged below for a second look."
    );
    assert!(!done.judgment);
    assert_eq!(done.title, "Tides");
    let mut blocked = run(0, 0);
    blocked.skipped.push(Skipped {
        thread: ServerId("t".into()),
        reason: SkipReason::Blocked,
        quotes: Vec::new(),
    });
    let said = refs::row_outcome("Tides", &blocked);
    assert!(said.judgment, "editorial work, in the warn colour");
    assert_eq!(
        said.text,
        "Needs your judgment: a quoted source is gone or changed under it. Moved to your queue."
    );
    let mut edited = run(0, 0);
    edited.skipped.push(Skipped {
        thread: ServerId("t".into()),
        reason: SkipReason::UnpublishedEdits,
        quotes: Vec::new(),
    });
    assert_eq!(
        refs::row_outcome("Tides", &edited).text,
        "Needs your judgment: it has unpublished edits. Publish or discard them, then refresh."
    );
    let mut held = run(0, 0);
    held.deferred.push(ServerId("t".into()));
    assert!(
        refs::row_outcome("Tides", &held)
            .text
            .starts_with("Held back")
    );
    assert_eq!(
        refs::row_outcome("Tides", &run(0, 0)).text,
        "Nothing to refresh: its quotes are current now."
    );
}

/// Studio's `refreshAllPrompt`: ready threads and their quotes, the ones
/// that need you, the ones left alone, and that it takes a while.
#[test]
fn refresh_all_says_what_it_will_do() {
    let t = |stale: u32, blocking: u32, dirty: bool| ThreadFreshness {
        id: "x".into(),
        version: 1,
        dirty,
        quotes: Vec::new(),
        stale,
        blocking,
        behind: stale,
    };
    let rows = [
        t(2, 0, false),
        t(1, 0, false),
        t(0, 2, false),
        t(1, 0, true),
    ];
    let refs_: Vec<&ThreadFreshness> = rows.iter().collect();
    let (title, body) = refs::refresh_all_prompt(&refs_);
    assert_eq!(title, "Refresh 2 threads?");
    assert!(
        body.starts_with("2 threads are ready to republish, re-baking 3 stale quotes."),
        "{body}"
    );
    assert!(
        body.contains("1 thread needs your judgment and goes to your queue."),
        "{body}"
    );
    assert!(
        body.contains("1 thread with unpublished edits is left alone."),
        "{body}"
    );
    assert!(body.contains("This can take a while"), "{body}");
}

#[test]
fn a_run_reads_in_a_line_with_its_largest_gap() {
    let mut r = run(2, 3);
    r.largest_gap_ms = Some(1_250);
    let line = refs::run_line(&r);
    assert!(line.contains("run now"), "{line}");
    assert!(
        line.contains("2 threads republished · 3 quotes re-baked"),
        "{line}"
    );
    assert!(line.ends_with("largest gap 1.3 s"), "{line}");
    r.trigger = Trigger::Schedule;
    r.largest_gap_ms = None;
    assert!(refs::run_line(&r).contains("scheduled"));
    assert!(!refs::run_line(&r).contains("largest gap"));
}

#[test]
fn the_schedule_reads_in_a_line() {
    use blyg_core::quote_refresh::{QuoteRefreshSettings, Schedule};
    let s = QuoteRefreshSettings {
        schedule: Some(Schedule::Daily),
        limit: Some(25),
    };
    assert_eq!(
        refs::schedule_line(&s),
        "Daily at 07:00, up to 25 threads a run"
    );
    let off = QuoteRefreshSettings {
        schedule: Some(Schedule::Manual),
        limit: Some(10),
    };
    assert_eq!(
        refs::schedule_line(&off),
        "Off: runs only when you press Run now, up to 10 threads a run"
    );
}

// ------------------------------------------------------------ the sheet

/// The quote refresh part: the schedule, Run now, and the runs (the
/// sample's two, newest first); Run now adds one.
#[gpui_kit::test]
fn the_sheet_shows_quote_refresh_and_runs_it_now(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open_sheet(cx);
    let runs = sheet(&view, cx, |s| s.hk.runs.clone());
    let runs = runs.expect("served").ready().cloned().expect("read");
    assert_eq!(runs.len(), 2);
    assert!(cx.debug_bounds("refs-quote-refresh").is_some());
    assert!(cx.debug_bounds("refs-run-now").is_some());
    assert!(cx.debug_bounds("refs-last-run").is_some());
    view.update(cx, |v, cx| v.refs_run_now(cx));
    cx.run_until_parked();
    let n = sheet(&view, cx, |s| {
        s.hk.runs.as_ref().and_then(|r| r.ready()).map(Vec::len)
    });
    assert_eq!(n, Some(3), "the run is listed");
    assert_eq!(
        Backend::refresh_runs(&*fake).unwrap().unwrap().len(),
        3,
        "the blyg ran it"
    );
    // The scheduled run refreshed the sample's stale thread.
    assert!(fake.item(&id(STALE)).unwrap().version > 2);
}

/// ⏎ is the highlighted row's own refresh: one run of that thread, with
/// the generated note, and the outcome stays at the top of the sheet.
#[gpui_kit::test]
fn a_rows_refresh_republishes_and_the_outcome_stays_on_top(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let before = fake.item(&id(STALE)).unwrap().version;
    open_sheet(cx);
    assert!(
        cx.debug_bounds("stale-row-refresh-0").is_some(),
        "every row has its own refresh"
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(fake.item(&id(STALE)).unwrap().version, before + 1);
    let note = fake
        .versions(&id(STALE))
        .unwrap()
        .last()
        .unwrap()
        .note
        .clone();
    assert_eq!(note.as_deref(), Some("Quotes refreshed: 1"));
    let out = sheet(&view, cx, |s| s.outcome.clone()).expect("the outcome is kept");
    assert!(
        out.text.starts_with("Refreshed: 1 quote re-baked"),
        "{out:?}"
    );
    assert!(!out.judgment);
    assert!(cx.debug_bounds("refs-outcome").is_some(), "on top");
    // The run is listed with the others.
    let n = sheet(&view, cx, |s| {
        s.hk.runs.as_ref().and_then(|r| r.ready()).map(Vec::len)
    });
    assert_eq!(n, Some(3));
}

/// A blocked thread's refresh doesn't fail: it says the thread needs your
/// judgment and that it's on your queue.
#[gpui_kit::test]
fn a_blocked_rows_refresh_says_it_needs_your_judgment(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.add_blocked_quote(&id(BLOCKED));
    open_sheet(cx);
    let first = sheet(&view, cx, |s| s.list.ready().unwrap()[0].id.clone());
    assert_eq!(first, Some(id(BLOCKED)), "needs you comes first");
    let v = fake.item(&id(BLOCKED)).unwrap().version;
    assert!(cx.debug_bounds("stale-row-refresh-0").is_some());
    // ⏎ is the highlighted row's own refresh, as its button is. A click at
    // the button's last drawn bounds missed it on CI's runner once: the
    // list changed after that frame, so the click found the old layout.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        fake.item(&id(BLOCKED)).unwrap().version,
        v,
        "not republished"
    );
    let out = sheet(&view, cx, |s| s.outcome.clone()).expect("the row's refresh said what it did");
    assert!(out.judgment);
    assert!(out.text.contains("Moved to your queue"), "{out:?}");
    // Its classes, as editorial work.
    assert!(cx.debug_bounds("refs-classes-0").is_some());
}

/// ⇧⏎ (Refresh All) says what it will do and asks; ⏎ then runs it once
/// for every thread; esc leaves everything as it was.
#[gpui_kit::test]
fn refresh_all_asks_first_then_runs(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let other = id("01J9PX1");
    fake.add_stale_quote(&other);
    fake.add_blocked_quote(&id(BLOCKED));
    let (v1, v2) = (
        fake.item(&id(STALE)).unwrap().version,
        fake.item(&other).unwrap().version,
    );
    open_sheet(cx);
    cx.simulate_keystrokes("shift-enter");
    cx.run_until_parked();
    let c = sheet(&view, cx, |s| s.confirm.clone()).expect("it asks");
    let Confirm::RefreshAll { title, body } = c else {
        panic!("Refresh All's question: {c:?}")
    };
    assert_eq!(title, "Refresh 2 threads?");
    assert!(body.contains("1 thread needs your judgment"), "{body}");
    assert!(cx.debug_bounds("refs-confirm").is_some());
    assert_eq!(fake.item(&id(STALE)).unwrap().version, v1, "nothing yet");
    // esc: no.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        sheet(&view, cx, |s| s.confirm.is_none()),
        "esc closes the question only"
    );
    cx.simulate_keystrokes("shift-enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(fake.item(&id(STALE)).unwrap().version, v1 + 1);
    assert_eq!(fake.item(&other).unwrap().version, v2 + 1);
    let out = sheet(&view, cx, |s| s.outcome.clone()).unwrap();
    assert_eq!(out.title, "Refresh All");
    assert!(
        out.text.starts_with("Re-baked 2 quotes in 2 threads."),
        "{out:?}"
    );
    assert!(out.text.contains("1 need your judgment."), "{out:?}");
}

/// The flags: each quote a run re-baked, its words before and after as a
/// word diff, and "Fine" dismisses it.
#[gpui_kit::test]
fn flags_show_a_word_diff_and_dismiss(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open_sheet(cx);
    let queue = sheet(&view, cx, |s| s.hk.queue.clone())
        .expect("served")
        .ready()
        .cloned()
        .unwrap();
    let flags = refs::flags(&queue);
    assert_eq!(flags.len(), 1);
    assert!(cx.debug_bounds("refs-flag-0").is_some());
    assert!(cx.debug_bounds("refs-flag-diff-0").is_some());
    let fid = flags[0].id.clone();
    view.update(cx, |v, cx| v.refs_dismiss(fid.clone(), cx));
    cx.run_until_parked();
    assert!(
        Backend::editorial_queue(&*fake)
            .unwrap()
            .unwrap()
            .iter()
            .all(|e| e.id != fid),
        "dismissed on the blyg"
    );
    assert!(cx.debug_bounds("refs-flag-0").is_none());
}

/// The standard actions on blocked threads: a notice and a mark take
/// several at once, with a result per thread; a withdrawal asks first and
/// takes one.
#[gpui_kit::test]
fn blocked_threads_take_notices_marks_and_a_withdrawal(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let second = id("01J9PX1");
    fake.add_blocked_quote(&id(BLOCKED));
    fake.add_blocked_quote(&second);
    open_sheet(cx);
    let sids: Vec<String> = sheet(&view, cx, |s| {
        s.list
            .ready()
            .unwrap()
            .iter()
            .filter(|r| r.report.needs_you())
            .map(|r| r.report.id.clone())
            .collect()
    });
    assert_eq!(sids.len(), 2);
    // Pick both: the bulk bar offers notices and marks.
    for sid in &sids {
        view.update(cx, |v, cx| v.refs_toggle_pick(sid.clone(), cx));
    }
    cx.run_until_parked();
    assert!(cx.debug_bounds("refs-bulk").is_some());
    let threads: Vec<ServerId> = sids.iter().map(|s| ServerId(s.clone())).collect();
    view.update_in(cx, |v, window, cx| {
        v.refs_act(EditorialAction::Mark, threads.clone(), window, cx)
    });
    cx.run_until_parked();
    let acted = sheet(&view, cx, |s| s.hk.acted.clone());
    for sid in &sids {
        assert_eq!(
            acted.get(sid).map(String::as_str),
            Some("On the editing backlog."),
            "{acted:?}"
        );
    }
    // A notice asks first, then republishes each.
    let v = fake.item(&id(BLOCKED)).unwrap().version;
    view.update_in(cx, |v, window, cx| {
        v.refs_act(EditorialAction::Notice, threads.clone(), window, cx)
    });
    cx.run_until_parked();
    assert!(matches!(
        sheet(&view, cx, |s| s.confirm.clone()),
        Some(Confirm::Notice(_))
    ));
    assert_eq!(
        fake.item(&id(BLOCKED)).unwrap().version,
        v,
        "not before yes"
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(fake.item(&id(BLOCKED)).unwrap().version, v + 1);
    let acted = sheet(&view, cx, |s| s.hk.acted.clone());
    assert!(
        acted.values().all(|w| w.starts_with("Notice in place")),
        "{acted:?}"
    );
    // A withdrawal: one thread, and it asks.
    fake.add_blocked_quote(&id(BLOCKED));
    view.update_in(cx, |v, window, cx| {
        v.refs_act(
            EditorialAction::Withdraw,
            vec![ServerId(sids[0].clone())],
            window,
            cx,
        )
    });
    cx.run_until_parked();
    let asked = sheet(&view, cx, |s| s.confirm.clone());
    assert!(matches!(asked, Some(Confirm::Withdraw(_))), "{asked:?}");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let withdrawn = [id(BLOCKED), second]
        .iter()
        .filter(|i| fake.item(i).unwrap().status == Status::Withdrawn)
        .count();
    assert_eq!(withdrawn, 1, "one thread at a time");
}

/// A blyg without quote refresh or the editorial queue: neither part
/// shows, and a row's refresh is the per-thread refresh it always was.
#[gpui_kit::test]
fn without_quote_refresh_the_sheet_is_the_stale_list(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup_with(cx, |f| {
        f.set_quote_refresh_served(false);
        f.set_editorial_served(false);
    });
    open_sheet(cx);
    let (runs, queue) = sheet(&view, cx, |s| (s.hk.runs.clone(), s.hk.queue.clone()));
    assert!(runs.is_none() && queue.is_none());
    assert!(cx.debug_bounds("refs-quote-refresh").is_none());
    assert!(cx.debug_bounds("refs-flag-0").is_none());
    let before = fake.item(&id(STALE)).unwrap().version;
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(fake.item(&id(STALE)).unwrap().version, before + 1);
    let note = fake
        .versions(&id(STALE))
        .unwrap()
        .last()
        .unwrap()
        .note
        .clone();
    assert_eq!(note.as_deref(), Some(super::stale::DEFAULT_NOTE));
    // The server id is still the sample's.
    assert_eq!(STALE_SID.len(), 23);
}
