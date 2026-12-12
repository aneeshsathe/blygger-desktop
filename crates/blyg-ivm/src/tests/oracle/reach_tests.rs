//! Testing the test, the second way: every census state has a history
//! built to reach it, and does reach it.
//!
//! See [`reach`](super::reach) for why measured reach (the census's
//! floors) is not enough on its own.

use super::domain;
use super::reach::{self, REACHES, Reach};

/// Every census state and every refusal is entered by the history built
/// for it, as the census reads that history.
#[test]
fn every_census_state_has_a_constructed_reach() {
    let missed: Vec<String> = Reach::all()
        .into_iter()
        .filter_map(|r| reach::reaches(r, &r.history()).err())
        .collect();
    assert!(
        missed.is_empty(),
        "{} of {REACHES} constructed reaches miss their state:\n{}",
        missed.len(),
        missed.join("\n")
    );
}

/// The check above, shown failing. A history that never changes anything
/// misses every state but the empty batch, and a history that changes
/// something at every step misses the empty batch. Without this the test
/// above passes just as well with a check that reads nothing.
#[test]
fn a_reach_that_misses_its_state_fails() {
    let nothing = reach::nothing();
    for r in Reach::all() {
        if r == Reach::EmptyBatch {
            assert!(reach::reaches(r, &nothing).is_ok(), "{r:?}");
            continue;
        }
        assert!(
            reach::reaches(r, &nothing).is_err(),
            "{r:?} is reached by a history in which nothing happens"
        );
    }
    assert!(
        reach::reaches(Reach::EmptyBatch, &domain::directed_straddling_changes(7)).is_err(),
        "a history whose every batch changes something reaches no empty batch"
    );
}

/// Each refusal reach asks for the refusal it is named for, and every
/// [`Illegal`](crate::Illegal) variant has one: the reverse map is
/// exhaustive, so a new variant cannot compile without a reach, and this
/// says the two maps agree.
#[test]
fn every_refusal_has_the_reach_named_for_it() {
    let refusals: Vec<Reach> = Reach::all()
        .into_iter()
        .filter(|r| r.illegal().is_some())
        .collect();
    assert_eq!(refusals.len(), 5, "one per variant of Illegal");
    for r in refusals {
        let illegal = r.illegal().expect("filtered above");
        assert_eq!(Reach::of_illegal(&illegal), r);
    }
}
