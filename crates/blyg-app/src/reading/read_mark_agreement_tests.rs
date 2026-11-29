//! Agreement oracle for the reading list's two ways to learn of a read mark.
//!
//! The UI has one incremental path: `CoreEvent::ReadMarked` changes the
//! marked rows in place (`MainView::read_marked`, `read_mark.rs`). Every
//! other change is a `CoreEvent::ReadingChanged`, which reads
//! `backend.reading()` again (`reading_changed`). Both are meant to leave the
//! same screen. This file drives the real production code both ways over
//! random histories on a real store (`LiveBackend`, as `read_mark_tests.rs`)
//! and compares what the screen is drawn from.
//!
//! A history is a small reading list (3 subscriptions x 3 post ids, some
//! cells empty, versions 1..=3, some rows read) and a run of events. Each
//! event first changes the store (never through the backend, so no event
//! fires on its own), then tells the view:
//! - a local read mark: the store raises rows, the incremental run is told
//!   `ReadMarked` (the rows raised, plus noise: marks claiming older, equal
//!   or newer versions than the row's, posts the list doesn't hold, the same
//!   row twice), the recompute run `ReadingChanged`;
//! - the same mark in one batch with a `ReadingChanged` (the in-flight case);
//! - an empty `ReadMarked`;
//! - a read state from sync, an edit (a new version), a mark of unread, which
//!   are `ReadingChanged` for both runs;
//! - a change of source (All, All unread), which is the user's, not an event.
//!
//! Properties, checked after every event:
//! - (a) the two runs hold the same rows, in the same order, with the same
//!   version and read version, and list the same rows;
//! - (b) they agree on every count: the status bar (`MainView::unread`), the
//!   header's "N to read", the sources pane's All unread and its subscription
//!   dots;
//! - (c) a read mark never lowers a row's read version in the incremental run
//!   (the event's own version is only a claim; the store says what's read);
//! - (d) a mark never reorders the rows or changes which are held.
//!
//! Compared: `reading.rows` (key, version, read version), `reading.shown`
//! (as keys), `MainView::unread`, and the sources pane's counts. Not compared:
//! the open post (these histories open none; it keeps the read state it
//! opened with by design, and `read_mark_tests.rs` covers it), per-row
//! drawing, the stream's cards, hoppers, and timing.
//!
//! `cargo test -p blyg-app agreement` runs 128 drawn histories; the ignored
//! `agreement_long_histories` runs many more, longer ones:
//! `cargo test -p blyg-app agreement_long -- --ignored`.
//!
//! Beside them, one history is written out rather than drawn:
//! [`a_mark_in_all_unread_stops_listing_the_row_it_read`]. The drawn
//! histories are a fresh search every run, so whichever fault you have in
//! mind they may or may not reach it; the written one is certain. Both go
//! through the same [`both_runs`], so a hand-written case is the same
//! oracle on a fixed input, never a bespoke assertion. A fault that a run
//! of the search caught, and another run of it missed, earns a case here.
//!
//! What a case may and may not share, because 256 of them run in one GPUI
//! app: a case owns its temporary directory, its store, its backend and its
//! window, and closes the window when it ends ([`Rig::close`]). The app's
//! own globals — the key bindings, the config — are set once in
//! [`app_once`], as the app sets them once. Setting them per case cost the
//! whole run: `bind_keys` appends to the keymap and marks every live window
//! dirty, and a window that is never closed is live for the rest of the
//! test, so a case paid for every case before it twice over (every window
//! redrawn, each draw resolving keys through a longer keymap). Measured over
//! 32 cases, a case went from 271 ms to 1,080 ms — while the SQLite open
//! and the `LiveBackend` open, the per-case cost that *looks* expensive,
//! stayed flat at 9 ms and 0.7 ms.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::store::Store;
use blyg_core::{
    Backend, ConfigStore, CoreEvent, LiveBackend, ReadMarked, ReadingItem, RemoteId, SubId,
    SyncOptions, synth,
};
use gpui_kit::TestAppContext;
use proptest::prelude::*;
use proptest::test_runner::{Config, TestCaseError, TestRunner};

use super::sources_vm::{self, Entry, Smart, Source};
use super::stream_vm::ReadMode;
use super::{View, vm};
use crate::app::MainView;
use crate::prefs::Prefs;
use crate::test_wait::settle;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";
const SUBS: u8 = 3;
const IDS: u8 = 3;

/// One cell of the list: (subscription, post id), both small indices.
type Cell = (u8, u8);

