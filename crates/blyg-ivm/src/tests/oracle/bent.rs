//! Operators that are wrong on purpose, so the oracle can be shown to
//! fail.
//!
//! A property test that passes tells you nothing until you know it can
//! fail. These are the controls: for each [`Fault`] but [`Fault::None`],
//! `fault_tests` runs the laws against the bent operator and asserts which
//! letter fires. [`Fault::None`] is the self-test — the same code with the
//! knob off passes every law — so a control that fails can only be failing
//! for the reason it is named for.
//!
//! The operators here are written from scratch rather than wrapped around
//! the engine's, for two reasons. A wrapper can only corrupt what an
//! operator published, and half of these faults are about what it
//! *holds*; and a second implementation that passes the same laws is worth
//! having on its own.
//!
//! The first three are written incrementally, because the faults they
//! carry are about what an increment gets wrong. The four added by the
//! relational wave are written as a **recompute and diff** of the rows
//! they hold: for a join or an argmax the cheap implementation *is* the
//! claim being calibrated, so a control that reached the answer the same
//! way could share its bug.
//!
//! The dirty range here is computed the model's way — the exact span of
//! ranks whose occupant changed, read off a before-and-after snapshot —
//! not the engine's. That keeps the control independent of the code it is
//! calibrating, and it is sound, so [`Fault::None`] passes law (f).
//!
//! [`Fault`] is the one list of faults in the crate, and the last five of
//! its variants belong to the history operators ([`crate::history`]);
//! the bent operators carrying those are in
//! [`history_bent`](super::history_bent), because they are recomputes over
//! a whole collection rather than variations on the three here.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::Illegal;
use crate::delta::{Batch, Delta};
use crate::ops::OrderChange;

use super::model::{self, Group, Key, Row};
use super::{Bad, OrderedLike, Refusal, Stage, param, pipes};

/// How many rows past the window a [`Fault::BoundedBuffer`] index keeps.
///
/// Larger than any world the generator settles at, so a bounded buffer
/// passes every random history and only a directed one — twenty rows at
/// once — outgrows it. That is the whole point of the fault: the bug is
/// invisible until the collection is bigger than the test world, which is
/// why `domain::directed_top_deleted` exists.
pub const CAP: usize = model::WINDOW_END + 8;

/// A deliberate bug.
///
/// Every variant is matched exhaustively in `fault_tests`, so adding one
/// without a control fails to compile rather than passing quietly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// No bug: the self-test that says the rest are only bent where they
    /// are named.
    None,
    /// Emits nothing.
    DropOutput,
    /// Rewrites the value wrongly.
    ShiftValue,
    /// Emits updates whose `old == new`.
    NoOpUpdates,
    /// Emits two deltas for one key.
    DuplicateKeys,
    /// Never frees a departed row. Output-correct for ever.
    LeakState,
    /// Sorts the wrong way round.
    ReversedOrder,
    /// A row edited while outside the window keeps its old value, so a
    /// later promotion republishes the stale one.
    StaleHeldValue,
    /// Keeps only [`CAP`] rows, forgetting the rest.
    BoundedBuffer,
    /// A departure is not checked against the value held.
    RetractByKeyIgnoringValue,
    /// Recomputes the sort key from the departing value instead of reading
    /// the one it filed the row under.
    RecomputeSortKeyAtRemoval,
    /// Leaves a changed rank out of `dirty()`.
    DirtyTooNarrow,
    /// Adds one per delta instead of the change the batch really makes.
    CountSignum,
    /// A join that looks for matches when its left side changes and not
    /// when its right side does.
    JoinMissesOneSide,
    /// A join that keeps publishing a pair whose row has left.
    JoinForgetsRetraction,
    /// A winner per group recomputed only when the batch named the row
    /// that *was* winning, rather than when any member changed.
    ArgMaxOnlyWhenWinnerChanges,
    /// A union that drops the side from its key, so both inputs publish
    /// under one and a key held by both is one row.
    UnionCollidesKeys,
    /// A reparameterise that answers with its new collection instead of
    /// the difference the parameter change makes.
    ReparamEmitsState,
    /// A `keep_order` that holds nothing, so every row is a newcomer and
    /// the answer is the incoming order: `keep_order` read as a **world
    /// function**, and provably right about that question. The fault the
    /// replay law exists for. Lives in [`history_bent`](super::history_bent).
    KeepResorts,
    /// A `keep_order` that puts the newcomers after the held rows rather
    /// than on top.
    KeepNewAtBottom,
    /// A `keep_order` that gives a new identity one rank rather than one
    /// per row carrying it: the duplicate is dropped instead of the first
    /// of a key winning.
    KeepDropsDuplicate,
    /// A `keep_order` that never frees a departed row. Output-correct for
    /// ever, and for a history operator the leak is in the very state its
    /// answer depends on.
    KeepLeaksRows,
    /// A pace-layered order whose tick enters the newcomer on top and does
    /// **not** sink the others.
    PaceDoesNotSink,
}

