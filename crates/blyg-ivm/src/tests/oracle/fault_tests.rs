//! Calibration: the oracle, run against operators that are wrong on
//! purpose.
//!
//! A property test that passes tells you nothing until you know it can
//! fail. For every [`Fault`] but [`Fault::None`] there is a control here,
//! and [`control`] is an **exhaustive match**, so a new fault without one
//! fails to compile rather than passing quietly.
//!
//! Each control says two things, and the second is the interesting one:
//!
//! 1. the law it is named for catches the fault (run with
//!    [`Laws::only`], so nothing else can be doing the catching);
//! 2. whether any *other* law catches it too
//!    ([`Laws::without`] the named one). A law that catches everything has
//!    told you nothing about what it is for, and (d) and (f) exist only
//!    because something slips past the rest: `LeakState` is output-correct
//!    for ever, and `DirtyTooNarrow` holds every row correctly and only
//!    lies about which of them to redraw. Those two are asserted to be
//!    caught by **nothing but** their own law. The rest record what caught
//!    them, since a fault being caught twice over is no complaint.
//!
//! # Measured
//!
//! Over 40 histories from the law's own generator at a fixed seed and the
//! two directed ones (`fault_report`, an ignored test, prints it):
//!
//! | fault | named | caught by |
//! |---|---|---|
//! | `DropOutput` | (a) | (a) (b) |
//! | `ShiftValue` | (a) | (a) (b) |
//! | `NoOpUpdates` | (e) | **(e)** |
//! | `DuplicateKeys` | (e) | **(e)** |
//! | `LeakState` | (d) | **(d)** |
//! | `ReversedOrder` | (b) | (b) |
//! | `StaleHeldValue` | (b) | (b) |
//! | `BoundedBuffer` | (b) | (b) (d) |
//! | `RetractByKeyIgnoringValue` | refusal | refusal |
//! | `RecomputeSortKeyAtRemoval` | (b) | (a) (b) |
//! | `DirtyTooNarrow` | (f) | **(f)** |
//! | `CountSignum` | (a) | (a) (b) (d) refusal |
//!
//! `LeakState` is caught by (d) and nothing else, and `DirtyTooNarrow` by
//! (f) and nothing else, which is the result those two laws exist for.
//!
//! `NoOpUpdates` and `DuplicateKeys` are caught by (e) alone, and that is
//! worth reading twice: canonical form hides both from (a) and (b), so an
//! operator emitting either is *provably correct* under the law the
//! crate's module docs lead with. (e) is the only reason a consumer's
//! repaints and its map-application order are accounted for at all.

use std::collections::BTreeSet;

use super::bent::{BentCount, BentMap, BentOrdered, FAULTS, Fault};
use super::{Broken, History, Law, Laws, domain, model};

/// Which bent operator carries a fault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Home {
    /// The value rewrite.
    Map,
    /// The count per group.
    Count,
    /// The ordered index.
    Order,
}

/// What a fault's control asserts.
#[derive(Clone, Copy, Debug)]
enum Control {
    /// Not bent at all: every law holds, on all three operators. The
    /// self-test that says every other control is failing for the reason
    /// it is named for and not because the operator was written badly.
    Clean,
    /// Bent in one place. `law` must fire; `alone` says the fault must be
    /// caught by that letter and no other.
    Caught { home: Home, law: Law, alone: bool },
}

