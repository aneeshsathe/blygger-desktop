//! What each operator emits, on the cases the law's corollaries name.
//!
//! Every test here is `step(d) == diff(f(s), f(s + d))` on one concrete
//! history: the answer written out by hand, and the operator's batch
//! asserted against it. The property-based oracle generalises these over
//! random histories; these say in one sentence each what the
//! generalisation is about — above all for [`Ordered`], where a wrong
//! answer is still a plausible-looking list, so the cases that tell a
//! correct operator from a convincing one are named rather than left to
//! chance.
//!
//! Three things the law cannot see have tests of their own here, because
//! each one has an operator that passes every law while being wrong:
//! `state_rows` coming back to zero (an operator can be output-correct for
//! ever while its state grows by an entry per edit), illegal input being
//! raised with nothing landing (a half-applied batch leaves the operator
//! and the collection disagreeing with nothing to say so), and a step's
//! cost measured from inside the element type rather than from the
//! operator's own account of itself.

use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::rc::Rc;

use crate::Illegal;
use crate::delta::{Batch, Delta};
use crate::ops::{
    ArgMax, CountBy, Filter, FlatMapKeys, Join, LeftJoin, MapValue, OrderChange, Ordered,
    ParamFilter, Side, Union, Which,
};
use crate::work::{Counted, Tally};

/// A row as [`Ordered`] sees it: the key it sorts by, and a body that can
/// change under an unchanged sort key.
type Row = (i64, &'static str);

/// An index over [`Row`]s keyed by name. The sort key is a function
/// pointer so a helper can name the type.
type Index = Ordered<&'static str, Row, i64, fn(&Row) -> i64>;

fn by_score(row: &Row) -> i64 {
    row.0
}

/// An index already shown `rows` in one batch, which is how a pipeline's
/// first step arrives.
fn index_of(rows: &[(&'static str, i64, &'static str)]) -> Index {
    let mut index: Index = Ordered::new(by_score);
    let mut batch = Batch::new();
    for (key, score, body) in rows {
        batch.arrive(*key, (*score, *body));
    }
    index
        .step(&batch)
        .expect("arrivals of rows that are not held are legal");
    index
}

/// The keys the index lists, in rank order.
fn keys(index: &Index) -> Vec<&'static str> {
    index
        .range(0..index.len())
        .into_iter()
        .map(|(key, _)| key)
        .collect()
}

/// A batch as plain tuples, canonical, which is what it means.
fn means<K: Ord + Clone, V: Clone + PartialEq>(
    batch: Batch<K, V>,
) -> Vec<(K, Option<V>, Option<V>)> {
    batch
        .canonical()
        .into_deltas()
        .into_iter()
        .map(|delta| (delta.key, delta.old, delta.new))
        .collect()
}

// ---- Filter -------------------------------------------------------------

#[test]
fn the_filter_table_turns_a_change_in_the_collection_into_a_change_in_the_view() {
    // The operator is the table: whether `old` passed and whether `new`
    // does decides which of the four changes the view sees.
    let mut big = Filter::new(|value: &i64| *value >= 10);
    let batch = Batch::from_deltas(vec![
        Delta::update("neither", 1, 2), // no, no
        Delta::update("joins", 1, 20),  // no, yes
        Delta::update("leaves", 20, 1), // yes, no
        Delta::update("stays", 20, 30), // yes, yes
    ]);
    assert_eq!(
        means(big.step(&batch)),
        vec![
            ("joins", None, Some(20)),
            ("leaves", Some(20), None),
            ("stays", Some(20), Some(30)),
        ]
    );
    assert_eq!(big.state_rows(), 0);
}