/// How many faults there are.
///
/// It is here so that a variant added to [`Fault`] and given a control,
/// but not spliced into [`Fault::next`]'s chain, fails a test rather than
/// quietly going uncontrolled: the chain would end twice and `all()` would
/// come back short.
pub const FAULTS: usize = 23;

impl Fault {
    /// The fault after this one, or `None` at the end of the list.
    ///
    /// A chain rather than an array, because a chain is an **exhaustive
    /// match**: a new variant cannot be added without the compiler asking
    /// for an arm, and the only arm that reads sensibly is one that names
    /// its successor.
    fn next(self) -> Option<Self> {
        match self {
            Self::None => Some(Self::DropOutput),
            Self::DropOutput => Some(Self::ShiftValue),
            Self::ShiftValue => Some(Self::NoOpUpdates),
            Self::NoOpUpdates => Some(Self::DuplicateKeys),
            Self::DuplicateKeys => Some(Self::LeakState),
            Self::LeakState => Some(Self::ReversedOrder),
            Self::ReversedOrder => Some(Self::StaleHeldValue),
            Self::StaleHeldValue => Some(Self::BoundedBuffer),
            Self::BoundedBuffer => Some(Self::RetractByKeyIgnoringValue),
            Self::RetractByKeyIgnoringValue => Some(Self::RecomputeSortKeyAtRemoval),
            Self::RecomputeSortKeyAtRemoval => Some(Self::DirtyTooNarrow),
            Self::DirtyTooNarrow => Some(Self::CountSignum),
            Self::CountSignum => Some(Self::JoinMissesOneSide),
            Self::JoinMissesOneSide => Some(Self::JoinForgetsRetraction),
            Self::JoinForgetsRetraction => Some(Self::ArgMaxOnlyWhenWinnerChanges),
            Self::ArgMaxOnlyWhenWinnerChanges => Some(Self::UnionCollidesKeys),
            Self::UnionCollidesKeys => Some(Self::ReparamEmitsState),
            Self::ReparamEmitsState => Some(Self::KeepResorts),
            // The history operators' faults; the bent operators carrying
            // them are in `history_bent`.
            Self::KeepResorts => Some(Self::KeepNewAtBottom),
            Self::KeepNewAtBottom => Some(Self::KeepDropsDuplicate),
            Self::KeepDropsDuplicate => Some(Self::KeepLeaksRows),
            Self::KeepLeaksRows => Some(Self::PaceDoesNotSink),
            Self::PaceDoesNotSink => None,
        }
    }

    /// Every fault, [`None`](Self::None) first.
    pub fn all() -> Vec<Self> {
        std::iter::successors(Some(Self::None), |fault| fault.next()).collect()
    }
}

// ---- the value rewrite --------------------------------------------------

/// A value rewrite that can be bent.
pub struct BentMap {
    fault: Fault,
}

