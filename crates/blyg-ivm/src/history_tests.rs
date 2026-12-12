//! The history operators' own tests: the sentences their doc comments
//! make, one assertion each, and the edges.
//!
//! The laws are the oracle's (`src/tests/oracle/history_law_tests.rs`);
//! what is here is what a reader of [`crate::history`] would want shown —
//! the three clauses of `keep_order`, the duplicate case it documents as
//! specification, the pace order's four rules, and what each operator says
//! about an empty collection and a rank past the end.

use crate::Illegal;
use crate::delta::{Batch, Delta};
use crate::history::{KeepOrder, LAYERS, PaceLayered, sink_speed};

// ---- keep_order ---------------------------------------------------------

/// A row as `keep_order`'s tests spell it: the order a refresh offers it
/// in, and a body that can change without changing that order.
type Row = (u8, u8);

type IdentOf = fn(&u8, &Row) -> u8;
type FreshOf = fn(&Row) -> u8;
type Keeper = KeepOrder<u8, Row, u8, u8, IdentOf, FreshOf>;

/// The identity of a row: the key modulo ten, so keys 0 and 10 carry one
/// identity. Burrow's duplicate is a post that is both a reading row and
/// one of your own, so the identity is the post and the key is the place
/// it came from — a function of the key, which is why an update can never
/// change it.
fn ident_of(key: &u8, _row: &Row) -> u8 {
    key % 10
}

/// The order a refresh offers a row in.
fn fresh_of(row: &Row) -> u8 {
    row.0
}

fn keeper() -> Keeper {
    KeepOrder::new(ident_of as IdentOf, fresh_of as FreshOf)
}

fn arrivals(rows: &[(u8, Row)]) -> Batch<u8, Row> {
    let mut batch = Batch::new();
    for (key, row) in rows {
        batch.arrive(*key, *row);
    }
    batch
}

/// The order a `keep_order` would draw.
fn drawn(keep: &Keeper) -> Vec<(u8, Row)> {
    keep.range(0..keep.len())
}

/// The doc comment, clause by clause: posts not held before on top in the
/// incoming order, then the held ones where they were with their fresh
/// data, and the ones gone dropped.
#[test]
fn new_rows_go_on_top_held_rows_stay_and_gone_rows_are_dropped() {
    let mut keep = keeper();
    // Three rows arrive, in an incoming order that is not their key order.
    keep.step(&arrivals(&[(1, (2, 0)), (2, (0, 0)), (3, (1, 0))]))
        .expect("three rows arrive");
    assert_eq!(
        drawn(&keep),
        vec![(2, (0, 0)), (3, (1, 0)), (1, (2, 0))],
        "the first refresh is all newcomers, so it is the incoming order"
    );

    // Now: one new row whose incoming order would put it last, one held
    // row edited, one held row gone.
    let mut next = Batch::new();
    next.arrive(4, (9, 0));
    next.update(3, (1, 0), (1, 7));
    next.depart(2, (0, 0));
    let step = keep.step(&next).expect("a refresh");
    assert_eq!(
        drawn(&keep),
        vec![(4, (9, 0)), (3, (1, 7)), (1, (2, 0))],
        "the newcomer on top although its incoming order is last; the held \
         rows in the order they were in, with their fresh data; the departed \
         one gone"
    );
    assert_eq!((step.len_before(), step.len_after()), (3, 3));
    // Ranks 0 and 1 changed their occupant; rank 2 did not, because the
    // row that was at the bottom is still there and still unedited. The
    // span is the span of what changed and not of what was looked at,
    // which is what lets a list redraw two rows instead of three.
    assert_eq!(step.dirty(), Some(0..2), "and rank 2 is not in it");
    assert_eq!(step.moved().len(), 2);
}

/// Several newcomers in one refresh go on top **in the incoming order**,
/// not in the order the batch happened to name them.
#[test]
fn several_newcomers_go_on_top_in_the_incoming_order() {
    let mut keep = keeper();
    keep.step(&arrivals(&[(1, (5, 0))])).expect("one row");
    // Keys 2 and 3 arrive, with key 3 earlier in the incoming order.
    keep.step(&arrivals(&[(2, (4, 0)), (3, (1, 0))]))
        .expect("two newcomers");
    assert_eq!(
        drawn(&keep),
        vec![(3, (1, 0)), (2, (4, 0)), (1, (5, 0))],
        "both on top, between themselves in the incoming order"
    );
}