/// Where each fault lives and which law must catch it.
///
/// The `match` is the mechanism: a variant added to [`Fault`] without a
/// line here fails to compile.
fn control(fault: Fault) -> Control {
    let caught = |home, law| Control::Caught {
        home,
        law,
        alone: false,
    };
    let only = |home, law| Control::Caught {
        home,
        law,
        alone: true,
    };
    match fault {
        Fault::None => Control::Clean,
        // Emits nothing at all: the difference between two recomputes is
        // not empty, so (a) goes first.
        Fault::DropOutput => caught(Home::Map, Law::A),
        // Right changes, wrong values.
        Fault::ShiftValue => caught(Home::Map, Law::A),
        // The bug this crate's `MapValue` had: a rewrite that flattens an
        // update, emitted. Canonical form hides it from (a) and (b).
        Fault::NoOpUpdates => only(Home::Map, Law::E),
        // Two deltas on one key. Canonical form hides it too.
        Fault::DuplicateKeys => only(Home::Map, Law::E),
        // Output-correct for ever, and its state grows by an entry per
        // group that ever held a row. Nothing but (d) can see it, which is
        // why (d) exists.
        Fault::LeakState => only(Home::Count, Law::D),
        // The order itself is wrong, and every length and rank it reports
        // is right, so it is the materialised view that catches it.
        Fault::ReversedOrder => caught(Home::Order, Law::B),
        // A row edited out of sight keeps its old value.
        Fault::StaleHeldValue => caught(Home::Order, Law::B),
        // Holds a bounded number of rows and forgets the rest. Reaches no
        // law on a random history; `domain::directed_top_deleted` is what
        // catches it.
        Fault::BoundedBuffer => caught(Home::Order, Law::B),
        // Takes a retraction on trust: it never raises the staleness it
        // should, so the refusal precondition is what fires.
        Fault::RetractByKeyIgnoringValue => caught(Home::Order, Law::Refusal),
        // Recomputes a departing row's place instead of reading the one it
        // filed it under, and leaves a rank with no row behind it.
        Fault::RecomputeSortKeyAtRemoval => caught(Home::Order, Law::B),
        // Holds every row correctly and lies about which to redraw. Only
        // (f) looks at that, which is why (f) exists.
        Fault::DirtyTooNarrow => only(Home::Order, Law::F),
        // One per delta instead of the change the batch makes: an update
        // read as an arrival, the classic weighted-stream bug.
        Fault::CountSignum => caught(Home::Count, Law::A),
    }
}

/// The histories every control is run against: forty from the law's own
/// generator at a fixed seed, and the two directed ones.
fn histories() -> Vec<History> {
    let mut out: Vec<History> = domain::draw(&domain::script(16), 40, 3)
        .iter()
        .map(domain::build)
        .collect();
    out.push(domain::directed_top_deleted(20));
    out.push(domain::directed_straddling_changes(7));
    out
}

/// One bent operator under `laws`, over one history.
fn run(home: Home, fault: Fault, h: &History, laws: Laws) -> Result<(), Box<Broken>> {
    match home {
        Home::Map => {
            super::laws_of_stage::<BentMap, _>(h, laws, || BentMap::new(fault), &model::Mapped)
        }
        Home::Count => {
            super::laws_of_stage::<BentCount, _>(h, laws, || BentCount::new(fault), &model::Counts)
        }
        Home::Order => super::laws_of_order::<BentOrdered, _>(
            h,
            laws,
            || BentOrdered::new(fault),
            &model::Order,
        ),
    }
}

/// Every law that catches `fault` when it is the only law being checked.
///
/// It is the law that *fired* that counts, not merely that the run failed:
/// [`Laws::only`] cannot switch the refusal precondition off (a step that
/// refuses a legal batch leaves no output for any other law to read), so a
/// fault the refusal catches would otherwise read as caught by all six.
fn caught_by(home: Home, fault: Fault, histories: &[History]) -> BTreeSet<Law> {
    Law::all()
        .into_iter()
        .filter(|law| {
            histories.iter().any(|h| {
                run(home, fault, h, Laws::only(*law))
                    .err()
                    .is_some_and(|broken| broken.law == *law)
            })
        })
        .collect()
}

/// The self-test: the same code with the knob off passes every law, on all
/// three operators and on every history. Without this a control could be
/// failing because the bent operator is badly written rather than because
/// it is bent.
#[test]
fn an_operator_that_is_not_bent_passes_every_law() {
    for h in &histories() {
        for home in [Home::Map, Home::Count, Home::Order] {
            if let Err(broken) = run(home, Fault::None, h, Laws::ALL) {
                panic!("{home:?} with no fault broke {broken}");
            }
        }
    }
}

/// Each fault is caught, by the letter it is named for.
#[test]
fn every_fault_is_caught_by_the_law_it_is_for() {
    let histories = histories();
    assert_eq!(
        Fault::all().len(),
        FAULTS,
        "a fault is missing from Fault::next's chain, so it has no control"
    );
    for fault in Fault::all() {
        let Control::Caught { home, law, alone } = control(fault) else {
            continue;
        };
        let caught = caught_by(home, fault, &histories);
        assert!(
            caught.contains(&law),
            "{fault:?} on the {home:?} operator was not caught by {law}; \
             the laws that did catch it: {caught:?}"
        );
        if alone {
            assert_eq!(
                caught,
                BTreeSet::from([law]),
                "{fault:?} is the reason {law} exists, and it was caught by \
                 {caught:?} — a law is less specific than the module docs claim"
            );
        }
    }
}