impl BentMap {
    /// One with `fault`.
    pub fn new(fault: Fault) -> Self {
        Self { fault }
    }
}

impl Stage for BentMap {
    type K = Key;
    type V = u8;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Key, u8>, Illegal<Key>> {
        if self.fault == Fault::DropOutput {
            return Ok(Batch::new());
        }
        let shift = u8::from(self.fault == Fault::ShiftValue);
        let mut out = Batch::new();
        for delta in input.iter() {
            let side = |value: Option<&Row>| value.map(|row| model::bucket_of(row) + shift);
            let (old, new) = (side(delta.old.as_ref()), side(delta.new.as_ref()));
            // The rewrite is not injective, so an update whose mapped
            // sides are equal is no change at all: law (e).
            if old == new && self.fault != Fault::NoOpUpdates {
                continue;
            }
            out.push(Delta {
                key: delta.key,
                old,
                new,
            });
            if self.fault == Fault::DuplicateKeys {
                out.push(Delta {
                    key: delta.key,
                    old,
                    new,
                });
            }
        }
        Ok(out)
    }

    fn state_rows(&self) -> usize {
        0
    }

    fn state(&self) -> Vec<(Key, u8)> {
        Vec::new()
    }

    fn refusal(bad: &Bad) -> Refusal {
        match bad.by_order {
            Refusal::Nothing => Refusal::Nothing,
            _ => Refusal::Blind,
        }
    }
}

// ---- the count ----------------------------------------------------------

/// A count per group that can be bent.
pub struct BentCount {
    fault: Fault,
    /// Counts by group. Under [`Fault::LeakState`] a group that empties
    /// keeps a zero here instead of being removed, which no consumer can
    /// see and `state_rows` can.
    counts: BTreeMap<Group, u64>,
}

impl BentCount {
    /// One with `fault`.
    pub fn new(fault: Fault) -> Self {
        Self {
            fault,
            counts: BTreeMap::new(),
        }
    }
}

impl Stage for BentCount {
    type K = Group;
    type V = u64;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Group, u64>, Illegal<Key>> {
        let mut net: BTreeMap<Group, i64> = BTreeMap::new();
        for delta in input.iter() {
            if delta.old.is_none() && delta.new.is_none() {
                return Err(Illegal::EmptyDelta(delta.key));
            }
            if self.fault == Fault::CountSignum {
                // One per delta, whatever the delta is: the classic
                // weighted-stream bug, where an update reads as an
                // arrival.
                let side = delta.new.as_ref().or(delta.old.as_ref());
                if let Some(value) = side {
                    *net.entry(model::group_of(&delta.key, value)).or_insert(0) += 1;
                }
                continue;
            }
            if let Some(old) = delta.old.as_ref() {
                *net.entry(model::group_of(&delta.key, old)).or_insert(0) -= 1;
            }
            if let Some(new) = delta.new.as_ref() {
                *net.entry(model::group_of(&delta.key, new)).or_insert(0) += 1;
            }
        }

        // Netted and checked whole before any count moves.
        let mut moves = Vec::new();
        for (group, change) in net {
            if change == 0 {
                continue;
            }
            let before = self.counts.get(&group).copied().unwrap_or(0);
            let after = before
                .checked_add_signed(change)
                .ok_or(Illegal::CountBelowZero)?;
            moves.push((group, before, after));
        }

        let mut out = Batch::new();
        for (group, before, after) in moves {
            if after == 0 && self.fault != Fault::LeakState {
                self.counts.remove(&group);
            } else {
                self.counts.insert(group, after);
            }
            match (before, after) {
                (0, after) => out.arrive(group, after),
                (before, 0) => out.depart(group, before),
                (before, after) => out.update(group, before, after),
            }
        }
        if self.fault == Fault::DropOutput {
            return Ok(Batch::new());
        }
        Ok(out)
    }

    /// What it holds — zeros included, which is the figure law (d) reads.
    fn state_rows(&self) -> usize {
        self.counts.len()
    }

