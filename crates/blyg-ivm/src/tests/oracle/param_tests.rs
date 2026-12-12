//! Law (g), over histories whose **query** changes as well as their data.
//!
//! `cargo test -p blyg-ivm law_g` runs the default case count;
//! `cargo test -p blyg-ivm law_g_long -- --ignored` runs many more,
//! longer histories.
//!
//! See [`param`](super::param) for the law's statement, for why both
//! orders of interleaving a `reparameterise` with a `step` are run, and
//! for how it reads for an operator that publishes ranks rather than
//! deltas.
//!
//! # Measured
//!
//! The figures the census asserts a floor against are in
//! [`the_schedule_reaches_a_change_that_changes_nothing`] and printed by
//! `param_report`.

use crate::delta::{Batch, Delta};
use crate::ops::{ArgMax, Ordered, ParamFilter};

use super::model::{self, Key, Row};
use super::param::{self, ParamHistory, When};
use super::campaign::{self, Campaign};
use super::{Broken, History, Laws, domain, fixed, pipes};

/// The parameters a plan's indices are read as. Three of each, so a change
/// can be to a parameter that keeps the same rows, to one that moves some,
/// or to the one already in force.
const KEEPS: [model::Keep; 3] = [
    model::Keep::Live,
    model::Keep::LowSlot,
    model::Keep::Everything,
];
const BYS: [model::By; 3] = [model::By::Slot, model::By::Body, model::By::BodyThenSlot];

/// Every parameterised operator, under `laws`, over one history and one
/// schedule.
fn check(h: &History, plan: &[Option<(usize, When)>], laws: Laws) {
    if let Err(broken) = every_operator(h, plan, laws) {
        panic!("{broken}");
    }
}

/// [`check`], answering the first broken law rather than panicking.
fn every_operator(
    h: &History,
    plan: &[Option<(usize, When)>],
    laws: Laws,
) -> Result<(), Box<Broken>> {
    let filtered = ParamHistory::new(h.clone(), plan, &KEEPS);
    param::laws_of_param::<pipes::ParamKept, _>(
        &filtered,
        laws,
        pipes::ParamKept::with,
        model::KeptUnder,
        model::Keep::Live,
    )?;
    let ordered = ParamHistory::new(h.clone(), plan, &BYS);
    param::laws_of_param::<pipes::Winning, _>(
        &ordered,
        laws,
        pipes::Winning::with,
        model::WinnersUnder,
        model::By::Body,
    )?;
    param::laws_of_param_order::<pipes::ParamIndex, _>(
        &ordered,
        laws,
        pipes::ParamIndex::with,
        model::OrderUnder,
        model::By::Slot,
    )?;
    Ok(())
}

/// (g), and (a) to (e) around it: a history of small edits with the
/// query changing at about a third of its steps, before the batch as
/// often as after it. A [`campaign`]: seeds 1, 2 and 3 and a random one.
#[test]
fn law_g_a_parameter_change_emits_the_difference_of_two_recomputes() {
    campaign::run(
        &Campaign::default_budget(
            module_path!(),
            "law_g_a_parameter_change_emits_the_difference_of_two_recomputes",
        ),
        &(domain::script(16), param::plan(20)),
        |(script, plan)| check(&domain::build(&script), &plan, Laws::ALL),
    );
}

/// (g) over every [`fixed`] history, under the fixed schedule the fault
/// controls use: the histories written by hand because a random one is not
/// trusted to reach them.
#[test]
fn law_g_holds_on_every_fixed_history() {
    for (what, h) in fixed::histories() {
        let plan = param::fixed_plan(h.batches.len());
        if let Err(broken) = every_operator(&h, &plan, Laws::ALL) {
            panic!("{what}: {broken}");
        }
    }
}

#[test]
#[ignore = "slow: the long run (see the module docs)"]
fn law_g_long_histories() {
    campaign::run(
        &Campaign {
            module: module_path!(),
            name: "law_g_long_histories",
            budget: 600,
            ignored: true,
        },
        &(domain::script(90), param::plan(100)),
        |(script, plan)| check(&domain::build(&script), &plan, Laws::ALL),
    );
}

fn row(slot: u8, body: u8, live: bool) -> Row {
    Row { slot, body, live }
}

