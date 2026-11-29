//! What each operator emits, on the cases the law's corollaries name.
//!
//! Every test here is `step(d) == f(s + d) - f(s)` on one concrete history:
//! the from-scratch answer written out by hand, and the operator's batch
//! asserted against it. The property-based oracle generalises these over
//! random histories; these say in one sentence each what the generalisation
//! is about — above all for [`TopK`], where a wrong answer is still a
//! plausible-looking window, so the cases that distinguish a correct
//! operator from a convincing one are named rather than left to chance.
//!
//! Output is compared consolidated, which is the only comparison that means
//! "means the same thing". An operator is free to emit a cancelling pair, or
//! the same row twice; it is not free to mean something else.

use crate::delta::{Batch, Change};
use crate::ops::{CountBy, Distinct, Filter, MapValue, TopK};

/// A row as [`TopK`] sees it: the score it sorts by, and a body that can
/// change under an unchanged score (the case a `(sort key, key)` diff
/// cannot see).
type Row = (i64, &'static str);

/// A window over [`Row`]s keyed by name. Spelled out as a function pointer
/// so a test can name the type in a helper's return.
type Named = TopK<&'static str, Row, i64, fn(&Row) -> i64>;

fn score(row: &Row) -> i64 {
    row.0
}

/// A batch as plain tuples, consolidated: what the operator means.
fn means<K: Ord + Clone, V: Ord + Clone>(batch: Batch<K, V>) -> Vec<(K, V, i64)> {
    batch
        .consolidate()
        .into_changes()
        .into_iter()
        .map(|c| (c.key, c.value, c.weight))
        .collect()
}

/// A [`TopK`] of `k` that has been shown `rows` in one batch, which is how a
/// pipeline's first step arrives.
fn loaded(k: usize, rows: &[(&'static str, i64, &'static str)]) -> Named {
    let mut top: Named = TopK::new(k, score);
    let mut batch = Batch::new();
    for (key, score, body) in rows {
        batch.insert(key, (*score, *body));
    }
    top.step(&batch);
    top
}

/// The keys a window publishes, in published order.
fn keys(window: &[(&'static str, Row)]) -> Vec<&'static str> {
    window.iter().map(|(key, _)| *key).collect()
}

// ---- Filter -------------------------------------------------------------

#[test]
fn a_filter_emits_only_the_changes_whose_value_passes() {
    let mut even = Filter::new(|v: &i64| v % 2 == 0);
    let mut batch = Batch::new();
    batch.insert("a", 2);
    batch.insert("b", 3);
    batch.retract("c", 4);
    assert_eq!(means(even.step(&batch)), vec![("a", 2, 1), ("c", 4, -1)]);
}

#[test]
fn a_filter_costs_its_batch_and_holds_nothing() {
    let mut all = Filter::new(|_: &i64| true);
    let mut batch = Batch::new();
    for key in 0..100 {
        batch.insert(key, key);
    }
    all.step(&batch);
    let first = all.work().rows();
    let mut one = Batch::new();
    one.insert(100, 100);
    all.step(&one);
    // The second step saw one change, so it cost about one change: a filter
    // that consulted what it had already passed would show it here.
    assert!(
        all.work().rows() - first <= 4,
        "a one-change step touched {} rows",
        all.work().rows() - first
    );
}

// ---- MapValue -----------------------------------------------------------

#[test]
fn a_map_rewrites_the_value_and_keeps_the_key_and_the_weight() {
    let mut lengths = MapValue::new(|v: &&'static str| v.len());
    let mut batch = Batch::new();
    batch.insert("a", "four");
    batch.retract("b", "seven..");
    assert_eq!(means(lengths.step(&batch)), vec![("a", 4, 1), ("b", 7, -1)]);
}

// ---- Distinct -----------------------------------------------------------

#[test]
fn distinct_publishes_a_doubly_arrived_pair_once() {
    let mut distinct = Distinct::new();
    let mut twice = Batch::new();
    twice.insert("a", "x");
    twice.insert("a", "x");
    assert_eq!(means(distinct.step(&twice)), vec![("a", "x", 1)]);

    // A third arrival is not news: the pair is already published.
    let mut again = Batch::new();
    again.insert("a", "x");
    assert_eq!(means(distinct.step(&again)), vec![]);
}

#[test]
fn distinct_retracts_only_when_the_last_of_a_pair_goes() {
    let mut distinct = Distinct::new();
    let mut twice = Batch::new();
    twice.insert("a", "x");
    twice.insert("a", "x");
    distinct.step(&twice);

    let mut one_goes = Batch::new();
    one_goes.retract("a", "x");
    assert_eq!(means(distinct.step(&one_goes)), vec![]);

    let mut last_goes = Batch::new();
    last_goes.retract("a", "x");
    assert_eq!(means(distinct.step(&last_goes)), vec![("a", "x", -1)]);
}

#[test]
fn distinct_reads_a_key_and_a_value_as_one_pair() {
    // Presence is of the row, not of the key: a key's second value is its
    // own arrival, and a retraction of the first leaves the second standing.
    let mut distinct = Distinct::new();
    let mut both = Batch::new();
    both.insert("a", "x");
    both.insert("a", "y");
    assert_eq!(
        means(distinct.step(&both)),
        vec![("a", "x", 1), ("a", "y", 1)]
    );

    let mut one_goes = Batch::new();
    one_goes.retract("a", "x");
    assert_eq!(means(distinct.step(&one_goes)), vec![("a", "x", -1)]);
}

// ---- CountBy ------------------------------------------------------------

#[test]
fn a_group_whose_count_changes_retracts_the_old_count_and_inserts_the_new() {
    // This is `Backend::unread_count` in the shape that costs the change:
    // the count is a row, so a count that moves is a row that moved.
    let mut unread = CountBy::new(|_: &&'static str, state: &&'static str| *state);
    let mut arrive = Batch::new();
    arrive.insert("p1", "unread");
    arrive.insert("p2", "unread");
    assert_eq!(means(unread.step(&arrive)), vec![("unread", 2, 1)]);

    let mut one_read = Batch::new();
    one_read.retract("p1", "unread");
    assert_eq!(
        means(unread.step(&one_read)),
        vec![("unread", 1, 1), ("unread", 2, -1)]
    );
}

#[test]
fn a_group_that_empties_emits_only_the_retraction() {
    let mut unread = CountBy::new(|_: &&'static str, state: &&'static str| *state);
    let mut arrive = Batch::new();
    arrive.insert("p1", "unread");
    unread.step(&arrive);

    let mut gone = Batch::new();
    gone.retract("p1", "unread");
    // No `insert(unread, 0)`: a group of nothing has no row, so there is
    // nothing to publish in its place.
    assert_eq!(means(unread.step(&gone)), vec![("unread", 1, -1)]);
}

#[test]
fn only_the_groups_a_batch_moves_are_mentioned() {
    let mut unread = CountBy::new(|_: &&'static str, state: &&'static str| *state);
    let mut arrive = Batch::new();
    arrive.insert("p1", "unread");
    arrive.insert("p2", "read");
    arrive.insert("p3", "saved");
    unread.step(&arrive);

    // One row moves from `unread` to `read`, so those two groups move. The
    // `saved` group is not mentioned: it is the collection the operator does
    // not pay for.
    let mut moved = Batch::new();
    moved.retract("p1", "unread");
    moved.insert("p1", "read");
    assert_eq!(
        means(unread.step(&moved)),
        vec![("read", 1, -1), ("read", 2, 1), ("unread", 1, -1)]
    );
}

// ---- TopK ---------------------------------------------------------------

#[test]
fn the_window_sorts_by_sort_key_and_breaks_a_tie_with_the_key() {
    // The key is the tie-break, so the order is total and the window is the
    // same whatever order the rows arrived in.
    let top = loaded(2, &[("b", 10, "b"), ("a", 10, "a"), ("c", 5, "c")]);
    assert_eq!(keys(&top.window()), vec!["c", "a"]);
}

#[test]
fn a_reversed_sort_key_puts_the_newest_first() {
    // Ascending is the only order the operator knows; newest-first is a
    // caller's sort key wrapped in `Reverse`.
    let mut newest = TopK::new(2, |row: &Row| std::cmp::Reverse(row.0));
    let mut batch = Batch::new();
    batch.insert("a", (1, "a"));
    batch.insert("b", (2, "b"));
    batch.insert("c", (3, "c"));
    batch.insert("d", (4, "d"));
    newest.step(&batch);
    assert_eq!(keys(&newest.window()), vec!["d", "c"]);
}

#[test]
fn an_update_is_applied_retractions_first_whatever_order_the_batch_lists_them() {
    let mut top = loaded(2, &[("a", 10, "a"), ("b", 20, "b"), ("c", 30, "c")]);
    assert_eq!(keys(&top.window()), vec!["a", "b"]);

    // The arrival is listed before the retraction it belongs to. Applied in
    // arrival order, the key would briefly hold two values at two places in
    // the order, and the retraction would take out the wrong one.
    let moved = Batch::from_changes(vec![
        Change {
            key: "a",
            value: (40, "a"),
            weight: 1,
        },
        Change {
            key: "a",
            value: (10, "a"),
            weight: -1,
        },
    ]);
    let out = top.step(&moved);
    assert_eq!(keys(&top.window()), vec!["b", "c"]);
    assert_eq!(means(out), vec![("a", (10, "a"), -1), ("c", (30, "c"), 1)]);
}

#[test]
fn a_row_outside_the_window_moves_in_when_a_windowed_row_leaves() {
    let mut top = loaded(2, &[("a", 10, "a"), ("b", 20, "b"), ("c", 30, "c")]);
    assert_eq!(keys(&top.window()), vec!["a", "b"]);

    let mut gone = Batch::new();
    gone.retract("b", (20, "b"));
    let out = top.step(&gone);

    assert_eq!(keys(&top.window()), vec!["a", "c"]);
    // `c` is emitted as an arrival although nothing about `c` changed: what
    // changed is the window it is now in. Holding every row is the whole
    // reason the operator can answer this at all.
    assert_eq!(means(out), vec![("b", (20, "b"), -1), ("c", (30, "c"), 1)]);
}

#[test]
fn a_value_change_inside_the_window_republishes_the_row() {
    let mut top = loaded(2, &[("a", 10, "first"), ("b", 20, "b"), ("c", 30, "c")]);

    // The sort key is unchanged, so the window's `(sort key, key)` set is
    // unchanged too: an operator that diffed that set would publish nothing
    // and leave the stale body on screen.
    let edited = Batch::from_changes(vec![
        Change {
            key: "a",
            value: (10, "first"),
            weight: -1,
        },
        Change {
            key: "a",
            value: (10, "second"),
            weight: 1,
        },
    ]);
    let out = top.step(&edited);

    assert_eq!(keys(&top.window()), vec!["a", "b"]);
    assert_eq!(top.window()[0].1, (10, "second"));
    assert_eq!(
        means(out),
        vec![("a", (10, "first"), -1), ("a", (10, "second"), 1)]
    );
}

#[test]
fn a_value_change_outside_the_window_emits_nothing() {
    let mut top = loaded(2, &[("a", 10, "a"), ("b", 20, "b"), ("c", 30, "first")]);
    let edited = Batch::from_changes(vec![
        Change {
            key: "c",
            value: (30, "first"),
            weight: -1,
        },
        Change {
            key: "c",
            value: (30, "second"),
            weight: 1,
        },
    ]);
    assert_eq!(means(top.step(&edited)), vec![]);
    assert_eq!(keys(&top.window()), vec!["a", "b"]);
}

#[test]
fn a_top_k_step_costs_the_batch_and_the_window_not_the_collection() {
    let k = 5;
    let held = 2_000_usize;
    let mut top: TopK<usize, Row, i64, fn(&Row) -> i64> = TopK::new(k, score);
    let mut load = Batch::new();
    for key in 0..held {
        load.insert(key, (key as i64, "row"));
    }
    top.step(&load);
    let loaded_at = top.work().rows();

    let mut one = Batch::new();
    one.retract(0, (0, "row"));
    top.step(&one);
    let step = top.work().rows() - loaded_at;

    // The bound `TopK::step` documents: three rows per change in the batch,
    // five per window row. The collection is not in it, and that is the
    // point — a step that rescanned the rows it holds would show 2,000 here.
    let bound = 3 * 1 + 5 * k as u64;
    assert!(
        step <= bound,
        "a one-change step touched {step} rows, over {bound}"
    );
    assert!(
        step < held as u64 / 10,
        "a one-change step touched {step} of {held} rows held"
    );
}

#[test]
fn a_window_of_none_publishes_nothing_but_still_holds_the_rows() {
    let mut top = loaded(0, &[("a", 10, "a"), ("b", 20, "b")]);
    assert_eq!(top.window(), vec![]);

    let mut gone = Batch::new();
    gone.retract("a", (10, "a"));
    assert_eq!(means(top.step(&gone)), vec![]);
    assert_eq!(top.window(), vec![]);
}

#[test]
fn a_batch_larger_than_the_collection_is_read_as_what_it_can_be() {
    let mut top = loaded(2, &[("a", 10, "a")]);
    // A retraction of a row that is not held is nothing to do; the arrivals
    // beside it still land.
    let mut mixed = Batch::new();
    mixed.retract("z", (99, "never held"));
    mixed.insert("b", (5, "b"));
    mixed.insert("c", (1, "c"));
    let out = top.step(&mixed);
    assert_eq!(keys(&top.window()), vec!["c", "b"]);
    assert_eq!(
        means(out),
        vec![("a", (10, "a"), -1), ("b", (5, "b"), 1), ("c", (1, "c"), 1)]
    );
}

#[test]
fn what_a_top_k_has_emitted_adds_up_to_the_window_it_publishes() {
    // The law's second line: `retained + step(d) == f(s + d)`. Add up every
    // batch the operator has ever emitted and it is the window, row for row,
    // at `+1` each — which is what a UI holding only the batches would show.
    let mut top: Named = TopK::new(2, score);
    let mut retained = Batch::new();

    let mut first = Batch::new();
    first.insert("a", (10, "a"));
    first.insert("b", (20, "b"));
    first.insert("c", (30, "c"));
    retained = retained.concat(top.step(&first));

    let mut second = Batch::new();
    second.retract("a", (10, "a"));
    retained = retained.concat(top.step(&second));

    let mut third = Batch::new();
    third.insert("d", (1, "d"));
    retained = retained.concat(top.step(&third));

    let mut published = Batch::new();
    for (key, value) in top.window() {
        published.insert(key, value);
    }
    assert_eq!(retained.consolidate(), published.consolidate());
    assert_eq!(keys(&top.window()), vec!["d", "b"]);
}