    /// What it publishes: a group with no rows is absent. A leak is
    /// invisible here on purpose, so that (c) does not catch what only (d)
    /// should.
    fn state(&self) -> Vec<(Group, u64)> {
        self.counts
            .iter()
            .filter(|(_, count)| **count > 0)
            .map(|(group, count)| (*group, *count))
            .collect()
    }

    fn refusal(bad: &Bad) -> Refusal {
        bad.by_count.clone()
    }
}

// ---- the ordered index --------------------------------------------------

/// An ordered index that can be bent.
pub struct BentOrdered {
    fault: Fault,
    /// The truth: every row's key, against the sort slot it was filed
    /// under. Read, never recomputed — `ops.rs` point 2.
    rows: BTreeMap<Key, u8>,
    /// What each key's value is, as far as the index knows.
    held: BTreeMap<Key, Row>,
    /// What `rows()` publishes. The same as [`held`](Self::held) except
    /// under [`Fault::StaleHeldValue`].
    shown: BTreeMap<Key, Row>,
    /// `(slot, key)` ascending, so a rank is an index.
    order: Vec<(u8, Key)>,
    /// Departed keys never freed ([`Fault::LeakState`]).
    graveyard: BTreeSet<Key>,
    /// Every key it has been told is in the collection, whether or not it
    /// still holds the row ([`Fault::BoundedBuffer`] forgets rows and
    /// still counts them).
    told: BTreeSet<Key>,
}

impl BentOrdered {
    /// One with `fault`.
    pub fn new(fault: Fault) -> Self {
        Self {
            fault,
            rows: BTreeMap::new(),
            held: BTreeMap::new(),
            shown: BTreeMap::new(),
            order: Vec::new(),
            graveyard: BTreeSet::new(),
            told: BTreeSet::new(),
        }
    }

    /// The sort slot a row is filed under.
    fn sort(&self, row: &Row) -> u8 {
        if self.fault == Fault::ReversedOrder {
            model::SLOTS - 1 - model::slot_of(row)
        } else {
            model::slot_of(row)
        }
    }

    /// The sort slot [`Fault::RecomputeSortKeyAtRemoval`] computes at
    /// removal instead of reading the filed one.
    ///
    /// It has to differ from [`sort`](Self::sort), and that is the finding
    /// rather than a convenience: with a **pure** sort key the fault is
    /// extensionally the correct code, because the engine's `check`
    /// refuses any `old` that is not the value held, so
    /// `sort_key(departing old)` is provably the slot the row is filed
    /// under. The fault is only observable when `F` is impure — Burrow's
    /// `clamped_at` reads the clock — which is exactly what `ops.rs`
    /// point 2 (the sort key is stored, never recomputed) exists to
    /// survive. This stands in for a clock that moved between the filing
    /// and the removal.
    fn sort_at_removal(&self, row: &Row) -> u8 {
        (model::slot_of(row) + 1) % model::SLOTS
    }

    /// Where `(slot, key)` is, or where it would go.
    fn place(&self, slot: u8, key: Key) -> Result<usize, usize> {
        self.order.binary_search(&(slot, key))
    }

    fn vacate(&mut self, slot: u8, key: Key) {
        if let Ok(at) = self.place(slot, key) {
            self.order.remove(at);
        }
    }

    fn occupy(&mut self, slot: u8, key: Key) {
        if let Err(at) = self.place(slot, key) {
            self.order.insert(at, (slot, key));
        }
    }

    /// Files a value for publication. Under [`Fault::StaleHeldValue`] a
    /// row already on file keeps the value it had unless its rank is
    /// inside the window: a row edited out of sight stays as it was, and a
    /// later promotion republishes it.
    fn publish(&mut self, key: Key, value: Row) {
        if self.fault == Fault::StaleHeldValue && self.shown.contains_key(&key) {
            let inside = self
                .rank(&key)
                .is_some_and(|rank| model::window().contains(&rank));
            if !inside {
                return;
            }
        }
        self.shown.insert(key, value);
    }

