//! How blyg-core, blyg-ai and the extension crates wait. This is the only
//! place they may call `std::thread::sleep`: each crate's `clippy.toml`
//! bans it everywhere else and names this module.
//!
//! A fixed sleep that "lets something finish" passes on an idle machine and
//! fails under load, so code waits for what it's about:
//!
//! - **Production** waits are deliberate pauses: [`pace`] (pacing a busy
//!   loop for others, a poll step of something that can't notify: a child
//!   process, a non-blocking socket), [`nap`] (a pause the user can cancel:
//!   backoff, a device-flow interval), [`poll_until`] (a bounded wait for a
//!   condition, false when it times out).
//! - **Tests** wait for a condition with [`until`] (a deadline long enough
//!   for a loaded machine), and let real time pass with [`wall_clock`] only
//!   when the code under test measures it (second-resolution stamps, a
//!   debounce, a timeout that must fire).
//! - **Timing reports** hold a wall-clock [`Budget`], and never gate a
//!   merge.

use std::time::{Duration, Instant};

/// How long [`until`] waits before failing.
pub const DEADLINE: Duration = Duration::from_secs(30);

/// How often [`until`] and [`poll_until`] look again, unless told.
const STEP: Duration = Duration::from_millis(5);

/// A deliberate pause in production code: pacing, or one step of polling
/// something that can't notify. Never to let other work finish.
pub fn pace(d: Duration) {
    sleep(d);
}

/// Pause `d`, looking at `cancelled` at least every 50 ms. False when it
/// was cancelled.
pub fn nap(d: Duration, mut cancelled: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + d;
    loop {
        if cancelled() {
            return false;
        }
        let now = Instant::now();
        if now >= end {
            return true;
        }
        sleep((end - now).min(Duration::from_millis(50)));
    }
}

/// Look at `done` every `step` until it holds (true) or `limit` passes
/// (false).
pub fn poll_until(limit: Duration, step: Duration, mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + limit;
    loop {
        if done() {
            return true;
        }
        if Instant::now() >= end {
            return false;
        }
        sleep(step);
    }
}

/// Tests: wait until `done` holds; fail naming `what` after [`DEADLINE`].
pub fn until(what: &str, done: impl FnMut() -> bool) {
    until_within(DEADLINE, what, done);
}

/// [`until`] with another limit.
pub fn until_within(limit: Duration, what: &str, done: impl FnMut() -> bool) {
    assert!(
        poll_until(limit, STEP, done),
        "timed out after {limit:?} waiting for {what}"
    );
}

/// Tests: let `d` of real time pass, for code under test that measures it.
/// Never to let other work finish: wait for it with [`until`].
pub fn wall_clock(d: Duration) {
    sleep(d);
}

/// Timing reports: the wall-clock budgets left once a test guarding an
/// algorithm counts work instead (queries, VM steps, renders, calls).
///
/// A budget measures the machine as much as the code: every one that gated
/// a merge failed on a slow, loaded or Windows runner sooner or later. So a
/// test that uses one is `#[ignore = "timing: run by the CI timing job"]`
/// and named `timing_…`: CI's `timing` job runs them (`scripts/check.sh
/// timing`), one at a time so no report times another, and reports without
/// blocking. This is the one place a budget is scaled;
/// `blyg-core/tests/it/timing_scan.rs` refuses any other.
///
/// How a budget is set, so the job stays green and turns red only on a real
/// slowdown:
/// - About 1.5x the worst figure CI's macOS runner printed for it, release
///   build, over several runs (the timing job prints every report's
///   figures), rounded up: to 0.5 ms under 10, 5 under 50, 10 above.
/// - Never under 5 ms: below that a scheduler hiccup is the figure. A step
///   whose figure is a fraction of that floor isn't guarded by the clock at
///   all, whatever its budget says; what guards it is the work its gate
///   counts.
/// - Where the runner's figures vary by more than about 2x between runs,
///   the report's comment says so, and the budget is from the worst.
/// - One figure per report, written where the report is. No CI-only factor
///   and no detecting CI; a local Mac passes it by a wide margin.
/// - What's timed is the work alone: a fixed pause (`settle`'s, a poll
///   round's) or a first run's warm-up inside the timed region is fixed
///   there, not budgeted. A step whose wall clock waits on another thread
///   measures its own awake time and hands that to [`check`](Self::check).
/// - A step cheap to repeat, and the same work each time, goes through
///   [`fastest`](Self::fastest): one scheduling hiccup then costs nothing.
///
/// There is no factor for how fast the runner happens to be. One was built
/// (a fixed calibration workload giving a speed factor each figure was
/// divided by) and taken out again: with the reports run one at a time, the
/// first CI job printed 1.84, 1.90 and 1.99 ms for the calibration across
/// its three processes — an 8% spread — and one overrun in the whole job,
/// by 0.3%, with every other budget 2.6x to 5x clear. A factor armed on
/// those figures would have widened a budget by 8%, which is neither what
/// the thin budgets need nor what the clear ones lack. Should a serialised
/// job ever spread between runs the way the contended one did, it is one
/// `git revert` away.
///
/// ```ignore
/// let mut budget = Budget::default();
/// let rows = budget.fastest("reading()", 60.0, || store.reading());
/// let saved = budget.time("save a post", 20.0, || store.save(&post));
/// budget.check("median keystroke", median, 4.0);
/// budget.done();
/// ```
#[derive(Default)]
#[must_use = "call done() to fail on an overrun"]
pub struct Budget {
    over: Vec<String>,
}

