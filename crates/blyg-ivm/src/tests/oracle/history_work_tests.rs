//! What a history operator's step costs, counted **inside the element
//! type**.
//!
//! [`Work`](crate::work::Work) is what an operator says about itself, so
//! it is not evidence. [`Counted`] bumps a shared [`Tally`] from inside
//! `Ord::cmp`, `PartialEq::eq` and `Clone::clone`, so what is measured is
//! what the data structures really did. These tests use nothing else, and
//! read the figures at collection sizes a decade apart, because a constant
//! bound cannot tell `O(k)` from `O(n)` in a small world.
//!
//! # What is claimed, and what is refused
//!
//! The two operators are not the same shape of cost, and the honest
//! statement differs:
//!
//! - **[`KeepOrder`] is cheap for the refresh it exists for.** A refresh
//!   that rewrites values in place costs a logarithm — and so does one
//!   that changes a row's *incoming-order key*, because a held row does
//!   not move, which is the whole point of the function and is asserted
//!   here as a cost as well as an answer. A refresh that brings in a new
//!   row identity costs the collection, because new rows go on top and
//!   every rank below them shifts: the step's own output is `Θ(n)` and
//!   nothing can emit `Θ(n)` deltas in less.
//!
//! - **[`PaceLayered`] cannot be made sublinear, and this is the
//!   measurement that says so rather than a claim that it can.** A tick
//!   sinks every other entry by its own layer's speed, so the layers
//!   cross, and `Θ(n)` ranks change their occupant. The output is `Θ(n)`,
//!   so the step is, and a **departure** is the same shape for the
//!   plainer reason that taking a rank out shifts every rank below it.
//!   Only a new version is cheap. What incremental maintenance buys is
//!   measured too, and it is large: a new version costs 143 / 147 / 161 /
//!   234 comparisons at 250 / 1,000 / 2,000 / 8,000 entries, where the
//!   replay it replaces costs 76,917 / 1,077,967 / 4,173,781 /
//!   64,856,786 — ratios of 537, 7,333, 25,924 and 277,165, growing with
//!   the collection because the replay is `Θ(n²)` and the version is
//!   `O(log n)`.
//!
//! # What the counters do not cover
//!
//! Four things, and none of them is hidden behind a figure that looks
//! better than it is:
//!
//! 1. **Element moves.** Both operators keep their order in a `Vec` so
//!    that a rank is an index. `Vec::splice`, `insert` and `remove` shift
//!    the tail with a `memmove` that neither compares nor clones, so
//!    neither counter sees it. `ops.rs` documents the same blind spot for
//!    [`ops::Ordered`](crate::ops::Ordered).
//! 2. **The pace tick's arithmetic.** Sinking every entry is `n` integer
//!    additions and `n` key comparisons; the counter sees the comparisons
//!    (`key != newcomer`, once per entry) and not the additions. The merge
//!    of the layers' runs that follows compares depths and stamps, which
//!    are not the counted type, so its `n log LAYERS` comparisons are
//!    invisible too. The figure that is not invisible, and the one that
//!    settles the question, is the **emitted batch**: it is `Θ(n)`, and
//!    `a_tick_costs_the_collection_because_its_output_does` measures it.
//! 3. **Carrying both readings of a step.** A step works the rank deltas
//!    out whether or not the caller wants them, which costs a copy of the
//!    window it may disturb. `history.rs` says so in the module docs; here
//!    it is why a tick's clones are `Θ(n)`.
//! 4. **Wall clock, and the comparison with `pace.rs` itself.** Not
//!    measured here, and it cannot be: `blyg-ivm` is a leaf and depends
//!    on neither `blyg-core` nor `blyg-app`, so nothing in this crate can
//!    call the function it is an incremental version of.
//!    [`one_version_against_the_replay_it_replaces`] measures the same
//!    *comparison* — one version against the whole history replayed — in
//!    counted work inside this crate instead, which is also what the
//!    repo's rule about asserting time asks for: a test guarding an
//!    algorithm counts work. The wall clock that does exist is the
//!    reading list's own, `docs/SPEC.md`'s roughly 30 ms at 4,000 rows in
//!    a release build (`timing_pace_layered_feed_at_scale`), and it is
//!    quoted rather than reproduced.

use std::rc::Rc;

use crate::delta::{Batch, Delta};
use crate::history::{KeepOrder, PaceLayered};
use crate::work::{Counted, Tally};

