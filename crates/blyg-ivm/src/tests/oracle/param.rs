//! Law (g): the query changing while the world stands still.
//!
//! > `reparameterise(p2)` emits exactly
//! > `diff(recompute(world, p1), recompute(world, p2))`.
//!
//! It is law (a) with the two recomputes taken over **one** world and two
//! parameters, instead of two worlds and one parameter, and that is the
//! whole of its content. It needs its own letter because it is the one
//! transition a delta model cannot express: `Smart::Today` is
//! `is_today(row, now)`, so at midnight the predicate's answer changes for
//! rows nothing has touched, and there is no batch anywhere to carry it.
//!
//! # What this harness adds, and what it reuses
//!
//! It reuses [`History`](super::History) — the same worlds, the same
//! differences, the same hand-built awkward inputs — and the same
//! [`Model`](super::model::Model) trait, because a model *of a parameter*
//! ([`KeptUnder`](super::model::KeptUnder) and its two siblings) is still
//! a from-scratch recompute of a world. What it adds is a **schedule**: at
//! some steps the operator is asked for a different parameter, either
//! before the step's batch or after it.
//!
//! The two orders both run, because they are different claims. A
//! reparameterise before a step changes what the step's own output has to
//! be; one after it changes what the next step's does. An operator that
//! recorded the new parameter and applied it lazily would pass one and
//! fail the other.
//!
//! # Which laws are checked around a reparameterise
//!
//! (g) on the emitted batch, and then (b), (d) and (e) exactly as
//! [`laws_of_stage`](super::laws_of_stage) checks them after a step — the
//! accumulated output is the recompute under the new parameter, the state
//! size is the model's figure, and the output is minimal. (c) runs as it
//! does elsewhere: a fork is handed the same batches in pieces and the
//! same parameter changes at the same points, and must end where the
//! atomic one did.
//!
//! (a) is checked at every step, against the model of whichever parameter
//! is in force — so a reparameterise that quietly left the operator in a
//! half-changed state is caught by the very next step even if its own
//! output happened to look right.
//!
//! # An ordered index emits ranks, not deltas
//!
//! For [`ParamIndex`](super::pipes::ParamIndex) law (g) reads as the exact
//! claim an [`OrderChange`] makes, the same translation law (a) already
//! gets: the two lengths are the two recomputes' lengths, the rows it
//! lists afterwards are the recompute under the new parameter, and
//! [`dirty()`](OrderChange::dirty) holds every rank whose occupant
//! differs between the two. Soundness, not minimality — and for a real
//! change of sort key the range is the whole index, which
//! `a_new_sort_key_dirties_the_whole_index` (in `ops_tests`, with the
//! other examples over the oracle's rows) says in so many words rather
//! than leaving it implied.

use std::fmt::Debug;

use proptest::prelude::*;

use crate::Illegal;
use crate::delta::Batch;
use crate::ops::OrderChange;

use super::model::{self, Key, Model, OrderModel, Row};
use super::{Broken, History, Law, Laws, require};

/// When a parameter change happens, relative to a step's batch.
///
/// Both, because they are different claims: see the module docs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// Before the step's batch is delivered.
    Before,
    /// After it.
    After,
}

/// A history with a parameter schedule: per step, a parameter to switch to
/// and when.
#[derive(Clone, Debug)]
pub struct ParamHistory<P> {
    /// The worlds and batches, unchanged.
    pub history: History,
    /// Per step, the parameter to ask for and when, or nothing.
    pub changes: Vec<Option<(P, When)>>,
}

impl<P: Copy> ParamHistory<P> {
    /// A schedule over `history`, reading `plan` as indices into
    /// `parameters`.
    ///
    /// The plan is generated as indices rather than as parameters so that
    /// one generated plan drives every parameterised operator, whatever
    /// its own parameter type is: the same history, the same steps, the
    /// same points of change.
    pub fn new(history: History, plan: &[Option<(usize, When)>], parameters: &[P]) -> Self {
        let changes = (0..history.batches.len())
            .map(|i| {
                plan.get(i)
                    .copied()
                    .flatten()
                    .map(|(at, when)| (parameters[at % parameters.len()], when))
            })
            .collect();
        Self { history, changes }
    }
}

/// A parameter change to ask for at a step, as an index into the caller's
/// parameters. About a third of steps carry one, so a history of a dozen
/// steps changes the query several times and still has runs of steps that
/// do not.
pub fn plan(steps: usize) -> impl Strategy<Value = Vec<Option<(usize, When)>>> {
    let change = (
        0usize..4,
        prop_oneof![Just(When::Before), Just(When::After)],
    );
    proptest::collection::vec(proptest::option::weighted(0.34, change), steps)
}