    /// Whether this key is one a bounded buffer was told about and then
    /// forgot. Such a key has no held value to check an `old` against.
    fn forgotten(&self, key: Key) -> bool {
        self.fault == Fault::BoundedBuffer
            && self.told.contains(&key)
            && !self.held.contains_key(&key)
    }

    /// Whether the whole batch can be read as a change to what is held.
    fn check(&self, input: &Batch<Key, Row>) -> Result<(), Illegal<Key>> {
        let mut landing: BTreeMap<Key, Option<Row>> = BTreeMap::new();
        for delta in input.iter() {
            let seen = landing.contains_key(&delta.key);
            let holds = match landing.get(&delta.key) {
                Some(slot) => *slot,
                None => self.held.get(&delta.key).copied(),
            };
            let blind = !seen && self.forgotten(delta.key);
            match (delta.old.as_ref(), delta.new.as_ref()) {
                (None, None) => return Err(Illegal::EmptyDelta(delta.key)),
                (None, Some(_)) if holds.is_some() => {
                    return Err(Illegal::AlreadyHeld(delta.key));
                }
                (Some(_), _) if holds.is_none() && !blind => {
                    return Err(Illegal::NotHeld(delta.key));
                }
                (Some(old), _) if !blind && holds != Some(*old) => {
                    // The fault that takes a departure on trust rather
                    // than checking it against the value held.
                    let retract = self.fault == Fault::RetractByKeyIgnoringValue;
                    if !(retract && delta.new.is_none()) {
                        return Err(Illegal::StaleOld(delta.key));
                    }
                }
                _ => {}
            }
            landing.insert(delta.key, delta.new);
        }
        Ok(())
    }

    /// The exact span of ranks whose occupant changed, the model's way:
    /// off a before-and-after snapshot, not off what the step did.
    fn changed_span(before: &[(Key, Row)], after: &[(Key, Row)]) -> Option<Range<usize>> {
        let changed: Vec<usize> = (0..before.len().max(after.len()))
            .filter(|i| before.get(*i) != after.get(*i))
            .collect();
        Some(*changed.first()?..changed.last()? + 1)
    }
}

impl OrderedLike for BentOrdered {
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<OrderChange, Illegal<Key>> {
        self.check(input)?;
        let before = self.rows();
        let len_before = self.reported_len();

        for delta in input.iter() {
            match (delta.old.as_ref(), delta.new.as_ref()) {
                (None, None) => {}
                (_, Some(value)) => {
                    let slot = self.sort(value);
                    match self.rows.get(&delta.key).copied() {
                        Some(filed) => {
                            if filed == slot && self.held.get(&delta.key) == Some(value) {
                                continue;
                            }
                            if filed != slot {
                                self.vacate(filed, delta.key);
                                self.occupy(slot, delta.key);
                            }
                        }
                        None => self.occupy(slot, delta.key),
                    }
                    self.rows.insert(delta.key, slot);
                    self.held.insert(delta.key, *value);
                    self.told.insert(delta.key);
                    self.publish(delta.key, *value);
                }
                (Some(old), None) => {
                    let filed = match self.fault {
                        Fault::RecomputeSortKeyAtRemoval => self.sort_at_removal(old),
                        _ => self.rows.get(&delta.key).copied().unwrap_or(0),
                    };
                    self.rows.remove(&delta.key);
                    self.held.remove(&delta.key);
                    self.shown.remove(&delta.key);
                    self.told.remove(&delta.key);
                    self.vacate(filed, delta.key);
                    if self.fault == Fault::LeakState {
                        self.graveyard.insert(delta.key);
                    }
                }
            }
        }

        if self.fault == Fault::BoundedBuffer && self.order.len() > CAP {
            // Rows past the buffer are dropped and not remembered. The
            // count stays right, so nothing but a look at the rows
            // themselves can see it.
            for (_, key) in self.order.split_off(CAP) {
                self.rows.remove(&key);
                self.held.remove(&key);
                self.shown.remove(&key);
            }
        }

        let after = self.rows();
        let span = Self::changed_span(&before, &after);
        let dirty = match self.fault {
            Fault::DropOutput => None,
            Fault::DirtyTooNarrow => span.map(|range| range.start + 1..range.end),
            _ => span,
        };
        Ok(OrderChange::new(dirty, len_before, self.reported_len()))
    }