/// Collection sizes a decade apart, for `KeepOrder`, whose build is
/// `O(n log n)`. The ends are where the law is stated; the middle one is
/// what tells a logarithm from a line.
const SMALL: u32 = 1_000;
const MIDDLE: u32 = 10_000;
const LARGE: u32 = 100_000;

/// Sizes for `PaceLayered`, which are smaller and have to be: building a
/// collection of `n` means `n` ticks, each of them `Θ(n)`, so the build
/// itself is `Θ(n²)`. That is not a shortcoming of the test — it is the
/// cost of the order, and the reason the operator exists is that the
/// *maintenance* afterwards is not quadratic.
const PACE_SMALL: u32 = 250;
const PACE_MIDDLE: u32 = 1_000;
const PACE_LARGE: u32 = 2_000;

/// What the ignored report measures as well, to show the growth over a
/// wider range than a default test run can afford: a quadratic build at
/// eight thousand entries takes about twenty seconds in a debug build,
/// which is a minute of CI for one figure.
const PACE_REPORT: u32 = 8_000;

/// A value: an incoming-order key (or pace layer) and a body.
type Pair = (u32, u32);

/// What one step cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cost {
    compares: u64,
    clones: u64,
    /// How many ranks the step reported as changed. Not a counter's
    /// figure but the operator's own output, and the one that settles
    /// whether a bound is possible at all.
    deltas: usize,
}

/// The `keep_order` operator over counted keys, identities and
/// incoming-order keys, so that every `BTreeMap` probe and every sort
/// comparison is counted.
type CountedKeep = KeepOrder<
    Counted<u32>,
    Pair,
    Counted<u32>,
    Counted<u32>,
    Box<dyn Fn(&Counted<u32>, &Pair) -> Counted<u32>>,
    Box<dyn Fn(&Pair) -> Counted<u32>>,
>;

/// The pace operator over counted keys.
type CountedPace =
    PaceLayered<Counted<u32>, Pair, Box<dyn Fn(&Pair) -> usize>, Box<dyn Fn(&Pair) -> bool>>;

/// A `keep_order` whose identity is the key — so no identity is
/// duplicated — and whose incoming order is the value's first half.
fn counted_keep(tally: &Rc<Tally>) -> CountedKeep {
    let (ids, sorts) = (Rc::clone(tally), Rc::clone(tally));
    KeepOrder::new(
        Box::new(move |key: &Counted<u32>, _value: &Pair| Counted::new(key.value, &ids)),
        Box::new(move |value: &Pair| Counted::new(value.0, &sorts)),
    )
}

/// A pace order whose layer is the value's first half and where a body of
/// zero means the version was maintenance.
fn counted_pace() -> CountedPace {
    PaceLayered::new(
        Box::new(|value: &Pair| (value.0 % 6) as usize),
        Box::new(|value: &Pair| value.1 == 0),
    )
}

/// `n` rows arriving at once, in ascending incoming order.
fn build(n: u32, tally: &Rc<Tally>) -> Batch<Counted<u32>, Pair> {
    let mut batch = Batch::new();
    for i in 0..n {
        // A body of one, so that a later edit to zero is a maintenance
        // version and an edit to two is not.
        batch.arrive(Counted::new(i, tally), (i, 1));
    }
    batch
}

/// The change whose cost is measured in a `keep_order`.
#[derive(Clone, Copy, Debug)]
enum Refresh {
    /// A row's body edited where it sits.
    InPlace,
    /// A row's **incoming-order key** edited. A held row does not move,
    /// which is what `keep_order` is for, so this must cost what
    /// [`Refresh::InPlace`] costs — not what a re-sort would.
    Reorder,
    /// One new row identity, which goes on top.
    Arrive,
    /// One row leaves.
    Depart,
}

/// The change whose cost is measured in a pace order.
#[derive(Clone, Copy, Debug)]
enum Tick {
    /// A new version, which climbs a place.
    Version,
    /// A new version that was maintenance, which climbs none.
    Maintained,
    /// A newcomer: the tick itself.
    Enter,
    /// An entry leaves.
    Leave,
}

