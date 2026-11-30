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
//! | `JoinMissesOneSide` | (a) | (a) (b) |
//! | `JoinForgetsRetraction` | (a) | (a) (b) (c) |
//! | `ArgMaxOnlyWhenWinnerChanges` | (a) | (a) (b) (c) |
//! | `UnionCollidesKeys` | (e) | (a) (b) (e) |
//! | `ReparamEmitsState` | (g) | (b) (g) |
//! | `KeepResorts` | (b) | (a) (b) (d) |
//! | `KeepNewAtBottom` | (b) | (a) (b) |
//! | `KeepDropsDuplicate` | (a) | (a) (b) (d) |
//! | `KeepLeaksRows` | (d) | **(d)** |
//! | `PaceDoesNotSink` | (b) | (a) (b) |
//!
//! `LeakState` is caught by (d) and nothing else, and `DirtyTooNarrow` by
//! (f) and nothing else, which is the result those two laws exist for.
//!
//! The last five are the history operators', and three things in that
//! half of the table are worth saying out loud.
//!
//! **`KeepLeaksRows` is caught by (d) alone**, which is the strongest
//! single result here. It is an operator whose every published answer is
//! correct for ever and which holds one extra row for every row that ever
//! left the collection — the leak a history operator is *most* exposed
//! to, because its answer legitimately depends on rows it is no longer
//! drawing, so "it still needs that row" is always an available excuse.
//! (d) is what makes the excuse checkable: the model says how many rows
//! the operator is entitled to, and the end of every history is an empty
//! collection, where the entitlement is zero.
//!
//! **`KeepResorts` is caught by three laws and by no letter in
//! particular**, and that is not (b) being vague. An operator that
//! re-answers the snapshot question gets the ranks wrong (b), gets the
//! rank→row map and its length wrong (a), and holds no rows at all (d).
//! What is load-bearing is not which letter catches it but *which model*:
//! against [`replay::KeptSnapshot`] it passes every law there is, and
//! `a_resorting_keep_order_is_right_about_the_wrong_question` is that
//! result. The replay law is the only thing in the crate that sees it.
//!
//! **`PaceDoesNotSink` is caught by (a) and (b)**, and nothing about the
//! refusal precondition — because a tick that sinks nothing still ticks
//! the clock, so the operator is not idle, it is wrong. Neither history
//! operator claims `Refusal::Nothing` (see
//! `super::mod`'s docs); the laws that remain are enough.
//!
//! `NoOpUpdates` and `DuplicateKeys` are caught by (e) alone, and that is
//! worth reading twice: canonical form hides both from (a) and (b), so an
//! operator emitting either is *provably correct* under the law the
//! crate's module docs lead with. (e) is the only reason a consumer's
//! repaints and its map-application order are accounted for at all.
//!
//! # What the relational wave's faults say about the laws
//!
//! Three readings, and two of them were not expected.
//!
//! **(c) catches two output-only faults.** `JoinForgetsRetraction` and
//! `ArgMaxOnlyWhenWinnerChanges` are caught by (c) as well as (a) and (b),
//! which looks at first like (c) losing its specificity. It is not: both
//! faults make the output a function of *how the batch was split*. A
//! retraction dropped from a batch of three is a different loss than the
//! same retraction dropped from three batches of one, and an argmax that
//! republishes a group only when the batch named its winner publishes
//! different things depending on which deltas arrived together. That is
//! precisely what (c) is a law about, so (c) catching them is (c) working.
//! The other way round is the thing to watch for, and it did not happen:
//! nothing here is caught by (c) and not by (a).
//!
//! **A join whose state stays right is caught by the output alone.**
//! `JoinMissesOneSide` lands both sides' changes correctly and only fails
//! to look for matches on one of them. (c) and (d) see nothing — there is
//! nothing wrong with what it holds — so the difference it emits is the
//! whole of the evidence, which
//! `a_join_that_misses_one_side_is_caught_by_the_difference_it_emits`
//! asserts rather than leaves to the table.
//!
//! **(g) is not reducible to (b).** `ReparamEmitsState` is caught by (b)
//! over the generated schedules, which would suggest (g) is redundant.
//! It is not: (b) only catches it because a row leaving the view is never
//! retracted. Restrict the schedule to parameter changes that *widen* the
//! predicate and (b) goes quiet while (g) still fires — see
//! `a_widening_reparameterise_slips_past_every_law_but_g`. A real
//! `Smart::Today` crossing midnight widens for most of the rows it moves.

