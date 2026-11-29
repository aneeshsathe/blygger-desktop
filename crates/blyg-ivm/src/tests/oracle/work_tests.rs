//! What a step costs, counted **inside the element type**.
//!
//! [`Work`](crate::work::Work) is what an operator says about itself, so
//! it is not evidence. [`Counted`] bumps a shared [`Tally`] from inside
//! `Ord::cmp`, `PartialEq::eq` and `Clone::clone`, so what is measured is
//! what the data structures really did. These tests use nothing else.
//!
//! # What is bounded here, and what is not
//!
//! The claim is about **comparisons and clones**, and the figures are read
//! at two collection sizes for the same batch, because a constant bound
//! cannot tell `O(k)` from `O(n)` in a small test world — a world of a
//! thousand rows satisfies "under ten thousand comparisons" whether the
//! step read one row or all of them.
//!
//! - The stateless operators and [`CountBy`] cost **exactly the same** for
//!   the same batch at a thousand rows and at a hundred thousand. They
//!   hold nothing, or hold one row per group and the groups do not grow
//!   with the collection, so the collection is not in the count at all.
//!   Measured: a filter's step is 0 comparisons and 2 clones at both
//!   sizes, a count's 7 and 2.
//! - [`Ordered`] costs the same number of **clones** at both sizes, and
//!   its comparisons grow with the **logarithm** of the collection: a
//!   `BTreeMap` lookup and a binary search. Equality would be the wrong
//!   law to state — `log2(100_000)` is not `log2(1_000)` — so the test
//!   measures three sizes a decade apart and asserts that the comparisons
//!   added by each decade are about the same, which a logarithm does and a
//!   linear scan does not (it would add ten times as many).
//!
//! **What is not bounded, and why that is acceptable.** `Ordered` keeps
//! its order in a sorted `Vec` so that a rank is an index, so an insert or
//! a removal shifts the tail with a `memmove`. That move neither compares
//! nor clones, so **neither counter sees it**, and no test here claims
//! `Ordered::step` is sublinear in the size of the collection — it is not.
//! `ops.rs` point 4 says the same in the operator's own words. It is
//! accepted because the alternative is worse in the place it matters: a
//! reading list is a few thousand small `(sort key, key)` entries, a
//! `memmove` of those is a single cache-friendly block copy, and it
//! replaces a re-sort of the whole list on every change. An
//! order-statistic tree would make the moves logarithmic at the cost of an
//! allocation per row and a much slower `at`, and the `Vec` stays until a
//! measurement says otherwise.

use std::rc::Rc;

use crate::delta::{Batch, Delta};
use crate::ops::{ArgMax, CountBy, Filter, Join, LeftJoin, Ordered, ParamFilter, Union};
use crate::work::{Counted, Tally};

/// Collection sizes a decade apart. The two ends are the sizes the law is
/// stated at; the middle one is what tells a logarithm from a line.
const SMALL: u32 = 1_000;
const MIDDLE: u32 = 10_000;
const LARGE: u32 = 100_000;

/// A value with a sort slot and a body, so an edit can move a row or leave
/// it where it is.
type Pair = (u32, u32);

/// What one batch cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cost {
    compares: u64,
    clones: u64,
}

impl Cost {
    fn of(tally: &Rc<Tally>) -> Self {
        Self {
            compares: tally.compares(),
            clones: tally.clones(),
        }
    }
}

/// The change whose cost is measured.
#[derive(Clone, Copy, Debug)]
enum Change {
    /// A body edited where the row sits: no move at all.
    InPlace,
    /// A sort slot edited, so the row moves to the end.
    Move,
    /// One new row, in the middle: the `Vec::insert` whose `memmove` no
    /// counter sees.
    Arrive,
    /// One row leaves, from the middle.
    Depart,
}