#[derive(Debug, Clone)]
enum Ev {
    /// A local read mark of these cells, told as `ReadMarked`. `noise` rows
    /// ride along (a claimed version the store may not bear out, a post the
    /// list doesn't hold); `twice` repeats the rows raised in the same batch;
    /// `with_refresh` sends a `ReadingChanged` in the same batch.
    Mark {
        cells: Vec<Cell>,
        noise: Vec<(Cell, u32)>,
        twice: bool,
        with_refresh: bool,
    },
    /// An empty `ReadMarked`.
    EmptyMark,
    /// The server's read state arrives for a cell (a pull): `ReadingChanged`.
    ServerRead(Cell, u32),
    /// A cell's post is edited to a new version: `ReadingChanged`.
    Edit(Cell),
    /// Cells marked unread: `ReadingChanged`.
    Unread(Vec<Cell>),
    /// The user picks All unread (true) or All (false).
    Source(bool),
}

#[derive(Debug, Clone)]
struct History {
    /// Per cell: held at this version, read at this version (or unread).
    cells: Vec<Option<(u32, Option<u32>)>>,
    events: Vec<Ev>,
}

fn cell() -> impl Strategy<Value = Cell> {
    (0..SUBS, 0..IDS)
}

fn event() -> impl Strategy<Value = Ev> {
    prop_oneof![
        6 => (
            prop::collection::vec(cell(), 1..4),
            prop::collection::vec((cell(), 0u32..5), 0..3),
            any::<bool>(),
            any::<bool>(),
        )
            .prop_map(|(cells, noise, twice, with_refresh)| Ev::Mark {
                cells,
                noise,
                twice,
                with_refresh,
            }),
        1 => Just(Ev::EmptyMark),
        2 => (cell(), 0u32..5).prop_map(|(c, v)| Ev::ServerRead(c, v)),
        1 => cell().prop_map(Ev::Edit),
        1 => prop::collection::vec(cell(), 1..3).prop_map(Ev::Unread),
        1 => any::<bool>().prop_map(Ev::Source),
    ]
}

fn history(max_events: usize) -> impl Strategy<Value = History> {
    (
        prop::collection::vec(
            prop::option::weighted(0.75, (1u32..4, prop::option::of(1u32..4))),
            (SUBS * IDS) as usize,
        ),
        prop::collection::vec(event(), 0..max_events),
    )
        .prop_map(|(cells, events)| History { cells, events })
}

/// A row as the screen holds it: (sub, post, version, read version).
type RowSnap = (String, String, u32, Option<u32>);

/// What the screen is drawn from, after one event.
#[derive(Debug, Clone, PartialEq)]
struct Snap {
    /// `reading.rows`, in order.
    rows: Vec<RowSnap>,
    /// `reading.shown`, as keys, in order.
    shown: Vec<(String, String)>,
    /// The status bar.
    status: usize,
    /// The header's "N to read".
    header: usize,
    /// The sources pane: All unread's count, then each subscription's dot.
    all_unread: usize,
    dots: Vec<(String, bool)>,
}

fn snap(v: &MainView) -> Snap {
    let entries = v.source_entries();
    Snap {
        rows: v
            .reading
            .rows
            .iter()
            .map(|r| {
                (
                    r.subscription_id.to_string(),
                    r.remote_id.to_string(),
                    r.version,
                    r.read_version,
                )
            })
            .collect(),
        shown: v
            .reading
            .shown_rows()
            .map(|r| {
                let k = vm::key(r);
                (k.0.to_string(), k.1.to_string())
            })
            .collect(),
        status: v.unread,
        header: sources_vm::unread_total(&v.reading.rows, &v.reading.hopper_only),
        all_unread: entries
            .iter()
            .find_map(|e| match e {
                Entry::Smart {
                    smart: Smart::Unread,
                    unread,
                } => Some(*unread),
                _ => None,
            })
            .unwrap(),
        dots: entries
            .iter()
            .filter_map(|e| match e {
                Entry::Sub { sub, unread, .. } => Some((sub.id.to_string(), *unread)),
                _ => None,
            })
            .collect(),
    }
}

fn sub_ids() -> Vec<SubId> {
    synth::subscriptions()
        .into_iter()
        .take(SUBS as usize)
        .map(|s| s.id)
        .collect()
}

fn rid(c: Cell) -> RemoteId {
    RemoteId::from(format!("post-{}", c.1))
}

