//! The right answer, computed from scratch, and nothing else.
//!
//! This file is the oracle's authority, so it is written so that it
//! *cannot* have borrowed the engine's reasoning: plain `BTreeMap`s and
//! `Vec`s, and not one name from [`crate::ops`]. `oracle::independence_tests`
//! reads this file's source and fails if an operator type is named in it,
//! because a model that reached for `Ordered` to decide what order means
//! would agree with a wrong `Ordered` and say nothing.
//!
//! [`crate::delta`] *is* used, and deliberately: the batches the engine is
//! given are built here by [`diff`], so the engine sees differences the
//! model computed and the model sees whole worlds the engine never reads.
//! `Batch` and `Delta` are the wire between them, not reasoning.
//!
//! # The world, and why it is this small
//!
//! A row is a sort slot, a body and a liveness flag. The domains are tiny
//! on purpose — [`KEYS`] keys, [`SLOTS`] sort slots, [`BODIES`] bodies —
//! because the states worth reaching are collisions: two rows in one tie
//! class, a tie class straddling a window boundary, a value edit that does
//! not move a row. A wide domain makes them vanishingly rare, and
//! `oracle::census` measures that rather than assuming it.
//!
//! # A model is a parameter
//!
//! [`Model`] and [`OrderModel`] are handed **every world so far**, not just
//! the latest. Every model here is a *snapshot* model and reads only
//! `worlds.last()`. A later wave's operators are not functions of the
//! current world at all — Burrow's `keep_order` leaves already-held rows
//! where they were, and its pace-layered order is a replay of the whole
//! history — so they need a *replay* model. Taking the whole slice is what
//! lets that wave add a second model rather than a second harness.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::ops::Range;

use crate::delta::{Batch, Delta};

/// How many distinct row keys a generated world may use. Fourteen, not a
/// handful: a promotion into the window only exists if there are ranks past
/// [`WINDOW_END`] for a row to be promoted *from*, and the census measures
/// how often that happens. The generator settles at about two thirds of the
/// keys, so a world holds four or five ranks past the window.
pub const KEYS: u8 = 14;
/// How many distinct sort slots. Narrow on purpose: with three slots and
/// fourteen keys a tie class spans several ranks, so a rank boundary lands
/// inside one often.
pub const SLOTS: u8 = 3;
/// How many distinct bodies. A body is what changes without moving a row.
pub const BODIES: u8 = 3;

/// The first rank a virtualised list has on screen.
pub const WINDOW_START: usize = 2;
/// One past the last rank on screen.
pub const WINDOW_END: usize = 5;

/// The ranks a list is showing: what "inside the window" means for the
/// census and for the faults that only misbehave outside it.
pub fn window() -> Range<usize> {
    WINDOW_START..WINDOW_END
}

/// A row's key.
pub type Key = u8;

/// A group key, for the operators that re-key by group.
pub type Group = u8;

/// A row. `slot` is what it sorts by, `body` is what can change without
/// moving it, `live` is what the filter reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Row {
    /// The sort slot. Three values, so ties are the common case.
    pub slot: u8,
    /// A payload that changes under an unchanged sort slot: `ops.rs`
    /// point 3, the row whose rank is dirty although nothing moved.
    pub body: u8,
    /// Whether the row passes the filter.
    pub live: bool,
}

/// A whole collection, by key. The oracle's histories are sequences of
/// these, and the engine never sees one.
pub type World = BTreeMap<Key, Row>;

/// What the ordered index sorts by. Only the slot: the trailing key is the
/// index's own last-resort tie-break, so a narrow slot domain means genuine
/// ties, settled by key.
pub fn slot_of(row: &Row) -> u8 {
    row.slot
}

/// What the filter keeps.
pub fn lives(row: &Row) -> bool {
    row.live
}

/// What the value rewrite computes: **not injective**, and that is the
/// point. Two bodies map to one bucket, so an edit between them is an
/// update whose mapped sides are equal — law (e)'s one real case.
pub fn bucket_of(row: &Row) -> u8 {
    row.body % 2
}

/// The groups a row is in at once (`ReadingItem::hoppers` in miniature).
/// Slot and body share a domain, so a row whose slot equals its body names
/// one group twice, which is the deduplication case.
pub fn groups_of(_key: &Key, row: &Row) -> Vec<Group> {
    vec![row.slot, row.body]
}

/// The one group a row is counted in.
pub fn group_of(_key: &Key, row: &Row) -> Group {
    row.slot
}

/// The difference between two collections, as a canonical batch: one delta
/// per key, in key order, and nothing at all for a key that did not change.
///
/// **This is how the engine is fed.** The batch delivered at step `i` is
/// `diff(worlds[i], worlds[i + 1])` — never the edits that produced the
/// world — so the engine is told only what changed and the model is told
/// only what the collection is. Neither can borrow the other's reasoning.
pub fn diff<K: Ord + Clone, V: Clone + PartialEq>(
    before: &BTreeMap<K, V>,
    after: &BTreeMap<K, V>,
) -> Batch<K, V> {
    let mut keys: BTreeSet<&K> = BTreeSet::new();
    keys.extend(before.keys());
    keys.extend(after.keys());
    let mut out = Batch::new();
    for key in keys {
        let old = before.get(key);
        let new = after.get(key);
        if old == new {
            continue;
        }
        out.push(Delta {
            key: key.clone(),
            old: old.cloned(),
            new: new.cloned(),
        });
    }
    out
}