/// An index of `n` rows, then one `change`, and what the change cost.
///
/// The rows arrive in ascending sort order, so every insert of the build
/// lands at the end: the build costs no `memmove`, which keeps it out of
/// the figure being compared.
fn ordered_cost(n: u32, change: Change) -> Cost {
    let tally = Tally::new();
    let sorting = Rc::clone(&tally);
    let mut index: Ordered<Counted<u32>, Pair, Counted<u32>, _> =
        Ordered::new(move |pair: &Pair| Counted::new(pair.0, &sorting));

    let mut build = Batch::new();
    for i in 0..n {
        build.arrive(Counted::new(i, &tally), (i, 0));
    }
    index.step(&build).expect("arrivals of rows not held");

    let mid = n / 2;
    let batch = Batch::from_deltas(vec![match change {
        Change::InPlace => Delta::update(Counted::new(mid, &tally), (mid, 0), (mid, 1)),
        Change::Move => Delta::update(Counted::new(mid, &tally), (mid, 0), (n + 1, 0)),
        Change::Arrive => Delta::arrive(Counted::new(n, &tally), (mid, 0)),
        Change::Depart => Delta::depart(Counted::new(mid, &tally), (mid, 0)),
    }]);

    tally.reset();
    index.step(&batch).expect("a legal change");
    Cost::of(&tally)
}

/// A count already shown `n` rows, then one row changing group.
fn count_cost(n: u32) -> Cost {
    let tally = Tally::new();
    let grouping = Rc::clone(&tally);
    let mut counts: CountBy<Counted<u32>, _> =
        CountBy::new(move |_key: &u32, value: &u32| Counted::new(value % 3, &grouping));

    let mut build = Batch::new();
    for i in 0..n {
        build.arrive(i, i);
    }
    counts.step(&build).expect("arrivals");

    tally.reset();
    counts
        .step(&Batch::from_deltas(vec![Delta::update(0, 0, 1)]))
        .expect("one row changes group");
    Cost::of(&tally)
}

/// A filter already shown `n` rows, then one row's value changing.
fn filter_cost(n: u32) -> Cost {
    let tally = Tally::new();
    let mut keep = Filter::new(|value: &Counted<u32>| value.value.is_multiple_of(2));

    let mut build = Batch::new();
    for i in 0..n {
        build.arrive(i, Counted::new(i, &tally));
    }
    keep.step(&build);

    let batch = Batch::from_deltas(vec![Delta::update(
        0u32,
        Counted::new(0, &tally),
        Counted::new(2, &tally),
    )]);
    tally.reset();
    keep.step(&batch);
    Cost::of(&tally)
}

/// A filter holds nothing, so the collection is not in the count: the same
/// batch costs *exactly* the same at a thousand rows and at a hundred
/// thousand.
#[test]
fn a_filters_step_costs_the_same_however_much_it_has_been_shown() {
    assert_eq!(filter_cost(SMALL), filter_cost(LARGE));
}

/// A count holds one row per group, and the groups do not grow with the
/// collection, so the same batch costs exactly the same at both sizes.
#[test]
fn a_counts_step_costs_the_batch_and_the_groups_not_the_collection() {
    assert_eq!(count_cost(SMALL), count_cost(LARGE));
}

/// The index's clones do not grow with the collection: a change clones the
/// row and the places it took, and nothing else, whether the index holds a
/// thousand rows or a hundred thousand.
#[test]
fn an_indexs_step_clones_the_change_not_the_collection() {
    for change in [
        Change::InPlace,
        Change::Move,
        Change::Arrive,
        Change::Depart,
    ] {
        let (small, large) = (ordered_cost(SMALL, change), ordered_cost(LARGE, change));
        assert_eq!(
            small.clones, large.clones,
            "{change:?}: {} clones at {SMALL} rows and {} at {LARGE}",
            small.clones, large.clones
        );
    }
}

/// Comparisons an index's step may make per bit of the collection's size.
///
/// A `BTreeMap` probe and a binary search are both `log2(n)` comparisons,
/// and a step makes a handful of each, so the figure to hold constant is
/// comparisons *divided by* `log2(n)` — not comparisons, which genuinely
/// grow. Measured at 1,000 / 10,000 / 100,000 rows:
///
/// | change | comparisons | per bit |
/// |---|---|---|
/// | in place | 62 / 73 / 112 | 6.2 / 5.2 / 6.6 |
/// | move | 86 / 105 / 150 | 8.6 / 7.5 / 8.8 |
/// | arrive | 93 / 138 / 161 | 9.3 / 9.9 / 9.5 |
/// | depart | 48 / 58 / 86 | 4.8 / 4.1 / 5.1 |
///
/// Twelve is a ceiling over all of them with room, and nowhere near a
/// step that read what it holds: a scan of a hundred thousand rows would
/// need about six thousand per bit.
const COMPARES_PER_BIT: u64 = 12;