/// A schedule with no dice in it: every third step asks for the next
/// parameter, alternating before and after the batch.
///
/// The fault tests need one, because a control has to be run against the
/// same schedule every time for its table to mean anything, and because a
/// fault that only shows up at one shrunken seed is a fault nobody can
/// reproduce.
pub fn fixed_plan(steps: usize) -> Vec<Option<(usize, When)>> {
    (0..steps)
        .map(|i| {
            (i % 3 == 1).then(|| {
                let when = if (i / 3) % 2 == 0 {
                    When::Before
                } else {
                    When::After
                };
                (i, when)
            })
        })
        .collect()
}

/// A parameterised keyed operator under the laws.
///
/// It is [`Stage`](super::Stage) plus a parameter: `step` is the
/// operator's own, `reparameterise` is the thing law (g) is about.
pub trait ParamStage {
    /// The key the operator publishes under.
    type K: Ord + Clone + Debug;
    /// The value it publishes.
    type V: Clone + PartialEq + Debug;
    /// The parameter its query is.
    type P: Copy + Debug + PartialEq;

    /// The operator's step.
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Self::K, Self::V>, Illegal<Key>>;

    /// Asks for another parameter, and answers with the batch the change
    /// causes.
    fn reparameterise(&mut self, parameter: Self::P) -> Batch<Self::K, Self::V>;

    /// What the operator says it holds.
    fn state_rows(&self) -> usize;

    /// The rows it holds, for (c)'s state comparison.
    fn state(&self) -> Vec<(Self::K, Self::V)>;
}

/// A parameterised ordered index under the laws.
pub trait ParamOrderedLike {
    /// The parameter its sort key is.
    type P: Copy + Debug + PartialEq;

    /// The index's step.
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<OrderChange, Illegal<Key>>;

    /// Asks for another sort key, and answers with what the change did to
    /// the ranks.
    fn reparameterise(&mut self, parameter: Self::P) -> OrderChange;

    /// The count a virtualised list would use.
    fn reported_len(&self) -> usize;

    /// Every row it would draw, in rank order.
    fn rows(&self) -> Vec<(Key, Row)>;

    /// What it says it holds.
    fn state_rows(&self) -> usize;
}

/// (a), (b), (c), (d), (e) and (g) over a parameterised keyed operator,
/// for the whole of one history and its schedule.
pub fn laws_of_param<S, M>(
    ph: &ParamHistory<S::P>,
    laws: Laws,
    make: impl Fn(S::P) -> S,
    model: impl Fn(S::P) -> M,
    first: S::P,
) -> Result<(), Box<Broken>>
where
    S: ParamStage,
    M: Model<K = S::K, V = S::V>,
{
    let h = &ph.history;
    let mut op = make(first);
    let mut forked = make(first);
    let mut acc: Batch<S::K, S::V> = Batch::new();
    let mut forked_acc: Batch<S::K, S::V> = Batch::new();
    let mut parameter = first;
    let fork = laws.has(Law::C);

    for (i, batch) in h.batches.iter().enumerate() {
        super::assert_canonical_input(batch);
        let change = ph.changes[i];

        // A reparameterise *before* the step: the world is the one the
        // last step left, and the step that follows has to be right under
        // the new parameter.
        if let Some((next, When::Before)) = change {
            let world = &h.worlds[..=i];
            let out = op.reparameterise(next);
            check_reparameterise(
                &out,
                &model(parameter),
                &model(next),
                world,
                i,
                laws,
                "before",
            )?;
            acc = acc.concat(out);
            after_reparameterise(&op, &acc, &model(next), world, i, laws)?;
            if fork {
                let out = forked.reparameterise(next);
                forked_acc = forked_acc.concat(out);
            }
            parameter = next;
        }

        let before = &h.worlds[..=i];
        let after = &h.worlds[..=i + 1];
        let here = model(parameter);

        let out = op.step(batch).map_err(|e| {
            Box::new(Broken::new(
                Law::Refusal,
                format!("step {i} refused a difference of two worlds: {e}"),
            ))
        })?;
        super::minimal(laws, i, &out)?;

        let want = model::diff(&here.recompute(before), &here.recompute(after)).canonical();
        let got = out.clone().canonical();
        require(laws, Law::A, got == want, || {
            format!(
                "step {i} at {parameter:?} emitted {got:?}, and the two recomputes differ \
                 by {want:?}"
            )
        })?;
        acc = acc.concat(out);
        after_reparameterise(&op, &acc, &here, after, i, laws)?;

        if fork {
            for piece in super::split(batch, h.chunks[i]) {
                let out = forked.step(&piece).map_err(|e| {
                    Box::new(Broken::new(
                        Law::C,
                        format!("step {i}: a sub-batch of a canonical batch was refused: {e}"),
                    ))
                })?;
                forked_acc = forked_acc.concat(out);
            }
        }

        // A reparameterise *after* the step: the world is the one the step
        // just made.
        if let Some((next, When::After)) = change {
            let out = op.reparameterise(next);
            check_reparameterise(&out, &here, &model(next), after, i, laws, "after")?;
            acc = acc.concat(out);
            after_reparameterise(&op, &acc, &model(next), after, i, laws)?;
            if fork {
                let out = forked.reparameterise(next);
                forked_acc = forked_acc.concat(out);
            }
            parameter = next;
        }

        if fork {
            let (split_means, whole_means) =
                (forked_acc.clone().canonical(), acc.clone().canonical());
            require(laws, Law::C, split_means == whole_means, || {
                format!(
                    "step {i}: split delivery accumulated {split_means:?}, atomic \
                     delivery {whole_means:?}"
                )
            })?;
            require(laws, Law::C, forked.state() == op.state(), || {
                format!(
                    "step {i}: split delivery holds {:?}, atomic {:?} — a divergence in \
                     state nobody publishes",
                    forked.state(),
                    op.state()
                )
            })?;
            require(laws, Law::C, forked.state_rows() == op.state_rows(), || {
                format!(
                    "step {i}: split delivery holds {} rows, atomic {}",
                    forked.state_rows(),
                    op.state_rows()
                )
            })?;
        }
    }

    require(laws, Law::D, op.state_rows() == 0, || {
        format!(
            "the whole collection departed and the operator still holds {} rows",
            op.state_rows()
        )
    })?;
    Ok(())
}