/// A from-scratch answer in the shape a keyed operator publishes, and the
/// amount of state the operator is entitled to hold to produce it.
///
/// `worlds` is every world so far. See the module docs on why.
pub trait Model {
    /// The key the answer is published under.
    type K: Ord + Clone + Debug;
    /// The value the answer publishes.
    type V: Clone + PartialEq + Debug;

    /// What a consumer of this operator should hold.
    fn recompute(&self, worlds: &[World]) -> BTreeMap<Self::K, Self::V>;

    /// How many rows the operator is entitled to hold. Law (d) is this
    /// figure against `state_rows()`, computed without asking the operator
    /// anything.
    fn state_rows(&self, worlds: &[World]) -> usize;
}

/// A from-scratch answer in the shape an ordered index publishes: rows in
/// rank order.
pub trait OrderModel {
    /// The rows, ascending by `(slot, key)`, which is the whole order.
    fn ordered(&self, worlds: &[World]) -> Vec<(Key, Row)>;

    /// How many rows the index is entitled to hold.
    fn state_rows(&self, worlds: &[World]) -> usize;
}

/// The latest world, or an empty one.
fn latest(worlds: &[World]) -> World {
    worlds.last().cloned().unwrap_or_default()
}

/// Rows that pass the filter.
pub struct Kept;

impl Model for Kept {
    type K = Key;
    type V = Row;

    fn recompute(&self, worlds: &[World]) -> BTreeMap<Key, Row> {
        latest(worlds)
            .into_iter()
            .filter(|(_, row)| lives(row))
            .collect()
    }

    fn state_rows(&self, _worlds: &[World]) -> usize {
        0
    }
}

/// Every row's value rewritten to its bucket.
pub struct Mapped;

impl Model for Mapped {
    type K = Key;
    type V = u8;

    fn recompute(&self, worlds: &[World]) -> BTreeMap<Key, u8> {
        latest(worlds)
            .iter()
            .map(|(key, row)| (*key, bucket_of(row)))
            .collect()
    }

    fn state_rows(&self, _worlds: &[World]) -> usize {
        0
    }
}

/// The filter and the rewrite, in that order: the chain that proves two
/// operators compose under the same laws one does.
pub struct KeptMapped;

impl Model for KeptMapped {
    type K = Key;
    type V = u8;

    fn recompute(&self, worlds: &[World]) -> BTreeMap<Key, u8> {
        latest(worlds)
            .iter()
            .filter(|(_, row)| lives(row))
            .map(|(key, row)| (*key, bucket_of(row)))
            .collect()
    }

    fn state_rows(&self, _worlds: &[World]) -> usize {
        0
    }
}

/// Every row under every group it is in, keyed `(group, key)`.
pub struct Grouped;

impl Model for Grouped {
    type K = (Group, Key);
    type V = Row;

    fn recompute(&self, worlds: &[World]) -> BTreeMap<(Group, Key), Row> {
        let mut out = BTreeMap::new();
        for (key, row) in latest(worlds) {
            for group in groups_of(&key, &row).into_iter().collect::<BTreeSet<_>>() {
                out.insert((group, key), row);
            }
        }
        out
    }

    fn state_rows(&self, _worlds: &[World]) -> usize {
        0
    }
}

/// How many rows each group holds. A group with no rows is absent, not a
/// row holding zero.
pub struct Counts;

impl Model for Counts {
    type K = Group;
    type V = u64;

    fn recompute(&self, worlds: &[World]) -> BTreeMap<Group, u64> {
        let mut out: BTreeMap<Group, u64> = BTreeMap::new();
        for (key, row) in latest(worlds) {
            *out.entry(group_of(&key, &row)).or_insert(0) += 1;
        }
        out
    }

    fn state_rows(&self, worlds: &[World]) -> usize {
        self.recompute(worlds).len()
    }
}

/// The rows of a world, ascending by `(slot, key)`.
fn sorted(world: &World) -> Vec<(Key, Row)> {
    let mut rows: Vec<(Key, Row)> = world.iter().map(|(key, row)| (*key, *row)).collect();
    rows.sort_by_key(|(key, row)| (slot_of(row), *key));
    rows
}

/// Every row in rank order.
pub struct Order;

impl OrderModel for Order {
    fn ordered(&self, worlds: &[World]) -> Vec<(Key, Row)> {
        sorted(&latest(worlds))
    }

    fn state_rows(&self, worlds: &[World]) -> usize {
        latest(worlds).len()
    }
}

/// The rows that pass the filter, in rank order: the filter feeding the
/// index, which is the pipeline Burrow's reading list is.
pub struct KeptOrder;

impl OrderModel for KeptOrder {
    fn ordered(&self, worlds: &[World]) -> Vec<(Key, Row)> {
        let world: World = latest(worlds)
            .into_iter()
            .filter(|(_, row)| lives(row))
            .collect();
        sorted(&world)
    }

    fn state_rows(&self, worlds: &[World]) -> usize {
        latest(worlds).values().filter(|row| lives(row)).count()
    }
}

/// The rank of a key in a world, or `None` when the world has no such row.
/// The census asks this; no operator is consulted.
pub fn rank_in(world: &World, key: Key) -> Option<usize> {
    sorted(world).iter().position(|(k, _)| *k == key)
}