/// The index's comparisons grow with the **logarithm** of the collection,
/// not with the collection.
///
/// Equality at two sizes is the wrong law here and the test says so
/// rather than weakening into a constant: `log2(100_000)` is not
/// `log2(1_000)`, so a correct index compares more at the larger size. The
/// claim that discriminates is the one above — comparisons per bit of
/// collection size, held at three sizes a decade apart. A step that
/// scanned what it holds would break it by three orders of magnitude at
/// the largest size while satisfying any constant chosen to fit the
/// smallest.
///
/// This says nothing about the element moves. See the module docs: the
/// `Vec::insert` behind `Change::Arrive` shifts half the collection and
/// neither counter can see it.
#[test]
fn an_indexs_step_compares_a_logarithm_not_the_collection() {
    for change in [
        Change::InPlace,
        Change::Move,
        Change::Arrive,
        Change::Depart,
    ] {
        for n in [SMALL, MIDDLE, LARGE] {
            let compares = ordered_cost(n, change).compares;
            let bits = u64::from(n.ilog2()) + 1;
            assert!(
                compares <= COMPARES_PER_BIT * bits,
                "{change:?} at {n} rows: {compares} comparisons, {bits} bits of \
                 collection, so {} per bit — over {COMPARES_PER_BIT}",
                compares / bits
            );
        }
        // And the two sizes the law is stated at, side by side: a hundred
        // times the collection costs under twice the comparisons.
        let (small, large) = (
            ordered_cost(SMALL, change).compares,
            ordered_cost(LARGE, change).compares,
        );
        assert!(
            large < small * 2,
            "{change:?}: {large} comparisons at {LARGE} rows against {small} at {SMALL}"
        );
    }
}

/// The figures the module docs quote, printed rather than asserted:
/// `cargo test -p blyg-ivm work_report -- --ignored --nocapture`.
#[test]
#[ignore = "a report, not a check (see the module docs)"]
fn work_report() {
    println!("filter  {SMALL}: {:?}", filter_cost(SMALL));
    println!("filter  {LARGE}: {:?}", filter_cost(LARGE));
    println!("count   {SMALL}: {:?}", count_cost(SMALL));
    println!("count   {LARGE}: {:?}", count_cost(LARGE));
    for change in [
        Change::InPlace,
        Change::Move,
        Change::Arrive,
        Change::Depart,
    ] {
        for n in [SMALL, MIDDLE, LARGE] {
            println!("ordered {change:?} {n}: {:?}", ordered_cost(n, change));
        }
    }
}

// ---- the relational operators -------------------------------------------

/// A join of `n` right rows, then **one** left row arriving that matches
/// `matches` of them. What that one arrival cost, and how many deltas it
/// published.
///
/// The right rows' join keys are distinct above `matches`, so the number
/// matched is set by the caller and the size of the collection is set
/// independently: that separation is the whole point, since a join's cost
/// is a function of both and only one of them is supposed to be in the
/// bound.
fn join_cost(n: u32, matches: u32) -> (Cost, usize) {
    let tally = Tally::new();
    let left_key = {
        let tally = Rc::clone(&tally);
        move |_key: &Counted<u32>, value: &u32| Counted::new(*value, &tally)
    };
    let right_key = {
        let tally = Rc::clone(&tally);
        move |_key: &Counted<u32>, value: &u32| Counted::new(*value, &tally)
    };
    let mut join: Join<Counted<u32>, u32, Counted<u32>, u32, Counted<u32>, _, _> =
        Join::new(left_key, right_key);

    let mut build = Batch::new();
    for i in 0..n {
        // Zero for the rows that are to be matched, and a distinct key
        // above zero for every other row.
        let key = if i < matches { 0 } else { i + 1 };
        build.arrive(Counted::new(i, &tally), key);
    }
    join.step(&Batch::new(), &build).expect("arrivals");

    let arrival = Batch::from_deltas(vec![Delta::arrive(Counted::new(0, &tally), 0)]);
    tally.reset();
    let out = join.step(&arrival, &Batch::new()).expect("one arrival");
    (Cost::of(&tally), out.len())
}