#[test]
fn a_row_that_stops_passing_is_a_departure_not_an_update() {
    // An unread row marked read leaves an unread-only view. A filter that
    // forwarded the update would leave a read row in the list.
    let mut unread = Filter::new(|state: &&'static str| *state == "unread");
    let mut batch = Batch::new();
    batch.update("p1", "unread", "read");
    assert_eq!(
        means(unread.step(&batch)),
        vec![("p1", Some("unread"), None)]
    );
}

#[test]
fn a_filter_passes_an_arrival_and_a_departure_through_as_themselves() {
    let mut all = Filter::new(|_: &i64| true);
    let batch = Batch::from_deltas(vec![Delta::arrive("a", 1), Delta::depart("b", 2)]);
    assert_eq!(
        means(all.step(&batch)),
        vec![("a", None, Some(1)), ("b", Some(2), None)]
    );
}

// ---- MapValue -----------------------------------------------------------

#[test]
fn a_map_rewrites_both_sides_and_keeps_which_change_it_is() {
    let mut lengths = MapValue::new(|value: &&'static str| value.len());
    let batch = Batch::from_deltas(vec![
        Delta::arrive("a", "four"),
        Delta::depart("b", "sevenes"),
        Delta::update("c", "four", "sevenes"),
    ]);
    assert_eq!(
        means(lengths.step(&batch)),
        vec![
            ("a", None, Some(4)),
            ("b", Some(7), None),
            ("c", Some(4), Some(7)),
        ]
    );
    assert_eq!(lengths.state_rows(), 0);
}

/// Mapping a post to its word count, when an edit did not change the
/// count: a rewrite that is not injective flattens the update, and the map
/// drops it rather than hand anyone a change of nothing.
///
/// [`Batch::canonical`] would drop it too, and that is not enough. A
/// step's output goes to the operator *downstream* verbatim, and an
/// ordered index handed a no-op update files the value again and reports
/// the rank dirty, so a list repaints a row that did not change. The
/// oracle's law (e) is the general statement — no duplicate keys and no
/// no-op delta — and this is its one real case by hand.
#[test]
fn a_rewrite_that_flattens_an_update_is_dropped_by_the_map() {
    let mut lengths = MapValue::new(|value: &&'static str| value.len());
    let mut batch = Batch::new();
    batch.update("a", "spot", "stop");
    assert!(
        lengths.step(&batch).is_empty(),
        "four letters either way, so nothing changed"
    );

    // An update the rewrite does not flatten is still one change.
    let mut batch = Batch::new();
    batch.update("a", "spot", "stopped");
    assert_eq!(means(lengths.step(&batch)), vec![("a", Some(4), Some(7))]);
}

// ---- FlatMapKeys --------------------------------------------------------

/// A post as the hopper view sees it: the hoppers it is in, and a body, so
/// a value change and a group change can be told apart.
type Post = (Vec<&'static str>, &'static str);

/// The hoppers a post is in: the groups it belongs to at once.
type HoppersOf = fn(&&'static str, &Post) -> Vec<&'static str>;

fn hoppers_of(_: &&'static str, post: &Post) -> Vec<&'static str> {
    post.0.clone()
}

fn by_hopper() -> FlatMapKeys<&'static str, HoppersOf> {
    FlatMapKeys::new(hoppers_of)
}

#[test]
fn a_row_leaving_one_group_and_joining_another_is_a_departure_and_an_arrival() {
    // The groups a row is leaving come from the delta's `old`: with only
    // the new value there would be no way to say which hopper the post was
    // taken out of.
    let mut view = by_hopper();
    let was: Post = (vec!["reading"], "body");
    let now: Post = (vec!["done"], "body");
    let mut batch = Batch::new();
    batch.update("p1", was.clone(), now.clone());
    assert_eq!(
        means(view.step(&batch)),
        vec![
            (("done", "p1"), None, Some(now)),
            (("reading", "p1"), Some(was), None),
        ]
    );
    assert_eq!(view.state_rows(), 0);
}

#[test]
fn a_row_that_stays_in_a_group_is_an_update_in_that_group() {
    let mut view = by_hopper();
    let was: Post = (vec!["a", "b"], "first");
    let now: Post = (vec!["b", "c"], "second");
    let mut batch = Batch::new();
    batch.update("p1", was.clone(), now.clone());
    assert_eq!(
        means(view.step(&batch)),
        vec![
            (("a", "p1"), Some(was.clone()), None),
            (("b", "p1"), Some(was), Some(now.clone())),
            (("c", "p1"), None, Some(now)),
        ]
    );
}

#[test]
fn a_departing_row_leaves_every_group_it_was_in() {
    let mut view = by_hopper();
    let was: Post = (vec!["a", "b"], "body");
    let mut batch = Batch::new();
    batch.depart("p1", was.clone());
    assert_eq!(
        means(view.step(&batch)),
        vec![
            (("a", "p1"), Some(was.clone()), None),
            (("b", "p1"), Some(was), None),
        ]
    );
}

#[test]
fn a_group_named_twice_is_one_group() {
    let mut view = FlatMapKeys::new(|_: &&'static str, _: &i64| vec!["reading", "reading"]);
    let mut batch = Batch::new();
    batch.arrive("p1", 1);
    assert_eq!(
        means(view.step(&batch)),
        vec![(("reading", "p1"), None, Some(1))]
    );
}

// ---- CountBy ------------------------------------------------------------

/// Which state a row is in: the group a count is kept per.
type StateOf = fn(&&'static str, &&'static str) -> &'static str;

fn state_of(_: &&'static str, state: &&'static str) -> &'static str {
    state
}

/// Counts rows by the state each one is in.
fn by_state() -> CountBy<&'static str, StateOf> {
    CountBy::new(state_of)
}

#[test]
fn a_group_whose_count_changes_emits_an_update_of_the_count() {
    // `Backend::unread_count` in the shape that costs the change: the count
    // is a row, so a count that moves is a row that moved.
    let mut counts = by_state();
    let mut arrive = Batch::new();
    arrive.arrive("p1", "unread");
    arrive.arrive("p2", "unread");
    assert_eq!(
        means(counts.step(&arrive).expect("arrivals are legal")),
        vec![("unread", None, Some(2))]
    );

    let mut read = Batch::new();
    read.update("p1", "unread", "read");
    assert_eq!(
        means(counts.step(&read).expect("an update is legal")),
        vec![("read", None, Some(1)), ("unread", Some(2), Some(1))]
    );
}

#[test]
fn a_group_that_empties_departs_rather_than_holding_zero() {
    let mut counts = by_state();
    let mut arrive = Batch::new();
    arrive.arrive("p1", "unread");
    counts.step(&arrive).expect("an arrival is legal");

    let mut gone = Batch::new();
    gone.depart("p1", "unread");
    assert_eq!(
        means(counts.step(&gone).expect("a departure is legal")),
        vec![("unread", Some(1), None)]
    );
    assert_eq!(counts.count(&"unread"), None);
}

#[test]
fn only_the_groups_a_batch_moves_are_mentioned() {
    let mut counts = by_state();
    let mut arrive = Batch::new();
    arrive.arrive("p1", "unread");
    arrive.arrive("p2", "read");
    arrive.arrive("p3", "saved");
    counts.step(&arrive).expect("arrivals are legal");

    // One row moves, so two groups move. `saved` is the collection the
    // operator does not pay for, and it is not mentioned.
    let mut moved = Batch::new();
    moved.update("p1", "unread", "read");
    assert_eq!(
        means(counts.step(&moved).expect("an update is legal")),
        vec![("read", Some(1), Some(2)), ("unread", Some(1), None)]
    );
}

#[test]
fn a_row_that_stays_in_its_group_moves_no_count() {
    let mut counts = by_state();
    let mut arrive = Batch::new();
    arrive.arrive("p1", "unread");
    counts.step(&arrive).expect("an arrival is legal");

    let mut edited = Batch::new();
    edited.update("p1", "unread", "unread");
    assert!(counts.step(&edited).expect("an update is legal").is_empty());
}

#[test]
fn a_count_that_would_go_below_zero_is_illegal_and_moves_nothing() {
    let mut counts = by_state();
    let mut arrive = Batch::new();
    arrive.arrive("p1", "unread");
    counts.step(&arrive).expect("an arrival is legal");

    // Two departures where one row is held: the operator was asked to take
    // out a row it was never given.
    let mut too_many = Batch::new();
    too_many.depart("p1", "unread");
    too_many.depart("p2", "unread");
    assert_eq!(counts.step(&too_many), Err(Illegal::CountBelowZero));
    assert_eq!(counts.count(&"unread"), Some(1));
    assert_eq!(counts.state_rows(), 1);
}

#[test]
fn a_count_by_raises_an_empty_delta_and_moves_nothing() {
    let mut counts = by_state();
    let batch = Batch::from_deltas(vec![
        Delta::arrive("p1", "unread"),
        Delta {
            key: "p2",
            old: None,
            new: None,
        },
    ]);
    assert_eq!(counts.step(&batch), Err(Illegal::EmptyDelta("p2")));
    assert_eq!(counts.state_rows(), 0);
}

#[test]
fn a_count_bys_state_comes_back_to_zero_when_the_whole_collection_departs() {
    let mut counts = by_state();
    let mut arrive = Batch::new();
    arrive.arrive("p1", "unread");
    arrive.arrive("p2", "read");
    counts.step(&arrive).expect("arrivals are legal");
    assert_eq!(counts.state_rows(), 2);

    let mut gone = Batch::new();
    gone.depart("p1", "unread");
    gone.depart("p2", "read");
    counts.step(&gone).expect("departures are legal");
    assert_eq!(counts.state_rows(), 0);
}

// ---- Ordered: point 1, the sort key carries the order -------------------

#[test]
fn the_key_only_settles_rows_whose_sort_key_is_really_equal() {
    // `b` and `a` share a score, so the key decides between them and
    // nothing else does.
    let index = index_of(&[("b", 10, "b"), ("a", 10, "a"), ("c", 5, "c")]);
    assert_eq!(keys(&index), vec!["c", "a", "b"]);
}

#[test]
fn a_caller_puts_the_whole_order_in_the_sort_key() {
    // The reading list is newest first, and breaks ties *descending* by
    // subscription and remote id (`blyg_core::order::reading_cmp_at`). The
    // caller spells that out in the sort key; an operator that tie-broke on
    // its own ascending key would list genuine ties backwards.
    type Key = Reverse<(&'static str, &'static str)>;
    let mut index: Ordered<&'static str, (&'static str, &'static str), Key, _> =
        Ordered::new(|row: &(&'static str, &'static str)| Reverse((row.0, row.1)));
    let mut batch = Batch::new();
    batch.arrive("x", ("2026-11-28", "sub-a"));
    batch.arrive("y", ("2026-11-28", "sub-b"));
    batch.arrive("z", ("2026-11-27", "sub-a"));
    index.step(&batch).expect("arrivals are legal");

    let listed: Vec<&str> = index
        .range(0..index.len())
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    assert_eq!(listed, vec!["y", "x", "z"]);
}

// ---- Ordered: point 2, the stored sort key ------------------------------

#[test]
fn a_row_is_taken_out_of_the_place_it_was_filed_under() {
    // An `F` that answers differently every time it is called: the index
    // must read the sort key it stored, not one it recomputes, or the row
    // it removes is not the row that is there and a ghost is left behind.
    let calls = Cell::new(0i64);
    let mut index: Ordered<&'static str, &'static str, i64, _> =
        Ordered::new(|_: &&'static str| {
            calls.set(calls.get() + 1);
            calls.get()
        });

    let mut arrive = Batch::new();
    arrive.arrive("a", "first");
    index.step(&arrive).expect("an arrival is legal");

    let mut moved = Batch::new();
    moved.update("a", "first", "second");
    index.step(&moved).expect("an update is legal");
    assert_eq!(index.len(), 1);
    assert_eq!(index.state_rows(), 1);

    let mut gone = Batch::new();
    gone.depart("a", "second");
    index.step(&gone).expect("a departure is legal");
    assert_eq!(index.len(), 0);
    assert_eq!(index.state_rows(), 0);
    assert!(index.at(0).is_none());
}

// ---- Ordered: point 3, a value change where the row sits ----------------

#[test]
fn a_value_change_that_leaves_the_sort_key_alone_still_dirties_the_rank() {
    let mut index = index_of(&[("a", 10, "first"), ("b", 20, "b"), ("c", 30, "c")]);
    let mut edited = Batch::new();
    edited.update("a", (10, "first"), (10, "second"));
    let change = index.step(&edited).expect("an update is legal");

    // An implementation that worked its output out by diffing the
    // `(sort key, key)` order would report nothing here and leave the stale
    // body on screen.
    assert_eq!(change, OrderChange::new(Some(0..1), 3, 3));
    assert!(!change.is_empty());
    assert_eq!(index.at(0).map(|(_, value)| *value), Some((10, "second")));
    assert_eq!(keys(&index), vec!["a", "b", "c"]);
}

#[test]
fn a_row_that_moves_dirties_the_ranks_between_its_two_places() {
    let mut index = index_of(&[("a", 10, "a"), ("b", 20, "b"), ("c", 30, "c")]);
    let mut moved = Batch::new();
    moved.update("a", (10, "a"), (25, "a"));
    let change = index.step(&moved).expect("an update is legal");

    assert_eq!(keys(&index), vec!["b", "a", "c"]);
    // Ranks 0 and 1 swapped occupants; rank 2 still holds `c`.
    assert_eq!(change, OrderChange::new(Some(0..2), 3, 3));
}

#[test]
fn a_departure_shifts_every_rank_after_it() {
    let mut index = index_of(&[("a", 10, "a"), ("b", 20, "b"), ("c", 30, "c")]);
    let mut gone = Batch::new();
    gone.depart("b", (20, "b"));
    let change = index.step(&gone).expect("a departure is legal");

    assert_eq!(keys(&index), vec!["a", "c"]);
    assert_eq!(change, OrderChange::new(Some(1..3), 3, 2));
    assert_eq!(index.rank(&"c"), Some(1));
}

// ---- Ordered: point 4, answers without a scan ---------------------------

#[test]
fn at_and_rank_and_range_answer_without_a_scan() {
    // Counted from inside the element: `Ord::cmp`, `PartialEq::eq` and
    // `Clone::clone` on the key and the sort key bump a shared tally,
    // whatever the operator says about itself.
    let held = 2048_u32;
    let tally = Tally::new();
    let sort_tally = Rc::clone(&tally);
    let mut index: Ordered<Counted<u32>, (u32, &'static str), Counted<u32>, _> =
        Ordered::new(move |row: &(u32, &'static str)| Counted::new(row.0, &sort_tally));

    let mut load = Batch::new();
    for key in 0..held {
        load.arrive(Counted::new(key, &tally), (key, "row"));
    }
    index.step(&load).expect("arrivals are legal");
    assert_eq!(index.len(), held as usize);

    // The bounds are a few multiples of `log2(2048) == 11`, which is what
    // these answers cost: as measured, 12 comparisons for `at`, 26 for
    // `rank` and 74 for a five-row `range`. A scan would be in the
    // thousands, and the headroom is there so a change to `BTreeMap`'s node
    // size moves the figures without moving the claim.
    tally.reset();
    assert_eq!(index.at(1000).map(|(_, value)| value.0), Some(1000));
    let at = tally.compares();
    assert!(at <= 64, "`at` compared {at} of {held} rows");

    tally.reset();
    assert_eq!(index.rank(&Counted::new(1000, &tally)), Some(1000));
    let rank = tally.compares();
    assert!(rank <= 64, "`rank` compared {rank} of {held} rows");

    tally.reset();
    assert_eq!(index.range(1000..1005).len(), 5);
    let range = tally.compares();
    assert!(
        range <= 5 * 64,
        "a five-row `range` compared {range} of {held} rows"
    );
}

#[test]
fn a_step_costs_the_batch_and_a_logarithm_not_the_collection() {
    let held = 2048_u32;
    let tally = Tally::new();
    let sort_tally = Rc::clone(&tally);
    let mut index: Ordered<Counted<u32>, (u32, &'static str), Counted<u32>, _> =
        Ordered::new(move |row: &(u32, &'static str)| Counted::new(row.0, &sort_tally));

    let mut load = Batch::new();
    for key in 0..held {
        load.arrive(Counted::new(key, &tally), (key, "row"));
    }
    index.step(&load).expect("arrivals are legal");

    tally.reset();
    let before = index.work().rows();
    let mut one = Batch::new();
    one.depart(Counted::new(0, &tally), (0, "row"));
    index.step(&one).expect("a departure is legal");

    // A couple of `BTreeMap` descents and two binary searches: 33
    // comparisons and one clone, as measured, against 2048 rows held. A
    // step that rescanned what it holds would compare thousands.
    //
    // What this cannot see is the `memmove` that `Vec::remove` does to the
    // tail of the order — it neither compares nor clones. That cost is
    // `O(n)` and `Ordered`'s doc comment says so; this test is about the
    // comparisons and the clones, and claims nothing else.
    let compares = tally.compares();
    assert!(
        compares <= 128,
        "a one-delta step compared {compares} of {held} rows"
    );
    assert!(
        tally.clones() <= 8,
        "a one-delta step cloned {} elements",
        tally.clones()
    );
    // And what the operator says about itself, for the same step: the
    // delta read twice, the row taken out, and the place it left.
    assert_eq!(index.work().rows() - before, 4);
}

// ---- Ordered: point 5, the edges ---------------------------------------

#[test]
fn an_empty_index_answers_nothing() {
    let index = index_of(&[]);
    assert_eq!(index.len(), 0);
    assert!(index.is_empty());
    assert!(index.at(0).is_none());
    assert_eq!(index.rank(&"a"), None);
    assert!(index.range(0..10).is_empty());
}

#[test]
fn a_step_over_an_empty_index_that_adds_nothing_reports_nothing() {
    let mut index = index_of(&[]);
    let change = index.step(&Batch::new()).expect("an empty batch is legal");
    assert_eq!(change, OrderChange::new(None, 0, 0));
    assert!(change.is_empty());
}

#[test]
fn a_single_row_sits_at_rank_zero() {
    let index = index_of(&[("a", 10, "a")]);
    assert_eq!(index.len(), 1);
    assert_eq!(index.rank(&"a"), Some(0));
    assert_eq!(index.at(0).map(|(key, _)| *key), Some("a"));
    assert_eq!(index.range(0..1).len(), 1);
}

#[test]
fn a_batch_larger_than_the_collection_lands_whole() {
    let mut index = index_of(&[("a", 10, "a")]);
    let mut bigger = Batch::new();
    bigger.arrive("b", (5, "b"));
    bigger.arrive("c", (1, "c"));
    let change = index.step(&bigger).expect("arrivals are legal");

    assert_eq!(keys(&index), vec!["c", "b", "a"]);
    assert_eq!(change, OrderChange::new(Some(0..3), 1, 3));
}

#[test]
fn a_batch_that_changes_nothing_touches_no_state() {
    let mut index = index_of(&[("a", 10, "a"), ("b", 20, "b")]);
    let mut same = Batch::new();
    same.update("a", (10, "a"), (10, "a"));
    let change = index.step(&same).expect("an update is legal");

    assert_eq!(change, OrderChange::new(None, 2, 2));
    assert!(change.is_empty());
    assert_eq!(keys(&index), vec!["a", "b"]);
}

#[test]
fn a_range_past_the_end_is_cut_to_what_is_there() {
    // A list that last drew against a longer collection asks for a window
    // that no longer exists: it gets rows, not a panic.
    let index = index_of(&[("a", 10, "a")]);
    assert_eq!(index.range(0..50).len(), 1);
    assert!(index.range(50..60).is_empty());
}

// ---- Ordered: illegal input, with nothing landing -----------------------

/// An index of one row, and what it holds, so a test can show that a
/// refused batch left it alone.
fn one_row() -> (Index, Vec<&'static str>) {
    let index = index_of(&[("a", 10, "a")]);
    let held = keys(&index);
    (index, held)
}

#[test]
fn an_arrival_of_a_row_already_held_is_illegal_and_nothing_lands() {
    let (mut index, held) = one_row();
    let mut again = Batch::new();
    again.arrive("b", (5, "b"));
    again.arrive("a", (1, "again"));
    assert_eq!(index.step(&again), Err(Illegal::AlreadyHeld("a")));
    assert_eq!(keys(&index), held);
    assert_eq!(index.state_rows(), 1);
}

#[test]
fn a_departure_of_a_row_that_is_not_held_is_illegal_and_nothing_lands() {
    let (mut index, held) = one_row();
    let mut gone = Batch::new();
    gone.arrive("b", (5, "b"));
    gone.depart("z", (99, "never held"));
    assert_eq!(index.step(&gone), Err(Illegal::NotHeld("z")));
    assert_eq!(keys(&index), held);
    assert_eq!(index.state_rows(), 1);
}

#[test]
fn an_old_value_that_is_not_the_one_held_is_illegal_and_nothing_lands() {
    let (mut index, held) = one_row();
    let mut stale = Batch::new();
    stale.update("a", (10, "stale"), (10, "new"));
    assert_eq!(index.step(&stale), Err(Illegal::StaleOld("a")));
    assert_eq!(keys(&index), held);
    assert_eq!(index.state_rows(), 1);
}

#[test]
fn an_empty_delta_is_illegal_and_nothing_lands() {
    let (mut index, held) = one_row();
    let batch = Batch::from_deltas(vec![
        Delta::arrive("b", (5, "b")),
        Delta {
            key: "c",
            old: None,
            new: None,
        },
    ]);
    assert_eq!(index.step(&batch), Err(Illegal::EmptyDelta("c")));
    assert_eq!(keys(&index), held);
    assert_eq!(index.state_rows(), 1);
}

#[test]
fn a_batch_is_checked_against_itself_as_well_as_against_what_is_held() {
    // A row departing and coming back in one batch is legal; the same row
    // arriving twice is not, and no state has moved when it is refused.
    let mut index = index_of(&[("a", 10, "a")]);
    let there_and_back = Batch::from_deltas(vec![
        Delta::depart("a", (10, "a")),
        Delta::arrive("a", (20, "again")),
    ]);
    index.step(&there_and_back).expect("depart then arrive");
    assert_eq!(index.at(0).map(|(_, value)| *value), Some((20, "again")));

    let twice = Batch::from_deltas(vec![
        Delta::depart("a", (20, "again")),
        Delta::arrive("a", (30, "once")),
        Delta::arrive("a", (40, "twice")),
    ]);
    assert_eq!(index.step(&twice), Err(Illegal::AlreadyHeld("a")));
    assert_eq!(index.at(0).map(|(_, value)| *value), Some((20, "again")));
}

// ---- Ordered: the state it holds ---------------------------------------

#[test]
fn an_indexs_state_comes_back_to_zero_when_the_whole_collection_departs() {
    let mut index = index_of(&[("a", 10, "a"), ("b", 20, "b"), ("c", 30, "c")]);
    assert_eq!(index.state_rows(), 3);
    assert_eq!(index.len(), index.state_rows());

    let mut gone = Batch::new();
    gone.depart("a", (10, "a"));
    gone.depart("b", (20, "b"));
    gone.depart("c", (30, "c"));
    let change = index.step(&gone).expect("departures are legal");

    assert_eq!(change, OrderChange::new(Some(0..3), 3, 0));
    assert_eq!(index.len(), 0);
    // The order holds the same rows as the index, so a ghost left behind by
    // a removal shows up here.
    assert_eq!(index.state_rows(), 0);
}

#[test]
fn an_index_holds_one_row_per_key_however_often_it_is_edited() {
    let mut index = index_of(&[("a", 1, "v1")]);
    for version in 2..40 {
        let mut edit = Batch::new();
        edit.update("a", (version - 1, "v1"), (version, "v1"));
        index.step(&edit).expect("an update is legal");
    }
    assert_eq!(index.len(), 1);
    assert_eq!(index.state_rows(), 1);
}

// ---- Join ---------------------------------------------------------------

/// A reading row: the blyg it came from, and its title.
type ReadRow = (&'static str, &'static str);

/// The join key of a reading row is the blyg it came from.
fn blyg_of_row(_: &&'static str, row: &ReadRow) -> &'static str {
    row.0
}

/// The join key of a subscription is its own key: subscriptions are keyed
/// by blyg. A join does not require the key and the join key to differ on
/// both sides, and this is the shape the real one has.
fn blyg_of_sub(key: &&'static str, _: &&'static str) -> &'static str {
    key
}

type RowKey = fn(&&'static str, &ReadRow) -> &'static str;
type SubKey = fn(&&'static str, &&'static str) -> &'static str;

/// Reading rows joined against subscriptions, which is the join the
/// crate exists for: `is_l0` reads `subs`.
type Subscribed =
    Join<&'static str, ReadRow, &'static str, &'static str, &'static str, RowKey, SubKey>;

fn subscribed() -> Subscribed {
    Join::new(blyg_of_row as RowKey, blyg_of_sub as SubKey)
}

type SubscribedOrNot =
    LeftJoin<&'static str, ReadRow, &'static str, &'static str, &'static str, RowKey, SubKey>;

fn subscribed_or_not() -> SubscribedOrNot {
    LeftJoin::new(blyg_of_row as RowKey, blyg_of_sub as SubKey)
}

/// A batch of reading rows arriving.
fn rows(rows: &[(&'static str, &'static str, &'static str)]) -> Batch<&'static str, ReadRow> {
    let mut batch = Batch::new();
    for (key, blyg, title) in rows {
        batch.arrive(*key, (*blyg, *title));
    }
    batch
}

#[test]
fn a_join_pairs_one_delta_with_every_match_on_the_other_side() {
    // Two reading rows from one blyg, then the subscription to it
    // arriving: one delta, two pairs. A join written for the one-to-one
    // case is right until this happens.
    let mut join = subscribed();
    let mut subs = Batch::new();
    assert_eq!(
        means(
            join.step(&rows(&[("p1", "a", "one"), ("p2", "a", "two")]), &subs)
                .expect("arrivals")
        ),
        vec![]
    );

    subs.arrive("a", "full");
    assert_eq!(
        means(join.step(&Batch::new(), &subs).expect("a subscription")),
        vec![
            (("p1", "a"), None, Some((("a", "one"), "full"))),
            (("p2", "a"), None, Some((("a", "two"), "full"))),
        ]
    );
}

#[test]
fn a_row_leaving_retracts_every_pair_it_was_in() {
    let mut join = subscribed();
    let mut subs = Batch::new();
    subs.arrive("a", "full");
    join.step(&rows(&[("p1", "a", "one"), ("p2", "a", "two")]), &subs)
        .expect("arrivals");

    let mut gone = Batch::new();
    gone.depart("a", "full");
    assert_eq!(
        means(join.step(&Batch::new(), &gone).expect("a departure")),
        vec![
            (("p1", "a"), Some((("a", "one"), "full")), None),
            (("p2", "a"), Some((("a", "two"), "full")), None),
        ]
    );
    assert_eq!(join.state_rows(), 3, "two reading rows under one join key");
}

#[test]
fn both_sides_changing_in_one_batch_moves_a_pair_once() {
    // This is why `step` takes both batches rather than one per side. Each
    // side delivered on its own would publish the pair twice: once for the
    // row's new value against the subscription's old, and once the other
    // way round. One of those is a state that never existed, and law (e)
    // forbids two deltas on one key besides.
    let mut join = subscribed();
    let mut subs = Batch::new();
    subs.arrive("a", "full");
    join.step(&rows(&[("p1", "a", "one")]), &subs)
        .expect("arrivals");

    let mut moved = Batch::new();
    moved.update("p1", ("a", "one"), ("a", "renamed"));
    let mut levelled = Batch::new();
    levelled.update("a", "full", "titles");
    assert_eq!(
        means(join.step(&moved, &levelled).expect("both sides")),
        vec![(
            ("p1", "a"),
            Some((("a", "one"), "full")),
            Some((("a", "renamed"), "titles"))
        )]
    );
}

#[test]
fn a_row_that_changes_which_blyg_it_is_from_moves_to_another_pair() {
    let mut join = subscribed();
    let mut subs = Batch::new();
    subs.arrive("a", "full");
    subs.arrive("b", "titles");
    join.step(&rows(&[("p1", "a", "one")]), &subs)
        .expect("arrivals");

    let mut moved = Batch::new();
    moved.update("p1", ("a", "one"), ("b", "one"));
    assert_eq!(
        means(join.step(&moved, &Batch::new()).expect("a move")),
        vec![
            (("p1", "a"), Some((("a", "one"), "full")), None),
            (("p1", "b"), None, Some((("b", "one"), "titles"))),
        ]
    );
}

#[test]
fn a_join_raises_illegal_input_with_the_side_it_came_from_and_moves_nothing() {
    let mut join = subscribed();
    let mut subs = Batch::new();
    subs.arrive("a", "full");
    join.step(&rows(&[("p1", "a", "one")]), &subs)
        .expect("arrivals");

    let mut again = Batch::new();
    again.arrive("a", "full");
    assert_eq!(
        join.step(&Batch::new(), &again),
        Err(Illegal::AlreadyHeld(Side::Right("a")))
    );
    let mut stale = Batch::new();
    stale.update("p1", ("a", "wrong"), ("a", "two"));
    assert_eq!(
        join.step(&stale, &Batch::new()),
        Err(Illegal::StaleOld(Side::Left("p1")))
    );
    // Nothing landed: the pair is still the one it was.
    assert_eq!(
        join.left_rows().collect::<Vec<_>>(),
        vec![(&"p1", &("a", "one"))]
    );
    assert_eq!(join.right_rows().collect::<Vec<_>>(), vec![(&"a", &"full")]);
}

#[test]
fn a_joins_state_comes_back_to_zero_when_both_collections_depart() {
    let mut join = subscribed();
    let mut subs = Batch::new();
    subs.arrive("a", "full");
    join.step(&rows(&[("p1", "a", "one"), ("p2", "a", "two")]), &subs)
        .expect("arrivals");

    let mut rows_gone = Batch::new();
    rows_gone.depart("p1", ("a", "one"));
    rows_gone.depart("p2", ("a", "two"));
    let mut subs_gone = Batch::new();
    subs_gone.depart("a", "full");
    join.step(&rows_gone, &subs_gone).expect("departures");
    assert_eq!(
        join.state_rows(),
        0,
        "the bucket index has to empty with the rows, or it is a leak a law cannot see"
    );
}

// ---- LeftJoin -----------------------------------------------------------

#[test]
fn a_left_join_publishes_an_unmatched_row_and_takes_it_back_when_a_match_arrives() {
    let mut join = subscribed_or_not();
    assert_eq!(
        means(
            join.step(&rows(&[("p1", "a", "one")]), &Batch::new())
                .expect("an arrival")
        ),
        vec![(("p1", None), None, Some((("a", "one"), None)))]
    );

    let mut subs = Batch::new();
    subs.arrive("a", "full");
    assert_eq!(
        means(join.step(&Batch::new(), &subs).expect("a subscription")),
        vec![
            (("p1", None), Some((("a", "one"), None)), None),
            (("p1", Some("a")), None, Some((("a", "one"), Some("full")))),
        ]
    );
}

#[test]
fn a_left_join_gives_a_row_its_null_extension_back_when_the_last_match_leaves() {
    // The reading row is not in this batch at all, and two of the three
    // deltas are about it. This is the case a left join cannot reach by
    // looking only at the keys it was handed.
    let mut join = subscribed_or_not();
    let mut subs = Batch::new();
    subs.arrive("a", "full");
    join.step(&rows(&[("p1", "a", "one")]), &subs)
        .expect("arrivals");

    let mut gone = Batch::new();
    gone.depart("a", "full");
    assert_eq!(
        means(join.step(&Batch::new(), &gone).expect("a departure")),
        vec![
            (("p1", None), None, Some((("a", "one"), None))),
            (("p1", Some("a")), Some((("a", "one"), Some("full"))), None),
        ]
    );
}

// ---- Union --------------------------------------------------------------

#[test]
fn a_union_keeps_both_sides_when_they_hold_the_same_key() {
    // The whole design question. The key carries the side, so a key both
    // inputs hold is two rows in the output and neither hides the other:
    // the output of a union of two collections of n rows has n + n rows,
    // which is what UNION ALL means.
    let mut both = Union::new();
    let mut left = Batch::new();
    left.arrive("p1", "from the hopper");
    let mut right = Batch::new();
    right.arrive("p1", "from the feed");
    assert_eq!(
        means(both.step(&left, &right)),
        vec![
            ((Which::Left, "p1"), None, Some("from the hopper")),
            ((Which::Right, "p1"), None, Some("from the feed")),
        ]
    );
    assert_eq!(both.state_rows(), 0, "a union holds nothing");

    // And one side's row leaving says nothing about the other's.
    let mut gone = Batch::new();
    gone.depart("p1", "from the hopper");
    assert_eq!(
        means(both.step(&gone, &Batch::new())),
        vec![((Which::Left, "p1"), Some("from the hopper"), None)]
    );
}

// ---- ArgMax -------------------------------------------------------------

/// A listed row: the row id it would be listed under, and how good a
/// version it is. `blyg-core`'s `listed`/`better` dedupe in one line.
type Listed = (&'static str, i64);

fn listed_as(_: &&'static str, row: &Listed) -> &'static str {
    row.0
}

fn how_good(_: &&'static str, row: &Listed) -> i64 {
    row.1
}

type ListedAs = fn(&&'static str, &Listed) -> &'static str;
type HowGood = fn(&&'static str, &Listed) -> i64;
type Best = ArgMax<&'static str, Listed, &'static str, i64, ListedAs, HowGood>;

fn best() -> Best {
    ArgMax::new(listed_as as ListedAs, how_good as HowGood)
}

#[test]
fn an_argmax_publishes_the_winner_of_each_group() {
    let mut best = best();
    let batch = Batch::from_deltas(vec![
        Delta::arrive("v1", ("post", 1)),
        Delta::arrive("v2", ("post", 3)),
        Delta::arrive("v3", ("other", 2)),
    ]);
    assert_eq!(
        means(best.step(&batch).expect("arrivals")),
        vec![
            ("other", None, Some(("v3", ("other", 2)))),
            ("post", None, Some(("v2", ("post", 3)))),
        ]
    );
    assert_eq!(best.winner(&"post"), Some(("v2", ("post", 3))));
    assert_eq!(best.state_rows(), 5, "three rows and two groups");
}

#[test]
fn an_argmax_changes_its_winner_when_a_row_that_was_losing_rises_past_it() {
    // The membership of the group does not change: one row's value does.
    // An argmax that recomputed a group only when the batch named its
    // winner publishes nothing here, and is wrong for ever after.
    let mut best = best();
    best.step(&Batch::from_deltas(vec![
        Delta::arrive("v1", ("post", 1)),
        Delta::arrive("v2", ("post", 3)),
    ]))
    .expect("arrivals");

    let mut risen = Batch::new();
    risen.update("v1", ("post", 1), ("post", 9));
    assert_eq!(
        means(best.step(&risen).expect("a loser rises")),
        vec![("post", Some(("v2", ("post", 3))), Some(("v1", ("post", 9))))]
    );
}

#[test]
fn an_argmax_breaks_a_tie_by_the_row_key_so_the_answer_does_not_depend_on_arrival() {
    // The tie-break *is* the specification. `blyg-core`'s dedupe keeps the
    // incumbent on a tie, and with a descending order that reads as "the
    // greatest key wins" — a statement about the state, not about who got
    // there first. So the same two rows give the same winner whichever
    // order they arrive in, which is what makes it a law at all.
    let one_then_two = {
        let mut best = best();
        best.step(&Batch::from_deltas(vec![Delta::arrive("v1", ("post", 5))]))
            .expect("one");
        best.step(&Batch::from_deltas(vec![Delta::arrive("v2", ("post", 5))]))
            .expect("two");
        best.winner(&"post")
    };
    let two_then_one = {
        let mut best = best();
        best.step(&Batch::from_deltas(vec![Delta::arrive("v2", ("post", 5))]))
            .expect("two");
        best.step(&Batch::from_deltas(vec![Delta::arrive("v1", ("post", 5))]))
            .expect("one");
        best.winner(&"post")
    };
    assert_eq!(one_then_two, two_then_one);
    assert_eq!(one_then_two, Some(("v2", ("post", 5))), "the greater key");
}

#[test]
fn an_argmax_group_departs_when_its_last_row_leaves() {
    let mut best = best();
    best.step(&Batch::from_deltas(vec![Delta::arrive("v1", ("post", 1))]))
        .expect("an arrival");
    assert_eq!(
        means(
            best.step(&Batch::from_deltas(vec![Delta::depart("v1", ("post", 1))]))
                .expect("a departure")
        ),
        vec![("post", Some(("v1", ("post", 1))), None)]
    );
    assert_eq!(best.state_rows(), 0, "and the group index empties with it");
}

#[test]
fn an_argmax_reparameterised_on_a_new_ordering_moves_only_the_winners_that_moved() {
    // Two groups, and the new ordering changes the winner of one. Law (g)
    // in one case: the batch is the difference between the two answers,
    // not the new answer.
    let mut best = best();
    best.step(&Batch::from_deltas(vec![
        Delta::arrive("v1", ("post", 1)),
        Delta::arrive("v2", ("post", 3)),
        Delta::arrive("v3", ("other", 2)),
    ]))
    .expect("arrivals");

    // Lowest wins instead of highest: the `post` group's winner changes,
    // the `other` group has one row and does not.
    fn worst(_: &&'static str, row: &Listed) -> i64 {
        -row.1
    }
    assert_eq!(
        means(best.reparameterise(worst as HowGood)),
        vec![("post", Some(("v2", ("post", 3))), Some(("v1", ("post", 1))))]
    );
}

// ---- ParamFilter --------------------------------------------------------

#[test]
fn a_parameterised_filter_publishes_the_view_its_predicate_names() {
    let mut keep: ParamFilter<&'static str, i64, fn(&i64) -> bool> =
        ParamFilter::new(|value: &i64| *value >= 10);
    let batch = Batch::from_deltas(vec![Delta::arrive("a", 20), Delta::arrive("b", 1)]);
    assert_eq!(
        means(keep.step(&batch).expect("arrivals")),
        vec![("a", None, Some(20))]
    );
    assert_eq!(
        keep.state_rows(),
        2,
        "it holds the rows it hid as well as the rows it published, which is \
         what a parameter change needs and what it costs"
    );
}

#[test]
fn a_new_predicate_emits_the_arrivals_and_departures_it_causes_and_nothing_else() {
    let mut keep: ParamFilter<&'static str, i64, fn(&i64) -> bool> =
        ParamFilter::new(|value: &i64| *value >= 10);
    keep.step(&Batch::from_deltas(vec![
        Delta::arrive("a", 20),
        Delta::arrive("b", 1),
        Delta::arrive("c", 30),
    ]))
    .expect("arrivals");

    // Now keep the ones under 25: `b` joins the view, `c` leaves it, and
    // `a` was in it and stays in it, so it is not mentioned.
    assert_eq!(
        means(keep.reparameterise(|value: &i64| *value < 25)),
        vec![("b", None, Some(1)), ("c", Some(30), None)]
    );
    // And asking again for the predicate in force moves nothing.
    assert_eq!(
        means(keep.reparameterise(|value: &i64| *value < 25)),
        vec![]
    );
}

#[test]
fn a_parameterised_filter_refuses_illegal_input_and_moves_nothing() {
    let mut keep: ParamFilter<&'static str, i64, fn(&i64) -> bool> =
        ParamFilter::new(|value: &i64| *value >= 10);
    keep.step(&Batch::from_deltas(vec![Delta::arrive("a", 20)]))
        .expect("an arrival");
    assert_eq!(
        keep.step(&Batch::from_deltas(vec![Delta::arrive("a", 30)])),
        Err(Illegal::AlreadyHeld("a"))
    );
    assert_eq!(keep.rows().collect::<Vec<_>>(), vec![(&"a", &20)]);
}

// ---- Ordered, reparameterised -------------------------------------------

#[test]
fn an_index_given_a_new_sort_key_republishes_the_order_and_dirties_what_moved() {
    let mut index = index_of(&[("a", 1, "one"), ("b", 2, "two"), ("c", 3, "three")]);
    let change = index.reparameterise(|row: &Row| -row.0);
    assert_eq!(keys(&index), vec!["c", "b", "a"]);
    assert_eq!(
        change.dirty(),
        Some(0..3),
        "a reversing sort key moves every rank"
    );
    assert_eq!((change.len_before(), change.len_after()), (3, 3));

    // The same key again moves nothing, and says so.
    let standing = index.reparameterise(|row: &Row| -row.0);
    assert_eq!(standing.dirty(), None);
}

// ---- re-keying: two input rows, and one output key ----------------------

#[test]
fn two_rows_in_one_group_keep_their_own_output_keys() {
    // The re-keying question, and the reason one delta per key is still
    // enough now that a re-keying operator is in the crate: `FlatMapKeys`
    // **adds** the group to the key rather than swapping the key for it,
    // so two posts in one hopper are two output keys and neither can hide
    // the other. `means` is the canonical form, so two rows here is also
    // the claim that nothing was composed away.
    let mut view = by_hopper();
    let one: Post = (vec!["reading"], "first");
    let two: Post = (vec!["reading"], "second");
    let mut batch = Batch::new();
    batch.arrive("p1", one.clone());
    batch.arrive("p2", two.clone());
    assert_eq!(
        means(view.step(&batch)),
        vec![
            (("reading", "p1"), None, Some(one)),
            (("reading", "p2"), None, Some(two)),
        ]
    );
}

#[test]
fn the_group_alone_could_not_be_the_key_and_canonical_is_where_it_would_show() {
    // The control for the test above: the same two rows under the group
    // alone, which is what a `FlatMapKeys` that published the group
    // instead of extending the key would emit. `canonical` keeps the first
    // `old` and the last `new` per key, so one of the two rows is simply
    // gone, and the batch that loses it is an ordinary one — no law could
    // see the loss, because the batch is self-consistent. This is the
    // multiplicity a weighted stream would have carried and a keyed delta
    // cannot, and `crate::delta`'s note on weights is the argument that
    // nothing in `ops.rs` asks for it.
    let one: Post = (vec!["reading"], "first");
    let two: Post = (vec!["reading"], "second");
    let projected: Batch<&'static str, Post> = Batch::from_deltas(vec![
        Delta::arrive("reading", one),
        Delta::arrive("reading", two.clone()),
    ]);
    assert_eq!(means(projected), vec![("reading", None, Some(two))]);
}

// ---- the table in `ops.rs`'s module docs, kept true of the file ---------

/// `ops.rs`'s own source, named at compile time rather than read by path:
/// a scan that reads a file by path quietly passes when the file moves,
/// and this one fails to compile instead. `oracle::independence_tests`
/// reads the model's source the same way.
const OPS: &str = include_str!("ops.rs");

/// A `pub struct` in `ops.rs` that is not an operator, so the table is not
/// asked to classify it. One entry, and it is a result type rather than a
/// thing with a `step`.
const NOT_OPERATORS: [&str; 1] = ["OrderChange"];

/// One row of the table in `ops.rs`'s module docs: the operator, the type
/// its step publishes, and how its output key is related to its input key.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Published {
    operator: String,
    publishes: String,
    rekeying: String,
}

/// The table, read out of the module docs. A row is a doc line beginning
/// `| [`, so the header and the separator are not rows.
fn published_keys(source: &str) -> Vec<Published> {
    source
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("//!"))
        .map(str::trim)
        .filter(|line| line.starts_with("| ["))
        .filter_map(|line| {
            let cells: Vec<&str> = line
                .trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().trim_matches('`'))
                .collect();
            let [operator, publishes, rekeying] = cells.as_slice() else {
                return None;
            };
            Some(Published {
                operator: operator
                    .trim_matches(|c| c == '[' || c == ']' || c == '`')
                    .into(),
                publishes: (*publishes).into(),
                rekeying: (*rekeying).into(),
            })
        })
        .collect()
}

/// Every `pub struct` declared in `ops.rs`: every operator, and the result
/// types [`NOT_OPERATORS`] names.
fn declared_structs(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| line.strip_prefix("pub struct "))
        .map(|rest| {
            rest.split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .collect()
}

/// `ops.rs` with its comments cut out, so a type the table names has to be
/// in a signature and not only in the table itself.
fn code_of(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether a published type is the shape its row's third column claims.
/// This is the whole argument of `crate::delta`'s note on weights, as
/// something the file can contradict.
fn shape_holds(rekeying: &str, publishes: &str) -> bool {
    match rekeying {
        // The input key, untouched: nothing is re-keyed, so nothing can
        // meet.
        "keeps" => publishes.starts_with("Batch<K, "),
        // The input key is still a component of the output key, so the
        // re-keying is injective and two input rows cannot land on one
        // output key.
        "extends" => publishes.starts_with("Batch<("),
        // An aggregate: one row per group *is* the answer, and the
        // multiplicity is in the value — a count, or the winning row's own
        // key. A `Batch<G, V>` here would be the hole, publishing one of a
        // group's rows with nothing to say which it was or that there was
        // another.
        "groups" => publishes == "Batch<G, u64>" || publishes.starts_with("Batch<G, (K,"),
        // Ranks rather than keys.
        "ranks" => publishes == "OrderChange",
        _ => false,
    }
}

#[test]
fn every_operator_says_what_key_it_publishes() {
    let classified: BTreeSet<String> = published_keys(OPS)
        .into_iter()
        .map(|row| row.operator)
        .collect();
    let declared: BTreeSet<String> = declared_structs(OPS)
        .into_iter()
        .filter(|name| !NOT_OPERATORS.contains(&name.as_str()))
        .collect();
    assert_eq!(
        classified, declared,
        "every operator in ops.rs is a row of the table in its module docs, naming the type it \
         publishes and how that output key is related to its input key. A new operator is the \
         one place `delta.rs`'s one-delta-per-key could start losing a row — a key that is a \
         projection of the input key has two input rows landing on it — so it answers the \
         question before anything is built on it"
    );
}

#[test]
fn a_published_key_is_the_shape_its_row_claims() {
    let code = code_of(OPS);
    let rows = published_keys(OPS);
    assert!(!rows.is_empty(), "the table has no rows at all");
    for row in rows {
        assert!(
            code.contains(&row.publishes),
            "the table says {} publishes `{}`, which is in no signature in ops.rs: the table \
             has drifted from the code, or the signature is wrapped over two lines",
            row.operator,
            row.publishes
        );
        assert!(
            shape_holds(&row.rekeying, &row.publishes),
            "the table calls {}'s `{}` a key that {}, and it is not that shape",
            row.operator,
            row.publishes,
            row.rekeying
        );
    }
}

#[test]
fn the_scan_catches_an_operator_that_is_not_in_the_table() {
    // Without this the two tests above pass just as well with a broken
    // matcher or an empty table.
    let planted = "//! | operator | publishes | re-keying |\n\
                   //! |---|---|---|\n\
                   //! | [`Filter`] | `Batch<K, V>` | keeps |\n\
                   pub struct Filter<F> {\n\
                   pub struct Project<K, G, F> {\n";
    assert_eq!(
        published_keys(planted),
        vec![Published {
            operator: "Filter".into(),
            publishes: "Batch<K, V>".into(),
            rekeying: "keeps".into(),
        }],
        "the header and the separator are not rows"
    );
    assert_eq!(declared_structs(planted), vec!["Filter", "Project"]);
}

#[test]
fn the_shape_check_refuses_a_group_that_cannot_say_which_row_won() {
    // The classification is checkable, not merely asserted: a projecting
    // key under either of the two words that promise no loss is refused.
    assert!(shape_holds("extends", "Batch<(G, K), V>"));
    assert!(!shape_holds("extends", "Batch<G, V>"));
    assert!(shape_holds("groups", "Batch<G, u64>"));
    assert!(shape_holds("groups", "Batch<G, (K, V)>"));
    assert!(!shape_holds("groups", "Batch<G, V>"));
    assert!(!shape_holds("keeps", "Batch<G, V>"));
    // And a word the table does not define is not a classification.
    assert!(!shape_holds("by group", "Batch<G, u64>"));
}
