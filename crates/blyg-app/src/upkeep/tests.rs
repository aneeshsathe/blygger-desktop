//! --- upkeep --- Stale quotes, signals, version diffs, alt text and Copy
//! Link in a headless window, against a zero-latency FakeBackend (whose
//! sample thread "Notes on The Field Guide to Small Gardens" has a stale
//! quote, `fake/upkeep_seed.rs`).

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, LocalId};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";
/// The sample's published thread with a stale quote (v2).
const STALE: &str = crate::fake::upkeep_seed::STALE_THREAD;
/// The sample's fragment with three versions of text (`fake/reading_seed.rs`).
const FRICTION: &str = "01J9M2A";

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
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

fn open(view: &Entity<MainView>, s: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| v.open(&id(s), window, cx));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_thread_with_a_stale_quote_is_marked_and_found(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx);
    let (ix, marked) = view.read_with(cx, |v, _| {
        let ix = v
            .list
            .results()
            .iter()
            .position(|i| i.local_id == id(STALE))
            .expect("the thread is listed");
        (ix, v.has_stale_quote(&v.list.results()[ix]))
    });
    assert!(marked);
    assert!(
        cx.debug_bounds(Box::leak(format!("row-stale-quote-{ix}").into_boxed_str()))
            .is_some(),
        "↻ is drawn on its row"
    );
    // The loose end, and its operator.
    view.update(cx, |v, cx| v.loose_ends_refresh(cx));
    cx.run_until_parked();
    let parts = view.read_with(cx, |v, _| v.loose_ends.summary.parts());
    assert!(
        parts
            .iter()
            .any(|(w, q)| *q == "is:stale-quote" && w == "1 thread with outdated quotes"),
        "{parts:?}"
    );
    cx.simulate_input("is:stale-quote");
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        let ids: Vec<_> = v
            .list
            .results()
            .iter()
            .map(|i| i.local_id.0.clone())
            .collect();
        assert_eq!(ids, vec![STALE.to_string()]);
    });
}

#[gpui_kit::test]
fn the_stale_sheet_says_what_changed_and_refreshes(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let before = fake.item(&id(STALE)).unwrap().version;
    cx.dispatch_action(super::ShowStaleQuotes);
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        let Some(s) = v.sheet.get::<crate::app::upkeep::StaleSheet>() else {
            panic!("the sheet is open")
        };
        let rows = s.list.ready().expect("the list loaded");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, Some(id(STALE)));
        assert_eq!(rows[0].report.line(), "2 versions behind · 1 stale quote");
        // The stale quote is of Lin's post, held in the reading list: it
        // shows by its title, not an id prefix.
        let lin = crate::fake::reading_seed::LIN_BENCH;
        let title = rows[0].quote_titles.get(lin).expect("Lin's post by title");
        assert!(!title.contains("01k2"), "{title}");
        // The highlighted thread's quotes, as their blygs answered.
        let probed = s.probed.get(&rows[0].report.id).and_then(|p| p.ready());
        let words: Vec<String> = probed.unwrap().quotes.iter().map(|q| q.words()).collect();
        assert!(
            words.contains(&"v1 → v3 at its blyg (fetched on refresh)".to_string()),
            "{words:?}"
        );
    });
    assert!(cx.debug_bounds("stale-row-0").is_some());
    // --- quote refresh --- every row has its own refresh (studio 0.79).
    assert!(cx.debug_bounds("stale-row-refresh-0").is_some());
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let item = fake.item(&id(STALE)).unwrap();
    assert_eq!(item.version, before + 1, "a refresh is a new version");
    let note = fake
        .versions(&id(STALE))
        .unwrap()
        .last()
        .unwrap()
        .note
        .clone();
    // --- quote refresh --- a row's refresh is one run of quote refresh
    // (studio 0.79), which writes its own note.
    assert_eq!(note.as_deref(), Some("Quotes refreshed: 1"));
    view.read_with(cx, |v, _| {
        assert!(!v.has_stale_quote(&item), "the ↻ is gone");
        let Some(s) = v.sheet.get::<crate::app::upkeep::StaleSheet>() else {
            panic!("the sheet stays open")
        };
        assert_eq!(
            s.list.ready().map(Vec::len),
            Some(0),
            "nothing is stale now"
        );
        let done = s.outcome.as_ref().expect("the outcome is kept");
        assert_eq!(
            done.text,
            "Refreshed: 1 quote re-baked and republished, flagged below for a second look."
        );
    });
}

/// The sample's published post given quotes a republish would fail on.
const BLOCKED: &str = "01J9E8B";

fn stale_sheet_rows(
    view: &Entity<MainView>,
    cx: &mut VisualTestContext,
) -> (
    Option<blyg_core::upkeep::StaleSummary>,
    Vec<super::stale::Row>,
) {
    view.read_with(cx, |v, _| {
        match v.sheet.get::<crate::app::upkeep::StaleSheet>() {
            Some(s) => (s.summary, s.list.ready().cloned().expect("loaded")),
            _ => panic!("the sheet is open"),
        }
    })
}