use std::collections::BTreeSet;

use super::bent::{
    BentArgMax, BentCount, BentJoin, BentMap, BentOrdered, BentParamFilter, BentUnion, FAULTS,
    Fault,
};
use super::history_bent::{BentKeep, BentPace};
use super::param::{self, ParamHistory};
use super::{Broken, History, Law, Laws, domain, model, replay};

/// Which bent operator carries a fault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Home {
    /// The value rewrite.
    Map,
    /// The count per group.
    Count,
    /// The ordered index.
    Order,
    /// The inner join of two collections.
    Join,
    /// The union of two collections.
    Union,
    /// The winner of each group.
    Winner,
    /// The filter whose predicate can change.
    Param,
    /// `keep_order`, under the **replay** law.
    Keep,
    /// The pace-layered order, under the replay law.
    Pace,
}

impl Home {
    /// The laws to run against this operator.
    ///
    /// Law (c) — a batch split into sub-batches ends where the atomic one
    /// did — is a claim about a *world* function, and `crate::history`'s
    /// module docs say why `keep_order` cannot make it: the step boundary
    /// is part of its input, so a split refresh is a different history.
    /// `history_law_tests` holds the counterexample and the law that
    /// replaces it; here (c) is simply not asked of it, so that a control
    /// named for another letter is not failing on this one.
    fn laws(self, laws: Laws) -> Laws {
        match self {
            Self::Keep => laws.without(Law::C),
            _ => laws,
        }
    }

