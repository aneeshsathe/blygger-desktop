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
/// - Never under 5 ms: below that a scheduler hiccup is the figure.
/// - One figure per report, written where the report is. No CI-only factor
///   and no detecting CI; a local Mac passes it by a wide margin.
/// - What's timed is the work alone: a fixed pause (`settle`'s, a poll
///   round's) or a first run's warm-up inside the timed region is fixed
///   there, not budgeted. A step whose wall clock waits on another thread
///   measures its own awake time and hands that to [`check`](Self::check).
/// - A step cheap to repeat, and the same work each time, goes through
///   [`fastest`](Self::fastest): one scheduling hiccup then costs nothing.
///
/// The figure is read against the runner, not taken from it: a run on a
/// machine `f` times slower than the baseline has every figure `f` times
/// larger, so [`check`](Self::check) divides by the runner-speed factor
/// before comparing, and prints both. The factor is the machine's, never
/// the code's — the calibration workload is the same whatever the code
/// under test does — so it widens a budget for a slow runner and cannot
/// absorb a slowdown in Burrow. `runner_factor` below says how it's
/// measured, `BASELINE_MS` what it's measured against, and `MAX_FACTOR`
/// how far it may go.
///
/// ```ignore
/// let mut budget = Budget::default();
/// let rows = budget.fastest("reading()", 60.0, || store.reading());
/// let saved = budget.time("save a post", 20.0, || store.save(&post));
/// budget.check("median keystroke", median, 4.0);
/// budget.done();
/// ```
#[must_use = "call done() to fail on an overrun"]
pub struct Budget {
    over: Vec<String>,
}

impl Default for Budget {
    fn default() -> Self {
        // The runner's speed, measured and printed before the report times
        // anything, so no calibration run falls inside a timed region.
        runner_factor();
        Self { over: Vec::new() }
    }
}

impl Budget {
    /// `ms`, a release build's budget on CI's macOS runner (see above),
    /// scaled once: a debug build gets 15x, Windows 4x on top (its runners
    /// are several times slower at anything that touches the disk). The
    /// runner's own speed is taken off the figure, not added here, so this
    /// is never tighter than `ms`.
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
    /// `ms`: one descheduled run then costs nothing. Only for a step that
    /// is cheap to repeat and the same work each time — a query, a pure
    /// function, a render, a merge that changes nothing. A step that leaves
    /// something behind (a first write, a cache it fills) goes through
    /// [`time`](Self::time). The last run's output is handed back.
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
    /// the figure, and the others are printed beside it.
    fn fastest_of(&mut self, what: &str, took: &[Duration], ms: f64) {
        let Some(&best) = took.iter().min() else {
            return;
        };
        let runs: Vec<String> = took
            .iter()
            .map(|d| format!("{:.2}", d.as_secs_f64() * 1e3))
            .collect();
        self.note(what, best, ms, &format!("  fastest of {}", runs.join(" ")));
    }

    /// Note `took` (measured by the test: a median, an awake time, say) if
    /// it's over `ms`, and print it.
    pub fn check(&mut self, what: &str, took: Duration, ms: f64) {
        self.note(what, took, ms, "");
    }