/// A row identity reaching one refresh twice: every row carrying it takes
/// a rank, each showing its own row.
///
/// `crate::history::KeepOrder` documents this as step 1 of the duplicate
/// case, and it is what the real function does — the indices of both rows
/// are in `picks`, because neither of their identities is held yet.
#[test]
fn a_duplicated_identity_takes_a_rank_per_row_when_it_arrives() {
    let (early, late) = ((0u8, (0u8, 1u8)), (10u8, (1u8, 2u8)));
    assert_eq!(ident_of(&early.0, &early.1), ident_of(&late.0, &late.1));

    let mut keep = keeper();
    keep.step(&arrivals(&[early, late])).expect("both arrive");
    assert_eq!(drawn(&keep), vec![early, late]);
    assert_eq!(keep.len(), 2);
    assert_eq!(keep.state_rows(), 4, "two rows, two ranks");
}

/// And on the refresh after that, both ranks show the **first** of the
/// key, as a search from the top would: step 2 of the duplicate case.
///
/// The second row is then held and drawn nowhere, which is the other half
/// of the same behaviour, and `rank` says so.
#[test]
fn the_first_of_a_duplicated_identity_wins_on_the_next_refresh() {
    let (early, late) = ((0u8, (0u8, 1u8)), (10u8, (1u8, 2u8)));
    let mut keep = keeper();
    keep.step(&arrivals(&[early, late])).expect("both arrive");

    // Any next refresh: here, one that says nothing at all.
    let step = keep.step(&Batch::new()).expect("an empty batch is legal");
    assert_eq!(drawn(&keep), vec![early, early]);
    assert_eq!(step.dirty(), Some(1..2), "the second rank converged");
    assert_eq!(keep.rank(&early.0), Some(0));
    assert_eq!(keep.rank(&late.0), None, "held, and drawn nowhere");

    // Which is to say the function is not idempotent: a third refresh
    // changes nothing more.
    let settled = keep.step(&Batch::new()).expect("legal");
    assert!(settled.is_empty(), "and it has converged: {settled:?}");
}

/// When the row a duplicated identity's ranks show departs, the ranks stay
/// and show the next first — the identity is still in the collection.
#[test]
fn a_duplicated_identitys_ranks_follow_the_first_row_left() {
    let (early, late) = ((0u8, (0u8, 1u8)), (10u8, (1u8, 2u8)));
    let mut keep = keeper();
    keep.step(&arrivals(&[early, late])).expect("both arrive");
    keep.step(&Batch::new()).expect("they converge");

    let mut batch = Batch::new();
    batch.depart(early.0, early.1);
    keep.step(&batch).expect("the first row departs");
    assert_eq!(
        drawn(&keep),
        vec![late, late],
        "two ranks still, both showing the one row left"
    );
    assert_eq!(keep.state_rows(), 3, "one row, two ranks");

    // And when the last row of the identity goes, so do its ranks.
    let mut batch = Batch::new();
    batch.depart(late.0, late.1);
    let step = keep.step(&batch).expect("the last row departs");
    assert!(keep.is_empty());
    assert_eq!(keep.state_rows(), 0, "nothing held");
    assert_eq!((step.len_before(), step.len_after()), (2, 0));
}

/// An identity whose every row departs **and** one of whose rows arrives
/// in the same refresh keeps its ranks: it never left the collection, so
/// it is not a newcomer and does not go on top.
#[test]
fn an_identity_replaced_within_one_refresh_keeps_its_rank() {
    let mut keep = keeper();
    keep.step(&arrivals(&[(0, (0, 0)), (1, (1, 0))]))
        .expect("two rows");
    assert_eq!(drawn(&keep), vec![(0, (0, 0)), (1, (1, 0))]);

    // Key 0 goes and key 10 — the same identity — arrives, in one batch.
    let mut batch = Batch::new();
    batch.depart(0, (0, 0));
    batch.arrive(10, (9, 5));
    keep.step(&batch).expect("a replacement");
    assert_eq!(
        drawn(&keep),
        vec![(10, (9, 5)), (1, (1, 0))],
        "rank 0 still holds that identity, now showing the row that is there"
    );
}