/// A left join of `n` right rows under one join key, then the **last** of
/// them leaving, with `lefts` left rows under that key. What the departure
/// cost, and how many deltas it published.
///
/// It is the left join's own hard case: the match count crosses zero, so
/// every left row under that key gets its null-extended copy back —
/// output nothing in the batch mentions.
fn left_join_cost(lefts: u32) -> (Cost, usize) {
    let tally = Tally::new();
    let left_key = {
        let tally = Rc::clone(&tally);
        move |_key: &Counted<u32>, value: &u32| Counted::new(*value, &tally)
    };
    let right_key = {
        let tally = Rc::clone(&tally);
        move |_key: &Counted<u32>, value: &u32| Counted::new(*value, &tally)
    };
    let mut join: LeftJoin<Counted<u32>, u32, Counted<u32>, u32, Counted<u32>, _, _> =
        LeftJoin::new(left_key, right_key);

    let mut build = Batch::new();
    for i in 0..lefts {
        build.arrive(Counted::new(i, &tally), 0);
    }
    let mut right = Batch::new();
    right.arrive(Counted::new(0, &tally), 0);
    join.step(&build, &right).expect("arrivals");

    let departure = Batch::from_deltas(vec![Delta::depart(Counted::new(0, &tally), 0)]);
    tally.reset();
    let out = join.step(&Batch::new(), &departure).expect("one departure");
    (Cost::of(&tally), out.len())
}

/// A winner per group already shown `n` rows in three groups, then **one
/// row that is not winning** edited in place. What that cost.
fn argmax_cost(n: u32) -> Cost {
    let tally = Tally::new();
    let group_of = {
        let tally = Rc::clone(&tally);
        move |_key: &Counted<u32>, value: &u32| Counted::new(value % 3, &tally)
    };
    let order_of = {
        let tally = Rc::clone(&tally);
        move |_key: &Counted<u32>, value: &u32| Counted::new(*value, &tally)
    };
    let mut winners: ArgMax<Counted<u32>, u32, Counted<u32>, Counted<u32>, _, _> =
        ArgMax::new(group_of, order_of);

    let mut build = Batch::new();
    for i in 0..n {
        build.arrive(Counted::new(i, &tally), i);
    }
    winners.step(&build).expect("arrivals");

    // Row 0 is the lowest of its group and stays the lowest: the group it
    // is in holds a third of the collection, and none of those rows but
    // its own winner may be read.
    let batch = Batch::from_deltas(vec![Delta::update(Counted::new(0, &tally), 0, 3)]);
    tally.reset();
    winners.step(&batch).expect("one row changes");
    Cost::of(&tally)
}

/// A parameterised filter already shown `n` rows, then one row's value
/// changing. What that cost.
fn param_filter_cost(n: u32) -> Cost {
    let tally = Tally::new();
    let mut keep: ParamFilter<Counted<u32>, u32, fn(&u32) -> bool> =
        ParamFilter::new(|value: &u32| value.is_multiple_of(2));

    let mut build = Batch::new();
    for i in 0..n {
        build.arrive(Counted::new(i, &tally), i);
    }
    keep.step(&build).expect("arrivals");

    let batch = Batch::from_deltas(vec![Delta::update(Counted::new(0, &tally), 0, 2)]);
    tally.reset();
    keep.step(&batch).expect("one row changes");
    Cost::of(&tally)
}

/// A parameterised filter already shown `n` rows, then asked for a
/// predicate that flips every one of them. What the parameter change cost.
fn param_filter_reparam_cost(n: u32) -> Cost {
    let tally = Tally::new();
    let mut keep: ParamFilter<Counted<u32>, u32, fn(&u32) -> bool> =
        ParamFilter::new(|value: &u32| value.is_multiple_of(2));

    let mut build = Batch::new();
    for i in 0..n {
        build.arrive(Counted::new(i, &tally), i);
    }
    keep.step(&build).expect("arrivals");

    tally.reset();
    keep.reparameterise(|value: &u32| !value.is_multiple_of(2));
    Cost::of(&tally)
}