/// A `keep_order` already holding `n` rows, then one `refresh`, and what
/// the refresh cost.
fn keep_cost(n: u32, refresh: Refresh) -> Cost {
    let tally = Tally::new();
    let mut keep = counted_keep(&tally);
    keep.step(&build(n, &tally)).expect("arrivals");

    let mid = n / 2;
    let batch = Batch::from_deltas(vec![match refresh {
        Refresh::InPlace => Delta::update(Counted::new(mid, &tally), (mid, 1), (mid, 2)),
        Refresh::Reorder => Delta::update(Counted::new(mid, &tally), (mid, 1), (n + 1, 1)),
        Refresh::Arrive => Delta::arrive(Counted::new(n, &tally), (mid, 1)),
        Refresh::Depart => Delta::depart(Counted::new(mid, &tally), (mid, 1)),
    }]);

    tally.reset();
    let step = keep.step(&batch).expect("a legal refresh");
    Cost {
        compares: tally.compares(),
        clones: tally.clones(),
        deltas: step.moved().len(),
    }
}

/// A pace order already holding `n` entries, then one `tick`, and what it
/// cost. The build's own cost is not in the figure.
fn pace_cost(n: u32, tick: Tick) -> Cost {
    let tally = Tally::new();
    let mut pace = counted_pace();
    pace.step(&build(n, &tally)).expect("arrivals");

    let mid = n / 2;
    let batch = Batch::from_deltas(vec![match tick {
        Tick::Version => Delta::update(Counted::new(mid, &tally), (mid, 1), (mid, 2)),
        Tick::Maintained => Delta::update(Counted::new(mid, &tally), (mid, 1), (mid, 0)),
        Tick::Enter => Delta::arrive(Counted::new(n, &tally), (mid, 1)),
        Tick::Leave => Delta::depart(Counted::new(mid, &tally), (mid, 1)),
    }]);

    tally.reset();
    let step = pace.step(&batch).expect("a legal change");
    Cost {
        compares: tally.compares(),
        clones: tally.clones(),
        deltas: step.moved().len(),
    }
}

/// What one new version costs when the whole history has to be replayed
/// for it: a fresh operator shown every arrival and then the version.
///
/// This is the shape of what the operator replaces. `pace.rs` and the
/// studio replay every version of every item to answer the question at
/// all; `docs/SPEC.md` records that at about 30 ms at 4,000 rows in a
/// release build (`timing_pace_layered_feed_at_scale`). The figure here is
/// not that wall clock — `blyg-ivm` is a leaf and cannot call `pace.rs` —
/// it is the same comparison made in counted work inside this crate,
/// which is what `CLAUDE.md` asks of a test guarding an algorithm.
fn pace_replay_cost(n: u32) -> Cost {
    let tally = Tally::new();
    let mut pace = counted_pace();
    let mid = n / 2;
    let batch = Batch::from_deltas(vec![Delta::update(
        Counted::new(mid, &tally),
        (mid, 1),
        (mid, 2),
    )]);
    let arrivals = build(n, &tally);

    tally.reset();
    pace.step(&arrivals).expect("arrivals");
    let step = pace.step(&batch).expect("a new version");
    Cost {
        compares: tally.compares(),
        clones: tally.clones(),
        deltas: step.moved().len(),
    }
}

/// Comparisons a `keep_order` refresh may make per bit of the collection's
/// size.
///
/// A `BTreeMap` probe and a `BTreeSet` probe are both `log2(n)`
/// comparisons and a refresh makes a handful of each, so the figure to
/// hold constant is comparisons *divided by* `log2(n)` — not comparisons,
/// which genuinely grow, as `ops.rs`'s own bound for `Ordered` is written.
/// Measured at 1,000 / 10,000 / 100,000 rows:
///
/// | refresh | comparisons | per bit |
/// |---|---|---|
/// | in place | 172 / 186 / 348 | 17.2 / 13.3 / 20.5 |
/// | reorder | 172 / 186 / 348 | 17.2 / 13.3 / 20.5 |
///
/// The two are the same figure to the comparison, which is the point of
/// [`a_held_row_whose_order_key_changed_does_not_move_and_does_not_cost`].
///
/// The figures are not smooth, and the reason is worth knowing: a
/// `BTreeMap` node holds up to eleven keys, so a look-up costs about
/// eleven comparisons per level and the count steps when the tree gains
/// one. Twenty-six is a ceiling over all six with room. What it is *not*
/// is a step that read what it holds: a scan of a hundred thousand rows
/// costs a hundred thousand comparisons, and this one costs 348.
const KEEP_COMPARES_PER_BIT: u64 = 26;