/// An identity that empties and comes back is a newcomer again, and goes
/// on top.
#[test]
fn an_identity_that_left_and_came_back_goes_on_top() {
    let mut keep = keeper();
    keep.step(&arrivals(&[(0, (0, 0)), (1, (1, 0))]))
        .expect("two rows");
    let mut batch = Batch::new();
    batch.depart(0, (0, 0));
    keep.step(&batch).expect("one leaves");
    assert_eq!(drawn(&keep), vec![(1, (1, 0))]);

    keep.step(&arrivals(&[(10, (9, 0))]))
        .expect("it comes back");
    assert_eq!(
        drawn(&keep),
        vec![(10, (9, 0)), (1, (1, 0))],
        "a newcomer again, so on top, although its incoming order is last"
    );
}

/// An empty `keep_order` answers for an empty list, and a step over
/// nothing changes nothing.
#[test]
fn an_empty_keep_order_answers_for_an_empty_list() {
    let mut keep = keeper();
    assert_eq!(keep.len(), 0);
    assert!(keep.is_empty());
    assert_eq!(keep.at(0), None);
    assert_eq!(keep.rank(&0), None);
    assert_eq!(keep.range(0..9), Vec::new());
    assert_eq!(keep.state_rows(), 0);

    let step = keep.step(&Batch::new()).expect("legal");
    assert!(step.is_empty());
    assert_eq!((step.len_before(), step.len_after()), (0, 0));
    assert!(step.moved().is_empty());
}

/// A span past the end is cut to what is there, so a list asking for the
/// window it last drew gets rows rather than a panic.
#[test]
fn a_span_past_the_end_of_a_keep_order_is_cut_to_what_is_there() {
    let mut keep = keeper();
    keep.step(&arrivals(&[(0, (0, 0)), (1, (1, 0))]))
        .expect("two rows");
    assert_eq!(keep.range(1..40), vec![(1, (1, 0))]);
    assert_eq!(keep.range(9..40), Vec::new());
    assert_eq!(keep.at(2), None);
}

/// Illegal input is refused and nothing lands.
#[test]
fn a_keep_order_refuses_what_it_cannot_read() {
    let mut keep = keeper();
    keep.step(&arrivals(&[(0, (0, 0))])).expect("one row");
    let before = drawn(&keep);

    for (batch, want) in [
        (
            Batch::from_deltas(vec![Delta::arrive(0, (0, 0))]),
            Illegal::AlreadyHeld(0),
        ),
        (
            Batch::from_deltas(vec![Delta::depart(5, (0, 0))]),
            Illegal::NotHeld(5),
        ),
        (
            Batch::from_deltas(vec![Delta::update(0, (0, 9), (0, 1))]),
            Illegal::StaleOld(0),
        ),
        (
            Batch::from_deltas(vec![Delta {
                key: 0,
                old: None,
                new: None,
            }]),
            Illegal::EmptyDelta(0),
        ),
    ] {
        assert_eq!(keep.step(&batch).err(), Some(want));
        assert_eq!(drawn(&keep), before, "nothing landed");
        assert_eq!(keep.state_rows(), 2);
    }
}

// ---- the pace-layered order --------------------------------------------

/// An entry as the pace tests spell it: its layer, whether a new version
/// of it is maintenance, and a body.
type Entry = (usize, bool, u8);

type LayerOf = fn(&Entry) -> usize;
type MaintOf = fn(&Entry) -> bool;
type Pacer = PaceLayered<u8, Entry, LayerOf, MaintOf>;

fn layer_of(entry: &Entry) -> usize {
    entry.0
}

fn maintenance_of(entry: &Entry) -> bool {
    entry.1
}

fn pacer() -> Pacer {
    PaceLayered::new(layer_of as LayerOf, maintenance_of as MaintOf)
}

/// One entry arriving, which is one tick.
fn tick(pace: &mut Pacer, key: u8, layer: usize) {
    let mut batch = Batch::new();
    batch.arrive(key, (layer, false, 0));
    pace.step(&batch).expect("an arrival");
}

/// The keys the order would draw, top first.
fn placed(pace: &Pacer) -> Vec<u8> {
    pace.range(0..pace.len())
        .into_iter()
        .map(|(key, _)| key)
        .collect()
}

