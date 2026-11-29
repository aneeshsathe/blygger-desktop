//! Testing the test: the generator's coverage, as counts with floors.
//!
//! See [`census`](super::census) for what is counted, why, and the
//! measured figures.

use super::{census, domain};

/// How many histories the census draws, and from where. The same strategy
/// the laws use, through proptest's own runner at a fixed seed.
const RUNS: usize = 400;
const SEED: u8 = 5;

/// Floors, at about half the measured figures (380, 65 and 2,581 — see
/// the census's module docs). **Not to be lowered**: a floor that cannot
/// be met means the generator stopped reaching the state, and the
/// generator is what should change.
const FLOOR_PROMOTIONS: usize = 200;
const FLOOR_STALE_PROMOTIONS: usize = 30;
const FLOOR_BOUNDARY_TIES: usize = 1_200;
const FLOOR_EMPTY_BATCHES: usize = 100;

/// Floors for the states the relational operators are for, at about half
/// the measured figures (1,884 / 587 / 551 / 402). Not to be lowered
/// either, for the same reason.
const FLOOR_MULTI_MATCHES: usize = 900;
const FLOOR_MATCHES_APPEAR: usize = 290;
const FLOOR_MATCHES_VANISH: usize = 270;
const FLOOR_WINNER_MOVES_IN_PLACE: usize = 200;
/// Floors for the three states the replay law needs, at about half the
/// measured figures (1,982, 2,244 and 1,137 of 4,017 steps — see the
/// census's module docs). **Not to be lowered**, for the same reason: a
/// floor that cannot be met means the generator stopped reaching the
/// state, and the law stopped being about anything.
const FLOOR_WOULD_MOVE: usize = 950;
const FLOOR_DUPLICATE_IDENTS: usize = 1_100;
const FLOOR_LAYERED_TICKS: usize = 550;

fn correlated() -> census::Census {
    let histories: Vec<_> = domain::draw(&domain::script(16), RUNS, SEED)
        .iter()
        .map(domain::build)
        .collect();
    census::over(&histories)
}

fn uncorrelated() -> census::Census {
    let histories: Vec<_> = domain::draw(&domain::loose_worlds(16), RUNS, SEED)
        .iter()
        .map(|worlds| domain::build_uncorrelated(worlds))
        .collect();
    census::over(&histories)
}

/// The three states the laws are for are reached, often.
#[test]
fn the_generator_reaches_the_states_the_laws_are_for() {
    let got = correlated();
    assert!(
        got.promotions >= FLOOR_PROMOTIONS,
        "an unchanged row past the window entering it: {} of {} steps, floor {FLOOR_PROMOTIONS}",
        got.promotions,
        got.steps
    );
    assert!(
        got.stale_promotions >= FLOOR_STALE_PROMOTIONS,
        "a row edited past the window and promoted later: {} of {} steps, \
         floor {FLOOR_STALE_PROMOTIONS}",
        got.stale_promotions,
        got.steps
    );
    assert!(
        got.boundary_ties >= FLOOR_BOUNDARY_TIES,
        "a change in a tie class straddling a rank boundary: {} of {} steps, \
         floor {FLOOR_BOUNDARY_TIES}",
        got.boundary_ties,
        got.steps
    );
    assert!(
        got.empty_batches >= FLOOR_EMPTY_BATCHES,
        "a batch that says nothing: {} of {} steps, floor {FLOOR_EMPTY_BATCHES}",
        got.empty_batches,
        got.steps
    );
}

/// The states a join and a winner-per-group are for are reached, often.
///
/// Each is the only place a whole class of bug shows: a delta with several
/// matches on the other side (a join written for the one-to-one case), a
/// match count crossing zero in either direction (a left join's
/// null-extended rows, which change without being named in any batch), and
/// a group whose winner moved while its membership stood still (an argmax
/// that only recomputes a group when the batch names its winner).
#[test]
fn the_generator_reaches_the_states_the_relational_operators_are_for() {
    let got = correlated();
    assert!(
        got.multi_matches >= FLOOR_MULTI_MATCHES,
        "a changed row matching two or more on the other side: {} of {} steps, \
         floor {FLOOR_MULTI_MATCHES}",
        got.multi_matches,
        got.steps
    );
    assert!(
        got.matches_appear >= FLOOR_MATCHES_APPEAR,
        "a match count going from zero to more under a left row: {} of {} steps, \
         floor {FLOOR_MATCHES_APPEAR}",
        got.matches_appear,
        got.steps
    );
    assert!(
        got.matches_vanish >= FLOOR_MATCHES_VANISH,
        "a match count going to zero under a left row: {} of {} steps, \
         floor {FLOOR_MATCHES_VANISH}",
        got.matches_vanish,
        got.steps
    );
    assert!(
        got.winner_moves_in_place >= FLOOR_WINNER_MOVES_IN_PLACE,
        "a group whose winner moved while its membership stood still: {} of {} steps, \
         floor {FLOOR_WINNER_MOVES_IN_PLACE}",
        got.winner_moves_in_place,
        got.steps
    );
}

