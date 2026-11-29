//! History operators that are wrong on purpose, so the replay law can be
//! shown to fail.
//!
//! The controls for the five faults [`Fault`] gained with
//! [`crate::history`]. As in [`bent`](super::bent), each is the same code
//! with a knob, [`Fault::None`] is the self-test that says a failing
//! control is failing for the reason it is named for, and `fault_tests`
//! asserts **which letter fires**.
//!
//! # These are recomputes, and that is the second implementation
//!
//! Both operators here hold the whole collection and the order they
//! published, and on every step they apply the batch and work the answer
//! out again from those two. That is a genuinely different implementation
//! from the one under test — `crate::history`'s operators maintain the
//! answer and never recompute it — and a different one again from
//! [`replay`](super::replay), which holds nothing and replays the entire
//! history on every question. Three readings of one definition: the
//! incremental one is what ships, the recompute is the control, and the
//! replay is the authority.
//!
//! The dirty span and the rank deltas here are computed the model's way,
//! off a before-and-after snapshot of the whole order, so that a control
//! cannot be failing law (f) or (e) because of how it computed them.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::Illegal;
use crate::delta::{Batch, Delta};
use crate::ops::OrderChange;

use super::bent::Fault;
use super::model::{self, Ident, Key, Row, World};
use super::{Bad, OrderedLike, Refusal, Stage};

/// What a history operator does with a hand-built input. The same reading
/// `history_pipes` documents: illegal input is refused, and the "means
/// nothing" case is not a claim a history operator can make.
fn history_refusal(bad: &Bad) -> Refusal {
    match &bad.by_order {
        Refusal::Raises(illegal) => Refusal::Raises(illegal.clone()),
        Refusal::Nothing | Refusal::Blind => Refusal::Blind,
    }
}

/// Whether a whole batch reads as a change to `world`, and if not, the
/// first reason why. The batch is read against itself as well, so a row
/// departing and arriving again in it is legal.
fn readable(input: &Batch<Key, Row>, world: &World) -> Result<(), Illegal<Key>> {
    let mut landing: BTreeMap<Key, Option<Row>> = BTreeMap::new();
    for delta in input.iter() {
        let now = match landing.get(&delta.key) {
            Some(slot) => *slot,
            None => world.get(&delta.key).copied(),
        };
        match (delta.old, delta.new) {
            (None, None) => return Err(Illegal::EmptyDelta(delta.key)),
            (None, Some(_)) if now.is_some() => return Err(Illegal::AlreadyHeld(delta.key)),
            (Some(_), _) if now.is_none() => return Err(Illegal::NotHeld(delta.key)),
            (Some(old), _) if now != Some(old) => return Err(Illegal::StaleOld(delta.key)),
            _ => {}
        }
        landing.insert(delta.key, delta.new);
    }
    Ok(())
}

/// The rank deltas between two orders, and their span: the exact answer,
/// read off a snapshot, so a control is never failing (e) or (f) for a
/// reason of its own.
/// What a step publishes: the change a list reads and the rank deltas
/// behind it, as [`crate::history::OrderStep`] carries them.
type Step = (OrderChange, Batch<usize, (Key, Row)>);

/// The same pair with the span still a bare range, before an
/// [`OrderChange`] is made of it.
type Moves = (Option<Range<usize>>, Batch<usize, (Key, Row)>);

fn moves(before: &[(Key, Row)], after: &[(Key, Row)]) -> Moves {
    let mut moved = Batch::new();
    let mut span: Option<Range<usize>> = None;
    for rank in 0..before.len().max(after.len()) {
        let (old, new) = (before.get(rank).copied(), after.get(rank).copied());
        if old == new {
            continue;
        }
        span = Some(match span {
            Some(range) => range.start..rank + 1,
            None => rank..rank + 1,
        });
        moved.push(Delta {
            key: rank,
            old,
            new,
        });
    }
    (span, moved)
}

/// The rows of a world in the order a refresh offers them.
fn fresh(world: &World) -> Vec<(Key, Row)> {
    let mut rows: Vec<(Key, Row)> = world.iter().map(|(key, row)| (*key, *row)).collect();
    rows.sort_by_key(|(key, row)| (model::slot_of(row), *key));
    rows
}

fn ident((key, row): &(Key, Row)) -> Ident {
    model::ident_of(key, row)
}

// ---- keep_order ---------------------------------------------------------