/// (g) and (e) over one emitted parameter change.
fn check_reparameterise<K, V, M>(
    out: &Batch<K, V>,
    was: &M,
    is: &M,
    worlds: &[model::World],
    step: usize,
    laws: Laws,
    when: &str,
) -> Result<(), Box<Broken>>
where
    K: Ord + Clone + Debug,
    V: Clone + PartialEq + Debug,
    M: Model<K = K, V = V>,
{
    super::minimal(laws, step, out)?;
    let want = model::diff(&was.recompute(worlds), &is.recompute(worlds)).canonical();
    let got = out.clone().canonical();
    require(laws, Law::G, got == want, || {
        format!(
            "step {step}: a reparameterise {when} the batch emitted {got:?}, and the two \
             recomputes of one world differ by {want:?}"
        )
    })
}

/// (b) and (d), after a step or a reparameterise.
fn after_reparameterise<S, M>(
    op: &S,
    acc: &Batch<S::K, S::V>,
    model: &M,
    worlds: &[model::World],
    step: usize,
    laws: Laws,
) -> Result<(), Box<Broken>>
where
    S: ParamStage,
    M: Model<K = S::K, V = S::V>,
{
    let held = acc.to_state();
    let should = model.recompute(worlds);
    require(laws, Law::B, held == should, || {
        format!(
            "step {step}: every batch so far leaves {held:?}, and a recompute of the \
             collection is {should:?}"
        )
    })?;
    let rows = model.state_rows(worlds);
    require(laws, Law::D, op.state_rows() == rows, || {
        format!(
            "step {step}: the operator holds {} rows, the model {rows}",
            op.state_rows()
        )
    })
}

/// (a), (b), (d), (f) and (g) over a parameterised ordered index.
pub fn laws_of_param_order<O, M>(
    ph: &ParamHistory<O::P>,
    laws: Laws,
    make: impl Fn(O::P) -> O,
    model: impl Fn(O::P) -> M,
    first: O::P,
) -> Result<(), Box<Broken>>
where
    O: ParamOrderedLike,
    M: OrderModel,
{
    let h = &ph.history;
    let mut index = make(first);
    let mut parameter = first;

    for (i, batch) in h.batches.iter().enumerate() {
        let change = ph.changes[i];

        if let Some((next, When::Before)) = change {
            resorted(
                &mut index,
                parameter,
                next,
                &model,
                &h.worlds[..=i],
                i,
                laws,
            )?;
            parameter = next;
        }

        let before = &h.worlds[..=i];
        let after = &h.worlds[..=i + 1];
        let here = model(parameter);
        let was = index.rows();
        let change_out = index.step(batch).map_err(|e| {
            Box::new(Broken::new(
                Law::Refusal,
                format!("step {i} refused a difference of two worlds: {e}"),
            ))
        })?;
        let now = index.rows();

        let (len_before, len_after) = (here.ordered(before).len(), here.ordered(after).len());
        require(laws, Law::A, change_out.len_before() == len_before, || {
            format!(
                "step {i} at {parameter:?}: it reports {} rows before, the model {len_before}",
                change_out.len_before()
            )
        })?;
        require(laws, Law::A, change_out.len_after() == len_after, || {
            format!(
                "step {i} at {parameter:?}: it reports {} rows after, the model {len_after}",
                change_out.len_after()
            )
        })?;
        let order = here.ordered(after);
        require(laws, Law::B, now == order, || {
            format!("step {i} at {parameter:?}: it lists {now:?}, a recompute lists {order:?}")
        })?;
        require(
            laws,
            Law::D,
            index.state_rows() == here.state_rows(after),
            || {
                format!(
                    "step {i}: the index holds {} rows, the model {}",
                    index.state_rows(),
                    here.state_rows(after)
                )
            },
        )?;
        super::dirty_is_sound(laws, i, &change_out, &was, &now)?;

        if let Some((next, When::After)) = change {
            resorted(&mut index, parameter, next, &model, after, i, laws)?;
            parameter = next;
        }
    }

    require(laws, Law::D, index.state_rows() == 0, || {
        format!(
            "the whole collection departed and the index still holds {} rows",
            index.state_rows()
        )
    })?;
    Ok(())
}

