//! The laws, over random correlated histories and over the directed ones
//! random edits never reach.
//!
//! `cargo test -p blyg-ivm law` runs the default case count;
//! `cargo test -p blyg-ivm law_long -- --ignored` runs many more, longer
//! histories.
//!
//! Every operator and both chains go through the same six laws, because a
//! law that holds of one operator and not of two composed is not a law of
//! the engine. The two-input operators go through them on a world cut in
//! two by key (`pipes::join_sides`), so the generator's ordinary edits
//! move both sides of a join without the generator knowing one exists.
//! Law (g) — the query changing rather than the data — is in
//! [`param_tests`](super::param_tests), because it needs a schedule of
//! parameter changes as well as a history.

use crate::Illegal;
use crate::delta::{Batch, Delta};
use crate::ops::{CountBy, Ordered};

use super::model::{self, Key, Row};
use super::campaign::{self, Campaign};
use super::{Broken, History, Laws, OrderedLike, Stage, domain, pipes};

/// Every operator and both chains, under `laws`, over one history.
///
/// A broken law panics with its letter and its own sentence; proptest
/// prints the history it shrank to.
pub fn check(h: &History, laws: Laws) {
    let fail = |broken: Box<Broken>| -> ! { panic!("{broken}") };
    let got = (|| -> Result<(), Box<Broken>> {
        super::laws_of_stage::<pipes::Kept, _>(h, laws, pipes::Kept::new, &model::Kept)?;
        super::laws_of_stage::<pipes::Mapped, _>(h, laws, pipes::Mapped::new, &model::Mapped)?;
        super::laws_of_stage::<pipes::KeptMapped, _>(
            h,
            laws,
            pipes::KeptMapped::new,
            &model::KeptMapped,
        )?;
        super::laws_of_stage::<pipes::Grouped, _>(h, laws, pipes::Grouped::new, &model::Grouped)?;
        super::laws_of_stage::<pipes::Counting, _>(h, laws, pipes::Counting::new, &model::Counts)?;
        super::laws_of_order::<pipes::Index, _>(h, laws, pipes::Index::new, &model::Order)?;
        super::laws_of_order::<pipes::KeptIndex, _>(
            h,
            laws,
            pipes::KeptIndex::new,
            &model::KeptOrder,
        )?;
        super::laws_of_stage::<pipes::Joining, _>(h, laws, pipes::Joining::new, &model::Paired)?;
        super::laws_of_stage::<pipes::LeftJoining, _>(
            h,
            laws,
            pipes::LeftJoining::new,
            &model::PairedOrNone,
        )?;
        super::laws_of_stage::<pipes::Uniting, _>(h, laws, pipes::Uniting::new, &model::Both)?;
        super::laws_of_stage::<pipes::Winning, _>(
            h,
            laws,
            pipes::Winning::new,
            &model::WinnersUnder(model::By::Body),
        )?;
        super::laws_of_stage::<pipes::ParamKept, _>(
            h,
            laws,
            pipes::ParamKept::new,
            &model::KeptUnder(model::Keep::Live),
        )?;
        super::laws_of_order::<pipes::ParamIndex, _>(
            h,
            laws,
            pipes::ParamIndex::new,
            &model::OrderUnder(model::By::Slot),
        )?;
        Ok(())
    })();
    if let Err(broken) = got {
        fail(broken);
    }
}

/// (a) to (f), over correlated worlds: an initial world and a sequence
/// of small edits, with the batch at each step the difference of two
/// worlds. A [`campaign`]: seeds 1, 2 and 3 and a random one.
#[test]
fn law_every_operator_holds_on_a_history_of_small_edits() {
    campaign::run(
        &Campaign::default_budget(
            module_path!(),
            "law_every_operator_holds_on_a_history_of_small_edits",
        ),
        &domain::script(24),
        |script| check(&domain::build(&script), Laws::ALL),
    );
}