/// The row of a cell as the store holds it: unique dates, so the list's
/// order is fixed.
fn item(subs: &[SubId], c: Cell, version: u32, read: Option<u32>) -> ReadingItem {
    let mut r = synth::reading(1, 7).remove(0);
    let n = u32::from(c.0) * u32::from(IDS) + u32::from(c.1);
    let at = format!("2030-01-{:02}T00:00:00Z", 1 + n);
    r.subscription_id = subs[c.0 as usize].clone();
    r.remote_id = rid(c);
    r.version = version;
    r.read_version = read;
    r.state = "current".into();
    r.created = Some(at.clone());
    r.updated = Some(at.clone());
    r.observed_at = at;
    r
}

fn key_of(subs: &[SubId], c: Cell) -> (SubId, RemoteId) {
    (subs[c.0 as usize].clone(), rid(c))
}

struct Rig<'a> {
    view: gpui_kit::Entity<MainView>,
    cx: &'a mut gpui_kit::VisualTestContext,
}

impl Rig<'_> {
    fn snap(&mut self) -> Snap {
        self.view.read_with(self.cx, |v, _| snap(v))
    }

    fn set_source(&mut self, unread: bool) {
        self.view.update(self.cx, |v, cx| {
            v.reading.source = Source::Smart(if unread { Smart::Unread } else { Smart::All });
            v.reading.refilter();
            cx.notify();
        });
    }

    /// End the case: close the window, so the view, its backend and the
    /// stores under it go before the case's temporary directory does.
    ///
    /// Without this the window stays open for the rest of the test (GPUI's
    /// test context never closes one), and a case pays for every case
    /// before it: a refresh draws every live window, and every window's
    /// draw reads a keymap that the next case's `bind_keys` makes longer.
    /// It also leaves a `LiveBackend` — two SQLite connections and a
    /// writer thread — alive per case, holding files inside a directory
    /// `TempDir` is about to remove.
    fn close(self) {
        let Rig { view, cx } = self;
        drop(view);
        cx.update(|window, _| window.remove_window());
        // The window's removal releases the view, and releasing the view
        // drops the backend: both happen in the effect flush, not in
        // `remove_window`.
        cx.run_until_parked();
    }

    /// Deliver as the app does: a batch through `on_core_events`, a lone
    /// event through `on_core_event`.
    fn tell(&mut self, events: Vec<CoreEvent>) {
        self.view.update_in(self.cx, |v, window, cx| {
            if events.len() == 1 {
                v.on_core_event(events.into_iter().next().unwrap(), window, cx);
            } else {
                v.on_core_events(events, window, cx);
            }
        });
        self.cx.run_until_parked();
    }
}