/// The sort key an index can be handed another of: a boxed closure, which
/// is the shape a captured parameter takes.
type Resort = Box<dyn Fn(&Pair) -> Counted<u32>>;

/// An index of `n` rows, then a new sort key. What the parameter change
/// cost, and what it called dirty.
///
/// `scramble` is the whole reason this takes a flag. A key that *reverses*
/// the index leaves the rebuilt vector in one descending run, which
/// `sort` recognises and reverses in a linear pass — so reversing measures
/// the pass and not the sort. A multiplicative hash scrambles the order
/// and measures what the sort really costs.
fn ordered_reparam_cost(n: u32, scramble: bool) -> (Cost, Option<std::ops::Range<usize>>) {
    let tally = Tally::new();
    let ascending: Resort = {
        let tally = Rc::clone(&tally);
        Box::new(move |pair: &Pair| Counted::new(pair.0, &tally))
    };
    let mut index: Ordered<Counted<u32>, Pair, Counted<u32>, Resort> = Ordered::new(ascending);

    let mut build = Batch::new();
    for i in 0..n {
        build.arrive(Counted::new(i, &tally), (i, 0));
    }
    index.step(&build).expect("arrivals");

    let next: Resort = {
        let tally = Rc::clone(&tally);
        Box::new(move |pair: &Pair| {
            // Knuth's multiplicative constant: a cheap scramble, so the
            // rebuilt order is no run the sort can shortcut.
            let key = if scramble {
                pair.0.wrapping_mul(2_654_435_761)
            } else {
                u32::MAX - pair.0
            };
            Counted::new(key, &tally)
        })
    };
    tally.reset();
    let change = index.reparameterise(next);
    (Cost::of(&tally), change.dirty())
}

/// A union already handed `n` rows, then one delta. What that cost.
fn union_cost(n: u32) -> Cost {
    let tally = Tally::new();
    let mut both = Union::new();

    let mut build = Batch::new();
    for i in 0..n {
        build.arrive(Counted::new(i, &tally), i);
    }
    both.step(&build, &Batch::new());

    let batch = Batch::from_deltas(vec![Delta::update(Counted::new(0, &tally), 0, 2)]);
    tally.reset();
    both.step(&batch, &Batch::new());
    Cost::of(&tally)
}

/// Comparisons a join's step may make per bit of the collection's size,
/// for a delta with one match.
///
/// Two `BTreeMap` probes of the bucket index and two of the rows, give or
/// take, so the figure to hold constant is comparisons *divided by*
/// `log2(n)` — the same shape as the index's bound, and for the same
/// reason: a correct join compares more at a larger size. Measured with
/// one match at 1,000 / 10,000 / 100,000 right rows:
///
/// | | comparisons | per bit | clones |
/// |---|---|---|---|
/// | join | 20 / 24 / 28 | 2.0 / 1.7 / 1.6 | 10 / 10 / 10 |
///
/// Four is a ceiling over all of them with room, and nowhere near a step
/// that read what it holds: a scan of a hundred thousand rows would need
/// about six thousand per bit.
const JOIN_COMPARES_PER_BIT: u64 = 4;