/// Studio 0.77's Updates page: a line of counts, then "needs you" (the
/// threads a republish would fail on, each saying why), then "stale now".
#[gpui_kit::test]
fn the_stale_sheet_counts_then_puts_what_needs_you_first(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.add_blocked_quote(&id(BLOCKED));
    cx.dispatch_action(super::ShowStaleQuotes);
    cx.run_until_parked();
    let (summary, rows) = stale_sheet_rows(&view, cx);
    let s = summary.expect("the blyg answered a summary");
    assert_eq!(s.affected, 2, "{s:?}");
    assert_eq!(
        s.current + s.refreshable + s.retained + s.passage_missing + s.unresolvable,
        s.quotes
    );
    assert!(
        s.line().contains("1 passage removed · 1 source gone"),
        "{}",
        s.line()
    );
    // Stalest first puts the blocked post last (nothing behind); needs you
    // puts it first.
    let ids: Vec<_> = rows.iter().map(|r| r.id.clone()).collect();
    assert_eq!(ids, vec![Some(id(BLOCKED)), Some(id(STALE))]);
    assert!(rows[0].report.needs_you() && !rows[1].report.needs_you());
    assert_eq!(
        rows[0].report.blockers(),
        "quoted passage removed · its post was withdrawn"
    );
    assert!(super::stale::why_not(&rows[0]).is_some());
    assert!(cx.debug_bounds("stale-summary").is_some(), "the counts");
    assert!(cx.debug_bounds("stale-needs-you").is_some(), "needs you");
    assert!(cx.debug_bounds("stale-now").is_some(), "stale now");
    // ↓ walks the sheet in the order shown: needs you, then stale now.
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    let sel = view.read_with(cx, |v, _| {
        v.sheet
            .get::<crate::app::upkeep::StaleSheet>()
            .map(|s| s.sel)
    });
    assert_eq!(sel, Some(1));
}

/// A studio before 0.77 answers no summary: the sheet stays one list,
/// stalest first, with no counts and no sections.
#[gpui_kit::test]
fn without_a_summary_the_stale_sheet_is_one_list(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.add_blocked_quote(&id(BLOCKED));
    fake.answer_no_stale_summary();
    cx.dispatch_action(super::ShowStaleQuotes);
    cx.run_until_parked();
    let (summary, rows) = stale_sheet_rows(&view, cx);
    assert_eq!(summary, None);
    let ids: Vec<_> = rows.iter().map(|r| r.id.clone()).collect();
    assert_eq!(
        ids,
        vec![Some(id(STALE)), Some(id(BLOCKED))],
        "stalest first"
    );
    assert!(cx.debug_bounds("stale-summary").is_none());
    assert!(cx.debug_bounds("stale-needs-you").is_none());
    assert!(cx.debug_bounds("stale-now").is_none());
}

#[gpui_kit::test]
fn edits_hold_a_refresh_and_refresh_all_skips_them(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    // A second stale thread of the sample's, with an edit not published.
    let other = id("01J9PX1");
    fake.add_stale_quote(&other);
    fake.save(&id(STALE), "Notes, edited and not published")
        .unwrap();
    cx.dispatch_action(super::ShowStaleQuotes);
    cx.run_until_parked();
    let rows = view.read_with(cx, |v, _| {
        match v.sheet.get::<crate::app::upkeep::StaleSheet>() {
            Some(s) => s.list.ready().cloned().unwrap(),
            _ => panic!("open"),
        }
    });
    let held = rows.iter().find(|r| r.id == Some(id(STALE))).unwrap();
    assert!(super::stale::why_not(held).is_some_and(|w| w.contains("unpublished edits")));
    let before = fake.item(&other).unwrap().version;
    // --- quote refresh --- Refresh All asks first (studio 0.79).
    cx.simulate_keystrokes("shift-enter");
    cx.run_until_parked();
    assert_eq!(fake.item(&other).unwrap().version, before, "it asks first");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(fake.item(&other).unwrap().version, before + 1);
    assert_eq!(fake.item(&id(STALE)).unwrap().version, 2, "held back");
}

#[gpui_kit::test]
fn signals_list_likes_dislikes_and_activity(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let r = fake
        .reading()
        .into_iter()
        .find(|r| r.thumb.is_none() && r.state != "tombstone")
        .unwrap();
    fake.signal(&r.subscription_id, &r.remote_id, Some(-1))
        .unwrap();
    cx.dispatch_action(super::ShowSignals);
    cx.run_until_parked();
    let liked = view.read_with(cx, |v, _| {
        match v.sheet.get::<crate::app::upkeep::SignalsSheet>() {
            Some(s) => s.rows().to_vec(),
            _ => panic!("open"),
        }
    });
    assert!(liked.iter().all(|row| row.what.is_none()));
    cx.simulate_keystrokes("2");
    cx.run_until_parked();
    let disliked = view.read_with(cx, |v, _| {
        match v.sheet.get::<crate::app::upkeep::SignalsSheet>() {
            Some(s) => s.rows().to_vec(),
            _ => panic!("open"),
        }
    });
    assert_eq!(disliked.len(), 1);
    assert_eq!(
        disliked[0].key,
        Some((r.subscription_id.clone(), r.remote_id.clone()))
    );
    cx.simulate_keystrokes("3");
    cx.run_until_parked();
    let activity = view.read_with(cx, |v, _| {
        match v.sheet.get::<crate::app::upkeep::SignalsSheet>() {
            Some(s) => s.rows().to_vec(),
            _ => panic!("open"),
        }
    });
    assert!(
        activity
            .iter()
            .any(|a| a.what.as_deref() == Some("less like this")),
        "{activity:?}"
    );
    // ⏎ on the disliked post opens it in Reading.
    cx.simulate_keystrokes("2");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(!v.sheet.is_open());
        assert_eq!(
            v.reading.opened.as_ref().map(|o| o.key.clone()),
            Some((r.subscription_id.clone(), r.remote_id.clone()))
        );
    });
}