    fn reported_len(&self) -> usize {
        if self.fault == Fault::BoundedBuffer {
            self.told.len()
        } else {
            self.order.len()
        }
    }

    fn rows(&self) -> Vec<(Key, Row)> {
        self.order
            .iter()
            .filter_map(|(_, key)| self.shown.get(key).map(|row| (*key, *row)))
            .collect()
    }

    fn rank(&self, key: &Key) -> Option<usize> {
        let slot = *self.rows.get(key)?;
        self.place(slot, *key).ok()
    }

    fn state_rows(&self) -> usize {
        self.rows.len() + self.graveyard.len()
    }

    fn refusal(bad: &Bad) -> Refusal {
        bad.by_order.clone()
    }
}

// ---- the controls for the relational wave -------------------------------
//
// These four are written as a **recompute and diff** of the rows they
// hold, rather than incrementally. A control is a second opinion about the
// answer, not a second performance claim, and a recompute is the one
// implementation that cannot share a bug with the operator it is
// calibrating: it reaches the right answer the only way the oracle itself
// trusts. `model::diff` is what turns the two recomputes into a batch,
// which is the same function that builds the engine's input and the law's
// expectation, so it is already trusted by everything here.

/// Whether a whole batch reads as a change to `held`, and if not, the
/// first reason why. The same check the real operators make, written once
/// for the three controls that hold rows.
fn readable(held: &BTreeMap<Key, Row>, input: &Batch<Key, Row>) -> Result<(), Illegal<Key>> {
    let mut landing: BTreeMap<Key, Option<Row>> = BTreeMap::new();
    for delta in input.iter() {
        let holds = match landing.get(&delta.key) {
            Some(slot) => *slot,
            None => held.get(&delta.key).copied(),
        };
        match (delta.old.as_ref(), delta.new.as_ref()) {
            (None, None) => return Err(Illegal::EmptyDelta(delta.key)),
            (None, Some(_)) if holds.is_some() => return Err(Illegal::AlreadyHeld(delta.key)),
            (Some(_), _) if holds.is_none() => return Err(Illegal::NotHeld(delta.key)),
            (Some(old), _) if holds != Some(*old) => return Err(Illegal::StaleOld(delta.key)),
            _ => {}
        }
        landing.insert(delta.key, delta.new);
    }
    Ok(())
}

/// Lands a batch on a plain map.
fn land(held: &mut BTreeMap<Key, Row>, input: &Batch<Key, Row>) {
    for delta in input.iter() {
        match delta.new {
            Some(row) => {
                held.insert(delta.key, row);
            }
            None => {
                held.remove(&delta.key);
            }
        }
    }
}

/// How many distinct join keys a collection's rows are under: the bucket
/// index a two-input operator is entitled to hold on top of the rows.
fn buckets(held: &BTreeMap<Key, Row>) -> usize {
    held.iter()
        .map(|(key, row)| model::join_key(key, row))
        .collect::<BTreeSet<_>>()
        .len()
}

/// Every pair of rows, one from each side, whose join keys are equal.
fn pairs(
    left: &BTreeMap<Key, Row>,
    right: &BTreeMap<Key, Row>,
) -> BTreeMap<(Key, Key), (Row, Row)> {
    let mut out = BTreeMap::new();
    for (kl, rl) in left {
        for (kr, rr) in right {
            if model::join_key(kl, rl) == model::join_key(kr, rr) {
                out.insert((*kl, *kr), (*rl, *rr));
            }
        }
    }
    out
}