/// Both orders of interleaving, by hand, because they are two claims and
/// the generated schedule mixes them.
///
/// An operator that recorded a new parameter and applied it lazily — on
/// the next step rather than now — passes the *after* order and fails the
/// *before* one, because the step that followed would still be judged
/// under the old predicate.
#[test]
fn law_g_a_reparameterise_and_a_step_compose_in_either_order() {
    let (live, dead) = (row(0, 0, true), row(1, 0, false));
    let mut batch: Batch<Key, Row> = Batch::new();
    batch.arrive(0, live);
    batch.arrive(1, dead);

    // The step first, then the parameter change.
    let mut first = ParamFilter::new(model::keep_fn(model::Keep::Live));
    let stepped = first.step(&batch).expect("two arrivals");
    let then_asked = first.reparameterise(model::keep_fn(model::Keep::Everything));
    assert_eq!(
        stepped.canonical().len(),
        1,
        "only the live row is in the view"
    );
    assert_eq!(
        then_asked.canonical().into_deltas(),
        vec![Delta::arrive(1, dead)],
        "and widening the predicate lets the other one in"
    );

    // The parameter change first, then the step.
    let mut second = ParamFilter::new(model::keep_fn(model::Keep::Live));
    let asked = second.reparameterise(model::keep_fn(model::Keep::Everything));
    assert!(
        asked.is_empty(),
        "nothing is held, so a wider predicate lets nothing in: {asked:?}"
    );
    let then_stepped = second.step(&batch).expect("two arrivals");
    assert_eq!(
        then_stepped.canonical().len(),
        2,
        "and the step that follows is judged under the new predicate"
    );

    // Both orders leave the same collection.
    let held = |keep: &ParamFilter<Key, Row, fn(&Row) -> bool>| -> Vec<(Key, Row)> {
        keep.rows().map(|(key, row)| (*key, *row)).collect()
    };
    assert_eq!(held(&first), held(&second));
}

/// A reparameterise to the predicate already in force emits nothing.
///
/// It is law (g) at `p1 == p2`, where the difference of two identical
/// recomputes is empty — and it is the case an operator answering with its
/// whole new collection fails loudest, since the collection is not empty
/// at all.
#[test]
fn law_g_asking_again_for_the_predicate_in_force_emits_nothing() {
    let mut keep = ParamFilter::new(model::keep_fn(model::Keep::Live));
    let mut batch: Batch<Key, Row> = Batch::new();
    for key in 0..6 {
        batch.arrive(key, row(key % model::SLOTS, 0, key % 2 == 0));
    }
    keep.step(&batch).expect("six arrivals");
    let again = keep.reparameterise(model::keep_fn(model::Keep::Live));
    assert!(again.is_empty(), "nothing changed: {again:?}");
    assert_eq!(keep.state_rows(), 6, "and the collection is still held");
}

/// A sort key an index can be handed another of: a function pointer, so
/// the same type names both the key in force and its replacement.
type SortKey = fn(&Row) -> (u8, u8);

/// An index whose sort key can change.
type Index = Ordered<Key, Row, (u8, u8), SortKey>;

/// An index of `rows`, ordered by `sort`, shown them in one batch.
fn index_of(rows: &[(Key, Row)], sort: SortKey) -> Index {
    let mut index = Ordered::new(sort);
    let mut batch: Batch<Key, Row> = Batch::new();
    for (key, row) in rows {
        batch.arrive(*key, *row);
    }
    index.step(&batch).expect("arrivals of rows not held");
    index
}

/// The keys an index lists, in rank order.
fn listed(index: &Index) -> Vec<Key> {
    index
        .range(0..index.len())
        .into_iter()
        .map(|(key, _)| key)
        .collect()
}

/// A new sort key moves every rank, so the dirty range is the **whole
/// index**, and that is said here rather than left implied.
///
/// The other two cases are what make the first a measurement rather than a
/// shrug: a sort key that reorders only the top of the list reports only
/// the top, and one that lists the rows in the order already in force
/// reports nothing at all.
#[test]
fn law_g_a_new_sort_key_dirties_the_whole_index() {
    // Slots ascending, bodies descending: the two orders are exact
    // reverses of one another.
    let reversing: Vec<(Key, Row)> = (0..6).map(|key| (key, row(key, 5 - key, true))).collect();
    let mut index = index_of(&reversing, model::sort_by_slot);
    assert_eq!(listed(&index), vec![0, 1, 2, 3, 4, 5]);

    let change = index.reparameterise(model::sort_by_body);
    assert_eq!(
        listed(&index),
        vec![5, 4, 3, 2, 1, 0],
        "the order is reversed"
    );
    assert_eq!(
        change.dirty(),
        Some(0..6),
        "every rank moved, so every rank is dirty — the whole index"
    );
    assert_eq!(
        (change.len_before(), change.len_after()),
        (6, 6),
        "the same rows, in another order"
    );

    let again = index.reparameterise(model::sort_by_body);
    assert_eq!(
        again.dirty(),
        None,
        "and the sort key already in force repaints nothing"
    );

    // Bodies that agree with the slots except for the lowest two, which
    // swap: a range of two ranks, not six.
    let top_swap: Vec<(Key, Row)> = (0..6)
        .map(|key| (key, row(key, if key < 2 { 1 - key } else { key }, true)))
        .collect();
    let mut index = index_of(&top_swap, model::sort_by_slot);
    assert_eq!(listed(&index), vec![0, 1, 2, 3, 4, 5]);
    let narrow = index.reparameterise(model::sort_by_body);
    assert_eq!(listed(&index), vec![1, 0, 2, 3, 4, 5]);
    assert_eq!(
        narrow.dirty(),
        Some(0..2),
        "only the two ranks that swapped, although a rebuild touched them all"
    );
}

