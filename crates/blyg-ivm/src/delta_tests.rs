//! The canonical form of a batch, which is what lets two batches be compared.
//!
//! [`Batch::consolidate`] is the only thing in the crate that decides when
//! two batches mean the same thing, so the law the crate is accountable to
//! (`step(d) == f(s + d) - f(s)`) is worth no more than these tests: a
//! `consolidate` that dropped a weight, or left two equal rows apart, would
//! make an operator's wrong answer compare equal to a right one, and every
//! test downstream would go green on it.
//!
//! The cases here are the ones an operator leans on. `push` skipping a zero
//! weight is why an operator may emit unconditionally; `consolidate`
//! dropping one is why an operator may emit a cancelling pair rather than
//! work out that it cancels. Negation is the retraction of a whole batch,
//! which is how a test undoes a step without knowing what the step did.

use crate::delta::{Batch, Change};

/// A change, written as the three things it is, so a test's expectation and
/// the batch it checks are built by different code.
fn change(key: &str, value: &str, weight: i64) -> Change<String, String> {
    Change {
        key: key.into(),
        value: value.into(),
        weight,
    }
}

/// A batch as plain tuples, in the order it holds them.
fn rows(batch: &Batch<String, String>) -> Vec<(String, String, i64)> {
    batch
        .iter()
        .map(|c| (c.key.clone(), c.value.clone(), c.weight))
        .collect()
}

/// What `rows` should equal, written the short way.
fn expect(rows: &[(&str, &str, i64)]) -> Vec<(String, String, i64)> {
    rows.iter()
        .map(|(k, v, w)| ((*k).to_string(), (*v).to_string(), *w))
        .collect()
}

#[test]
fn consolidate_sums_the_weights_of_equal_rows() {
    let batch = Batch::from_changes(vec![
        change("a", "x", 1),
        change("b", "y", 1),
        change("a", "x", 2),
    ])
    .consolidate();
    assert_eq!(rows(&batch), expect(&[("a", "x", 3), ("b", "y", 1)]));
}

#[test]
fn consolidate_keeps_apart_two_values_under_one_key() {
    // A key is not a row: an update's retraction and arrival share a key and
    // must not be summed into nothing.
    let batch =
        Batch::from_changes(vec![change("a", "old", -1), change("a", "new", 1)]).consolidate();
    assert_eq!(rows(&batch), expect(&[("a", "new", 1), ("a", "old", -1)]));
}

#[test]
fn consolidate_drops_a_row_whose_weights_cancel() {
    let batch = Batch::from_changes(vec![
        change("a", "x", 1),
        change("a", "x", -1),
        change("b", "y", 1),
    ])
    .consolidate();
    assert_eq!(rows(&batch), expect(&[("b", "y", 1)]));
}

#[test]
fn consolidate_sorts_by_key_then_value() {
    let batch = Batch::from_changes(vec![
        change("b", "y", 1),
        change("a", "z", 1),
        change("a", "x", 1),
    ])
    .consolidate();
    assert_eq!(
        rows(&batch),
        expect(&[("a", "x", 1), ("a", "z", 1), ("b", "y", 1)])
    );
}

#[test]
fn consolidating_a_consolidated_batch_changes_nothing() {
    let once = Batch::from_changes(vec![
        change("b", "y", 1),
        change("a", "x", 2),
        change("a", "x", -2),
        change("a", "z", 1),
    ])
    .consolidate();
    assert_eq!(once.clone().consolidate(), once);
}

#[test]
fn push_skips_a_zero_weight_but_from_changes_keeps_one() {
    // `push` is the operators' door: a change of nothing never reaches a
    // batch through it, so an operator may emit without checking.
    let mut pushed = Batch::new();
    pushed.push("a".into(), "x".into(), 0);
    pushed.push("a".into(), "x".into(), 1);
    assert_eq!(rows(&pushed), expect(&[("a", "x", 1)]));

    // `from_changes` keeps what it is given, which is what lets this test
    // show that `consolidate` is the thing that drops a zero.
    let given = Batch::from_changes(vec![change("a", "x", 0)]);
    assert_eq!(rows(&given), expect(&[("a", "x", 0)]));
    assert!(given.consolidate().is_empty());
}

#[test]
fn insert_and_retract_are_the_weights_plus_one_and_minus_one() {
    let mut batch = Batch::new();
    batch.insert("a".into(), "x".into());
    batch.retract("b".into(), "y".into());
    assert_eq!(rows(&batch), expect(&[("a", "x", 1), ("b", "y", -1)]));
}

#[test]
fn negating_twice_is_the_batch_it_started_as() {
    let batch = Batch::from_changes(vec![change("a", "x", 1), change("b", "y", -2)]);
    assert_eq!(
        batch.clone().negate().negate().consolidate(),
        batch.consolidate()
    );
}

#[test]
fn a_batch_concatenated_with_its_negation_means_nothing() {
    // Undoing a step is applying its negation: this is the corollary of the
    // law that lets a test wind a pipeline back without knowing its state.
    let batch = Batch::from_changes(vec![
        change("a", "x", 1),
        change("b", "y", 3),
        change("c", "z", -1),
    ]);
    let undone = batch.clone().concat(batch.negate());
    assert!(undone.consolidate().is_empty());
}

#[test]
fn a_batch_collected_from_changes_holds_them_verbatim() {
    let batch: Batch<String, String> = vec![change("b", "y", 0), change("a", "x", 1)]
        .into_iter()
        .collect();
    assert_eq!(rows(&batch), expect(&[("b", "y", 0), ("a", "x", 1)]));
    assert_eq!(batch.len(), 2);
    assert_eq!(batch.into_changes().len(), 2);
}

#[test]
fn an_empty_batch_is_empty_and_has_no_rows() {
    let batch: Batch<String, String> = Batch::default();
    assert!(batch.is_empty());
    assert_eq!(batch.len(), 0);
    assert_eq!(batch.iter().count(), 0);
}
