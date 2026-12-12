//! The generator: correlated worlds, and the inputs a difference of two
//! worlds can never be.
//!
//! **Correlated, not independent.** A history is one initial world and a
//! sequence of small edits — a row arrives, departs, changes body, changes
//! sort slot, is written back unchanged — and the worlds are the fold.
//! Independent random worlds almost never produce the transitions worth
//! testing: a row promoted into the window unchanged, a row edited while
//! outside it and promoted later, a change landing in a tie class that
//! straddles a rank boundary. `census` measures both generators against
//! those three states rather than taking it on trust, and the numbers are
//! recorded there.
//!
//! **Narrow domains.** [`model::KEYS`] keys, [`model::SLOTS`] sort slots,
//! [`model::BODIES`] bodies. Arrivals outweigh departures two to one, so a
//! world settles at about two thirds of the keys: enough rows that several
//! ranks past the window exist, which is what a promotion needs. A step
//! applies up to five edits, so the rows around a row that sits still move
//! often enough to promote it.
//!
//! **Awkward input is generated, not bolted on.** A difference of two
//! worlds is always canonical and always legal, so the inputs that are not
//! are built by hand against the world the operator holds at that step:
//! every [`Illegal`] variant, and a no-op update that must mean nothing.
//! [`BadKind`] is the list, and `census::every_refusal_is_reachable`
//! asserts each one is actually reached.

use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

use crate::Illegal;
use crate::delta::{Batch, Delta};

use super::model::{self, Key, OrderModel as _, Row, World};
use super::{Bad, History, Refusal, delta};

/// A row as the generator spells it: slot, body, liveness.
pub type Spec = (u8, u8, bool);

/// A row from its spec.
fn row_of((slot, body, live): Spec) -> Row {
    Row { slot, body, live }
}

/// One small edit to a world. An edit naming a key the world does not hold
/// does nothing, which is how an empty batch arises: the step happens, the
/// world does not change, and every operator must change nothing.
#[derive(Clone, Copy, Debug)]
pub enum Edit {
    /// A row arrives, or is written over if it is already there.
    Arrive(Key, Spec),
    /// A row departs.
    Depart(Key),
    /// A row's body changes: its rank is dirty and it does not move.
    Body(Key, u8),
    /// A row's sort slot changes: it moves.
    Slot(Key, u8),
    /// A row's liveness flips: an arrival or a departure to everything
    /// behind a filter, and an ordinary update in front of one.
    Live(Key),
    /// A row is written back exactly as it was: the world does not change,
    /// so the batch is empty.
    Touch(Key),
}

/// An input the generator builds by hand. A difference of two worlds can
/// never be one of these.
#[derive(Clone, Copy, Debug)]
pub enum BadKind {
    /// An arrival of a row the operator already holds.
    AlreadyHeld,
    /// The same absent key arriving **twice in one batch**. Illegal for
    /// the same reason, and a different reading: the batch is checked
    /// against itself, not only against what is held.
    ArrivesTwice,
    /// A departure of a row it does not hold.
    NotHeld,
    /// An update whose `old` is not the value held.
    StaleOld,
    /// A *departure* whose `old` is not the value held. Its own kind
    /// because the operator that takes a retraction on trust — checking
    /// the key and not the value — passes every other one.
    StaleOldDeparture,
    /// A delta with no old and no new.
    EmptyDelta,
    /// More departures from one group than it has rows: the only thing a
    /// count can see, since a count is all it holds.
    CountUnder,
    /// A legal update whose `old` and `new` are the same. It must mean
    /// nothing: no state moves and the canonical output is empty.
    NoOp,
}

/// One step of a history.
#[derive(Clone, Debug)]
pub struct Step {
    /// The edits that make the next world.
    pub edits: Vec<Edit>,
    /// How many deltas the split fork is handed at a time (`0` = all).
    pub chunk: usize,
    /// An awkward input to offer a fresh operator replayed to this step.
    pub bad: Option<BadKind>,
}

/// A whole history, before it is folded: the initial world's rows, the
/// steps, and the split patterns for the two implicit transitions (the
/// initial world arriving, and the whole collection departing at the end).
pub type Script = (Vec<(Key, Spec)>, Vec<Step>, usize, usize);