/// A group whose winner changes under a new ordering is an **update**, and
/// a group whose winner does not change is not mentioned at all.
///
/// A reparameterise cannot move a row between groups — only the ordering
/// changed — so no group arrives or departs, and the batch names exactly
/// the groups a reader could tell apart.
#[test]
fn law_g_a_new_ordering_updates_only_the_groups_whose_winner_moved() {
    type Group = fn(&Key, &Row) -> u8;
    type Ord = fn(&Key, &Row) -> (u8, u8);
    let mut winners: ArgMax<Key, Row, u8, (u8, u8), Group, Ord> =
        ArgMax::new(model::group_of, model::ord_by_body);

    let mut batch: Batch<Key, Row> = Batch::new();
    // Group 0: two rows, and the one with the higher body is not the one
    // with the higher key — so the ordering is what decides it.
    batch.arrive(0, row(0, 2, true));
    batch.arrive(1, row(0, 1, true));
    // Group 1: one row, so no ordering can change its winner.
    batch.arrive(2, row(1, 0, true));
    winners.step(&batch).expect("three arrivals");
    assert_eq!(winners.winner(&0), Some((0, row(0, 2, true))));

    // By slot the two rows of group 0 tie, and the greater row key wins.
    let out = winners.reparameterise(model::ord_by_slot);
    let moved = out.canonical().into_deltas();
    assert_eq!(moved.len(), 1, "only group 0 moved: {moved:?}");
    assert_eq!(moved[0].key, 0);
    assert_eq!(moved[0].old, Some((0, row(0, 2, true))));
    assert_eq!(
        moved[0].new,
        Some((1, row(0, 1, true))),
        "a tie on the ordering key goes to the greater row key"
    );
    assert_eq!(
        winners.winner(&1),
        Some((2, row(1, 0, true))),
        "and the group with one row was never mentioned"
    );
}

/// The parameter a closure captured, which is the shape `Smart::Today`
/// has: the predicate reads a value that is not in the row at all, and
/// midnight is a `reparameterise` with no input delta anywhere.
///
/// This is why `reparameterise` takes the operator's own closure type
/// rather than a parameter type. A caller that has to capture something
/// picks `Box<dyn Fn>`; one switching between two named predicates uses a
/// function pointer; the operator needs no opinion about which.
#[test]
fn law_g_a_predicate_can_capture_a_parameter_that_is_not_in_the_row() {
    type Today = Box<dyn Fn(&Row) -> bool>;

    // "Today" is the slot that matches the day, and nothing in a row says
    // which day it is.
    fn is_today(day: u8) -> Today {
        Box::new(move |row: &Row| row.slot == day)
    }

    let mut keep: ParamFilter<Key, Row, Today> = ParamFilter::new(is_today(0));
    let mut batch: Batch<Key, Row> = Batch::new();
    for key in 0..6 {
        batch.arrive(key, row(key % 2, 0, true));
    }
    let today = keep.step(&batch).expect("six arrivals");
    assert_eq!(today.canonical().len(), 3, "the three rows in slot 0");

    // Midnight: no delta anywhere, and the view changes completely.
    let moved = keep.reparameterise(is_today(1)).canonical().into_deltas();
    assert_eq!(moved.len(), 6, "three leave and three arrive: {moved:?}");
    assert_eq!(moved.iter().filter(|d| d.is_departure()).count(), 3);
    assert_eq!(moved.iter().filter(|d| d.is_arrival()).count(), 3);
}

/// How many parameter changes the schedule asks for, and how many of them
/// change nothing.
fn schedule_census() -> (usize, usize) {
    let scripts = domain::draw(&domain::script(16), 400, 7);
    let plans = domain::draw(&param::plan(20), 400, 9);
    let (mut total, mut empty) = (0, 0);
    for (script, plan) in scripts.iter().zip(&plans) {
        let ph = ParamHistory::new(domain::build(script), plan, &KEEPS);
        let (asked, nothing) = param::census::<pipes::ParamKept, _>(
            &ph,
            pipes::ParamKept::with,
            model::KeptUnder,
            model::Keep::Live,
        );
        total += asked;
        empty += nothing;
    }
    (total, empty)
}

/// The schedule reaches a parameter change that **changes nothing**,
/// often.
///
/// A law stated only about parameter changes that move rows would never
/// visit the state an operator answering with its whole new collection
/// looks right in. Measured: of **1,371** parameter changes the schedules
/// ask for, **676** change nothing — a predicate asked for again, or asked
/// of a world none of whose rows it moves. The floor is at about half that
/// and is not to be lowered: a census that cannot meet it means the
/// schedule stopped reaching the state, and the schedule is what should
/// change.
#[test]
fn the_schedule_reaches_a_change_that_changes_nothing() {
    const FLOOR: usize = 300;
    let (total, empty) = schedule_census();
    assert!(
        empty >= FLOOR,
        "the schedule asked for {total} parameter changes and {empty} of them changed \
         nothing, floor {FLOOR}"
    );
}

/// The figures the module docs quote, printed rather than asserted:
/// `cargo test -p blyg-ivm param_report -- --ignored --nocapture`.
#[test]
#[ignore = "a report, not a check (see the module docs)"]
fn param_report() {
    let (total, empty) = schedule_census();
    println!("parameter changes asked for: {total}, changing nothing: {empty}");
}
