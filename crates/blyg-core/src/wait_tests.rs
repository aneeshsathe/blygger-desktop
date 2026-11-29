//! How a timing budget is read: the scaling `limit` applies, and taking
//! the fastest of a step's runs.
//!
//! Every figure here is a `Duration` written down, never one measured: a
//! test that measures time is the thing this module exists to stop (see
//! `blyg-core/tests/it/timing_scan.rs`). So these tests say what the
//! arithmetic does, and hand `fastest_of` the runs rather than timing any.

use std::time::Duration;

use super::*;

/// Runs in milliseconds, as a report prints them.
fn runs(ms: &[f64]) -> Vec<Duration> {
    ms.iter()
        .map(|m| Duration::from_secs_f64(m / 1e3))
        .collect()
}

/// Every figure here is one CI's first serialised timing job printed, so
/// the line between a step whose runs are samples of one quantity and a
/// step that is still warming is drawn where the real data put it.
#[test]
fn runs_that_fall_are_told_from_runs_that_sit_together() {
    // One quantity: the order of these made no difference.
    assert!(
        !falling(&runs(&[227.57, 225.66, 202.41])),
        "an unchanged merge of 2k"
    );
    assert!(
        !falling(&runs(&[15.06, 16.79, 13.94])),
        "reading() after the pull"
    );
    // Still warming, so the fastest is the cheapest path and not a figure.
    assert!(falling(&runs(&[53.96, 44.24, 18.92])), "reading() warm");
    assert!(
        falling(&runs(&[21.42, 20.71, 13.09])),
        "reading() after a mark"
    );
    assert!(falling(&runs(&[1.08, 0.50, 0.24])), "cached_changelogs");
    assert!(
        falling(&runs(&[0.76, 0.60, 0.51])),
        "a map among 4,000 posts"
    );
    assert!(!falling(&[]), "no runs, nothing to say");
}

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