/// A refresh that rewrites a value where it sits costs a logarithm, not
/// the collection.
///
/// Equality at two sizes would be the wrong law — `log2(100_000)` is not
/// `log2(1_000)`, so a correct operator compares more at the larger
/// size — so the claim is comparisons per bit of collection size, held at
/// three sizes a decade apart, and the two ends side by side.
#[test]
fn a_refresh_in_place_costs_a_logarithm_not_the_collection() {
    for refresh in [Refresh::InPlace] {
        // Measured once per size and read several times: a build at a
        // hundred thousand rows is the expensive part of this file.
        let measured = [SMALL, MIDDLE, LARGE].map(|n| (n, keep_cost(n, refresh)));
        for (n, cost) in measured {
            let bits = u64::from(n.ilog2()) + 1;
            assert!(
                cost.compares <= KEEP_COMPARES_PER_BIT * bits,
                "{refresh:?} at {n} rows: {} comparisons over {bits} bits, so {} per \
                 bit — over {KEEP_COMPARES_PER_BIT}",
                cost.compares,
                cost.compares / bits
            );
            assert_eq!(
                cost.deltas, 1,
                "{refresh:?} at {n} rows changed one rank, and the step says so"
            );
        }
        let (small, large) = (measured[0].1, measured[2].1);
        assert!(
            large.compares < small.compares * 3,
            "{refresh:?}: {} comparisons at {LARGE} rows against {} at {SMALL}",
            large.compares,
            small.compares
        );
        // The claim read the other way round, which is the one a reader
        // cares about: a hundredfold collection does not cost a
        // hundredfold, and does not come near reading what it holds.
        assert!(
            large.compares * 20 < u64::from(LARGE),
            "{refresh:?} at {LARGE} rows cost {} comparisons, which is not \
             far enough below a scan to be saying anything",
            large.compares
        );
        assert_eq!(
            small.clones, large.clones,
            "{refresh:?} clones the change and not the collection"
        );
    }
}

/// The claim `keep_order` exists to make, read as a cost: a held row whose
/// **incoming-order key changed** does not move, so the refresh costs what
/// a value edit costs and reports one rank.
///
/// A world-function order would move the row and report every rank
/// between its old place and its new one. That is the difference the
/// replay law is about, and this is the same difference in comparisons
/// rather than in answers.
#[test]
fn a_held_row_whose_order_key_changed_does_not_move_and_does_not_cost() {
    let tally = Tally::new();
    let mut keep = counted_keep(&tally);
    keep.step(&build(64, &tally)).expect("arrivals");
    let key = Counted::new(8, &tally);
    assert_eq!(keep.rank(&key), Some(8), "it sits where it came in");

    // Its incoming-order key goes to the very end of the order.
    let step = keep
        .step(&Batch::from_deltas(vec![Delta::update(
            Counted::new(8, &tally),
            (8, 1),
            (1_000, 1),
        )]))
        .expect("a legal refresh");
    assert_eq!(keep.rank(&key), Some(8), "and it has not moved");
    assert_eq!(step.dirty(), Some(8..9), "only its own rank is dirty");
    assert_eq!(step.moved().len(), 1);

    // And the cost is the cost of a value edit — the same number of
    // comparisons, not merely the same order of growth — at every size.
    for n in [SMALL, MIDDLE, LARGE] {
        let (reorder, in_place) = (
            keep_cost(n, Refresh::Reorder),
            keep_cost(n, Refresh::InPlace),
        );
        assert_eq!(
            (reorder.compares, reorder.clones, reorder.deltas),
            (in_place.compares, in_place.clones, in_place.deltas),
            "a reorder of a held row costs what a value edit costs, at {n} rows"
        );
    }
}

/// A refresh that brings in a new row identity costs the collection, and
/// says so: new rows go on top, so every rank below shifts.
///
/// This is not a bound being missed. The step's own output is `Θ(n)`
/// deltas, and no operator can emit `Θ(n)` deltas in less than `Θ(n)`.
/// What the test holds down is that this is the *only* refresh shaped like
/// that: the figure is read beside
/// [`a_refresh_in_place_costs_a_logarithm_not_the_collection`]'s.
#[test]
fn a_new_row_costs_the_collection_because_its_output_does() {
    for n in [SMALL, MIDDLE] {
        let cost = keep_cost(n, Refresh::Arrive);
        assert_eq!(
            cost.deltas,
            n as usize + 1,
            "a new row on top shifts every rank below it, at {n} rows"
        );
        assert!(
            cost.compares > u64::from(n),
            "and the step costs at least its own output: {} comparisons at \
             {n} rows",
            cost.compares
        );
    }
    // A departure is the same shape, from where it happened: the row
    // taken out sits at the middle rank, so the ranks below it shift and
    // the ranks above it do not — which is the window being tight rather
    // than merely sound.
    assert_eq!(
        keep_cost(SMALL, Refresh::Depart).deltas,
        (SMALL / 2) as usize,
        "a departure shifts every rank below it, and none above"
    );
}