/// The sink speeds are the studio's `2^-layer`, in thirty-seconds of a
/// place, and a layer past the last reads as the last.
#[test]
fn a_layer_sinks_at_half_the_speed_of_the_one_above() {
    assert_eq!(sink_speed(0), 32, "a whole place a tick");
    for layer in 1..LAYERS {
        assert_eq!(
            sink_speed(layer) * 2,
            sink_speed(layer - 1),
            "layer {layer} sinks at half the speed of {}",
            layer - 1
        );
    }
    assert_eq!(sink_speed(LAYERS - 1), 1, "the slowest, a thirty-second");
    assert_eq!(
        sink_speed(LAYERS + 40),
        sink_speed(LAYERS - 1),
        "a layer past the last reads as the last"
    );
}

/// An arrival is a tick: everything already there sinks by its own layer's
/// speed, and the newcomer enters on top.
#[test]
fn an_arrival_sinks_every_other_entry_and_enters_on_top() {
    let mut pace = pacer();
    tick(&mut pace, 1, 0);
    tick(&mut pace, 2, 2);
    assert_eq!(pace.depth(&1), Some(sink_speed(0)));
    assert_eq!(pace.depth(&2), Some(0), "the newcomer");
    assert_eq!(placed(&pace), vec![2, 1]);

    tick(&mut pace, 3, 5);
    assert_eq!(pace.depth(&1), Some(2 * sink_speed(0)), "a fast sinker");
    assert_eq!(pace.depth(&2), Some(sink_speed(2)), "a slower one");
    assert_eq!(placed(&pace), vec![3, 2, 1], "shallowest first");
}

/// A new version climbs one place; one that was maintenance climbs none,
/// and its rank is dirty all the same because the row on screen changed.
#[test]
fn a_new_version_climbs_a_place_and_a_maintenance_one_does_not() {
    let mut pace = pacer();
    tick(&mut pace, 1, 0);
    tick(&mut pace, 2, 0);
    tick(&mut pace, 3, 0);
    assert_eq!(placed(&pace), vec![3, 2, 1]);

    let step = pace
        .step(&Batch::from_deltas(vec![Delta::update(
            1,
            (0, false, 0),
            (0, false, 1),
        )]))
        .expect("a new version");
    assert_eq!(placed(&pace), vec![3, 1, 2], "one place");
    assert_eq!(step.moved().len(), 2, "two ranks swapped");

    let step = pace
        .step(&Batch::from_deltas(vec![Delta::update(
            1,
            (0, false, 1),
            (0, true, 2),
        )]))
        .expect("a maintenance version");
    assert_eq!(placed(&pace), vec![3, 1, 2], "no place");
    assert_eq!(step.dirty(), Some(1..2), "and its rank is dirty");
}

/// Inside an equal-depth class a climb goes to the **top of the class**,
/// not up one rank — because the depths are already equal, so the swap
/// changes no number and the tie-break is re-stamped instead.
///
/// `crate::history::PaceLayered` documents it, and this is the
/// construction that reaches it: a layer-2 entry eight ticks old, a
/// layer-1 entry four ticks old and a layer-0 entry two ticks old all sit
/// at the same depth, `8/32 · 8 = 16/32 · 4 = 32/32 · 2`.
#[test]
fn a_climb_inside_an_equal_depth_class_goes_to_the_top_of_it() {
    let mut pace = pacer();
    // Tick 0: the slow one. Ticks 1 to 3, 5, 7 and 8: fillers.
    tick(&mut pace, 10, 2);
    tick(&mut pace, 1, 0);
    tick(&mut pace, 2, 0);
    tick(&mut pace, 3, 0);
    tick(&mut pace, 20, 1); // tick 4
    tick(&mut pace, 5, 0);
    tick(&mut pace, 30, 0); // tick 6
    tick(&mut pace, 7, 0);
    tick(&mut pace, 8, 0);

    let class = 8 * sink_speed(2);
    for key in [10, 20, 30] {
        assert_eq!(pace.depth(&key), Some(class), "key {key} is in the class");
    }
    assert_eq!(
        placed(&pace),
        vec![8, 7, 30, 20, 10, 5, 3, 2, 1],
        "inside the class the later entrant is on top"
    );

    // The oldest entrant of the class gets a new version.
    let step = pace
        .step(&Batch::from_deltas(vec![Delta::update(
            10,
            (2, false, 0),
            (2, false, 1),
        )]))
        .expect("a new version");
    assert_eq!(
        placed(&pace),
        vec![8, 7, 10, 30, 20, 5, 3, 2, 1],
        "it is the latest entrant of its class now, so it is on top of it — \
         two ranks, not one"
    );
    assert_eq!(step.dirty(), Some(2..5), "the class, and nothing else");
}