/// Applies one edit. An edit on a key the world does not hold does
/// nothing.
fn apply(world: &mut World, edit: Edit) {
    match edit {
        Edit::Arrive(key, spec) => {
            world.insert(key, row_of(spec));
        }
        Edit::Depart(key) => {
            world.remove(&key);
        }
        Edit::Body(key, body) => {
            if let Some(row) = world.get_mut(&key) {
                row.body = body;
            }
        }
        Edit::Slot(key, slot) => {
            if let Some(row) = world.get_mut(&key) {
                row.slot = slot;
            }
        }
        Edit::Live(key) => {
            if let Some(row) = world.get_mut(&key) {
                row.live = !row.live;
            }
        }
        Edit::Touch(key) => {
            // Written back exactly as it was: the world does not change,
            // so the step's batch is empty.
            if let Some(row) = world.get(&key).copied() {
                world.insert(key, row);
            }
        }
    }
}

/// The groups of a world, with how many rows each holds.
fn counts(world: &World) -> Vec<(u8, usize)> {
    let mut out: std::collections::BTreeMap<u8, usize> = std::collections::BTreeMap::new();
    for (key, row) in world {
        *out.entry(model::group_of(key, row)).or_insert(0) += 1;
    }
    out.into_iter().collect()
}

/// An awkward input against the world an operator holds at this step, or
/// `None` when this world cannot produce one (an empty world has no row to
/// hold staleley, a full one no absent key to depart).
fn bad_against(kind: BadKind, world: &World) -> Option<Bad> {
    let first = world.iter().next().map(|(key, row)| (*key, *row));
    match kind {
        BadKind::AlreadyHeld => {
            let (key, row) = first?;
            Some(Bad {
                what: "an arrival of a row already held",
                batch: Batch::from_deltas(vec![Delta::arrive(key, row)]),
                by_order: Refusal::Raises(Illegal::AlreadyHeld(key)),
                // A count cannot tell a double arrival from two different
                // rows; `CountBy`'s docs say so.
                by_count: Refusal::Blind,
            })
        }
        BadKind::ArrivesTwice => {
            let key = (0..model::KEYS).find(|key| !world.contains_key(key))?;
            let row = Row {
                slot: 1,
                body: 1,
                live: true,
            };
            Some(Bad {
                what: "the same key arriving twice in one batch",
                batch: Batch::from_deltas(vec![Delta::arrive(key, row), Delta::arrive(key, row)]),
                by_order: Refusal::Raises(Illegal::AlreadyHeld(key)),
                by_count: Refusal::Blind,
            })
        }
        BadKind::NotHeld => {
            let key = (0..model::KEYS).find(|key| !world.contains_key(key))?;
            let row = Row {
                slot: 0,
                body: 0,
                live: true,
            };
            Some(Bad {
                what: "a departure of a row that is not held",
                batch: Batch::from_deltas(vec![Delta::depart(key, row)]),
                by_order: Refusal::Raises(Illegal::NotHeld(key)),
                by_count: Refusal::Blind,
            })
        }
        BadKind::StaleOld => {
            let (key, row) = first?;
            let stale = Row {
                body: (row.body + 1) % model::BODIES,
                ..row
            };
            Some(Bad {
                what: "an update whose old is not the value held",
                batch: Batch::from_deltas(vec![Delta::update(key, stale, row)]),
                by_order: Refusal::Raises(Illegal::StaleOld(key)),
                by_count: Refusal::Blind,
            })
        }
        BadKind::StaleOldDeparture => {
            let (key, row) = first?;
            let stale = Row {
                body: (row.body + 1) % model::BODIES,
                ..row
            };
            Some(Bad {
                what: "a departure whose old is not the value held",
                batch: Batch::from_deltas(vec![Delta::depart(key, stale)]),
                by_order: Refusal::Raises(Illegal::StaleOld(key)),
                by_count: Refusal::Blind,
            })
        }
        BadKind::EmptyDelta => Some(Bad {
            what: "a delta with no old and no new",
            batch: Batch::from_deltas(vec![delta(0, None, None)]),
            by_order: Refusal::Raises(Illegal::EmptyDelta(0)),
            by_count: Refusal::Raises(Illegal::EmptyDelta(0)),
        }),
        BadKind::CountUnder => {
            // Every row of one group departs, and the first one departs
            // twice: the count goes one below zero, which is all a count
            // can see, and the index sees the second departure of a row it
            // no longer holds.
            let (group, _) = counts(world).into_iter().find(|(_, held)| *held > 0)?;
            let rows: Vec<(Key, Row)> = world
                .iter()
                .filter(|(key, row)| model::group_of(key, row) == group)
                .map(|(key, row)| (*key, *row))
                .collect();
            let (first_key, first_row) = *rows.first()?;
            let mut deltas: Vec<Delta<Key, Row>> = rows
                .iter()
                .map(|(key, row)| Delta::depart(*key, *row))
                .collect();
            deltas.push(Delta::depart(first_key, first_row));
            Some(Bad {
                what: "more departures from a group than it has rows",
                batch: Batch::from_deltas(deltas),
                by_order: Refusal::Raises(Illegal::NotHeld(first_key)),
                by_count: Refusal::Raises(Illegal::CountBelowZero),
            })
        }
        BadKind::NoOp => {
            let (key, row) = first?;
            Some(Bad {
                what: "an update whose old and new are the same",
                batch: Batch::from_deltas(vec![Delta::update(key, row, row)]),
                by_order: Refusal::Nothing,
                by_count: Refusal::Nothing,
            })
        }
    }
}