/// One refresh of `keep_order`, with a knob.
///
/// The three bent readings, each of them a mistake that reads as
/// plausible:
///
/// - [`Fault::KeepResorts`] holds **nothing**, so every row is a newcomer
///   and the answer is the incoming order. That is `keep_order` read as a
///   world function, and it is the fault the replay law exists for: it is
///   provably correct about the snapshot question.
/// - [`Fault::KeepNewAtBottom`] puts the newcomers after the held rows
///   rather than on top.
/// - [`Fault::KeepDropsDuplicate`] gives a new identity one rank rather
///   than one per row carrying it: the duplicate is dropped instead of the
///   first of a key winning.
fn keep_with(fault: Fault, held: &[(Key, Row)], fresh: &[(Key, Row)]) -> Vec<(Key, Row)> {
    let resorts = fault == Fault::KeepResorts;
    let held_idents: BTreeSet<Ident> = if resorts {
        BTreeSet::new()
    } else {
        held.iter().map(ident).collect()
    };
    let mut first: BTreeMap<Ident, usize> = BTreeMap::new();
    for (at, row) in fresh.iter().enumerate() {
        first.entry(ident(row)).or_insert(at);
    }
    let mut arriving: Vec<usize> = (0..fresh.len())
        .filter(|at| !held_idents.contains(&ident(&fresh[*at])))
        .collect();
    if fault == Fault::KeepDropsDuplicate {
        let mut seen: BTreeSet<Ident> = BTreeSet::new();
        arriving.retain(|at| seen.insert(ident(&fresh[*at])));
    }
    let staying: Vec<usize> = if resorts {
        Vec::new()
    } else {
        held.iter()
            .filter_map(|row| first.get(&ident(row)).copied())
            .collect()
    };
    let picks: Vec<usize> = if fault == Fault::KeepNewAtBottom {
        staying.into_iter().chain(arriving).collect()
    } else {
        arriving.into_iter().chain(staying).collect()
    };
    picks.into_iter().map(|at| fresh[at]).collect()
}

/// A `keep_order` that can be bent: the collection and the order it
/// published, recomputed on every refresh.
pub struct BentKeep {
    fault: Fault,
    world: World,
    held: Vec<(Key, Row)>,
    /// Keys of departed rows, never freed ([`Fault::KeepLeaksRows`]). The
    /// order it publishes is right for ever and the rows it holds grow by
    /// one per row that ever left — which only law (d) can see, and for a
    /// history operator that is the state its answer depends on.
    graveyard: BTreeSet<Key>,
}

impl BentKeep {
    /// One with `fault`.
    pub fn new(fault: Fault) -> Self {
        Self {
            fault,
            world: World::new(),
            held: Vec::new(),
            graveyard: BTreeSet::new(),
        }
    }

    /// One refresh.
    fn advance(&mut self, input: &Batch<Key, Row>) -> Result<Step, Illegal<Key>> {
        readable(input, &self.world)?;
        let before = self.held.clone();
        for delta in input.iter() {
            match delta.new {
                Some(row) => {
                    self.world.insert(delta.key, row);
                    self.graveyard.remove(&delta.key);
                }
                None => {
                    self.world.remove(&delta.key);
                    if self.fault == Fault::KeepLeaksRows {
                        self.graveyard.insert(delta.key);
                    }
                }
            }
        }
        self.held = keep_with(self.fault, &self.held, &fresh(&self.world));
        let (span, moved) = moves(&before, &self.held);
        Ok((OrderChange::new(span, before.len(), self.held.len()), moved))
    }

    /// The two figures a `keep_order` is entitled to hold: the collection,
    /// and the ranks on screen.
    fn held_rows(&self) -> usize {
        self.world.len() + self.graveyard.len() + self.held.len()
    }
}

impl OrderedLike for BentKeep {
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<OrderChange, Illegal<Key>> {
        self.advance(input).map(|(change, _)| change)
    }

    fn reported_len(&self) -> usize {
        self.held.len()
    }

    fn rows(&self) -> Vec<(Key, Row)> {
        self.held.clone()
    }

    fn rank(&self, key: &Key) -> Option<usize> {
        self.held.iter().position(|(at, _)| at == key)
    }

    fn state_rows(&self) -> usize {
        self.held_rows()
    }

    fn refusal(bad: &Bad) -> Refusal {
        history_refusal(bad)
    }
}

impl Stage for BentKeep {
    type K = usize;
    type V = (Key, Row);

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<usize, (Key, Row)>, Illegal<Key>> {
        self.advance(input).map(|(_, moved)| moved)
    }

    fn state_rows(&self) -> usize {
        self.held_rows()
    }

    fn state(&self) -> Vec<(usize, (Key, Row))> {
        self.held.iter().copied().enumerate().collect()
    }

    fn refusal(bad: &Bad) -> Refusal {
        history_refusal(bad)
    }
}

// ---- the pace-layered order --------------------------------------------

/// Pace layers, named again rather than imported: a control that read the
/// operator's own constant would agree with a wrong one.
const LAYERS: usize = 6;

/// How deep an entry of `layer` sinks per tick, in thirty-seconds of a
/// place.
fn sink(layer: usize) -> i64 {
    (1 << (LAYERS - 1)) >> layer.min(LAYERS - 1)
}

