//! The replay law, over the same generated histories the world functions
//! face, and the two claims a history operator provably cannot make.
//!
//! `cargo test -p blyg-ivm history` runs the lot;
//! `cargo test -p blyg-ivm replay_long -- --ignored` runs many more cases
//! over longer histories.
//!
//! Both operators go through both readings of their answer — the ranks and
//! the rank-keyed deltas — because (e) says nothing about an operator that
//! publishes an order and everything about the deltas a list applies.

use crate::delta::{Batch, Delta};
use crate::history::{KeepOrder, PaceLayered};

use super::campaign::{self, Campaign};
use super::model::{self, Key, OrderModel as _, Row, World};
use super::{Broken, History, Law, Laws, domain, fixed, history_pipes};

/// Both history operators, under `laws`, over one history.
///
/// Law (c) is not asked of `keep_order`: see
/// [`a_split_refresh_is_a_different_history`], which holds the
/// counterexample and the law that replaces it.
pub fn check(h: &History, laws: Laws) {
    if let Err(broken) = both_operators(h, laws) {
        panic!("{broken}");
    }
}

/// [`check`], answering the first broken law rather than panicking.
fn both_operators(h: &History, laws: Laws) -> Result<(), Box<Broken>> {
    let kept = laws.without(Law::C);
    super::laws_of_order::<history_pipes::Keep, _>(
        h,
        kept,
        history_pipes::Keep::new,
        &super::replay::Kept,
    )?;
    super::laws_of_stage::<history_pipes::KeepRanks, _>(
        h,
        kept,
        history_pipes::KeepRanks::new,
        &super::replay::Kept,
    )?;
    super::laws_of_order::<history_pipes::Pace, _>(
        h,
        laws,
        history_pipes::Pace::new,
        &super::replay::Pace,
    )?;
    super::laws_of_stage::<history_pipes::PaceRanks, _>(
        h,
        laws,
        history_pipes::PaceRanks::new,
        &super::replay::Pace,
    )?;
    Ok(())
}

/// The replay law, over correlated worlds: an initial world and a
/// sequence of small edits, with the batch at each step the difference
/// of two worlds and the model a fold over every world so far. A
/// [`campaign`]: seeds 1, 2 and 3 and a random one.
#[test]
fn history_every_operator_holds_on_a_history_of_small_edits() {
    campaign::run(
        &Campaign::default_budget(
            module_path!(),
            "history_every_operator_holds_on_a_history_of_small_edits",
        ),
        &domain::script(24),
        |script| check(&domain::build(&script), Laws::ALL),
    );
}

/// Fewer cases over shorter histories than `law_tests`'s long run, and
/// the reason is the model: a replay folds every world so far, so a
/// history of `n` steps costs the model `O(n²)` where a recompute of
/// the latest world costs it `O(n)`. Three hundred histories of sixty
/// steps is about the same total work as that test's two thousand of
/// a hundred and twenty, and it is what found the window bug
/// `PaceLayered::window` documents — at step thirty of a history the
/// default run never reaches.
#[test]
#[ignore = "slow: the long run (see the module docs)"]
fn replay_long_histories() {
    campaign::run(
        &Campaign {
            module: module_path!(),
            name: "replay_long_histories",
            budget: 300,
            ignored: true,
        },
        &domain::script(60),
        |script| check(&domain::build(&script), Laws::ALL),
    );
}

/// The replay law over every [`fixed`] history: twenty rows with the top
/// removed each time — the hardest case there is for a history operator,
/// since every removal rewrites the ranks below it and `keep_order` must
/// still not move the rows that stayed relative to each other — the
/// counterexamples below, and a history built to enter each census state
/// and refusal.
#[test]
fn history_every_operator_holds_on_every_fixed_history() {
    for (what, h) in fixed::histories() {
        if let Err(broken) = both_operators(&h, Laws::ALL) {
            panic!("{what}: {broken}");
        }
    }
}