/// A winner moving while its group's membership stands still needs
/// correlated worlds too, and by a wider margin than a promotion does.
///
/// It is a row edited in place, which independent worlds reach only by
/// accident: 402 against 31, thirteen-fold. The two join states are the
/// other way round — independent worlds churn both sides harder, so they
/// reach a multi-match and a match count crossing zero *more* often — and
/// that is the honest reading. What buys those two is the narrow slot
/// domain and the key split, not the fold, exactly as it is for the
/// boundary ties.
#[test]
fn a_winner_moving_in_place_needs_correlated_worlds() {
    let (near, loose) = (correlated(), uncorrelated());
    assert!(
        loose.winner_moves_in_place * 5 < near.winner_moves_in_place,
        "correlated worlds moved a winner in place {} times in {} steps, independent \
         ones {} in {}",
        near.winner_moves_in_place,
        near.steps,
        loose.winner_moves_in_place,
        loose.steps
    );
    assert!(
        loose.multi_matches > 0 && near.multi_matches > 0,
        "both generators reach a multi-match: the narrow slot domain is what buys it"
    );
}

/// And the three states the **replay** law is for are reached, often.
///
/// These matter more than a count usually does. The first is the only
/// state in which `keep_order` and a world-function re-sort give different
/// answers, so a generator that missed it would make the replay law
/// vacuous and the whole wave pointless; the second is the only state the
/// duplicate clause is reachable in; the third is what makes the pace
/// order's layers do anything at all.
#[test]
fn the_generator_reaches_the_states_the_replay_law_is_for() {
    let got = correlated();
    assert!(
        got.held_rows_that_would_move >= FLOOR_WOULD_MOVE,
        "a held row whose place in the incoming order changed: {} of {} steps, \
         floor {FLOOR_WOULD_MOVE}",
        got.held_rows_that_would_move,
        got.steps
    );
    assert!(
        got.duplicate_idents >= FLOOR_DUPLICATE_IDENTS,
        "one row identity carried by two keys at once: {} of {} steps, \
         floor {FLOOR_DUPLICATE_IDENTS}",
        got.duplicate_idents,
        got.steps
    );
    assert!(
        got.layered_ticks >= FLOOR_LAYERED_TICKS,
        "a tick onto a collection of mixed pace layers: {} of {} steps, \
         floor {FLOOR_LAYERED_TICKS}",
        got.layered_ticks,
        got.steps
    );
}

/// Why the generator folds small edits instead of drawing whole worlds.
///
/// A promotion is a rank move of a row the previous world held
/// **unchanged**, so it needs the next world to be mostly the same world.
/// Drawing each world independently reaches it a fraction as often — nine
/// times less, and twenty-two times less for the stale-outside promotion,
/// which needs two such steps. This is the number that justifies the
/// generator's design rather than a guess that it is better.
///
/// The margin asserted is five-fold, not the nine measured: the narrow
/// domains mean independent worlds do collide on a row's value sometimes,
/// so this ratio is the one figure here that is sensitive to `SLOTS` and
/// `BODIES`. The census's module docs have the whole table.
#[test]
fn correlated_worlds_reach_promotions_that_independent_ones_do_not() {
    let (near, loose) = (correlated(), uncorrelated());
    assert!(
        loose.promotions * 5 < near.promotions,
        "correlated worlds promoted {} times in {} steps, independent ones {} in {} — \
         not the margin the generator is designed for",
        near.promotions,
        near.steps,
        loose.promotions,
        loose.steps
    );
    assert!(
        loose.stale_promotions * 5 < near.stale_promotions,
        "correlated worlds reached a stale-outside promotion {} times, independent \
         ones {}",
        near.stale_promotions,
        loose.stale_promotions
    );
}

/// Every refusal is asked for. A variant the generator never reaches is a
/// variant nothing has proven, however carefully it is written.
#[test]
fn every_refusal_is_reachable() {
    let got = correlated();
    for variant in [
        "AlreadyHeld",
        "NotHeld",
        "StaleOld",
        "CountBelowZero",
        "EmptyDelta",
    ] {
        assert!(
            got.refusals.get(variant).copied().unwrap_or(0) > 0,
            "the generator never asks for Illegal::{variant}: {:?}",
            got.refusals
        );
    }
}

/// The figures the census's module docs quote, printed rather than
/// asserted: `cargo test -p blyg-ivm census_report -- --ignored
/// --nocapture`.
#[test]
#[ignore = "a report, not a check (see the census module docs)"]
fn census_report() {
    println!("correlated:   {:?}", correlated());
    println!("uncorrelated: {:?}", uncorrelated());
}
