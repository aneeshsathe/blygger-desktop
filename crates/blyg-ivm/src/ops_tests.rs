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
use std::rc::Rc;

use crate::Illegal;
use crate::delta::{Batch, Delta};
use crate::ops::{CountBy, Filter, FlatMapKeys, MapValue, OrderChange, Ordered};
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