/// An inner join that can be bent.
pub struct BentJoin {
    fault: Fault,
    left: BTreeMap<Key, Row>,
    right: BTreeMap<Key, Row>,
}

impl BentJoin {
    /// One with `fault`.
    pub fn new(fault: Fault) -> Self {
        Self {
            fault,
            left: BTreeMap::new(),
            right: BTreeMap::new(),
        }
    }
}

impl Stage for BentJoin {
    type K = (Key, Key);
    type V = (Row, Row);

    fn step(
        &mut self,
        input: &Batch<Key, Row>,
    ) -> Result<Batch<(Key, Key), (Row, Row)>, Illegal<Key>> {
        let (left, right) = pipes::join_sides(input);
        readable(&self.left, &left)?;
        readable(&self.right, &right)?;

        let was = pairs(&self.left, &self.right);
        let stale = self.right.clone();
        land(&mut self.left, &left);
        land(&mut self.right, &right);

        // The right side's changes are landed and never looked *for*: a
        // delta on it moves no pair at all, which is a join that misses
        // matches on one side only. Its state stays right, so nothing but
        // the output can say so.
        let other = if self.fault == Fault::JoinMissesOneSide {
            &stale
        } else {
            &self.right
        };
        let out = model::diff(&was, &pairs(&self.left, other));

        if self.fault == Fault::JoinForgetsRetraction {
            // A matched row leaving takes its pairs with it, and this one
            // keeps publishing them.
            return Ok(out
                .into_iter()
                .filter(|delta| delta.new.is_some())
                .collect());
        }
        Ok(out)
    }

    fn state_rows(&self) -> usize {
        self.left.len() + buckets(&self.left) + self.right.len() + buckets(&self.right)
    }

    fn state(&self) -> Vec<((Key, Key), (Row, Row))> {
        pipes::held_sides(self.left.iter(), self.right.iter())
    }

    fn refusal(bad: &Bad) -> Refusal {
        bad.by_order.clone()
    }
}

/// A union that can be bent.
pub struct BentUnion {
    fault: Fault,
}

impl BentUnion {
    /// One with `fault`.
    pub fn new(fault: Fault) -> Self {
        Self { fault }
    }
}

impl Stage for BentUnion {
    type K = (model::Hand, Key);
    type V = Row;

    fn step(
        &mut self,
        input: &Batch<Key, Row>,
    ) -> Result<Batch<(model::Hand, Key), Row>, Illegal<Key>> {
        let (left, right) = pipes::union_sides(input);
        let mut out = Batch::new();
        for (hand, side) in [(model::Hand::Left, &left), (model::Hand::Right, &right)] {
            // The side dropped from the key: both inputs publish under one
            // tag, so a key held by both is one row and whichever side was
            // written last is the row you see. The same bug as keying by
            // the row key alone, said in the key type the model uses.
            let tag = if self.fault == Fault::UnionCollidesKeys {
                model::Hand::Left
            } else {
                hand
            };
            for delta in side.iter() {
                out.push(Delta {
                    key: (tag, delta.key),
                    old: delta.old,
                    new: delta.new,
                });
            }
        }
        Ok(out)
    }

    fn state_rows(&self) -> usize {
        0
    }

    fn state(&self) -> Vec<((model::Hand, Key), Row)> {
        Vec::new()
    }

    fn refusal(bad: &Bad) -> Refusal {
        match bad.by_order {
            Refusal::Nothing => Refusal::Nothing,
            _ => Refusal::Blind,
        }
    }
}

/// The winner of each group of `held`, by body then row key: the ordering
/// `pipes::Winning` is built with.
fn winners(held: &BTreeMap<Key, Row>) -> BTreeMap<Group, (Key, Row)> {
    let mut out: BTreeMap<Group, (Key, Row)> = BTreeMap::new();
    for (key, row) in held {
        let rank = (model::ord_by_body(key, row), *key);
        let group = model::group_of(key, row);
        match out.get(&group) {
            Some((held_key, held_row))
                if (model::ord_by_body(held_key, held_row), *held_key) >= rank => {}
            _ => {
                out.insert(group, (*key, *row));
            }
        }
    }
    out
}