/// (d), the other way round: the leak is invisible to every law but its
/// own. `Laws::only` says (d) catches it; this says the other five, run
/// together over the same histories, do not.
#[test]
fn a_leaked_row_slips_past_every_law_but_the_state_size() {
    let histories = histories();
    for h in &histories {
        run(Home::Count, Fault::LeakState, h, Laws::ALL.without(Law::D))
            .unwrap_or_else(|broken| panic!("a leak was caught by {broken}"));
    }
    assert!(
        histories
            .iter()
            .any(|h| run(Home::Count, Fault::LeakState, h, Laws::only(Law::D)).is_err()),
        "(d) must catch the leak"
    );
}

/// (f), the other way round: a dirty range with a changed rank left out is
/// invisible to every law but its own. The index holds every row
/// correctly; the only thing wrong is which of them it asks a list to
/// redraw, and nothing else looks at that.
#[test]
fn a_narrow_dirty_range_slips_past_every_law_but_its_own() {
    let histories = histories();
    for h in &histories {
        run(
            Home::Order,
            Fault::DirtyTooNarrow,
            h,
            Laws::ALL.without(Law::F),
        )
        .unwrap_or_else(|broken| panic!("a narrow dirty range was caught by {broken}"));
    }
    assert!(
        histories
            .iter()
            .any(|h| run(Home::Order, Fault::DirtyTooNarrow, h, Laws::only(Law::F)).is_err()),
        "(f) must catch a changed rank left out of dirty()"
    );
}

/// Every fault against every law, printed rather than asserted:
/// `cargo test -p blyg-ivm fault_report -- --ignored --nocapture`.
///
/// A fault caught by more letters than its own is not a complaint unless
/// its own law exists *because* nothing else catches it, which is what
/// `alone` asserts above. This is the table that shows which is which.
#[test]
#[ignore = "a report, not a check (see the module docs)"]
fn fault_report() {
    let histories = histories();
    for fault in Fault::all() {
        let Control::Caught { home, law, alone } = control(fault) else {
            continue;
        };
        let caught = caught_by(home, fault, &histories);
        let names: Vec<String> = caught.iter().map(|law| law.to_string()).collect();
        println!(
            "{fault:?} on {home:?}: named {law}{}, caught by {}",
            if alone { " (alone)" } else { "" },
            names.join(" ")
        );
    }
}

/// `ops.rs` point 3, as a fault: an index that reports no dirty rank at
/// all.
///
/// The rows it holds are right, the lengths it reports are right, and a
/// list told to redraw nothing leaves every edited row on screen as it
/// was. Only (f) looks at that — the same result as `DirtyTooNarrow`, by
/// the loudest possible version of the same bug, which is worth asserting
/// separately because an index that *worked its answer out by diffing the
/// order* would report exactly this for a value change that leaves the
/// sort key alone.
#[test]
fn an_index_that_reports_no_dirty_rank_is_caught_by_f_alone() {
    let histories = histories();
    for h in &histories {
        run(Home::Order, Fault::DropOutput, h, Laws::ALL.without(Law::F))
            .unwrap_or_else(|broken| panic!("an empty dirty range was caught by {broken}"));
    }
    assert_eq!(
        caught_by(Home::Order, Fault::DropOutput, &histories),
        BTreeSet::from([Law::F]),
    );
}

/// A bounded buffer passes every random history and fails a directed one.
///
/// That is the whole reason directed histories exist: the bug is invisible
/// until the collection is larger than the worlds a few random arrivals
/// and departures settle at, and no number of cases will get there.
#[test]
fn a_bounded_buffer_passes_random_histories_and_fails_a_directed_one() {
    for script in domain::draw(&domain::script(16), 200, 11) {
        let h = domain::build(&script);
        run(Home::Order, Fault::BoundedBuffer, &h, Laws::ALL)
            .expect("a random history never outgrows the buffer");
    }
    let directed = domain::directed_top_deleted(20);
    let broken = run(Home::Order, Fault::BoundedBuffer, &directed, Laws::ALL)
        .expect_err("twenty rows outgrow the buffer");
    assert!(
        matches!(broken.law, Law::B | Law::D),
        "a forgotten row is a missing row or a missing count, not {broken}"
    );
}