/// A join's step costs **the rows it matches**, not the collections it
/// holds.
///
/// With one match, the same arrival costs the same number of clones at a
/// thousand right rows and at a hundred thousand, and its comparisons grow
/// with the logarithm of the collection. The rows under every other join
/// key are never read — which is the only bound a join can promise, and
/// the next test is what the promise leaves out.
#[test]
fn a_joins_step_costs_the_matches_not_the_collections() {
    let (small, large) = (join_cost(SMALL, 1), join_cost(LARGE, 1));
    assert_eq!(small.1, 1, "one match, one pair published");
    assert_eq!(large.1, 1);
    assert_eq!(
        small.0.clones, large.0.clones,
        "{} clones at {SMALL} right rows and {} at {LARGE}",
        small.0.clones, large.0.clones
    );
    for n in [SMALL, MIDDLE, LARGE] {
        let compares = join_cost(n, 1).0.compares;
        let bits = u64::from(n.ilog2()) + 1;
        assert!(
            compares <= JOIN_COMPARES_PER_BIT * bits,
            "a join at {n} right rows: {compares} comparisons, {bits} bits of \
             collection, so {} per bit — over {JOIN_COMPARES_PER_BIT}",
            compares / bits
        );
    }
    assert!(
        join_cost(LARGE, 1).0.compares < 2 * join_cost(SMALL, 1).0.compares,
        "a hundred times the collection costs under twice the comparisons"
    );
}

/// What the bound above does **not** cover: a join is never cheaper than
/// its output, and its output is the number of matches.
///
/// One delta matching sixteen rows publishes sixteen deltas and pays for
/// them. Said plainly because it is the one place in this crate where a
/// single input row can cost an unbounded amount of work, and no amount of
/// indexing changes it — the work is the answer. What the index buys is
/// that the rows it does *not* match are free, which is the test above.
///
/// Measured at 1,000 right rows, matching 1 / 2 / 4 / 8 / 16 of them:
/// 10 / 14 / 22 / 38 / 70 clones, which is `6 + 4m` — linear in the
/// matches, as the output is. The **comparisons** are 20 / 38 / 92 / 246 /
/// 604, which is not: the candidate pairs go into a `BTreeSet`, so there
/// is an `m log m` in the middle of an `m`-sized answer. It is left there
/// because the set is what makes a pair that both sides moved in one batch
/// appear once — law (e) — and because `m` is a match count, not a
/// collection size. A fan-out large enough for the logarithm to matter is
/// a different operator's problem.
#[test]
fn a_joins_step_costs_its_output_which_is_what_no_index_can_avoid() {
    let mut last = 0;
    for matches in [1, 2, 4, 8, 16] {
        let (cost, published) = join_cost(SMALL, matches);
        assert_eq!(
            published, matches as usize,
            "{matches} matches, {published} pairs published"
        );
        assert!(
            cost.clones >= u64::from(matches),
            "{matches} matches cost {} clones: at least one per pair published",
            cost.clones
        );
        assert!(
            cost.clones > last,
            "{matches} matches cost {} clones, {} matches cost {last} — the cost is \
             the output, so it has to grow",
            cost.clones,
            matches / 2
        );
        last = cost.clones;
    }
    // And linearly, not worse: sixteen matches cost under sixteen times
    // what one does, with the per-step overhead counted once.
    let (one, sixteen) = (join_cost(SMALL, 1).0, join_cost(SMALL, 16).0);
    assert!(
        sixteen.clones <= 16 * one.clones,
        "one match costs {} clones and sixteen cost {}",
        one.clones,
        sixteen.clones
    );
}

/// A left join's own hard case costs the left rows whose match count
/// crossed zero — again its output, and again nothing else.
///
/// The last right row under a join key leaving gives every left row under
/// that key its null-extended copy back. Those rows are not in the batch
/// at all, so the output is larger than the input by the number of them,
/// and the cost follows the output.
#[test]
fn a_left_joins_step_costs_the_rows_whose_match_count_crossed_zero() {
    for lefts in [1, 2, 4, 8] {
        let (cost, published) = left_join_cost(lefts);
        assert_eq!(
            published,
            2 * lefts as usize,
            "{lefts} pairs retracted and {lefts} null-extended rows published"
        );
        assert!(
            cost.clones >= u64::from(lefts),
            "{lefts} left rows cost {} clones",
            cost.clones
        );
    }
}

/// Comparisons an argmax's step may make per bit of the collection's size.
///
/// Measured with one non-winning row edited in place, in a collection of
/// three groups, at 1,000 / 10,000 / 100,000 rows:
///
/// | | comparisons | per bit | clones |
/// |---|---|---|---|
/// | argmax | 78 / 109 / 130 | 7.8 / 7.8 / 7.6 | 9 / 9 / 9 |
///
/// Ten is a ceiling with room. The per-bit figure is flat across two
/// decades, which is the reading: the group holds a third of the
/// collection and the step reads a logarithm of it.
const ARGMAX_COMPARES_PER_BIT: u64 = 10;

