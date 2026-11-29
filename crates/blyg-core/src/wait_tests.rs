//! The arithmetic a timing budget is read with: the runner-speed factor,
//! and taking the fastest of a step's runs.
//!
//! Every figure here is a `Duration` written down, never one measured: a
//! test that measures time is the thing this module exists to stop (see
//! `blyg-core/tests/it/timing_scan.rs`). So these tests say what the
//! arithmetic does, and the calibration's own figure is only ever checked
//! for being the same work twice.

use std::time::Duration;

use super::*;

/// The factor on a runner `x` times slower than the baseline, to nine
/// places (a figure in nanoseconds and back is not exact in binary, and
/// nine places is far finer than any budget reads).
fn factor_at(x: f64) -> f64 {
    let calibration = Duration::from_secs_f64(BASELINE_MS * x / 1e3);
    (factor_from(calibration) * 1e9).round() / 1e9
}

#[test]
fn a_runner_at_the_baselines_speed_or_faster_reads_a_budget_as_written() {
    assert_eq!(factor_at(1.0), 1.0);
    assert_eq!(
        factor_at(0.5),
        1.0,
        "a fast runner never gets a tighter budget than the figure written"
    );
    assert_eq!(factor_at(0.01), 1.0);
}

#[test]
fn a_slow_runner_widens_a_budget_by_how_much_slower_it_is_up_to_the_cap() {
    assert_eq!(factor_at(2.0), 2.0);
    assert_eq!(factor_at(2.7), 2.7);
    const {
        assert!(
            MAX_FACTOR >= 2.7,
            "CI's macOS runners have been 2.7x apart; the cap has to cover that"
        );
    }
    // Past the cap, the calibration run is what went wrong, not the runner.
    assert_eq!(factor_at(10.0), MAX_FACTOR);
}

#[test]
fn a_figure_read_at_the_baselines_speed_is_the_runners_divided_by_the_factor() {
    // Halves and quarters, so the division is exact in binary.
    let took = Duration::from_millis(300);
    assert_eq!(at_baseline(took, 2.0), Duration::from_millis(150));
    assert_eq!(at_baseline(took, 4.0), Duration::from_millis(75));
    assert_eq!(
        at_baseline(took, 1.0),
        took,
        "at the baseline, the figure stands"
    );
}

#[test]
fn a_budget_is_never_read_tighter_than_the_figure_written_for_it() {
    // Every factor `limit` applies multiplies; none divides.
    assert!(Budget::limit(10.0) >= Duration::from_millis(10));
    assert!(Budget::limit(0.5) >= Duration::from_micros(500));
}

#[test]
fn the_calibration_workload_does_the_same_work_every_time() {
    assert_eq!(mix(1_000), mix(1_000), "the same rounds, the same answer");
    assert_ne!(mix(1_000), mix(2_000), "every round counts; none is elided");
    assert_ne!(mix(1_000), 0);
}

#[test]
fn a_step_run_more_than_once_is_read_against_its_fastest_run() {
    // Against the scaled limit, so this holds in a debug build too.
    let ms = 10.0;
    let limit = Budget::limit(ms);
    let (slow, quick) = (limit * 4, limit / 2);
    let mut budget = Budget::default();
    budget.fastest_of("one lucky run", &[slow, quick, slow], ms);
    assert!(budget.over.is_empty(), "{:?}", budget.over);
    let least = limit * 2;
    budget.fastest_of("every run over", &[slow, limit * 3, least], ms);
    assert_eq!(budget.over.len(), 1, "{:?}", budget.over);
    let over = budget.over[0].clone();
    assert!(over.contains("every run over"), "{over}");
    assert!(
        over.contains(&format!("{least:?}")),
        "the fastest run is the figure: {over}"
    );
    budget.over.clear();
    budget.done();
}

#[test]
fn a_repeated_step_runs_its_rounds_and_hands_back_the_last_run() {
    let mut budget = Budget::default();
    let mut runs: usize = 0;
    let out = budget.fastest("counted", 1e6, || {
        runs += 1;
        runs
    });
    assert_eq!(runs, FASTEST_REPS);
    assert_eq!(out, FASTEST_REPS, "the last run's output");
    const {
        assert!(FASTEST_REPS > 1, "one run is not a fastest-of");
    }
    budget.done();
}
