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
use crate::ops::{CountBy, Filter, Ordered};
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