/// One entry of the replay.
#[derive(Clone, Copy, Debug)]
struct Live {
    depth: i64,
    entered: u64,
    layer: usize,
}

/// Shallowest first, and at equal depth the later entrant on top.
fn ranked(live: &BTreeMap<Key, Live>) -> Vec<Key> {
    let mut keys: Vec<Key> = live.keys().copied().collect();
    keys.sort_by_key(|key| (live[key].depth, std::cmp::Reverse(live[key].entered)));
    keys
}

/// A pace-layered order that can be bent.
///
/// [`Fault::PaceDoesNotSink`] is the one fault: a tick enters the newcomer
/// on top and **does not sink the others**. The length is right, every row
/// is right, every rank is occupied — the only thing wrong is the order,
/// which is what the order is for.
pub struct BentPace {
    fault: Fault,
    world: World,
    live: BTreeMap<Key, Live>,
    clock: u64,
}

impl BentPace {
    /// One with `fault`.
    pub fn new(fault: Fault) -> Self {
        Self {
            fault,
            world: World::new(),
            live: BTreeMap::new(),
            clock: 0,
        }
    }

    /// The order it would draw.
    fn order(&self) -> Vec<(Key, Row)> {
        ranked(&self.live)
            .into_iter()
            .filter_map(|key| self.world.get(&key).map(|row| (key, *row)))
            .collect()
    }

    /// One step: every delta of the batch replayed, in the batch's order.
    fn advance(&mut self, input: &Batch<Key, Row>) -> Result<Step, Illegal<Key>> {
        readable(input, &self.world)?;
        let before = self.order();
        for delta in input.iter() {
            match (delta.old, delta.new) {
                (None, Some(row)) => {
                    self.world.insert(delta.key, row);
                    if self.fault != Fault::PaceDoesNotSink {
                        for (key, entry) in self.live.iter_mut() {
                            if *key != delta.key {
                                entry.depth += sink(entry.layer);
                            }
                        }
                    }
                    self.live.insert(
                        delta.key,
                        Live {
                            depth: 0,
                            entered: self.clock,
                            layer: model::layer_of(&row),
                        },
                    );
                    self.clock += 1;
                }
                (Some(_), None) => {
                    self.world.remove(&delta.key);
                    self.live.remove(&delta.key);
                }
                (Some(_), Some(row)) => {
                    self.world.insert(delta.key, row);
                    if let Some(entry) = self.live.get_mut(&delta.key) {
                        entry.layer = model::layer_of(&row);
                    }
                    if model::maintenance_of(&row) {
                        continue;
                    }
                    self.climb(delta.key);
                }
                (None, None) => {}
            }
        }
        let after = self.order();
        let (span, moved) = moves(&before, &after);
        Ok((OrderChange::new(span, before.len(), after.len()), moved))
    }

    /// One place up: the depths swap, and at equal depths the climber is
    /// re-stamped as the latest entrant instead.
    fn climb(&mut self, key: Key) {
        let order = ranked(&self.live);
        let Some(at) = order.iter().position(|other| *other == key) else {
            return;
        };
        if at == 0 {
            return;
        }
        let above = order[at - 1];
        let (own, theirs) = (self.live[&key].depth, self.live[&above].depth);
        if let Some(entry) = self.live.get_mut(&key) {
            entry.depth = theirs;
        }
        if let Some(entry) = self.live.get_mut(&above) {
            entry.depth = own;
        }
        if theirs == own
            && let Some(entry) = self.live.get_mut(&key)
        {
            entry.entered = self.clock;
            self.clock += 1;
        }
    }
}

impl OrderedLike for BentPace {
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<OrderChange, Illegal<Key>> {
        self.advance(input).map(|(change, _)| change)
    }

    fn reported_len(&self) -> usize {
        self.live.len()
    }

    fn rows(&self) -> Vec<(Key, Row)> {
        self.order()
    }

    fn rank(&self, key: &Key) -> Option<usize> {
        ranked(&self.live).iter().position(|other| other == key)
    }

    fn state_rows(&self) -> usize {
        self.live.len()
    }

    fn refusal(bad: &Bad) -> Refusal {
        history_refusal(bad)
    }
}

impl Stage for BentPace {
    type K = usize;
    type V = (Key, Row);

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<usize, (Key, Row)>, Illegal<Key>> {
        self.advance(input).map(|(_, moved)| moved)
    }

    fn state_rows(&self) -> usize {
        self.live.len()
    }

    fn state(&self) -> Vec<(usize, (Key, Row))> {
        self.order().into_iter().enumerate().collect()
    }

    fn refusal(bad: &Bad) -> Refusal {
        history_refusal(bad)
    }
}