/// A winner per group costs a logarithm, not the group.
///
/// The group the edited row is in holds a third of the collection, and the
/// step reads none of it but the winner: a `BTreeSet` walked to its right
/// edge, which is a logarithm. An argmax that recomputed the winner by
/// scanning the group would break this by three orders of magnitude at the
/// largest size while satisfying any constant chosen to fit the smallest.
#[test]
fn an_argmaxs_step_costs_a_logarithm_not_the_group() {
    for n in [SMALL, MIDDLE, LARGE] {
        let compares = argmax_cost(n).compares;
        let bits = u64::from(n.ilog2()) + 1;
        assert!(
            compares <= ARGMAX_COMPARES_PER_BIT * bits,
            "an argmax at {n} rows: {compares} comparisons, {bits} bits of collection, \
             so {} per bit — over {ARGMAX_COMPARES_PER_BIT}",
            compares / bits
        );
    }
    assert_eq!(
        argmax_cost(SMALL).clones,
        argmax_cost(LARGE).clones,
        "and the clones do not grow with the collection at all"
    );
}

/// Comparisons a parameterised filter's step may make per bit.
///
/// One probe of the landing table and one of the rows. Measured with one
/// row changing at 1,000 / 10,000 / 100,000 rows: 8 / 10 / 12
/// comparisons, 0.8 / 0.7 / 0.7 per bit, and 2 clones throughout. Two is
/// a ceiling with room.
const PARAM_FILTER_COMPARES_PER_BIT: u64 = 2;

/// A parameterised filter's step costs the batch and a lookup, not the
/// collection — which is what it holds, and the point worth measuring
/// about an operator whose state is the whole collection.
#[test]
fn a_parameterised_filters_step_costs_the_batch_and_a_lookup() {
    let (small, large) = (param_filter_cost(SMALL), param_filter_cost(LARGE));
    assert_eq!(
        small.clones, large.clones,
        "{} clones at {SMALL} rows and {} at {LARGE}",
        small.clones, large.clones
    );
    for n in [SMALL, MIDDLE, LARGE] {
        let compares = param_filter_cost(n).compares;
        let bits = u64::from(n.ilog2()) + 1;
        assert!(
            compares <= PARAM_FILTER_COMPARES_PER_BIT * bits,
            "a parameterised filter at {n} rows: {compares} comparisons, {bits} bits, \
             so {} per bit — over {PARAM_FILTER_COMPARES_PER_BIT}",
            compares / bits
        );
    }
}