/// One run of a history. `incremental`: a read mark reaches the view as
/// `ReadMarked`; otherwise as `ReadingChanged`. Returns the screen after the
/// opening state and after each event.
fn run(cx: &mut TestAppContext, h: &History, incremental: bool) -> Vec<Snap> {
    let dir = tempfile::tempdir().unwrap();
    let subs = sub_ids();
    let kinds = synth::kinds();
    // What the store holds, by cell: its version.
    let mut held: BTreeMap<Cell, u32> = BTreeMap::new();
    let store = Store::open(&dir.path().join("blygger.db")).unwrap();
    store
        .take_served_subscriptions(&synth::subscriptions(), blyg_core::api::Prune::Allowed)
        .unwrap();
    let mut rows = Vec::new();
    for (i, slot) in h.cells.iter().enumerate() {
        let c = ((i as u8) / IDS, (i as u8) % IDS);
        if let Some((v, read)) = slot {
            // A row read at a version beyond its own can't happen.
            held.insert(c, *v);
            rows.push(item(&subs, c, *v, read.map(|r| r.min(*v))));
        }
    }
    store.merge_reading(&rows, true, &kinds).unwrap();

    let live = Arc::new(
        LiveBackend::open_with(
            dir.path(),
            "http://127.0.0.1:9",
            "read-mark-agreement",
            SyncOptions {
                start_worker: false,
                ..SyncOptions::default()
            },
        )
        .unwrap(),
    );
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    let backend: Arc<dyn Backend> = live;
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(backend, None, prefs, std::time::Instant::now(), window, cx)
    });
    settle(cx);
    view.update_in(cx, |v, window, cx| {
        if v.reading.view != View::Reading {
            v.show_view(View::Reading, window, cx);
        }
        v.set_read_mode(ReadMode::Reader, window, cx);
    });
    cx.run_until_parked();
    let mut rig = Rig { view, cx };

    let mut out = vec![rig.snap()];
    for ev in &h.events {
        // The store changes first; `told` is what the view hears.
        let told: Vec<CoreEvent> = match ev {
            Ev::Mark {
                cells,
                noise,
                twice,
                with_refresh,
            } => {
                let targets: Vec<_> = cells.iter().map(|c| key_of(&subs, *c)).collect();
                let raised = store.mark_many_read(&targets, false).unwrap();
                let mut marks: Vec<ReadMarked> = raised
                    .unwrap_or_default()
                    .into_iter()
                    .map(|m| ReadMarked {
                        sub: m.sub,
                        remote_id: m.remote_id,
                        version: m.version,
                    })
                    .collect();
                if *twice {
                    marks.extend(marks.clone());
                }
                marks.extend(noise.iter().map(|(c, v)| ReadMarked {
                    sub: subs[c.0 as usize].clone(),
                    remote_id: rid(*c),
                    version: *v,
                }));
                let mut told = if incremental {
                    vec![CoreEvent::ReadMarked(marks)]
                } else {
                    vec![CoreEvent::ReadingChanged]
                };
                if *with_refresh && incremental {
                    told.push(CoreEvent::ReadingChanged);
                }
                told
            }
            Ev::EmptyMark => {
                if incremental {
                    vec![CoreEvent::ReadMarked(vec![])]
                } else {
                    vec![CoreEvent::ReadingChanged]
                }
            }
            Ev::ServerRead(c, v) => {
                if let Some(ver) = held.get(c) {
                    // The store merges `max(local, server)`.
                    let row = item(&subs, *c, *ver, Some((*v).clamp(1, *ver)));
                    store.merge_reading(&[row], false, &kinds).unwrap();
                }
                vec![CoreEvent::ReadingChanged]
            }
            Ev::Edit(c) => {
                if let Some(ver) = held.get_mut(c) {
                    *ver += 1;
                    store
                        .merge_reading(&[item(&subs, *c, *ver, None)], false, &kinds)
                        .unwrap();
                }
                vec![CoreEvent::ReadingChanged]
            }
            Ev::Unread(cells) => {
                let targets: Vec<_> = cells.iter().map(|c| key_of(&subs, *c)).collect();
                store.mark_many_unread(&targets, false).unwrap();
                vec![CoreEvent::ReadingChanged]
            }
            Ev::Source(unread) => {
                rig.set_source(*unread);
                out.push(rig.snap());
                continue;
            }
        };
        rig.tell(told);
        out.push(rig.snap());
    }
    rig.close();
    out
}

/// The properties, over the two runs' screens (index 0 is the opening state).
fn check(h: &History, inc: &[Snap], rec: &[Snap]) -> Result<(), String> {
    if inc.len() != rec.len() {
        return Err(format!("{} screens against {}", inc.len(), rec.len()));
    }
    for (i, (a, b)) in inc.iter().zip(rec).enumerate() {
        let at = if i == 0 {
            "at the start".to_string()
        } else {
            format!("after event {} ({:?})", i - 1, h.events[i - 1])
        };
        if a.rows != b.rows || a.shown != b.shown {
            return Err(format!(
                "(a) rows differ {at}\n in place: {:?}\n shown: {:?}\n re-read: {:?}\n shown: {:?}",
                a.rows, a.shown, b.rows, b.shown
            ));
        }
        if (a.status, a.header, a.all_unread, &a.dots)
            != (b.status, b.header, b.all_unread, &b.dots)
        {
            return Err(format!("(b) counts differ {at}\n {a:?}\n {b:?}"));
        }
        if i == 0 {
            continue;
        }
        if matches!(h.events[i - 1], Ev::Mark { .. } | Ev::EmptyMark) {
            let before = &inc[i - 1].rows;
            let keys = |s: &[RowSnap]| {
                s.iter()
                    .map(|r| (r.0.clone(), r.1.clone()))
                    .collect::<Vec<_>>()
            };
            if keys(before) != keys(&a.rows) {
                return Err(format!("(d) a mark reordered or changed the rows {at}"));
            }
            for (x, y) in before.iter().zip(&a.rows) {
                if y.3 < x.3 {
                    return Err(format!("(c) a mark lowered {x:?} to {y:?} {at}"));
                }
            }
        }
    }
    Ok(())
}