/// Comparisons a pace-layered step may make per bit of the collection's
/// size, for the changes that are not ticks.
///
/// Measured at 250 / 1,000 / 2,000 entries, and at 8,000 in the report:
///
/// | change | comparisons | per bit |
/// |---|---|---|
/// | new version | 143 / 147 / 161 / 234 | 17.9 / 14.7 / 14.6 / 18.0 |
/// | maintenance version | 94 / 105 / 119 / 180 | 11.8 / 10.5 / 10.8 / 13.8 |
///
/// A **departure** is not in the table, and that is a measurement and not
/// an omission: it costs 4,121 / 8,699 / 37,297 / 177,779 comparisons,
/// because taking a rank out shifts every rank below it, so its output is
/// `Θ(n)` and so is it. It is asserted with the tick, in
/// [`a_tick_costs_the_collection_because_its_output_does`].
const PACE_COMPARES_PER_BIT: u64 = 24;

/// A new version climbs a place, and costs a logarithm: two ranks change
/// and two deltas are emitted, whatever the collection holds.
///
/// This is the half of the pace order incremental maintenance does win,
/// and it is the common case in a refresh — a post edited, a thumb, a
/// Background reason — where a recompute replays every version of every
/// item. It is also the whole of the win: an arrival and a departure both
/// cost the collection, and the next test says so.
#[test]
fn a_new_version_costs_a_logarithm_not_the_collection() {
    for tick in [Tick::Version, Tick::Maintained] {
        for n in [PACE_SMALL, PACE_MIDDLE, PACE_LARGE] {
            let cost = pace_cost(n, tick);
            let bits = u64::from(n.ilog2()) + 1;
            assert!(
                cost.compares <= PACE_COMPARES_PER_BIT * bits,
                "{tick:?} at {n} entries: {} comparisons over {bits} bits, so {} \
                 per bit — over {PACE_COMPARES_PER_BIT}",
                cost.compares,
                cost.compares / bits
            );
        }
        let (small, large) = (pace_cost(PACE_SMALL, tick), pace_cost(PACE_LARGE, tick));
        assert!(
            large.compares < small.compares * 2,
            "{tick:?}: {} comparisons at {PACE_LARGE} entries against {} at \
             {PACE_SMALL}",
            large.compares,
            small.compares
        );
    }
    assert_eq!(
        pace_cost(PACE_LARGE, Tick::Version).deltas,
        2,
        "a climb swaps two ranks and reports two"
    );
    assert_eq!(
        pace_cost(PACE_LARGE, Tick::Maintained).deltas,
        1,
        "a maintenance version moves nothing and its rank is still dirty"
    );
}