/// Two in-place value changes with untouched ranks between them. For these
/// operators the dirty span is the span of the deltas they emit, so it is
/// tight where `ops::Ordered`'s is deliberately conservative; this is the
/// case that says so.
#[test]
fn history_a_dirty_span_is_the_span_of_the_deltas() {
    let h = domain::directed_straddling_changes(7);
    check(&h, Laws::ALL);

    let mut keep = keeper();
    keep.step(&h.batches[0]).expect("the rows arrive");
    let step = keep.step(&h.batches[1]).expect("two bodies change");
    let ranks: Vec<usize> = step.moved().iter().map(|delta| delta.key).collect();
    assert_eq!(
        ranks.len(),
        2,
        "two rows changed in place, so two ranks changed: {ranks:?}"
    );
    let dirty = step.dirty().expect("something changed");
    assert_eq!(
        dirty,
        ranks[0]..ranks[1] + 1,
        "the span is the span of the deltas, not of the batch"
    );
    assert!(
        dirty.len() > ranks.len(),
        "and it is still a span, so the ranks between are inside it"
    );
}

// ---- (c): a split refresh is a different history ------------------------

/// Law (c) is **false** of `keep_order`, and here is the counterexample.
///
/// (c) says a batch delivered in sub-batches ends where the atomic one
/// did. For `keep_order` the step boundary *is* part of the input: the
/// newcomers of the first piece are *held* when the second arrives, and
/// held rows keep their places, so the second piece's newcomer goes above
/// them rather than into the incoming order beside them.
///
/// Two rows arrive in one refresh, in the incoming order 0 then 1. Atomic,
/// the answer is `[0, 1]` — "newcomers on top, in the incoming order".
/// Split, row 0 arrives first and is held, so row 1 goes on top of it:
/// `[1, 0]`.
///
/// This is not a bug in either implementation. It is what makes
/// `keep_order` worth having, and the honest statement of it is that **the
/// operator is right about the history it was actually shown** — which is
/// [`a_split_refresh_is_a_different_history`].
///
/// (It is worth knowing when the two do agree: they agree exactly when the
/// incoming order is the reverse of the delivery order, since a canonical
/// batch is in key order and each newcomer lands on top of the last. The
/// reading list's own incoming order is newest first, which is the reverse
/// of its key order only within a single timestamp — so this divergence is
/// reachable there, not a theoretical one.)
#[test]
fn a_split_refresh_is_not_the_same_as_an_atomic_one() {
    let h = fixed::split_refresh();
    let rows: Vec<(Key, Row)> = h.worlds[1].iter().map(|(k, r)| (*k, *r)).collect();
    assert_eq!(rows, vec![(0, row(0, 0)), (1, row(1, 0))]);
    let batch = &h.batches[0];

    let mut atomic = keeper();
    atomic.step(batch).expect("two rows arrive at once");
    assert_eq!(
        atomic.range(0..2),
        vec![rows[0], rows[1]],
        "newcomers on top, in the incoming order"
    );

    let mut split = keeper();
    for piece in split_into(batch, h.chunks[0]) {
        split
            .step(&piece)
            .expect("a sub-batch of a canonical batch is legal");
    }
    assert_eq!(
        split.range(0..2),
        vec![rows[1], rows[0]],
        "the first piece's newcomer is held when the second arrives, so \
         the second goes on top of it"
    );
    assert_ne!(atomic.range(0..2), split.range(0..2), "which is law (c)");
}