/// Set up the app once for a whole test, not once per case.
///
/// These are the app's own globals, and the app sets them once:
/// `bind_keys` *appends* to the keymap, so a case used to add the whole
/// table again (every window's draw then resolves keys through a keymap N
/// times too long), and it marks every live window dirty, which in a test
/// context draws them all. `settings::init` replaces a global, which
/// notifies its observers. None of it is per-case state: a case's
/// isolation is its own temporary directory, store, backend and window.
///
/// The empty window outlives every case. [`Rig::close`] removes a case's
/// window, and GPUI quits the app when the last window closes on a
/// platform whose windows are the app (`QuitMode::Default` is
/// `cfg!(not(target_os = "macos"))`) — which would free the leaked
/// `VisualTestContext`s the next case is about to use. This window is
/// never the last one.
fn app_once(cx: &mut TestAppContext) {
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
    cx.add_empty_window();
}

/// One history both ways, and the properties over the two screens. Every
/// case goes through here, drawn or written by hand.
fn both_runs(cx: &mut TestAppContext, h: &History) -> Result<(), String> {
    let inc = run(cx, h, true);
    let rec = run(cx, h, false);
    check(h, &inc, &rec)
}

fn agreement(cx: &mut TestAppContext, cases: u32, max_events: usize) {
    app_once(cx);
    let cx = RefCell::new(cx);
    let mut runner = TestRunner::new(Config {
        cases,
        failure_persistence: None,
        max_shrink_iters: 2_000,
        ..Config::default()
    });
    let r = runner.run(&history(max_events), |h| {
        both_runs(&mut cx.borrow_mut(), &h).map_err(TestCaseError::fail)
    });
    if let Err(e) = r {
        panic!("{e}");
    }
}

// Hangs on Windows and takes the whole test binary with it: CI showed 631 tests
// completing in the three minutes before this one started and *zero* afterwards,
// then the 90-minute job timeout. Total silence means every thread stopped, not
// just this test, which is what a GPUI test holding a serialising lock looks like.
// The written case below still runs on both platforms, so the fault this oracle
// was calibrated against stays covered everywhere; what Windows loses is the
// 128-case random search. Unverified hypothesis, recorded so the next person
// doesn't start from nothing: `remove_window()` in `Rig::close` may wait on a
// platform event a headless Windows runner never delivers. Diagnosing it needs a
// Windows machine -- it cannot be reproduced on macOS, and each CI attempt costs
// a 90-minute timeout.
#[gpui_kit::test]
#[cfg_attr(
    windows,
    ignore = "hangs the test binary on Windows; see the comment above"
)]
fn agreement_in_place_marks_and_a_re_read_leave_the_same_screen(cx: &mut TestAppContext) {
    agreement(cx, 128, 12);
}

#[gpui_kit::test]
#[ignore = "slow: the long run (see the module docs)"]
fn agreement_long_histories(cx: &mut TestAppContext) {
    agreement(cx, 5000, 40);
}

/// A mark that reads a row stops All unread listing it — the one fault
/// this file was calibrated on, as a case that runs every time.
///
/// The fault is `r.refilter()` gone from [`MainView::read_marked`]
/// (`read_mark.rs`): the row's read version changes in place, but `shown`
/// still holds it, so All unread (Reader) goes on listing a post it has
/// just marked read. Re-reading the list drops it, so the two screens
/// disagree and property (a) catches it.
///
/// Why it is written out rather than left to the proptest beside it:
/// `agreement_in_place_marks_and_a_re_read_leave_the_same_screen` draws
/// fresh histories on every run (`TestRunner::new` is seeded from
/// entropy, and `failure_persistence` is off, so nothing is remembered),
/// and reaching this state needs All unread to be picked *and* a later
/// mark to raise a row that was listed. That is a draw, not a given: with
/// the fault seeded, four runs of the proptest caught it three times and
/// passed once. This history is the minimal one it shrank to — one held
/// row, two events — and it is certain. The proptest keeps searching for
/// the faults nobody has thought of; this case holds the one that is
/// known.
///
/// It is the same oracle, not a bespoke assertion: the same `run` both
/// ways and the same [`check`], so all six properties are asked of it.
#[gpui_kit::test]
fn a_mark_in_all_unread_stops_listing_the_row_it_read(cx: &mut TestAppContext) {
    app_once(cx);
    let mut cells = vec![None; (SUBS * IDS) as usize];
    // The first cell: subscription 0, post 0, held at version 1, unread.
    cells[0] = Some((1, None));
    let h = History {
        cells,
        events: vec![
            Ev::Source(true),
            Ev::Mark {
                cells: vec![(0, 0)],
                noise: vec![],
                twice: false,
                with_refresh: false,
            },
        ],
    };
    if let Err(e) = both_runs(cx, &h) {
        panic!("{e}");
    }
}