#[test]
#[ignore = "slow: the long run (see the module docs)"]
fn law_long_histories() {
    campaign::run(
        &Campaign {
            module: module_path!(),
            name: "law_long_histories",
            budget: 2000,
            ignored: true,
        },
        &domain::script(120),
        |script| check(&domain::build(&script), Laws::ALL),
    );
}

/// Twenty rows at once, then the top row removed nineteen times. The
/// generator settles at seven or eight rows and removes them in any order,
/// so it reaches neither the size nor the run of rank-0 removals; this is
/// what catches an index that holds only a bounded number of rows past the
/// window.
#[test]
fn law_twenty_rows_with_the_top_removed_each_time() {
    check(&domain::directed_top_deleted(20), Laws::ALL);
}

/// (f) is soundness, and this is the case `ops.rs` documents as
/// deliberately wider than it needs to be: two in-place value changes with
/// untouched ranks between them. The dirty range spans the lot, because
/// proving which of the ranks between moved costs more than redrawing
/// them. The assertion is that every changed rank is **inside** it, and
/// then — to pin the conservatism down rather than leave it implied — that
/// the range really is wider than the ranks that changed, so a minimality
/// law would fail here against correct code.
#[test]
fn law_a_conservative_dirty_range_is_sound_and_not_minimal() {
    let h = domain::directed_straddling_changes(7);
    check(&h, Laws::ALL);

    let mut index = pipes::Index::new();
    index.step(&h.batches[0]).expect("the rows arrive");
    let before = index.rows();
    let change = index.step(&h.batches[1]).expect("two bodies change");
    let after = index.rows();
    let changed: Vec<usize> = (0..after.len().max(before.len()))
        .filter(|i| before.get(*i) != after.get(*i))
        .collect();
    assert_eq!(changed, vec![0, 6], "the lowest rank and the highest");
    let dirty = change.dirty().expect("something changed");
    assert!(
        changed.iter().all(|rank| dirty.contains(rank)),
        "(f) {dirty:?} must hold {changed:?}"
    );
    assert_eq!(
        dirty,
        0..7,
        "and it is the whole span, not the two ranks: conservative on purpose"
    );
}

/// An index already holding `rows`, by arrival.
fn index_of(rows: &[(Key, Row)]) -> Ordered<Key, Row, u8, fn(&Row) -> u8> {
    let mut index = Ordered::new(model::slot_of as fn(&Row) -> u8);
    let mut batch = Batch::new();
    for (key, row) in rows {
        batch.arrive(*key, *row);
    }
    index.step(&batch).expect("arrivals of rows not held");
    index
}

fn row(slot: u8, body: u8) -> Row {
    Row {
        slot,
        body,
        live: true,
    }
}

/// A row departing and arriving again in one batch is legal, and composes
/// to an update: the keyed-delta shape's reason for being. A consumer
/// applying the canonical batch in any order keeps the row.
#[test]
fn law_a_departure_and_an_arrival_on_one_key_compose_to_an_update() {
    let was = row(1, 0);
    let is = row(2, 1);
    let mut index = index_of(&[(0, was), (1, row(0, 0))]);
    let batch = Batch::from_deltas(vec![Delta::depart(0, was), Delta::arrive(0, is)]);
    let change = index.step(&batch).expect("a deletion and a rewrite");
    assert_eq!(change.len_after(), 2, "the row is still there");
    assert_eq!(index.range(0..2), vec![(1, row(0, 0)), (0, is)]);
    assert_eq!(index.state_rows(), 2);

    // And as a batch it means one update, not two changes with an order.
    let means = batch.canonical().into_deltas();
    assert_eq!(means, vec![Delta::update(0, was, is)]);
}

/// The same key arriving twice in one batch is illegal, and nothing lands:
/// the batch is checked against itself as well as against what is held.
#[test]
fn law_the_same_key_arriving_twice_in_one_batch_is_illegal() {
    let mut index = index_of(&[(0, row(0, 0))]);
    let was = index.range(0..1);
    let new = row(1, 1);
    let batch = Batch::from_deltas(vec![Delta::arrive(1, new), Delta::arrive(1, new)]);
    assert_eq!(index.step(&batch), Err(Illegal::AlreadyHeld(1)));
    assert_eq!(index.range(0..index.len()), was, "nothing landed");
    assert_eq!(index.state_rows(), 1);
}