/// The law that replaces (c): split delivery is a **different history**,
/// and the operator is right about that one.
///
/// A refresh is the quantum of `keep_order`'s input, so splitting a batch
/// inserts a refresh. The right statement is therefore not "the pieces end
/// where the whole did" but "the pieces end where a replay of the *split*
/// sequence of worlds ends" — the intermediate world included. That is a
/// real law with teeth: an operator that deferred its newcomers to the end
/// of a batch, or batched them lazily, would fail it.
#[test]
fn a_split_refresh_is_a_different_history() {
    for script in domain::draw(&domain::script(10), 60, 17) {
        let h = domain::build(&script);
        let mut op = keeper();
        // The worlds the operator is really shown, which is one per
        // sub-batch rather than one per step.
        let mut shown: Vec<World> = vec![World::new()];
        let mut world = World::new();
        for (step, batch) in h.batches.iter().enumerate() {
            for piece in split_into(batch, 1 + step % 3) {
                for delta in piece.iter() {
                    match delta.new {
                        Some(row) => world.insert(delta.key, row),
                        None => world.remove(&delta.key),
                    };
                }
                shown.push(world.clone());
                op.step(&piece).expect("a sub-batch is legal");
                assert_eq!(
                    op.range(0..op.len()),
                    super::replay::Kept.ordered(&shown),
                    "step {step}: the operator and a replay of the split \
                     history disagree"
                );
            }
        }
        assert_eq!(op.state_rows(), 0, "the whole collection departed");
    }
}

/// And the pace-layered order **does** satisfy (c) as stated, which is
/// worth asserting rather than leaving to the property test: a tick is a
/// tick wherever the batch was cut, because the replay reads the batch in
/// its own order either way.
#[test]
fn a_split_batch_leaves_the_pace_order_where_an_atomic_one_did() {
    for script in domain::draw(&domain::script(12), 60, 23) {
        let h = domain::build(&script);
        let (mut atomic, mut split) = (pacer(), pacer());
        for (step, batch) in h.batches.iter().enumerate() {
            atomic.step(batch).expect("a difference of two worlds");
            for piece in split_into(batch, 1 + step % 3) {
                split.step(&piece).expect("a sub-batch is legal");
            }
            assert_eq!(
                split.range(0..split.len()),
                atomic.range(0..atomic.len()),
                "step {step}: a cut batch left the pace order elsewhere"
            );
        }
    }
}

// ---- refusal: "means nothing" is a world-function claim -----------------

/// `keep_order` is **not idempotent**: a refresh that says nothing still
/// converges a duplicated row identity.
///
/// Two collection keys carry one identity (keys 0 and 10, with
/// [`model::IDENTS`] of ten). On the refresh where that identity is new,
/// both of its ranks show **their own** row. On the next refresh — any
/// next refresh, including one whose batch is empty — both show the
/// **first** row of the identity, because that is what `keep_order` does
/// with a held key.
///
/// So "a legal input that means nothing leaves the operator exactly as it
/// was" is not a claim this operator can make, and `history_pipes` answers
/// [`Refusal::Blind`](super::Refusal::Blind) for that case rather than
/// having the law weakened. The replay model agrees with the operator
/// here, which is the point: the behaviour is `keep_order`'s, not the
/// operator's.
#[test]
fn a_no_op_refresh_still_converges_a_duplicated_identity() {
    let h = fixed::duplicated_identity_then_nothing();
    let (early, late) = ((0u8, row(0, 0)), (10u8, row(1, 1)));
    assert_eq!(h.worlds[1], [early, late].into_iter().collect::<World>());
    assert_eq!(
        model::ident_of(&early.0, &early.1),
        model::ident_of(&late.0, &late.1),
        "keys 0 and 10 carry one identity"
    );

    let mut keep = keeper();
    keep.step(&h.batches[0]).expect("both arrive");
    assert_eq!(
        keep.range(0..keep.len()),
        vec![early, late],
        "a new identity takes a rank per row, each showing its own row"
    );

    // A batch that says nothing at all.
    assert!(h.batches[1].is_empty());
    let step = keep.step(&h.batches[1]).expect("an empty batch is legal");
    assert_eq!(
        keep.range(0..keep.len()),
        vec![early, early],
        "and on the next refresh both ranks show the first of the key"
    );
    assert_eq!(
        step.moved().len(),
        1,
        "one rank changed, and the step says which: {step:?}"
    );
    assert_eq!(step.dirty(), Some(1..2));

    // The replay says the same, so this is `keep_order` and not a bug.
    let world: World = [early, late].into_iter().collect();
    let once = super::replay::one_refresh(&[], &world);
    assert_eq!(
        super::replay::one_refresh(&once, &world),
        vec![early, early]
    );

    // The second row is held and drawn nowhere, which is the other half of
    // the same behaviour.
    assert_eq!(keep.rank(&late.0), None, "held, and drawn nowhere");
    assert_eq!(keep.state_rows(), 4, "two rows, two ranks");
}