/// A departure takes its entry out and ticks nothing: a tick is a
/// publication, and this is the opposite of one.
#[test]
fn a_departure_ticks_nothing() {
    let mut pace = pacer();
    tick(&mut pace, 1, 0);
    tick(&mut pace, 2, 0);
    tick(&mut pace, 3, 0);
    let depths: Vec<Option<i64>> = [1u8, 3].iter().map(|key| pace.depth(key)).collect();

    let mut batch = Batch::new();
    batch.depart(2, (0, false, 0));
    let step = pace.step(&batch).expect("one leaves");
    assert_eq!(placed(&pace), vec![3, 1]);
    assert_eq!(
        [1u8, 3]
            .iter()
            .map(|key| pace.depth(key))
            .collect::<Vec<_>>(),
        depths,
        "nobody sank"
    );
    assert_eq!((step.len_before(), step.len_after()), (3, 2));
    assert_eq!(pace.state_rows(), 2, "the entry is gone, not shelved");
}

/// An empty pace order answers for an empty list, and a step over nothing
/// changes nothing.
#[test]
fn an_empty_pace_order_answers_for_an_empty_list() {
    let mut pace = pacer();
    assert!(pace.is_empty());
    assert_eq!(pace.len(), 0);
    assert_eq!(pace.at(0), None);
    assert_eq!(pace.rank(&0), None);
    assert_eq!(pace.depth(&0), None);
    assert_eq!(pace.range(0..9), Vec::new());
    assert_eq!(pace.state_rows(), 0);

    let step = pace.step(&Batch::new()).expect("legal");
    assert!(step.is_empty());
    assert!(step.moved().is_empty());
}

/// Illegal input is refused and nothing lands.
#[test]
fn a_pace_order_refuses_what_it_cannot_read() {
    let mut pace = pacer();
    tick(&mut pace, 1, 0);
    let before = placed(&pace);

    for (batch, want) in [
        (
            Batch::from_deltas(vec![Delta::arrive(1, (0, false, 0))]),
            Illegal::AlreadyHeld(1),
        ),
        (
            Batch::from_deltas(vec![Delta::depart(5, (0, false, 0))]),
            Illegal::NotHeld(5),
        ),
        (
            Batch::from_deltas(vec![Delta::update(1, (0, false, 9), (0, false, 1))]),
            Illegal::StaleOld(1),
        ),
        (
            Batch::from_deltas(vec![Delta {
                key: 1,
                old: None,
                new: None,
            }]),
            Illegal::EmptyDelta(1),
        ),
    ] {
        assert_eq!(pace.step(&batch).err(), Some(want));
        assert_eq!(placed(&pace), before, "nothing landed");
        assert_eq!(pace.state_rows(), 1);
    }
}

/// The two readings of a step never disagree: the dirty span is `None`
/// exactly when no rank was reported.
#[test]
fn the_dirty_span_is_none_exactly_when_no_rank_was_reported() {
    let mut keep = keeper();
    let mut pace = pacer();
    let batches = [
        arrivals(&[(0, (0, 0)), (1, (1, 0))]),
        Batch::new(),
        Batch::from_deltas(vec![Delta::update(0, (0, 0), (0, 1))]),
        Batch::from_deltas(vec![Delta::depart(1, (1, 0))]),
    ];
    for batch in &batches {
        let step = keep.step(batch).expect("legal");
        assert_eq!(
            step.dirty().is_none(),
            step.moved().is_empty(),
            "keep: {step:?}"
        );
        if let Some(span) = step.dirty() {
            let ranks: Vec<usize> = step.moved().iter().map(|delta| delta.key).collect();
            assert!(ranks.iter().all(|rank| span.contains(rank)));
            assert_eq!(span.start, ranks[0]);
            assert_eq!(span.end, ranks[ranks.len() - 1] + 1);
        }
    }
    let mut entering: Batch<u8, Entry> = Batch::new();
    entering.arrive(0, (0, false, 0));
    for batch in [
        entering,
        Batch::new(),
        Batch::from_deltas(vec![Delta::update(0, (0, false, 0), (0, true, 1))]),
    ] {
        let step = pace.step(&batch).expect("legal");
        assert_eq!(
            step.dirty().is_none(),
            step.moved().is_empty(),
            "pace: {step:?}"
        );
    }
}