/// An empty batch changes nothing, and says so.
#[test]
fn law_an_empty_batch_changes_nothing() {
    let mut index = index_of(&[(0, row(0, 0)), (1, row(1, 0))]);
    let change = index.step(&Batch::new()).expect("an empty batch is legal");
    assert!(change.is_empty(), "no rank is dirty: {change:?}");
    assert_eq!((change.len_before(), change.len_after()), (2, 2));
    assert_eq!(index.state_rows(), 2);

    let mut counts = CountBy::new(model::group_of as fn(&Key, &Row) -> u8);
    let out = counts.step(&Batch::new()).expect("an empty batch is legal");
    assert!(out.is_empty());
    assert_eq!(counts.state_rows(), 0);
}

/// A no-op update — `old == new`, the value already held — is legal and
/// means nothing: no state moves, and every operator's canonical output is
/// empty. A difference of two worlds can never be one, so it is fed by
/// hand.
#[test]
fn law_a_no_op_update_in_the_input_changes_nothing() {
    let held = row(1, 1);
    let mut index = index_of(&[(0, held), (1, row(0, 0))]);
    let before = index.range(0..2);
    let batch = Batch::from_deltas(vec![Delta::update(0, held, held)]);
    let change = index.step(&batch).expect("legal");
    assert!(change.is_empty(), "no rank is dirty: {change:?}");
    assert_eq!(index.range(0..2), before);
    assert_eq!(index.state_rows(), 2);

    let mut counts = CountBy::new(model::group_of as fn(&Key, &Row) -> u8);
    counts
        .step(&Batch::from_deltas(vec![Delta::arrive(0, held)]))
        .expect("the row arrives");
    let out = counts.step(&batch).expect("legal");
    assert!(out.canonical().is_empty(), "no count moved");
    assert_eq!(counts.count(&1), Some(1));

    // The rewrite drops it outright, which is what the `W: PartialEq`
    // bound buys: the operator downstream is handed the step's output
    // verbatim, not its canonical form.
    let mut mapped = pipes::Mapped::new();
    assert!(
        mapped.step(&batch).expect("stateless").is_empty(),
        "a rewrite of a no-op update emits nothing at all"
    );

    // The filter is another matter, and this is why (e) is stated of
    // canonical input rather than of any input at all: `Filter` is
    // documented as "as canonical as the input", and handed a no-op update
    // on a row that passes it rightly hands one on. It means nothing — the
    // canonical form is empty — and no batch the engine is ever given by a
    // difference of two worlds holds one.
    let mut kept = pipes::Kept::new();
    let out = kept.step(&batch).expect("stateless");
    assert_eq!(out.len(), 1, "as canonical as its input, and no more");
    assert!(out.canonical().is_empty(), "and it means nothing");
}

/// A batch larger than the collection is ordinary: it is checked whole and
/// lands whole. Every history's first batch is one of these (the whole
/// initial world arriving on an empty operator); this says it in one
/// sentence.
#[test]
fn law_a_batch_larger_than_the_collection_lands_whole() {
    let mut index = index_of(&[(0, row(0, 0))]);
    let mut batch = Batch::new();
    for key in 1..9 {
        batch.arrive(key, row(key % model::SLOTS, 0));
    }
    let change = index.step(&batch).expect("eight arrivals onto one row");
    assert_eq!((change.len_before(), change.len_after()), (1, 9));
    assert_eq!(index.state_rows(), 9);
    // Rank 0 still holds the row that was there (key 0, the lowest slot and
    // the lowest key), so the dirty range starts at 1 rather than sweeping
    // a list that has nothing to redraw at the top.
    assert_eq!(index.at(0).map(|(key, _)| *key), Some(0));
    assert_eq!(change.dirty(), Some(1..9));
}