/// (g) for an index: the two lengths are the two recomputes' lengths, the
/// rows listed afterwards are the recompute under the new parameter, and
/// `dirty()` holds every rank whose occupant the two recomputes disagree
/// about.
fn resorted<O, M>(
    index: &mut O,
    was: O::P,
    is: O::P,
    model: &impl Fn(O::P) -> M,
    worlds: &[model::World],
    step: usize,
    laws: Laws,
) -> Result<(), Box<Broken>>
where
    O: ParamOrderedLike,
    M: OrderModel,
{
    let (before, after) = (model(was).ordered(worlds), model(is).ordered(worlds));
    let listed = index.rows();
    let change = index.reparameterise(is);

    require(laws, Law::G, change.len_before() == before.len(), || {
        format!(
            "step {step}: a reparameterise reports {} rows before, the recompute at \
             {was:?} lists {}",
            change.len_before(),
            before.len()
        )
    })?;
    require(laws, Law::G, change.len_after() == after.len(), || {
        format!(
            "step {step}: a reparameterise reports {} rows after, the recompute at \
             {is:?} lists {}",
            change.len_after(),
            after.len()
        )
    })?;
    require(laws, Law::G, index.rows() == after, || {
        format!(
            "step {step}: after a reparameterise to {is:?} it lists {:?}, a recompute \
             lists {after:?}",
            index.rows()
        )
    })?;
    require(laws, Law::G, index.reported_len() == after.len(), || {
        format!(
            "step {step}: after a reparameterise it counts {} rows and lists {}",
            index.reported_len(),
            index.rows().len()
        )
    })?;
    require(
        laws,
        Law::D,
        index.state_rows() == model(is).state_rows(worlds),
        || {
            format!(
                "step {step}: after a reparameterise the index holds {} rows, the model {}",
                index.state_rows(),
                model(is).state_rows(worlds)
            )
        },
    )?;
    // (f)'s claim, about the ranks a parameter change moved rather than
    // the ranks a batch moved. `listed` is what it was drawing; the model
    // says what it should be drawing now.
    super::dirty_is_sound(laws, step, &change, &listed, &after)
}

/// How often a schedule reaches a parameter change that **changes
/// nothing**: the state in which a reparameterise that emitted the new
/// collection instead of the difference would look right, and the one a
/// law stated only about busy changes would never visit.
///
/// Returns the changes a schedule asked for and how many of them the two
/// recomputes agree about.
pub fn census<S, M>(
    ph: &ParamHistory<S::P>,
    make: impl Fn(S::P) -> S,
    model: impl Fn(S::P) -> M,
    first: S::P,
) -> (usize, usize)
where
    S: ParamStage,
    M: Model<K = S::K, V = S::V>,
{
    let h = &ph.history;
    let mut op = make(first);
    let mut parameter = first;
    let (mut total, mut empty) = (0, 0);
    let changes_nothing = |was: S::P, is: S::P, worlds: &[model::World]| {
        usize::from(model(was).recompute(worlds) == model(is).recompute(worlds))
    };

    for (i, batch) in h.batches.iter().enumerate() {
        if let Some((next, When::Before)) = ph.changes[i] {
            total += 1;
            empty += changes_nothing(parameter, next, &h.worlds[..=i]);
            op.reparameterise(next);
            parameter = next;
        }
        if op.step(batch).is_err() {
            break;
        }
        if let Some((next, When::After)) = ph.changes[i] {
            total += 1;
            empty += changes_nothing(parameter, next, &h.worlds[..=i + 1]);
            op.reparameterise(next);
            parameter = next;
        }
    }
    (total, empty)
}