    /// The next operator the self-test covers, or `None` at the end.
    ///
    /// The match is exhaustive, so an operator added to [`Home`] without a
    /// place in this chain fails to compile. That is not decoration: both
    /// waves extended the self-test by editing a literal list of their own,
    /// and merging them left seven operators on one side, five on the
    /// other and nine in the enum — a list that can disagree with the enum
    /// silently, which is exactly the shape `Fault::next` exists to rule
    /// out for the faults. `HOMES` is the ratchet for the other half: a
    /// variant nothing points *at* would satisfy the match and never be
    /// reached.
    fn next(self) -> Option<Self> {
        match self {
            Self::Map => Some(Self::Count),
            Self::Count => Some(Self::Order),
            Self::Order => Some(Self::Join),
            Self::Join => Some(Self::Union),
            Self::Union => Some(Self::Winner),
            Self::Winner => Some(Self::Param),
            Self::Param => Some(Self::Keep),
            Self::Keep => Some(Self::Pace),
            Self::Pace => None,
        }
    }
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
        // A delta on the right side produces no pairs. Its state stays
        // right, so only the output can say so.
        Fault::JoinMissesOneSide => caught(Home::Join, Law::A),
        // A pair whose row has left is still published: the emitted batch
        // is a prefix of the right one, so (a) sees the missing
        // retraction first.
        Fault::JoinForgetsRetraction => caught(Home::Join, Law::A),
        // A row that was losing rises past the winner and the group is
        // never republished.
        Fault::ArgMaxOnlyWhenWinnerChanges => caught(Home::Winner, Law::A),
        // Both inputs publish under one side tag, so a key held by both
        // is one row and a consumer keeps whichever it applied last. That
        // is law (e)'s duplicate key exactly, and (e) is the law the
        // union's key design exists to satisfy.
        Fault::UnionCollidesKeys => caught(Home::Union, Law::E),
        // A parameter change answered with the new collection instead of
        // the difference. (g) is the law for it; see
        // `a_widening_reparameterise_slips_past_every_law_but_g` for the
        // case where nothing else can see it.
        Fault::ReparamEmitsState => caught(Home::Param, Law::G),
        // `keep_order` read as a world function: it holds nothing, so
        // every row is a newcomer and the answer is the incoming order.
        //
        // Measured, it is caught by (a), (b) *and* (d) — all three read
        // against the replay, which is the part that matters: (a) sees it
        // because a held duplicated identity has fewer ranks than rows, so
        // the lengths differ; (d) because the operator holds no rows at
        // all. It is **not** `only`, and the reason is not that (b) is
        // vague: it is that re-answering the wrong question gets
        // everything wrong at once.
        //
        // `a_resorting_keep_order_is_right_about_the_wrong_question` is
        // the other half of the result, and the one the wave turns on:
        // against a *snapshot* model this operator passes every law there
        // is, so what catches it is the replay, not any letter.
        Fault::KeepResorts => caught(Home::Keep, Law::B),
        // Newcomers after the held rows rather than on top.
        Fault::KeepNewAtBottom => caught(Home::Keep, Law::B),
        // A new identity gets one rank rather than one per row carrying
        // it, so a duplicate is dropped instead of the first of a key
        // winning. The list is a row short, so (a)'s lengths see it too.
        Fault::KeepDropsDuplicate => caught(Home::Keep, Law::A),
        // Output-correct for ever, holding one more row per row that ever
        // left. For a history operator the leak is in the state its
        // answer depends on, which is why (d) matters most here.
        Fault::KeepLeaksRows => only(Home::Keep, Law::D),
        // A tick that enters the newcomer and sinks nothing: every row
        // right, every length right, the order wrong.
        Fault::PaceDoesNotSink => caught(Home::Pace, Law::B),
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

/// The schedule the parameterised controls are run against: fixed, so
/// the table below means the same thing on every run.
fn schedule(h: &History, first: model::Keep) -> ParamHistory<model::Keep> {
    let plan = param::fixed_plan(h.batches.len());
    ParamHistory::new(
        h.clone(),
        &plan,
        &[
            first,
            model::Keep::LowSlot,
            model::Keep::Everything,
            model::Keep::Live,
        ],
    )
}

/// One bent operator under `laws`, over one history.
///
/// A history operator is run twice, under both readings of its answer:
/// the ranks ([`OrderedLike`](super::OrderedLike)), which is where (b),
/// (d) and (f) live, and the rank-keyed deltas
/// ([`Stage`](super::Stage)), which is the only reading law (e) says
/// anything about. The laws are masked per home (see [`Home::laws`]).
fn run(home: Home, fault: Fault, h: &History, laws: Laws) -> Result<(), Box<Broken>> {
    let laws = home.laws(laws);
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
        Home::Join => {
            super::laws_of_stage::<BentJoin, _>(h, laws, || BentJoin::new(fault), &model::Paired)
        }
        Home::Union => {
            super::laws_of_stage::<BentUnion, _>(h, laws, || BentUnion::new(fault), &model::Both)
        }
        Home::Winner => super::laws_of_stage::<BentArgMax, _>(
            h,
            laws,
            || BentArgMax::new(fault),
            &model::WinnersUnder(model::By::Body),
        ),
        Home::Param => param::laws_of_param::<BentParamFilter, _>(
            &schedule(h, model::Keep::Live),
            laws,
            |at| BentParamFilter::new(fault, at),
            model::KeptUnder,
            model::Keep::Live,
        ),
        Home::Keep => {
            super::laws_of_order::<BentKeep, _>(h, laws, || BentKeep::new(fault), &replay::Kept)?;
            super::laws_of_stage::<BentKeep, _>(h, laws, || BentKeep::new(fault), &replay::Kept)
        }
        Home::Pace => {
            super::laws_of_order::<BentPace, _>(h, laws, || BentPace::new(fault), &replay::Pace)?;
            super::laws_of_stage::<BentPace, _>(h, laws, || BentPace::new(fault), &replay::Pace)
        }
    }
}

/// Every law that catches `fault` when it is the only law being checked.
///
/// It is the law that *fired* that counts, not merely that the run failed:
/// [`Laws::only`] cannot switch the refusal precondition off (a step that
/// refuses a legal batch leaves no output for any other law to read), so a
/// fault the refusal catches would otherwise read as caught by every
/// letter there is — this walks [`Law::all`], so that is all seven.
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

/// Every home, so that the self-test and the reports cover all of them.
/// Every operator the controls cover, walked from the chain.
const HOMES: usize = 9;

fn homes() -> Vec<Home> {
    let mut out = vec![Home::Map];
    while let Some(next) = out[out.len() - 1].next() {
        out.push(next);
    }
    assert_eq!(
        out.len(),
        HOMES,
        "an operator was added to Home but nothing in next() points at it"
    );
    out
}

/// The self-test: the same code with the knob off passes every law, on
/// every operator in [`homes()`] and on every history. Without this a
/// control could be failing because the bent operator is badly written
/// rather than because it is bent.
#[test]
fn an_operator_that_is_not_bent_passes_every_law() {
    for h in &histories() {
        for home in homes() {
            if let Err(broken) = run(home, Fault::None, h, Laws::ALL) {
                panic!("{home:?} with no fault broke {broken}");
            }
        }
    }
}