#[gpui_kit::test]
fn cmd_y_shows_what_changed_between_versions(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open(&view, FRICTION, cx);
    cx.dispatch_action(crate::app::reading::ShowVersions);
    cx.run_until_parked();
    let at = cx
        .debug_bounds("own-diff")
        .expect("the chip shows")
        .center();
    cx.simulate_click(at, gpui_kit::Modifiers::none());
    cx.run_until_parked();
    let (old, new) = (
        fake.version_text(&id(FRICTION), 2).unwrap(),
        fake.version_text(&id(FRICTION), 3).unwrap(),
    );
    assert_ne!(old, new);
    view.read_with(cx, |v, _| {
        let d = v.upkeep.diff.as_ref().expect("a diff");
        assert_eq!((d.from, d.to), (2, 3));
        let runs = d.runs.ready().expect("both versions read");
        let shown: String = runs.iter().map(|(_, s)| s.as_str()).collect();
        assert!(runs.iter().any(|(op, _)| *op != crate::vm::DiffOp::Same));
        assert!(shown.len() >= new.len().min(old.len()));
    });
    assert!(cx.debug_bounds("own-diff-text").is_some());
    // The chip again hides it.
    let at = cx.debug_bounds("own-diff").unwrap().center();
    cx.simulate_click(at, gpui_kit::Modifiers::none());
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.upkeep.diff.is_none()));
}

#[gpui_kit::test]
fn copy_link_copies_the_open_posts_permalink(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open(&view, FRICTION, cx);
    cx.dispatch_action(super::CopyLink);
    cx.run_until_parked();
    let link = fake.item(&id(FRICTION)).unwrap().permalink.unwrap();
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied, Some(link));
    // A draft has no link: nothing is copied over it.
    open(&view, "01J9QK3", cx);
    cx.update(|_, cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("x".into())));
    cx.dispatch_action(super::CopyLink);
    cx.run_until_parked();
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some("x"));
}

#[gpui_kit::test]
fn a_pasted_image_asks_for_its_alt_text(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open(&view, FRICTION, cx);
    view.update_in(cx, |v, window, cx| {
        v.start_upload(vec![1, 2, 3], "image/png".into(), window, cx)
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.sheet.is::<crate::app::upkeep::AltSheet>()));
    cx.simulate_input("two crabs at dusk");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| !v.sheet.is_open()));
    let text = fake.item(&id(FRICTION)).unwrap().content_md;
    assert!(text.contains("![two crabs at dusk](https://"), "{text}");
}

#[test]
fn the_new_smart_feeds_filter_by_kind_and_thumb() {
    use crate::app::reading::sources_vm::{Smart, Source, in_source};
    use std::collections::HashMap;
    let now = chrono::Utc::now();
    let rows = crate::fake::reading_seed::seed(now).reading;
    let filed = HashMap::new();
    let mut down = rows[0].clone();
    down.thumb = Some(-1);
    down.state = "current".into();
    assert!(in_source(
        &down,
        &Source::Smart(Smart::Disliked),
        &filed,
        now
    ));
    assert!(!in_source(
        &down,
        &Source::Smart(Smart::Thumbed),
        &filed,
        now
    ));
    for r in rows.iter().filter(|r| r.state != "tombstone") {
        let thread = r.kind == blyg_core::Kind::Thread;
        assert_eq!(
            in_source(r, &Source::Smart(Smart::Threads), &filed, now),
            thread
        );
        assert_eq!(
            in_source(r, &Source::Smart(Smart::Fragments), &filed, now),
            !thread
        );
    }
}

/// Stale Refs and Signals are named once, by the host's dialog (HIG
/// 01:A4): their bodies are unnamed roots.
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn the_upkeep_sheets_say_their_titles_once(cx: &mut TestAppContext) {
    use crate::a11y_support_tests::{ax_sheet_titled_once, ax_tree};
    let (view, _, cx) = setup(cx);
    cx.dispatch_action(super::ShowStaleQuotes);
    cx.run_until_parked();
    ax_sheet_titled_once(&ax_tree(cx), super::refs::TITLE);
    view.update_in(cx, |v, window, cx| v.close_sheet(window, cx));
    cx.dispatch_action(super::ShowSignals);
    cx.run_until_parked();
    ax_sheet_titled_once(&ax_tree(cx), "Signals");
}