// ---- the oracle's rows: examples moved out of the oracle ----------------

/// The pace order's rules one at a time, an empty batch, and illegal input
/// refused with nothing landing, over the oracle's own row type
/// ([`crate::oracle::model::Row`]).
///
/// They were in `oracle/history_law_tests.rs` until the oracle was held to
/// holding laws only (the TanStack Oracles checklist's ORC-016): each is
/// one history written by hand, so an example. The replay law over
/// generated and fixed histories, and the two counterexamples that show
/// where a history operator departs from a world function's laws, are
/// still there.
mod over_the_oracles_rows {
    use crate::delta::{Batch, Delta};
    use crate::history::{KeepOrder, PaceLayered, sink_speed};
    use crate::oracle::model::{self, Key, Row};

    type Keeper =
        KeepOrder<Key, Row, model::Ident, u8, fn(&Key, &Row) -> model::Ident, fn(&Row) -> u8>;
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

    fn arrivals(rows: &[(Key, Row)]) -> Batch<Key, Row> {
        let mut batch = Batch::new();
        for (key, row) in rows {
            batch.arrive(*key, *row);
        }
        batch
    }

    /// A row written back exactly as it was changes nothing, and a batch that
    /// says nothing changes nothing — as long as no identity is duplicated,
    /// which is the carve-out
    /// `oracle::history_law_tests::a_no_op_refresh_still_converges_a_duplicated_identity`
    /// states.
    #[test]
    fn an_empty_batch_changes_nothing() {
        let mut keep = keeper();
        let mut pace = pacer();
        let batch = arrivals(&[(0, row(0, 0)), (1, row(1, 0))]);
        keep.step(&batch).expect("two rows arrive");
        pace.step(&batch).expect("two rows arrive");
        let (kept, paced) = (keep.range(0..keep.len()), pace.range(0..pace.len()));

        let keep_step = keep.step(&Batch::new()).expect("an empty batch is legal");
        let pace_step = pace.step(&Batch::new()).expect("an empty batch is legal");
        assert!(keep_step.is_empty(), "no rank is dirty: {keep_step:?}");
        assert!(pace_step.is_empty(), "no rank is dirty: {pace_step:?}");
        assert!(keep_step.moved().is_empty() && pace_step.moved().is_empty());
        assert_eq!(keep.range(0..keep.len()), kept);
        assert_eq!(pace.range(0..pace.len()), paced);
        assert_eq!(keep.state_rows(), 4, "two rows and two ranks");
        assert_eq!(pace.state_rows(), 2);
    }

    /// A tick sinks every other entry by its own layer's speed, which is what
    /// makes the layers cross and the order worth maintaining.
    #[test]
    fn a_tick_sinks_every_other_entry_by_its_layers_speed() {
        // Layer 0 (slot 0) sinks a whole place a tick, layer 2 a quarter of
        // one.
        let fast = (0u8, row(0, 0));
        let slow = (1u8, row(2, 0));
        let mut pace = pacer();
        pace.step(&arrivals(&[fast, slow])).expect("both arrive");
        assert_eq!(pace.depth(&fast.0), Some(sink_speed(0)));
        assert_eq!(pace.depth(&slow.0), Some(0), "the newcomer is on top");

        pace.step(&arrivals(&[(2u8, row(1, 0))])).expect("a third");
        assert_eq!(
            pace.depth(&fast.0),
            Some(2 * sink_speed(0)),
            "the fast layer has sunk twice"
        );
        assert_eq!(
            pace.depth(&slow.0),
            Some(sink_speed(2)),
            "the slow layer a quarter of a place"
        );
        assert_eq!(
            pace.range(0..3)
                .iter()
                .map(|(key, _)| *key)
                .collect::<Vec<_>>(),
            vec![2, 1, 0],
            "shallowest first: the newcomer, the slow sinker, the fast one"
        );
    }

