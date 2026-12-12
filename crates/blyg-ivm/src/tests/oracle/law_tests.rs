//! The laws, over random correlated histories and over the directed ones
//! random edits never reach.
//!
//! `cargo test -p blyg-ivm law` runs the default case count;
//! `cargo test -p blyg-ivm law_long -- --ignored` runs many more, longer
//! histories.
//!
//! Every operator and both chains go through the same six laws, because a
//! law that holds of one operator and not of two composed is not a law of
//! the engine. The two-input operators go through them on a world cut in
//! two by key (`pipes::join_sides`), so the generator's ordinary edits
//! move both sides of a join without the generator knowing one exists.
//! Law (g) — the query changing rather than the data — is in
//! [`param_tests`](super::param_tests), because it needs a schedule of
//! parameter changes as well as a history.

use super::campaign::{self, Campaign};
use super::model;
use super::{Broken, History, Laws, OrderedLike, domain, fixed, pipes};

/// Every operator and both chains, under `laws`, over one history.
///
/// A broken law panics with its letter and its own sentence; the campaign
/// prints the history it shrank to.
pub fn check(h: &History, laws: Laws) {
    if let Err(broken) = every_operator(h, laws) {
        panic!("{broken}");
    }
}

/// [`check`], answering the first broken law rather than panicking.
fn every_operator(h: &History, laws: Laws) -> Result<(), Box<Broken>> {
    super::laws_of_stage::<pipes::Kept, _>(h, laws, pipes::Kept::new, &model::Kept)?;
    super::laws_of_stage::<pipes::Mapped, _>(h, laws, pipes::Mapped::new, &model::Mapped)?;
    super::laws_of_stage::<pipes::KeptMapped, _>(
        h,
        laws,
        pipes::KeptMapped::new,
        &model::KeptMapped,
    )?;
    super::laws_of_stage::<pipes::Grouped, _>(h, laws, pipes::Grouped::new, &model::Grouped)?;
    super::laws_of_stage::<pipes::Counting, _>(h, laws, pipes::Counting::new, &model::Counts)?;
    super::laws_of_order::<pipes::Index, _>(h, laws, pipes::Index::new, &model::Order)?;
    super::laws_of_order::<pipes::KeptIndex, _>(h, laws, pipes::KeptIndex::new, &model::KeptOrder)?;
    super::laws_of_stage::<pipes::Joining, _>(h, laws, pipes::Joining::new, &model::Paired)?;
    super::laws_of_stage::<pipes::LeftJoining, _>(
        h,
        laws,
        pipes::LeftJoining::new,
        &model::PairedOrNone,
    )?;
    super::laws_of_stage::<pipes::Uniting, _>(h, laws, pipes::Uniting::new, &model::Both)?;
    super::laws_of_stage::<pipes::Winning, _>(
        h,
        laws,
        pipes::Winning::new,
        &model::WinnersUnder(model::By::Body),
    )?;
    super::laws_of_stage::<pipes::ParamKept, _>(
        h,
        laws,
        pipes::ParamKept::new,
        &model::KeptUnder(model::Keep::Live),
    )?;
    super::laws_of_order::<pipes::ParamIndex, _>(
        h,
        laws,
        pipes::ParamIndex::new,
        &model::OrderUnder(model::By::Slot),
    )?;
    Ok(())
}

/// (a) to (f), over correlated worlds: an initial world and a sequence
/// of small edits, with the batch at each step the difference of two
/// worlds. A [`campaign`]: seeds 1, 2 and 3 and a random one.
#[test]
fn law_every_operator_holds_on_a_history_of_small_edits() {
    campaign::run(
        &Campaign::default_budget(
            module_path!(),
            "law_every_operator_holds_on_a_history_of_small_edits",
        ),
        &domain::script(24),
        |script| check(&domain::build(&script), Laws::ALL),
    );
}

#[test]
#[ignore = "slow: the long run (see the module docs)"]
fn law_long_histories() {
    campaign::run(
        &Campaign {
            module: module_path!(),
            name: "law_long_histories",
            budget: 2000,
            ignored: true,
        },
        &domain::script(120),
        |script| check(&domain::build(&script), Laws::ALL),
    );
}

/// (a) to (f) over every [`fixed`] history: the ones written by hand
/// because a random history is not trusted to reach them — twenty rows
/// with the top removed each time, and a history built to enter each
/// census state and refusal.
#[test]
fn law_every_operator_holds_on_every_fixed_history() {
    for (what, h) in fixed::histories() {
        if let Err(broken) = every_operator(&h, Laws::ALL) {
            panic!("{what}: {broken}");
        }
    }
}

/// (f) is soundness, and this is the case `ops.rs` documents as
/// deliberately wider than it needs to be: two in-place value changes with
/// untouched ranks between them. The dirty range spans the lot, because
/// proving which of the ranks between moved costs more than redrawing
/// them. The assertion is that every changed rank is **inside** it, and
/// then — to pin the conservatism down rather than leave it implied — that
/// the range really is wider than the ranks that changed, so a minimality
/// law would fail here against correct code.
#[test]
fn law_a_conservative_dirty_range_is_sound_and_not_minimal() {
    let h = domain::directed_straddling_changes(7);
    check(&h, Laws::ALL);

    let mut index = pipes::Index::new();
    index.step(&h.batches[0]).expect("the rows arrive");
    let before = index.rows();
    let change = index.step(&h.batches[1]).expect("two bodies change");
    let after = index.rows();
    let changed: Vec<usize> = (0..after.len().max(before.len()))
        .filter(|i| before.get(*i) != after.get(*i))
        .collect();
    assert_eq!(changed, vec![0, 6], "the lowest rank and the highest");
    let dirty = change.dirty().expect("something changed");
    assert!(
        changed.iter().all(|rank| dirty.contains(rank)),
        "(f) {dirty:?} must hold {changed:?}"
    );
    assert_eq!(
        dirty,
        0..7,
        "and it is the whole span, not the two ranks: conservative on purpose"
    );
}
