//! How a timing budget is read: the scaling `limit` applies, and taking
//! the fastest of a step's runs.
//!
//! Every figure here is a `Duration` written down, never one measured: a
//! test that measures time is the thing this module exists to stop (see
//! `blyg-core/tests/it/timing_scan.rs`). So these tests say what the
//! arithmetic does, and hand `fastest_of` the runs rather than timing any.

use std::time::Duration;

use super::*;

#[test]
fn a_budget_is_never_read_tighter_than_the_figure_written_for_it() {
    // Every factor `limit` applies multiplies; none divides.
    assert!(Budget::limit(10.0) >= Duration::from_millis(10));
    assert!(Budget::limit(0.5) >= Duration::from_micros(500));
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