    /// A new version that was maintenance climbs no place — and its rank is
    /// dirty all the same, because the row on screen did change.
    #[test]
    fn a_maintenance_version_climbs_no_place_and_is_still_dirty() {
        let (under, over) = ((0u8, row(0, 0)), (1u8, row(0, 0)));
        let mut pace = pacer();
        pace.step(&arrivals(&[under, over])).expect("both arrive");
        let before = pace.range(0..2);

        // `maintenance_of` is "does not pass the filter", so flipping `live`
        // off is a maintenance version.
        let maintained = Row {
            live: false,
            ..under.1
        };
        assert!(model::maintenance_of(&maintained));
        let step = pace
            .step(&Batch::from_deltas(vec![Delta::update(
                under.0, under.1, maintained,
            )]))
            .expect("a new version");
        assert_eq!(
            pace.range(0..2)
                .iter()
                .map(|(key, _)| *key)
                .collect::<Vec<_>>(),
            before.iter().map(|(key, _)| *key).collect::<Vec<_>>(),
            "no place was climbed"
        );
        assert_eq!(step.moved().len(), 1, "and one rank is dirty: {step:?}");
        assert_eq!(step.dirty(), Some(1..2));
    }

    /// The top entry's new version has nowhere to climb to, and the step says
    /// only that its rank is dirty.
    #[test]
    fn a_new_version_of_the_top_entry_climbs_nowhere() {
        let top = (0u8, row(0, 0));
        let mut pace = pacer();
        pace.step(&arrivals(&[top])).expect("one row arrives");
        let edited = Row { body: 1, ..top.1 };
        let step = pace
            .step(&Batch::from_deltas(vec![Delta::update(
                top.0, top.1, edited,
            )]))
            .expect("a new version");
        assert_eq!(pace.range(0..1), vec![(top.0, edited)]);
        assert_eq!(step.dirty(), Some(0..1));
        assert_eq!(step.len_before(), 1);
        assert_eq!(step.len_after(), 1);
    }

    /// Illegal input is refused and **nothing lands**, in both operators: the
    /// half of the refusal precondition a history operator makes exactly as
    /// every other does.
    #[test]
    fn illegal_input_is_refused_and_nothing_lands() {
        let held = (0u8, row(1, 1));
        let other = (1u8, row(0, 0));
        let mut keep = keeper();
        let mut pace = pacer();
        keep.step(&arrivals(&[held, other])).expect("two arrive");
        pace.step(&arrivals(&[held, other])).expect("two arrive");
        let (kept, paced) = (keep.range(0..keep.len()), pace.range(0..pace.len()));
        let (kept_rows, paced_rows) = (keep.state_rows(), pace.state_rows());

        let stale = Row { body: 2, ..held.1 };
        let bad: [(&str, Batch<Key, Row>, crate::Illegal<Key>); 4] = [
            (
                "an arrival of a row already held",
                Batch::from_deltas(vec![Delta::arrive(held.0, held.1)]),
                crate::Illegal::AlreadyHeld(held.0),
            ),
            (
                "a departure of a row that is not held",
                Batch::from_deltas(vec![Delta::depart(9, held.1)]),
                crate::Illegal::NotHeld(9),
            ),
            (
                "an update whose old is not the value held",
                Batch::from_deltas(vec![Delta::update(held.0, stale, held.1)]),
                crate::Illegal::StaleOld(held.0),
            ),
            (
                "a delta with no old and no new",
                Batch::from_deltas(vec![crate::oracle::delta(held.0, None, None)]),
                crate::Illegal::EmptyDelta(held.0),
            ),
        ];
        for (what, batch, want) in bad {
            assert_eq!(keep.step(&batch).err(), Some(want.clone()), "keep: {what}");
            assert_eq!(pace.step(&batch).err(), Some(want), "pace: {what}");
            assert_eq!(keep.range(0..keep.len()), kept, "keep moved on: {what}");
            assert_eq!(pace.range(0..pace.len()), paced, "pace moved on: {what}");
            assert_eq!(keep.state_rows(), kept_rows);
            assert_eq!(pace.state_rows(), paced_rows);
        }
    }
}