impl Budget {
    /// `ms`, a release build's budget on CI's macOS runner (see above),
    /// scaled once: a debug build gets 15x, Windows 4x on top (its runners
    /// are several times slower at anything that touches the disk). Both
    /// multiply, so this is never tighter than `ms`.
    pub fn limit(ms: f64) -> Duration {
        let debug = if cfg!(debug_assertions) { 15.0 } else { 1.0 };
        let os = if cfg!(windows) { 4.0 } else { 1.0 };
        Duration::from_secs_f64(ms * debug * os / 1e3)
    }

    /// Time `f` once, print it, and note it if it was over `ms`. For a step
    /// cheap to repeat, [`fastest`](Self::fastest) instead.
    pub fn time<T>(&mut self, what: &str, ms: f64, f: impl FnOnce() -> T) -> T {
        let t = Instant::now();
        let out = f();
        self.check(what, t.elapsed(), ms);
        out
    }

    /// Time `f` [`FASTEST_REPS`] times and read the fastest run against
    /// `ms`: one descheduled run then costs nothing. The last run's output
    /// is handed back.
    ///
    /// Only for a step whose runs are **samples of one quantity**: a pure
    /// function, a render, a merge that changes nothing. Nothing in what
    /// this prints says *which* quantity it measured, and that is what
    /// makes it a sharp tool — given a step whose runs differ, it reports
    /// the cheapest path through that step in the same format, and with
    /// the same confidence, as a figure for the step itself.
    ///
    /// So a step that leaves anything behind for the next run to find goes
    /// through [`time`](Self::time) — including a cache the first call
    /// fills **inside something the step calls**, which is the easy one to
    /// miss. Six sites came back off `fastest` once CI printed their runs.
    /// Four of them reach `Store::reading_rows`, whose cache the first call
    /// fills; and two of those four followed a write that dirtied that
    /// cache exactly once, so their first run measured the refresh their
    /// label named while the other two measured a clean cache hit. The
    /// minimum there was not a cautious reading of "reading() after a
    /// mark": it was a confident reading of something else. The remaining
    /// two came off for a first `prepare_cached` parse that was most of the
    /// figure, and for runs that fell 4.5x with no cache of ours in them —
    /// a series that falls is not one quantity, whatever is behind it.
    ///
    /// The printed runs are the check: they sit together when they are one
    /// quantity (227.57 225.66 202.41), and fall when they aren't (53.96
    /// 44.24 18.92). A line whose runs fall far enough says so, and means
    /// the step wanted `time`, or wants warming up before the part being
    /// timed.
    pub fn fastest<T>(&mut self, what: &str, ms: f64, mut f: impl FnMut() -> T) -> T {
        let mut took = Vec::with_capacity(FASTEST_REPS);
        let mut out = None;
        for _ in 0..FASTEST_REPS {
            let t = Instant::now();
            let o = f();
            took.push(t.elapsed());
            out = Some(o);
        }
        self.fastest_of(what, &took, ms);
        out.expect("FASTEST_REPS is at least one")
    }