/// A tick costs the collection, and **cannot be made not to**.
///
/// A tick sinks every other entry by its own layer's speed, so entries in
/// different layers cross and `Θ(n)` ranks change their occupant. The
/// step's output is therefore `Θ(n)` deltas, and that is the whole
/// argument: no operator emits `Θ(n)` deltas in less than `Θ(n)`, so no
/// implementation of this order has a sublinear tick. The measurement is
/// here so that the claim is a figure and not a paragraph.
///
/// Measured: a tick onto 250 / 1,000 / 2,000 entries reports 212 / 830 /
/// 1,562 changed ranks — about four fifths of the collection each time,
/// and eight times as many for an eightfold collection.
///
/// A **departure** reports 209 / 355 / 1,345, which grows the same way
/// but is not a fixed fraction, and the reason is worth keeping: a
/// departure shifts the ranks *below* it only, and how far down an entry
/// sits depends on how deep it has sunk, not on its key. So the claim
/// here is the one the figures support — the count grows with the
/// collection — and not a fraction they happen to hit.
#[test]
fn a_tick_costs_the_collection_because_its_output_does() {
    let mut reported = Vec::new();
    let mut departures = Vec::new();
    for n in [PACE_SMALL, PACE_MIDDLE, PACE_LARGE] {
        departures.push(pace_cost(n, Tick::Leave));
        let cost = pace_cost(n, Tick::Enter);
        reported.push((n, cost.deltas));
        assert!(
            cost.deltas * 2 > n as usize,
            "a tick onto {n} entries changed {} ranks — if it were a small \
             number, the order would not be the pace-layered one",
            cost.deltas
        );
        assert!(
            cost.compares >= u64::from(n),
            "and the step costs at least its own output: {} comparisons at \
             {n} entries",
            cost.compares
        );
    }
    // And the figure grows with the collection rather than sitting at a
    // constant, which is what tells `Θ(n)` from `O(1)`.
    let (small, large) = (reported[0].1, reported[2].1);
    assert!(
        large > small * 4,
        "an eightfold collection reported {large} ranks against {small}"
    );

    // A departure is the same shape, for the plainer reason that taking a
    // rank out shifts every rank below it — but *how many* ranks that is
    // depends on how deep the entry had sunk, so the claim is the growth
    // and a floor, not a fraction.
    for ((n, _), cost) in reported.iter().zip(&departures) {
        assert!(
            cost.deltas * 8 > *n as usize,
            "a departure from {n} entries changed {} ranks",
            cost.deltas
        );
    }
    assert!(
        departures[2].deltas > departures[0].deltas * 4
            && departures[2].compares > departures[0].compares * 4,
        "and it costs the collection, not a logarithm: {:?}",
        departures
            .iter()
            .map(|cost| (cost.deltas, cost.compares))
            .collect::<Vec<_>>()
    );
}

/// What incremental maintenance buys, measured: one new version against
/// the replay it replaces.
///
/// The replay is a fresh operator shown the whole history and then the
/// version, which is `Θ(n²)` — `n` ticks, each `Θ(n)` — and is the shape
/// of what `pace.rs` does on every rebuild. The incremental step is the
/// same version on an operator that already holds the order.
///
/// Measured: 500 / 2,000 / 8,000 entries —
///
/// | entries | replay | incremental | ratio |
/// |---|---|---|---|
/// | 250 | 76,917 | 143 | 537 |
/// | 1,000 | 1,077,967 | 147 | 7,333 |
/// | 2,000 | 4,173,781 | 161 | 25,924 |
/// | 8,000 | 64,856,786 | 234 | 277,165 |
///
/// The ratio grows with the collection, which is the claim: the win is not
/// a constant factor but an order of growth. It is also the honest bound
/// of the win — the *tick* stays linear, so what is replaced is the
/// replay and not the order.
#[test]
fn one_version_against_the_replay_it_replaces() {
    let mut ratios = Vec::new();
    for n in [PACE_SMALL, PACE_MIDDLE] {
        let (replay, incremental) = (pace_replay_cost(n), pace_cost(n, Tick::Version));
        assert!(
            incremental.compares * 100 < replay.compares,
            "at {n} entries a version cost {} incrementally and {} replayed — \
             not the margin the operator exists for",
            incremental.compares,
            replay.compares
        );
        ratios.push(replay.compares / incremental.compares.max(1));
    }
    assert!(
        ratios[1] > ratios[0] * 2,
        "the margin must grow with the collection, not sit at a constant: \
         {ratios:?}"
    );
}

/// The figures the module docs quote, printed rather than asserted:
/// `cargo test -p blyg-ivm history_work_report -- --ignored --nocapture`.
#[test]
#[ignore = "a report, not a check (see the module docs)"]
fn history_work_report() {
    for refresh in [
        Refresh::InPlace,
        Refresh::Reorder,
        Refresh::Arrive,
        Refresh::Depart,
    ] {
        for n in [SMALL, MIDDLE, LARGE] {
            println!("keep {refresh:?} {n}: {:?}", keep_cost(n, refresh));
        }
    }
    for tick in [Tick::Version, Tick::Maintained, Tick::Enter, Tick::Leave] {
        for n in [PACE_SMALL, PACE_MIDDLE, PACE_LARGE, PACE_REPORT] {
            println!("pace {tick:?} {n}: {:?}", pace_cost(n, tick));
        }
    }
    for n in [PACE_SMALL, PACE_MIDDLE, PACE_LARGE, PACE_REPORT] {
        let (replay, incremental) = (pace_replay_cost(n), pace_cost(n, Tick::Version));
        println!(
            "pace replay {n}: {replay:?} against incremental {incremental:?} — \
             ratio {}",
            replay.compares / incremental.compares.max(1)
        );
    }
}