/// A reparameterise is **one pass over the collection**, and that is the
/// honest bound: linear, never sublinear, and no worse than linear for a
/// filter or `n log n` for an index.
///
/// There is no incremental story to tell about a parameter change — every
/// row's answer can have changed — so the claim worth measuring is that
/// the pass happens once. Ten times the collection costs ten times as much
/// for a filter: 1,000 clones at 1,000 rows and 10,000 at 10,000, exactly
/// one per row. A quadratic implementation would cost a hundred times.
///
/// For the index it depends on the key, and that is worth saying because
/// the obvious measurement is the misleading one. A sort key that
/// **reverses** the index costs 1,999 comparisons at 1,000 rows and
/// 19,999 at 10,000 — linear, because the rebuilt vector is one descending
/// run and `sort` reverses such a run in a pass. Scramble the key with a
/// multiplicative hash and it costs 11,672 and 153,639: `n log n`, a
/// factor of 11.7 and 15.4 on the row count against the 2.0 a reversing
/// key costs, which is the sort doing its work. So
/// the bound to hold is `n log n`, the reversing figure is not evidence
/// for anything better, and a reparameterised index is the most expensive
/// thing in this crate — which is point 4 of `ops.rs` paid in full, once,
/// instead of per step.
#[test]
fn a_reparameterise_is_one_pass_over_the_collection_and_no_more() {
    let (small, large) = (
        param_filter_reparam_cost(SMALL),
        param_filter_reparam_cost(MIDDLE),
    );
    assert!(
        large.clones >= 9 * small.clones && large.clones <= 11 * small.clones,
        "a filter's reparameterise cost {} clones at {SMALL} rows and {} at {MIDDLE}: \
         ten times the collection should cost about ten times as much",
        small.clones,
        large.clones
    );

    for n in [SMALL, MIDDLE] {
        let rows = u64::from(n);
        let bits = u64::from(n.ilog2()) + 1;
        for scramble in [false, true] {
            let (cost, dirty) = ordered_reparam_cost(n, scramble);
            assert!(
                cost.compares <= 2 * rows * bits,
                "an index's reparameterise at {n} rows, scramble={scramble}: {} \
                 comparisons, {} per row per bit",
                cost.compares,
                cost.compares / (rows * bits)
            );
            assert!(
                cost.compares >= rows,
                "and it really does read every row: {} comparisons for {rows} rows",
                cost.compares
            );
            // Both keys move all but at most one rank. Not *every* rank:
            // the scramble is a multiplicative hash and it sends zero to
            // zero, so the lowest key stays lowest and `dirty` leaves rank
            // 0 out — which is the index declining to claim a rank it can
            // see did not move, and exactly what law (f) permits.
            let span = dirty.expect("a new sort key moves ranks");
            assert!(
                span.end == n as usize && span.len() + 1 >= n as usize,
                "a new sort key at {n} rows, scramble={scramble}, dirtied {span:?}"
            );
        }
        // And the sort is the sort: a scrambled key costs more than a
        // reversing one, which is the pass alone.
        assert!(
            ordered_reparam_cost(n, true).0.compares > ordered_reparam_cost(n, false).0.compares
        );
    }
}

/// A union holds nothing, so nothing it has been handed is in the count:
/// the same delta costs exactly the same after a thousand rows and after a
/// hundred thousand.
#[test]
fn a_unions_step_costs_the_batch_and_nothing_else() {
    assert_eq!(union_cost(SMALL), union_cost(LARGE));
}

/// The figures the constants above are set from. A report, not a check.
#[test]
#[ignore = "a report, not a check (see the module docs)"]
fn relational_work_report() {
    for n in [SMALL, MIDDLE, LARGE] {
        let bits = u64::from(n.ilog2()) + 1;
        let (join, _) = join_cost(n, 1);
        let argmax = argmax_cost(n);
        let keep = param_filter_cost(n);
        println!(
            "n={n:>6} bits={bits:>2}  join {:>4}c/{:>3}k ({:>2}/bit)  argmax {:>4}c/{:>3}k ({:>2}/bit)  keep {:>4}c/{:>3}k ({:>2}/bit)",
            join.compares,
            join.clones,
            join.compares / bits,
            argmax.compares,
            argmax.clones,
            argmax.compares / bits,
            keep.compares,
            keep.clones,
            keep.compares / bits,
        );
    }
    for matches in [1, 2, 4, 8, 16] {
        let (cost, published) = join_cost(SMALL, matches);
        println!(
            "fan-out {matches:>2}: {:>4} compares, {:>3} clones, {published} deltas",
            cost.compares, cost.clones
        );
    }
    for lefts in [1, 2, 4, 8] {
        let (cost, published) = left_join_cost(lefts);
        println!(
            "left join, {lefts:>2} lefts: {:>4} compares, {:>3} clones, {published} deltas",
            cost.compares, cost.clones
        );
    }
    for n in [SMALL, MIDDLE] {
        let filter = param_filter_reparam_cost(n);
        let (reversed, dirty) = ordered_reparam_cost(n, false);
        let (scrambled, _) = ordered_reparam_cost(n, true);
        println!(
            "reparameterise at {n:>6}: filter {:>7}c/{:>7}k, index reversed {:>8}c, \
             scrambled {:>8}c, dirty={dirty:?}",
            filter.compares, filter.clones, reversed.compares, scrambled.compares
        );
    }
    println!(
        "union: {:?} at {SMALL}, {:?} at {LARGE}",
        union_cost(SMALL),
        union_cost(LARGE)
    );
}
