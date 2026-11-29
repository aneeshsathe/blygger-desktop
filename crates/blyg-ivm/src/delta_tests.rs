//! The canonical form of a batch, which is what lets two batches be
//! compared and what makes one safe to apply.
//!
//! [`Batch::canonical`] carries two claims, and the crate leans on both.
//! The first is that two canonical batches are `==` exactly when they mean
//! the same thing, so the law (`step(d) == diff(f(s), f(s + d))`) is a
//! plain `assert_eq!`; a `canonical` that left two deltas on one key apart,
//! or dropped a change, would make an operator's wrong answer compare equal
//! to a right one and every test downstream would go green on it. The
//! second is that a canonical batch holds at most one delta per key, so
//! applying it is order-blind — which is the bug this shape of change
//! exists to rule out, and the one test here that is about a hazard rather
//! than a rule.

use std::collections::BTreeMap;

use crate::delta::{Batch, Delta};

/// What a batch holds, as plain tuples in its own order: key, old, new.
type Rows = Vec<(&'static str, Option<&'static str>, Option<&'static str>)>;

/// A batch of text keyed by text, which is all these tests need.
type Text = Batch<&'static str, &'static str>;

fn rows(batch: &Text) -> Rows {
    batch
        .iter()
        .map(|delta| (delta.key, delta.old, delta.new))
        .collect()
}

/// The rows a batch leaves, worked out the way a consumer would: delta by
/// delta, in the order the batch lists them.
fn applied(batch: &Text) -> BTreeMap<&'static str, &'static str> {
    let mut state = BTreeMap::new();
    for delta in batch.iter() {
        match delta.new {
            Some(value) => {
                state.insert(delta.key, value);
            }
            None => {
                state.remove(delta.key);
            }
        }
    }
    state
}

/// The same batch, back to front.
fn reversed(batch: Text) -> Text {
    Batch::from_deltas(batch.into_deltas().into_iter().rev().collect())
}

// ---- what a delta is ----------------------------------------------------

#[test]
fn a_delta_with_no_old_and_no_new_cannot_be_built() {
    // It would say nothing, and every operator is written knowing that the
    // constructor refuses to make one.
    assert!(Delta::<&'static str, &'static str>::new("a", None, None).is_none());
    assert!(Delta::new("a", None, Some("x")).is_some());
    assert!(Delta::new("a", Some("x"), None).is_some());
    assert!(Delta::new("a", Some("x"), Some("y")).is_some());
}

#[test]
fn a_delta_says_which_of_the_three_changes_it_is() {
    let arrived = Delta::arrive("a", "x");
    let departed = Delta::depart("a", "x");
    let updated = Delta::update("a", "x", "y");

    assert!(arrived.is_arrival() && !arrived.is_departure() && !arrived.is_update());
    assert!(departed.is_departure() && !departed.is_arrival() && !departed.is_update());
    assert!(updated.is_update() && !updated.is_arrival() && !updated.is_departure());
}

#[test]
fn a_departure_carries_what_the_row_was() {
    // This is the whole reason for the shape: an operator that groups or
    // orders rows has to know what it is taking out of which place.
    assert_eq!(Delta::depart("a", "x").old, Some("x"));
}

// ---- the four composition rules -----------------------------------------

#[test]
fn two_updates_on_one_key_keep_the_first_old_and_the_last_new() {
    let batch = Batch::from_deltas(vec![
        Delta::update("a", "one", "two"),
        Delta::update("a", "two", "three"),
    ]);
    assert_eq!(
        rows(&batch.canonical()),
        vec![("a", Some("one"), Some("three"))]
    );
}

#[test]
fn an_arrival_then_a_departure_composes_to_nothing() {
    // The row was never there and is not there now, so there is nothing to
    // tell anyone: it is dropped, not kept as a change of nothing.
    let batch = Batch::from_deltas(vec![Delta::arrive("a", "x"), Delta::depart("a", "x")]);
    assert!(batch.canonical().is_empty());
}

#[test]
fn a_departure_then_an_arrival_composes_to_an_update() {
    let batch = Batch::from_deltas(vec![Delta::depart("a", "old"), Delta::arrive("a", "new")]);
    assert_eq!(
        rows(&batch.canonical()),
        vec![("a", Some("old"), Some("new"))]
    );
}

#[test]
fn a_value_edited_back_to_what_it_was_is_dropped() {
    let batch = Batch::from_deltas(vec![
        Delta::update("a", "one", "two"),
        Delta::update("a", "two", "one"),
    ]);
    assert!(batch.canonical().is_empty());
}

// ---- what canonical form is ---------------------------------------------

#[test]
fn canonical_holds_at_most_one_delta_per_key() {
    let batch = Batch::from_deltas(vec![
        Delta::update("a", "one", "two"),
        Delta::arrive("b", "x"),
        Delta::update("a", "two", "three"),
        Delta::update("b", "x", "y"),
    ]);
    let canonical = batch.canonical();
    assert_eq!(canonical.len(), 2);
    assert_eq!(
        rows(&canonical),
        vec![("a", Some("one"), Some("three")), ("b", None, Some("y")),]
    );
}

#[test]
fn canonical_sorts_by_key() {
    let batch = Batch::from_deltas(vec![
        Delta::arrive("c", "z"),
        Delta::arrive("a", "x"),
        Delta::arrive("b", "y"),
    ]);
    let keys: Vec<&str> = batch.canonical().iter().map(|delta| delta.key).collect();
    assert_eq!(keys, vec!["a", "b", "c"]);
}

#[test]
fn canonicalising_a_canonical_batch_changes_nothing() {
    let once = Batch::from_deltas(vec![
        Delta::update("b", "one", "two"),
        Delta::arrive("a", "x"),
        Delta::update("b", "two", "three"),
        Delta::depart("c", "gone"),
    ])
    .canonical();
    assert_eq!(once.clone().canonical(), once);
}

#[test]
fn from_deltas_keeps_what_canonical_drops() {
    // `from_deltas` is verbatim, which is what lets a test show that
    // `canonical` is the thing doing the fixing up.
    let given = Batch::from_deltas(vec![
        Delta::update("a", "x", "x"),
        Delta {
            key: "b",
            old: None,
            new: None,
        },
    ]);
    assert_eq!(given.len(), 2);
    assert!(given.canonical().is_empty());
}

#[test]
fn concat_then_canonical_composes_across_the_two_batches() {
    let first = Batch::from_deltas(vec![Delta::arrive("a", "x"), Delta::arrive("b", "y")]);
    let second = Batch::from_deltas(vec![Delta::update("a", "x", "z"), Delta::depart("b", "y")]);
    assert_eq!(
        rows(&first.concat(second).canonical()),
        vec![("a", None, Some("z"))]
    );
}

// ---- the hazard the shape rules out -------------------------------------

#[test]
fn a_canonical_batch_applies_in_any_order_and_a_raw_one_does_not() {
    // Two deltas on one key have an order, and a consumer that applies them
    // the wrong way round does insert-then-remove and loses a row that
    // should have stayed. This is the bug a weight and a sum cannot see,
    // because addition does not care about order.
    let raw = Batch::from_deltas(vec![Delta::depart("a", "old"), Delta::arrive("a", "new")]);
    assert_eq!(applied(&raw), BTreeMap::from([("a", "new")]));
    assert_eq!(applied(&reversed(raw.clone())), BTreeMap::new());

    // One delta per key, and there is nothing to get wrong.
    let canonical = raw.canonical();
    let expected = BTreeMap::from([("a", "new")]);
    assert_eq!(applied(&canonical), expected);
    assert_eq!(applied(&reversed(canonical)), expected);
}

// ---- reading a batch as a collection ------------------------------------

#[test]
fn to_state_reads_a_batch_as_the_rows_it_leaves() {
    let batch = Batch::from_deltas(vec![
        Delta::arrive("a", "x"),
        Delta::arrive("b", "y"),
        Delta::update("a", "x", "z"),
        Delta::depart("b", "y"),
    ]);
    assert_eq!(batch.to_state(), BTreeMap::from([("a", "z")]));
    // It ignores what the deltas claim was there before, so a batch and its
    // canonical form read the same.
    assert_eq!(batch.clone().canonical().to_state(), batch.to_state());
}

// ---- the plumbing -------------------------------------------------------

#[test]
fn an_empty_batch_holds_nothing() {
    let batch: Text = Batch::default();
    assert!(batch.is_empty());
    assert_eq!(batch.len(), 0);
    assert_eq!(batch.iter().count(), 0);
    assert!(batch.canonical().is_empty());
}

#[test]
fn a_batch_collected_from_deltas_holds_them_verbatim() {
    let batch: Text = vec![Delta::update("b", "x", "x"), Delta::arrive("a", "y")]
        .into_iter()
        .collect();
    assert_eq!(
        rows(&batch),
        vec![("b", Some("x"), Some("x")), ("a", None, Some("y"))]
    );
    assert_eq!(batch.into_deltas().len(), 2);
}

#[test]
fn the_helpers_push_the_delta_they_are_named_for() {
    let mut batch = Batch::new();
    batch.arrive("a", "x");
    batch.depart("b", "y");
    batch.update("c", "z", "w");
    assert_eq!(
        rows(&batch),
        vec![
            ("a", None, Some("x")),
            ("b", Some("y"), None),
            ("c", Some("z"), Some("w")),
        ]
    );
}