    /// Print `took` under `what` (with `tail`, any detail the caller has),
    /// and note it if it's over `ms` once the runner's speed is off it.
    fn note(&mut self, what: &str, took: Duration, ms: f64, tail: &str) {
        let limit = Self::limit(ms);
        let factor = runner_factor();
        let at = at_baseline(took, factor);
        let took_ms = took.as_secs_f64() * 1e3;
        if factor > 1.0 {
            eprintln!(
                "{what:<44} {took_ms:>9.2} ms  {:>8.2} at the baseline{tail}",
                at.as_secs_f64() * 1e3
            );
        } else {
            eprintln!("{what:<44} {took_ms:>9.2} ms{tail}");
        }
        if at >= limit {
            self.over.push(if factor > 1.0 {
                format!(
                    "{what}: {took:?}, {at:?} at the baseline (budget {limit:?}, \
                     runner factor {factor:.2})"
                )
            } else {
                format!("{what}: {took:?} (budget {limit:?})")
            });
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

// ------------------------------------------------------ the runner's speed

/// Rounds of [`mix`] one calibration run does, chosen so a run is about a
/// millisecond on a current Mac: long enough that the clock's resolution
/// and a single cache miss don't show in it, short enough that all
/// [`CALIBRATION_REPS`] of them cost less than one step of any report.
const CALIBRATION_ROUNDS: usize = 262_144;

/// Calibration runs taken, the fastest kept: a run the scheduler
/// interrupted would otherwise widen every budget in the process.
const CALIBRATION_REPS: usize = 5;

/// How long [`CALIBRATION_ROUNDS`] of [`mix`] take on the machine the
/// budgets are written for, in milliseconds.
///
/// Set it to the *lowest* figure CI's timing job has printed (it prints
/// this run's, every run): a runner at that speed then reads every budget
/// as written, and a slower one gets the budget widened by just how much
/// slower it is. Raising it tightens every budget, lowering it widens every
/// budget, so it is only ever moved to a figure the job printed — never to
/// one measured on a loaded machine, where the figure is the load.
///
/// 2.5 is the top of what the rounds can plausibly cost on a runner of
/// CI's generation, not a figure measured there. A baseline nobody has
/// measured has to err towards doing nothing: too high and the factor
/// stays 1 and the budgets are read exactly as they were before it
/// existed, which is safe; too low and every budget quietly widens, which
/// is not. The first timing run after this lands prints the real figure.
const BASELINE_MS: f64 = 2.5;

/// The most [`runner_factor`] may widen a budget. CI's macOS runners have
/// been seen 2.7x apart (5.8 s to 15.8 s for the store report's seeding
/// step, over 29 runs), so 4 covers the spread with room; past it the
/// calibration run is what went wrong, and a budget that wide would report
/// nothing.
const MAX_FACTOR: f64 = 4.0;

/// The runner-speed factor one calibration figure gives: how many times
/// slower this machine is than [`BASELINE_MS`], never under 1 (a fast
/// runner keeps the budget as written) and never over [`MAX_FACTOR`].
fn factor_from(calibration: Duration) -> f64 {
    (calibration.as_secs_f64() * 1e3 / BASELINE_MS).clamp(1.0, MAX_FACTOR)
}

/// `took` as it would have been on a runner at the baseline's speed.
fn at_baseline(took: Duration, factor: f64) -> Duration {
    took.div_f64(factor)
}

/// How many times slower this machine is than the one the budgets are
/// written for, measured once per process and printed.
///
/// A debug build keeps 1: [`Budget::limit`]'s 15x already covers everything
/// an unoptimised build is slower at, and the calibration workload is
/// unoptimised too, so measuring it would count the slowdown twice.
fn runner_factor() -> f64 {
    static FACTOR: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *FACTOR.get_or_init(|| {
        if cfg!(debug_assertions) {
            return 1.0;
        }
        let mut best = Duration::MAX;
        for _ in 0..CALIBRATION_REPS {
            let t = Instant::now();
            std::hint::black_box(mix(CALIBRATION_ROUNDS));
            best = best.min(t.elapsed());
        }
        let factor = factor_from(best);
        eprintln!(
            "runner calibration {:.3} ms (baseline {BASELINE_MS:.2}), factor {factor:.2}{}",
            best.as_secs_f64() * 1e3,
            if factor >= MAX_FACTOR {
                " (capped)"
            } else {
                ""
            }
        );
        factor
    })
}

/// The calibration workload: `rounds` of mixing over a 64 KiB buffer, each
/// round's place in it taken from the last round's value, so the loads are
/// a dependent chain the processor can't run ahead of. It does the same
/// work on every machine, allocates nothing, makes no call to the system
/// and never sleeps — so what varies is the machine.
fn mix(rounds: usize) -> u64 {
    /// 64 KiB: a cache's worth on every machine Burrow builds for, so the
    /// figure is the processor's speed and not the memory bus's.
    const WORDS: usize = 8 * 1024;
    let mut buf = [0u64; WORDS];
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    for (i, word) in buf.iter_mut().enumerate() {
        seed = splitmix(seed);
        *word = seed ^ (i as u64);
    }
    let mut h = 0xCBF2_9CE4_8422_2325_u64;
    let mut at = 0usize;
    for _ in 0..rounds {
        h = splitmix(h ^ buf[at]);
        at = (h >> 13) as usize % WORDS;
        buf[at] = buf[at].wrapping_add(h);
    }
    std::hint::black_box(h)
}

/// One round of the splitmix64 mixer: a few shifts and two multiplies, the
/// same everywhere, with no branch to predict.
const fn splitmix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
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