/// A winner per group that can be bent.
pub struct BentArgMax {
    fault: Fault,
    rows: BTreeMap<Key, Row>,
}

impl BentArgMax {
    /// One with `fault`.
    pub fn new(fault: Fault) -> Self {
        Self {
            fault,
            rows: BTreeMap::new(),
        }
    }
}

impl Stage for BentArgMax {
    type K = Group;
    type V = (Key, Row);

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Group, (Key, Row)>, Illegal<Key>> {
        readable(&self.rows, input)?;
        let named: BTreeSet<Key> = input.iter().map(|delta| delta.key).collect();
        let was = winners(&self.rows);
        land(&mut self.rows, input);
        let out = model::diff(&was, &winners(&self.rows));

        if self.fault == Fault::ArgMaxOnlyWhenWinnerChanges {
            // A group is republished only when the batch named the row
            // that *was* winning it. A row that was losing and rose past
            // the winner moves nothing, which is the whole point of an
            // argmax and the easiest thing to get wrong.
            return Ok(out
                .into_iter()
                .filter(|delta| match delta.old {
                    Some((winner, _)) => named.contains(&winner),
                    None => true,
                })
                .collect());
        }
        Ok(out)
    }

    fn state_rows(&self) -> usize {
        let groups: BTreeSet<Group> = self
            .rows
            .iter()
            .map(|(key, row)| model::group_of(key, row))
            .collect();
        self.rows.len() + groups.len()
    }

    fn state(&self) -> Vec<(Group, (Key, Row))> {
        self.rows
            .iter()
            .map(|(key, row)| (model::group_of(key, row), (*key, *row)))
            .collect()
    }

    fn refusal(bad: &Bad) -> Refusal {
        bad.by_order.clone()
    }
}

/// A parameterised filter that can be bent.
pub struct BentParamFilter {
    fault: Fault,
    at: model::Keep,
    rows: BTreeMap<Key, Row>,
}

impl BentParamFilter {
    /// One with `fault`, at `at`.
    pub fn new(fault: Fault, at: model::Keep) -> Self {
        Self {
            fault,
            at,
            rows: BTreeMap::new(),
        }
    }

    /// The view the parameter in force publishes.
    fn view(&self, at: model::Keep) -> BTreeMap<Key, Row> {
        let keep = model::keep_fn(at);
        self.rows
            .iter()
            .filter(|(_, row)| keep(row))
            .map(|(key, row)| (*key, *row))
            .collect()
    }
}

impl param::ParamStage for BentParamFilter {
    type K = Key;
    type V = Row;
    type P = model::Keep;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Key, Row>, Illegal<Key>> {
        readable(&self.rows, input)?;
        let was = self.view(self.at);
        land(&mut self.rows, input);
        Ok(model::diff(&was, &self.view(self.at)))
    }

    fn reparameterise(&mut self, at: model::Keep) -> Batch<Key, Row> {
        let was = self.view(self.at);
        self.at = at;
        let is = self.view(at);
        if self.fault == Fault::ReparamEmitsState {
            // The new collection, as arrivals, instead of the difference.
            // What a consumer holds is then right about every row that is
            // *in* the new view and wrong about every row that left it,
            // so a parameter change that only widens the predicate slips
            // past every law but (g).
            return is
                .into_iter()
                .map(|(key, row)| Delta::arrive(key, row))
                .collect();
        }
        model::diff(&was, &is)
    }

    fn state_rows(&self) -> usize {
        self.rows.len()
    }

    fn state(&self) -> Vec<(Key, Row)> {
        self.rows.iter().map(|(key, row)| (*key, *row)).collect()
    }
}