/// A history from a sequence of whole worlds, with the split patterns and
/// the awkward inputs lined up against them.
///
/// It is the only constructor: the batches are `diff(worlds[i],
/// worlds[i + 1])` and nothing else can build one, so no history can
/// accidentally hand the engine the edits instead of their difference.
pub fn from_worlds(
    mut worlds: Vec<World>,
    chunks: Vec<usize>,
    bad: Vec<Option<BadKind>>,
) -> History {
    // Every history begins with nothing held and ends with the whole
    // collection departed: law (d)'s closing assertion needs the second,
    // and the first is what makes the engine's first batch an arrival of
    // everything (a batch larger than the collection, routinely).
    worlds.insert(0, World::new());
    worlds.push(World::new());
    let batches: Vec<Batch<Key, Row>> = worlds
        .windows(2)
        .map(|pair| model::diff(&pair[0], &pair[1]))
        .collect();
    let bad = (0..batches.len())
        .map(|i| {
            bad.get(i)
                .copied()
                .flatten()
                .and_then(|kind| bad_against(kind, &worlds[i]))
        })
        .collect();
    let chunks = (0..batches.len())
        .map(|i| chunks.get(i).copied().unwrap_or(0))
        .collect();
    History {
        worlds,
        batches,
        chunks,
        bad,
    }
}

/// A history from a script: the initial world, then each step's edits
/// folded onto the last world.
pub fn build(script: &Script) -> History {
    let (initial, steps, first_chunk, last_chunk) = script;
    let mut world: World = initial
        .iter()
        .map(|(key, spec)| (*key, row_of(*spec)))
        .collect();
    let mut worlds = vec![world.clone()];
    for step in steps {
        for edit in &step.edits {
            apply(&mut world, *edit);
        }
        worlds.push(world.clone());
    }
    // One chunk per transition: the initial world's arrival, each step, and
    // the final departure.
    let mut chunks = vec![*first_chunk];
    chunks.extend(steps.iter().map(|step| step.chunk));
    chunks.push(*last_chunk);
    // The first transition is onto an empty operator, where nothing can be
    // illegal yet; the last one is offered the step's own awkward input.
    let mut bad = vec![None];
    bad.extend(steps.iter().map(|step| step.bad));
    bad.push(None);
    from_worlds(worlds, chunks, bad)
}

/// A history whose worlds are drawn **independently** of one another: the
/// generator the census exists to rule out. Nothing else uses it.
pub fn build_uncorrelated(worlds: &[Vec<(Key, Spec)>]) -> History {
    let worlds: Vec<World> = worlds
        .iter()
        .map(|rows| {
            rows.iter()
                .map(|(key, spec)| (*key, row_of(*spec)))
                .collect()
        })
        .collect();
    from_worlds(worlds, Vec::new(), Vec::new())
}

fn key() -> impl Strategy<Value = Key> {
    0..model::KEYS
}

/// A row. Three quarters live, so the filtered pipelines hold enough rows
/// to have ranks past the window too.
fn spec() -> impl Strategy<Value = Spec> {
    (
        0..model::SLOTS,
        0..model::BODIES,
        prop_oneof![3 => Just(true), 1 => Just(false)],
    )
}

/// Arrivals outweigh departures two to one: see the module docs on why a
/// world has to settle large.
fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        6 => (key(), spec()).prop_map(|(key, spec)| Edit::Arrive(key, spec)),
        3 => key().prop_map(Edit::Depart),
        4 => (key(), 0..model::BODIES).prop_map(|(key, body)| Edit::Body(key, body)),
        4 => (key(), 0..model::SLOTS).prop_map(|(key, slot)| Edit::Slot(key, slot)),
        2 => key().prop_map(Edit::Live),
        1 => key().prop_map(Edit::Touch),
    ]
}