/// In the pace order a **publication** is the event, so an update is a new
/// version whether or not its bytes changed, and a no-op update climbs.
///
/// The studio reads an item's versions from its changelog; a version whose
/// content repeats the last one is still a version and still climbs. So
/// "a legal input that means nothing changes nothing" is not a claim this
/// operator can make either — for a different reason from `keep_order`'s,
/// and one worth telling apart: `keep_order`'s non-idempotence is a
/// convergence it had not finished, and this is an event the collection
/// cannot see.
#[test]
fn a_no_op_update_is_a_new_version_and_climbs() {
    let h = fixed::no_op_update();
    let (first, second) = ((0u8, row(0, 0)), (1u8, row(0, 0)));
    let mut pace = pacer();
    pace.step(&h.batches[0]).expect("both arrive");
    assert_eq!(
        pace.range(0..2),
        vec![second, first],
        "the later entrant is on top, and the first has sunk a place"
    );

    // An update whose old and new are identical: nothing in the
    // collection changed.
    let noop = &h.bad[1].as_ref().expect("the no-op update").batch;
    assert_eq!(
        noop.iter().cloned().collect::<Vec<_>>(),
        vec![Delta::update(first.0, first.1, first.1)]
    );
    let step = pace.step(noop).expect("a no-op update is legal");
    assert_eq!(
        pace.range(0..2),
        vec![first, second],
        "and the new version climbed a place all the same"
    );
    assert_eq!(step.moved().len(), 2, "two ranks swapped: {step:?}");
    assert_eq!(step.dirty(), Some(0..2));
}

// The pace order's rules one at a time, an empty batch, and the half of
// the refusal precondition a history operator makes as every other does
// are examples, so they are in `history_tests.rs`; the laws judge the same
// cases here through the campaigns and `fixed`.

// ---- helpers ------------------------------------------------------------

type Keeper = KeepOrder<Key, Row, model::Ident, u8, fn(&Key, &Row) -> model::Ident, fn(&Row) -> u8>;
type Pacer = PaceLayered<Key, Row, fn(&Row) -> usize, fn(&Row) -> bool>;

fn keeper() -> Keeper {
    KeepOrder::new(
        model::ident_of as fn(&Key, &Row) -> model::Ident,
        model::slot_of as fn(&Row) -> u8,
    )
}

fn pacer() -> Pacer {
    PaceLayered::new(
        model::layer_of as fn(&Row) -> usize,
        model::maintenance_of as fn(&Row) -> bool,
    )
}

fn row(slot: u8, body: u8) -> Row {
    Row {
        slot,
        body,
        live: true,
    }
}

/// A batch in pieces of `chunk` deltas, in order. The harness's own
/// `split` is private to it; this is the same reading, for the tests that
/// drive a fork by hand.
fn split_into(batch: &Batch<Key, Row>, chunk: usize) -> Vec<Batch<Key, Row>> {
    if chunk == 0 || batch.len() <= chunk {
        return vec![batch.clone()];
    }
    batch
        .iter()
        .cloned()
        .collect::<Vec<_>>()
        .chunks(chunk)
        .map(|piece| Batch::from_deltas(piece.to_vec()))
        .collect()
}