/// The result the replay law exists for, stated both ways round.
///
/// `KeepResorts` is `keep_order` read as a world function: it holds
/// nothing, so no row was ever held before and the answer is the incoming
/// order. It is *right about that question*, and this test is the proof —
/// against [`replay::KeptSnapshot`], which asks that question, it passes
/// every law the harness has. Against [`replay::Kept`], which replays the
/// refreshes, (b) fails.
///
/// So the replay law is not a restatement of the other five: it is the
/// only thing in the crate that can tell an operator maintaining the
/// order on screen from one re-sorting it on every edit — which is the one
/// behaviour `keep_order` exists to prevent, because a re-sort moves the
/// row under the reader's cursor.
#[test]
fn a_resorting_keep_order_is_right_about_the_wrong_question() {
    let histories = histories();
    let laws = Laws::ALL.without(Law::C);
    for h in &histories {
        super::laws_of_order::<BentKeep, _>(
            h,
            laws,
            || BentKeep::new(Fault::KeepResorts),
            &replay::KeptSnapshot,
        )
        .unwrap_or_else(|broken| {
            panic!("the world-function reading failed its own question: {broken}")
        });
    }
    let broken = histories
        .iter()
        .find_map(|h| {
            super::laws_of_order::<BentKeep, _>(
                h,
                laws,
                || BentKeep::new(Fault::KeepResorts),
                &replay::Kept,
            )
            .err()
        })
        .expect("the replay law must catch a keep_order that re-sorts");
    assert!(
        matches!(broken.law, Law::A | Law::B | Law::D),
        "the replay must catch the re-sort through one of the three laws \
         that see it: {broken}"
    );

    // And which laws do catch it, named rather than left to the reader:
    // all three of (a), (b) and (d), every one of them against the
    // replay. Pinned, so that a law quietly stopping to see it is a
    // failure here and not a silence.
    assert_eq!(
        caught_by(Home::Keep, Fault::KeepResorts, &histories),
        BTreeSet::from([Law::A, Law::B, Law::D]),
        "the laws that see a re-sort, read against the replay"
    );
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
/// (d) for a history operator, the other way round: a leaked row is
/// invisible to every law but the state size.
///
/// It is the same shape as the count's `LeakState`, and it matters more
/// here. A history operator's answer is a function of what it holds, so
/// its state is not an implementation detail that happens to be bounded —
/// it is the thing the answer is *made of*, and an operator whose state
/// grows by a row per row that ever left is one whose cost per refresh
/// grows with the age of the session while every answer it gives stays
/// right.
#[test]
fn a_keep_order_that_never_frees_a_row_slips_past_every_law_but_the_state_size() {
    let histories = histories();
    let laws = Laws::ALL.without(Law::C).without(Law::D);
    for h in &histories {
        run(Home::Keep, Fault::KeepLeaksRows, h, laws)
            .unwrap_or_else(|broken| panic!("a leaked row was caught by {broken}"));
    }
    assert!(
        histories
            .iter()
            .any(|h| run(Home::Keep, Fault::KeepLeaksRows, h, Laws::only(Law::D)).is_err()),
        "(d) must catch the leak"
    );
}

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

/// (g), the other way round: a parameter change that answers with its new
/// collection instead of the difference is invisible to every law but its
/// own, **when the change only widens the view**.
///
/// This is the finding, and it is why (g) has to exist rather than being
/// folded into (a). Over the generated schedules the same fault is also
/// caught by (b), because a row that leaves the view is never retracted
/// and the accumulated collection keeps it. Narrow the schedule to
/// parameter changes that only *widen* the predicate and (b) goes quiet:
/// every row the consumer holds is a row it should hold, every row it
/// should hold is one it has been told about, and the only thing wrong is
/// that the batch named rows that did not change. Nothing but (g) is
/// looking at that.
#[test]
fn a_widening_reparameterise_slips_past_every_law_but_g() {
    // Every change asks for the widest predicate there is, so the first
    // one lets rows in and the rest change nothing: **no row ever leaves
    // the view**, which is what takes (b) out of the running.
    let widening = |h: &History| {
        let plan = param::fixed_plan(h.batches.len());
        ParamHistory::new(h.clone(), &plan, &[model::Keep::Everything])
    };
    let run_widening = |fault: Fault, h: &History, laws: Laws| {
        param::laws_of_param::<BentParamFilter, _>(
            &widening(h),
            laws,
            |at| BentParamFilter::new(fault, at),
            model::KeptUnder,
            model::Keep::Live,
        )
    };

    for h in &histories() {
        run_widening(Fault::None, h, Laws::ALL)
            .unwrap_or_else(|broken| panic!("a correct reparameterise broke {broken}"));
        run_widening(Fault::ReparamEmitsState, h, Laws::ALL.without(Law::G))
            .unwrap_or_else(|broken| panic!("a whole-state reparameterise was caught by {broken}"));
    }
    assert!(
        histories().iter().any(
            |h| run_widening(Fault::ReparamEmitsState, h, Laws::only(Law::G))
                .is_err_and(|broken| broken.law == Law::G)
        ),
        "(g) must catch a reparameterise that emits the new state"
    );
}

/// A join that misses matches on one side only is caught although its
/// **state stays right**, which is the reading worth having: nothing about
/// what it holds is wrong, so (c) and (d) are both silent and the
/// difference it emits is the only evidence.
#[test]
fn a_join_that_misses_one_side_is_caught_by_the_difference_it_emits() {
    let histories = histories();
    let caught = caught_by(Home::Join, Fault::JoinMissesOneSide, &histories);
    assert!(caught.contains(&Law::A), "(a) must catch it: {caught:?}");
    assert!(
        !caught.contains(&Law::C) && !caught.contains(&Law::D),
        "its state is right, so (c) and (d) have nothing to see: {caught:?}"
    );
}

// ---- the law list, derived from the one place it is declared -----------

/// The oracle's own source. `include_str!` rather than a path read at run
/// time, for `independence_tests`'s reason: a scan that reads a file by
/// path quietly passes when the file moves, and this one fails to compile
/// instead.
const ORACLE: &str = include_str!("mod.rs");

/// The variants of `enum Law`, read out of the declaration: the doc
/// comments between them are not variants.
fn declared_laws(source: &str) -> Vec<String> {
    let at = source
        .find("pub enum Law {")
        .expect("`enum Law` is declared in mod.rs");
    let body = &source[at..];
    let end = body.find("\n}").expect("the declaration closes");
    body[..end]
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .map(|line| line.trim_end_matches(',').to_string())
        .collect()
}

/// Every law is one the harness actually asks about.
///
/// **What the compiler already forces, and what it does not.** `Law::bit`
/// is an exhaustive `match`, so a law added to the enum cannot compile
/// until it is given a bit: the new variant has to be *acknowledged*.
/// What nothing forces is the new variant into [`Law::all`] — a literal
/// array whose length the compiler only checks against its own contents —
/// or into `Laws::ALL`, a literal `0xff` mask. A law missing from the
/// first has no control calibrated against it; a law missing from the
/// second is checked by no property run at all, and in both cases every
/// test stays green. That is `FAULTS`'s failure in another shape, so the
/// list is derived from the declaration rather than written a third time.
#[test]
fn every_law_is_one_the_harness_asks_on_its_own() {
    let declared = declared_laws(ORACLE);
    let asked: Vec<String> = Law::all().iter().map(|law| format!("{law:?}")).collect();
    assert_eq!(
        asked, declared,
        "`Law::all()` must list every variant of `enum Law`, in the order it declares them: \
         the fault tests walk it to ask each law on its own, so a law missing from it is a law \
         no control is calibrated against"
    );
    for law in Law::all() {
        assert!(
            Laws::ALL.has(law),
            "`Laws::ALL` does not check {law}, so no property run does either"
        );
    }
}

#[test]
fn the_law_scan_reads_the_declaration_and_not_its_doc_comments() {
    // Without this the test above passes just as well with a matcher that
    // finds nothing on both sides.
    let planted = "pub enum Law {\n    \
                   /// (a) delta: the emitted batch is a difference.\n    \
                   A,\n    \
                   /// Illegal input is refused.\n    \
                   Refusal,\n\
                   }\n";
    assert_eq!(declared_laws(planted), vec!["A", "Refusal"]);
    // And a law added to the enum is seen, which is the whole point: it
    // is what `Law::all()` would then have to be caught not listing.
    assert_eq!(
        declared_laws("pub enum Law {\n    A,\n    H,\n}\n"),
        vec!["A", "H"]
    );
}
