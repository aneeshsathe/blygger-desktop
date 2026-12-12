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

use super::campaign::{self, Campaign};
use super::model;
use super::param::{self, ParamHistory, When};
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