fn bad_kind() -> impl Strategy<Value = BadKind> {
    prop_oneof![
        Just(BadKind::AlreadyHeld),
        Just(BadKind::ArrivesTwice),
        Just(BadKind::NotHeld),
        Just(BadKind::StaleOld),
        Just(BadKind::StaleOldDeparture),
        Just(BadKind::EmptyDelta),
        Just(BadKind::CountUnder),
        Just(BadKind::NoOp),
    ]
}

fn step() -> impl Strategy<Value = Step> {
    (
        proptest::collection::vec(edit(), 1..6),
        0usize..4,
        proptest::option::weighted(0.15, bad_kind()),
    )
        .prop_map(|(edits, chunk, bad)| Step { edits, chunk, bad })
}

/// A script of at most `steps` steps.
pub fn script(steps: usize) -> impl Strategy<Value = Script> {
    (
        proptest::collection::vec((key(), spec()), 0..model::KEYS as usize),
        proptest::collection::vec(step(), 1..steps),
        0usize..4,
        0usize..4,
    )
}

/// Worlds drawn independently of one another, for the census's comparison.
pub fn loose_worlds(count: usize) -> impl Strategy<Value = Vec<Vec<(Key, Spec)>>> {
    proptest::collection::vec(
        proptest::collection::vec((key(), spec()), 0..model::KEYS as usize),
        1..count,
    )
}

/// Draws `count` values from `strategy` at a fixed seed.
///
/// The census has to measure **the generator the laws use**, not a
/// convenient stand-in, so it draws from the same strategy through
/// proptest's own runner rather than rolling its own dice.
pub fn draw<S: Strategy>(strategy: &S, count: usize, seed: u8) -> Vec<S::Value> {
    let rng = TestRng::from_seed(RngAlgorithm::ChaCha, &[seed; 32]);
    let mut runner = TestRunner::new_with_rng(Config::default(), rng);
    (0..count)
        .map(|_| {
            strategy
                .new_tree(&mut runner)
                .expect("a strategy with no filters always produces a value")
                .current()
        })
        .collect()
}

/// `rows` rows arrive at once, then the top row departs `rows - 1` times.
///
/// Random small edits essentially never reach this: it needs a collection
/// several times larger than one a few arrivals and departures settle at,
/// and then a long run of removals all at rank 0. It is what catches an
/// index that keeps only a bounded number of rows past the window —
/// output-correct on every small world, and short of rows the moment the
/// collection outgrows its buffer — and it drives the dirty range hardest,
/// since every removal shifts every rank.
pub fn directed_top_deleted(rows: u8) -> History {
    let mut world = World::new();
    for key in 0..rows {
        world.insert(
            key,
            Row {
                // Three slots over twenty rows: tie classes of six or
                // seven, so every boundary is inside one.
                slot: key % model::SLOTS,
                body: key % model::BODIES,
                live: true,
            },
        );
    }
    let mut worlds = vec![world.clone()];
    for _ in 1..rows {
        // The row at rank 0, read off the model's order: the index is
        // never asked where its own top row is.
        if let Some((key, _)) = model::Order.ordered(&[world.clone()]).first().copied() {
            world.remove(&key);
        }
        worlds.push(world.clone());
    }
    from_worlds(worlds, Vec::new(), Vec::new())
}

/// Two in-place value changes with untouched ranks between them: the case
/// `ops.rs` documents as deliberately conservative. Law (f) is soundness,
/// so it holds; a minimality law would fail here against correct code.
pub fn directed_straddling_changes(rows: u8) -> History {
    let mut world = World::new();
    for key in 0..rows {
        world.insert(
            key,
            Row {
                slot: key % model::SLOTS,
                body: 0,
                live: true,
            },
        );
    }
    let mut worlds = vec![world.clone()];
    // The lowest and the highest rank change body; everything between is
    // untouched.
    let order = model::Order.ordered(&[world.clone()]);
    let (low, _) = order[0];
    let (high, _) = order[order.len() - 1];
    for key in [low, high] {
        if let Some(row) = world.get_mut(&key) {
            row.body = 1;
        }
    }
    worlds.push(world.clone());
    from_worlds(worlds, Vec::new(), Vec::new())
}