    /// [`fastest`](Self::fastest) once its runs are timed: the fastest is
    /// the figure, the others are printed beside it, and a series that
    /// falls by [`FALLING`] or more is said to be falling. That last is a
    /// label, never an assertion: a ratio between two measured times would
    /// be one more wall-clock bound to go red on a slow machine, which is
    /// what this module exists to stop. It tells a reader of the job's log
    /// that the step wanted [`time`](Self::time).
    fn fastest_of(&mut self, what: &str, took: &[Duration], ms: f64) {
        let Some(&best) = took.iter().min() else {
            return;
        };
        let runs: Vec<String> = took
            .iter()
            .map(|d| format!("{:.2}", d.as_secs_f64() * 1e3))
            .collect();
        let note = if falling(took) {
            "  ← falling, so these runs aren't one quantity"
        } else {
            ""
        };
        self.note(
            what,
            best,
            ms,
            &format!("  fastest of {}{note}", runs.join(" ")),
        );
    }

    /// Note `took` (measured by the test: a median, an awake time, say) if
    /// it's over `ms`, and print it.
    pub fn check(&mut self, what: &str, took: Duration, ms: f64) {
        self.note(what, took, ms, "");
    }

    /// Print `took` under `what` (with `tail`, any detail the caller has),
    /// and note it if it's over `ms`.
    fn note(&mut self, what: &str, took: Duration, ms: f64, tail: &str) {
        let limit = Self::limit(ms);
        eprintln!("{what:<44} {:>9.2} ms{tail}", took.as_secs_f64() * 1e3);
        if took >= limit {
            self.over
                .push(format!("{what}: {took:?} (budget {limit:?})"));
        }
    }

    /// Fail, listing every overrun, if there was one.
    pub fn done(self) {
        assert!(
            self.over.is_empty(),
            "over budget:\n{}",
            self.over.join("\n")
        );
    }
}

/// How many times [`Budget::fastest`] runs a step, keeping the fastest.
pub const FASTEST_REPS: usize = 3;

/// How far apart a step's slowest and fastest runs have to be for
/// [`Budget::fastest`] to call the series falling. The runs that were one
/// quantity on CI's first serialised job spread 1.12x and 1.20x; the ones
/// that weren't spread 1.49x, 1.64x, 2.85x and 4.50x. 1.4 sits in the gap.
const FALLING: f64 = 1.4;

/// The shortest run [`falling`] will take a ratio against, in seconds.
const RESOLUTION: f64 = 50e-6;

/// Whether `took`'s runs *fall*: each no slower than the one before, and
/// the last faster than the first by [`FALLING`] or more. Then the step was
/// still warming and the fastest run is the warmed path, not a figure for
/// the step. Nothing asserts on this: it labels a printed line.
///
/// Falling, not merely spread out. A series that scatters (1.09, 0.58,
/// 0.74) is one quantity measured on a machine doing other things, and
/// absorbing that is what [`Budget::fastest`] is for; a series that falls
/// (1.22, 1.01, 0.45) is two quantities, and no amount of repeating fixes
/// it. Scatter and warming both spread the runs, so a ratio alone can't
/// tell them apart — the order can, since only warming puts the slow runs
/// first.
fn falling(took: &[Duration]) -> bool {
    let (Some(first), Some(last)) = (took.first(), took.last()) else {
        return false;
    };
    // A ratio needs a denominator that is a measurement. A report prints to
    // two places in milliseconds, so a run under this is `0.00` on the page
    // and the clock's own granularity below it: nothing to take a ratio of.
    last.as_secs_f64() >= RESOLUTION
        && took.is_sorted_by(|a, b| a >= b)
        && first.as_secs_f64() >= last.as_secs_f64() * FALLING
}

#[expect(
    clippy::disallowed_methods,
    reason = "the one sleep these crates may use; see this module's docs"
)]
fn sleep(d: Duration) {
    std::thread::sleep(d);
}

#[cfg(test)]
#[path = "wait_tests.rs"]
mod tests;
