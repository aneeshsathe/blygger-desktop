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
//! # Two collections out of one world
//!
//! The operators that take two inputs are given one world cut in two by
//! key: [`JOIN_SPLIT`] for the joins, [`UNION_RIGHT_START`] and
//! [`UNION_LEFT_END`] — which **overlap** — for the union. One world,
//! because every generator, census and refusal in the oracle is written
//! against [`World`], and because a join whose right side never moves
//! tests almost nothing: cutting the key space means the generator's
//! ordinary small edits land on both sides, and `oracle::census` measures
//! how often each does rather than leaving it to be assumed.
//!
//! # The query as a parameter
//!
//! [`Keep`] and [`By`] are the parameters the parameterised operators are
//! asked to change to, and [`KeptUnder`], [`OrderUnder`] and
//! [`WinnersUnder`] are models *of a parameter*, so law (g) —
//! `reparameterise(p2)` emits `diff(recompute(w, p1), recompute(w, p2))`
//! — is two recomputes of the same world by this file, exactly as (a) is
//! two recomputes of two worlds.
//!
//! # A model is a parameter
//!
//! [`Model`] and [`OrderModel`] are handed **every world so far**, not just
//! the latest. Every model *here* is a *snapshot* model and reads only
//! `worlds.last()`. The operators in `crate::history` are not functions of
//! the current world at all — Burrow's `keep_order` leaves already-held
//! rows where they were, and the pace-layered order's entry clock is when
//! the reader first saw an item — so they need a *replay* model, which is
//! in [`super::replay`]. Taking the whole slice is what let that be a
//! second model rather than a second harness.
//!
//! The domain functions the replay models read — [`ident_of`],
//! [`layer_of`], [`maintenance_of`] — are here with the rest, because what
//! a `Row` means is the generator's business and not an operator's.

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

/// How many distinct **row identities** the keys share.
///
/// Ten identities over [`KEYS`] keys, so keys 10 to 13 carry the same
/// identity as 0 to 3: whenever both of such a pair are in the collection,
/// one identity reaches `keep_order` twice, which is the duplicate case its
/// "the first of a key wins" exists for. Burrow's own duplicate is a post
/// that is both a reading row and one of your own, so the identity is the
/// post and the key is the place it came from — which is why this is a
/// function of the key alone and an update can never change it.
/// `census::Census::duplicate_idents` is what says how often it happens.
pub const IDENTS: u8 = 10;

/// A row's key.
pub type Key = u8;

/// What `keep_order` treats as one row: see [`IDENTS`].
pub type Ident = u8;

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

/// The row identity `keep_order` keeps an order of: the key's, modulo
/// [`IDENTS`], so two keys can carry one identity and an update never
/// changes one. See [`IDENTS`].
pub fn ident_of(key: &Key, _row: &Row) -> Ident {
    key % IDENTS
}

/// An entry's pace layer: its slot, so layers 0 to 2 of the six are
/// reached and a tick sinks different entries by different amounts (a
/// uniform sink would preserve the order and the law would see nothing).
pub fn layer_of(row: &Row) -> usize {
    usize::from(row.slot)
}

/// Whether a new version of a row was maintenance, and so climbs no place:
/// a row that does not pass the filter. One domain bit, read two ways —
/// the filter's and the pace order's — which is deliberate: it keeps a
/// quarter of the updates from climbing without widening the world.
pub fn maintenance_of(row: &Row) -> bool {
    !lives(row)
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

// ---- two collections, from one world ------------------------------------

/// Where a world is cut in two for the operators that take two inputs:
/// keys below this are the left collection, the rest the right one.
///
/// One world rather than two, because the harness's [`World`] is what
/// every generator, census and refusal in the oracle is written against,
/// and a join whose right side is a second static world would test almost
/// nothing. Cutting the key space means the generator's ordinary small
/// edits land on **both** sides — `census::count` measures how often each
/// side moves, rather than leaving it to be assumed.
pub const JOIN_SPLIT: Key = 7;

/// One past the last key the left input of a union holds.
pub const UNION_LEFT_END: Key = 9;
/// The first key the right input of a union holds. It is **below**
/// [`UNION_LEFT_END`], so the keys between the two are held by both sides
/// at once: that overlap is the state the union's whole design question is
/// about, and a disjoint cut would never reach it.
pub const UNION_RIGHT_START: Key = 5;

/// The rows of a world whose key `wanted` accepts.
///
/// The cuts are open at the top on purpose: a directed history uses more
/// keys than [`KEYS`], and a side that stopped at `KEYS` would quietly
/// disagree with the harness about where the collection ends.
fn keys_where(world: &World, wanted: impl Fn(Key) -> bool) -> World {
    world
        .iter()
        .filter(|(key, _)| wanted(**key))
        .map(|(key, row)| (*key, *row))
        .collect()
}

/// The left collection of a join.
pub fn left_side(world: &World) -> World {
    keys_where(world, |key| key < JOIN_SPLIT)
}

/// The right collection of a join.
pub fn right_side(world: &World) -> World {
    keys_where(world, |key| key >= JOIN_SPLIT)
}

/// The left input of a union.
pub fn union_left(world: &World) -> World {
    keys_where(world, |key| key < UNION_LEFT_END)
}

/// The right input of a union.
pub fn union_right(world: &World) -> World {
    keys_where(world, |key| key >= UNION_RIGHT_START)
}

/// What the two sides of a join match on: the sort slot. Three values over
/// four or five rows a side, so a row matches several on the other side as
/// a matter of course, and a slot with nothing on one side happens often
/// enough for a match count to cross zero — the two states a join's whole
/// difficulty lives in. `census::count` measures both.
pub fn join_key(_key: &Key, row: &Row) -> u8 {
    row.slot
}

/// Which input of a union a published row came from.
///
/// The model's own tag, not the engine's: this file may name nothing from
/// the operators, and a model that borrowed the engine's side tag would
/// agree with an engine that put every row under the same one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hand {
    /// The left input.
    Left,
    /// The right input.
    Right,
}

/// How many distinct join keys a collection's rows are under: the bucket
/// index a two-input operator is entitled to hold, on top of the rows.
fn buckets(world: &World) -> usize {
    world
        .iter()
        .map(|(key, row)| join_key(key, row))
        .collect::<BTreeSet<_>>()
        .len()
}

/// What a two-input operator may hold: both collections, and one per join
/// key either of them has a row under.
fn two_sided_rows(world: &World) -> usize {
    let (left, right) = (left_side(world), right_side(world));
    left.len() + buckets(&left) + right.len() + buckets(&right)
}

/// Every pair of rows, one from each side, whose join keys are equal.
pub struct Paired;

impl Model for Paired {
    type K = (Key, Key);
    type V = (Row, Row);

    fn recompute(&self, worlds: &[World]) -> BTreeMap<(Key, Key), (Row, Row)> {
        let world = latest(worlds);
        let (left, right) = (left_side(&world), right_side(&world));
        let mut out = BTreeMap::new();
        for (kl, rl) in &left {
            for (kr, rr) in &right {
                if join_key(kl, rl) == join_key(kr, rr) {
                    out.insert((*kl, *kr), (*rl, *rr));
                }
            }
        }
        out
    }

    fn state_rows(&self, worlds: &[World]) -> usize {
        two_sided_rows(&latest(worlds))
    }
}

/// Every matched pair, and one null-extended row per left row that matches
/// nothing at all.
pub struct PairedOrNone;

impl Model for PairedOrNone {
    type K = (Key, Option<Key>);
    type V = (Row, Option<Row>);

    fn recompute(&self, worlds: &[World]) -> BTreeMap<(Key, Option<Key>), (Row, Option<Row>)> {
        let world = latest(worlds);
        let (left, right) = (left_side(&world), right_side(&world));
        let mut out = BTreeMap::new();
        for (kl, rl) in &left {
            let mut matched = false;
            for (kr, rr) in &right {
                if join_key(kl, rl) == join_key(kr, rr) {
                    matched = true;
                    out.insert((*kl, Some(*kr)), (*rl, Some(*rr)));
                }
            }
            if !matched {
                out.insert((*kl, None), (*rl, None));
            }
        }
        out
    }

    fn state_rows(&self, worlds: &[World]) -> usize {
        two_sided_rows(&latest(worlds))
    }
}

/// Both inputs' rows, each under the side it came from: `UNION ALL`, so a
/// key held by both sides is two rows.
pub struct Both;

impl Model for Both {
    type K = (Hand, Key);
    type V = Row;

    fn recompute(&self, worlds: &[World]) -> BTreeMap<(Hand, Key), Row> {
        let world = latest(worlds);
        let mut out = BTreeMap::new();
        for (key, row) in union_left(&world) {
            out.insert((Hand::Left, key), row);
        }
        for (key, row) in union_right(&world) {
            out.insert((Hand::Right, key), row);
        }
        out
    }

    fn state_rows(&self, _worlds: &[World]) -> usize {
        0
    }
}

// ---- the query as a parameter -------------------------------------------

/// Which predicate a parameterised filter is asked for.
///
/// Three, not two: a change between two of them has to be able to leave
/// some rows alone, or law (g) would only ever be asserted about a batch
/// that mentions everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// The rows that are live: the predicate the unparameterised filter
    /// uses, so the two read the same collection.
    Live,
    /// The rows in the lowest sort slot. Unrelated to liveness, so a
    /// change between the two moves rows both ways at once.
    LowSlot,
    /// Every row. The parameter under which the filter is the identity,
    /// which is the widest difference from either of the others.
    Everything,
}

/// What [`Keep::Live`] keeps.
pub fn keeps_live(row: &Row) -> bool {
    lives(row)
}

/// What [`Keep::LowSlot`] keeps.
pub fn keeps_low_slot(row: &Row) -> bool {
    row.slot == 0
}

/// What [`Keep::Everything`] keeps.
pub fn keeps_everything(_row: &Row) -> bool {
    true
}

/// The predicate one parameter asks for, as a function pointer: that is
/// what lets a parameterised filter be handed another one of the same
/// type.
pub fn keep_fn(parameter: Keep) -> fn(&Row) -> bool {
    match parameter {
        Keep::Live => keeps_live,
        Keep::LowSlot => keeps_low_slot,
        Keep::Everything => keeps_everything,
    }
}

/// Which order a parameterised index, or a parameterised winner, is asked
/// for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// By sort slot, ties left to the row key: the order the
    /// unparameterised index uses.
    Slot,
    /// By body. Unrelated to the slot, so a change between the two moves
    /// almost every rank.
    Body,
    /// By body, then slot. It agrees with [`By::Body`] wherever the bodies
    /// differ, so a change between the two moves *some* ranks — the case
    /// a whole-index answer would be lying about if the narrow one were
    /// never reached.
    BodyThenSlot,
}

/// The sort key [`By::Slot`] asks for.
pub fn sort_by_slot(row: &Row) -> (u8, u8) {
    (row.slot, 0)
}

/// The sort key [`By::Body`] asks for.
pub fn sort_by_body(row: &Row) -> (u8, u8) {
    (row.body, 0)
}

/// The sort key [`By::BodyThenSlot`] asks for.
pub fn sort_by_body_then_slot(row: &Row) -> (u8, u8) {
    (row.body, row.slot)
}

/// The sort key one parameter asks for, as a function pointer.
pub fn sort_fn(parameter: By) -> fn(&Row) -> (u8, u8) {
    match parameter {
        By::Slot => sort_by_slot,
        By::Body => sort_by_body,
        By::BodyThenSlot => sort_by_body_then_slot,
    }
}

/// The ordering key [`By::Slot`] asks a winner for.
pub fn ord_by_slot(_key: &Key, row: &Row) -> (u8, u8) {
    sort_by_slot(row)
}

/// The ordering key [`By::Body`] asks a winner for.
pub fn ord_by_body(_key: &Key, row: &Row) -> (u8, u8) {
    sort_by_body(row)
}

/// The ordering key [`By::BodyThenSlot`] asks a winner for.
pub fn ord_by_body_then_slot(_key: &Key, row: &Row) -> (u8, u8) {
    sort_by_body_then_slot(row)
}

/// The ordering key one parameter asks for, as a function pointer.
pub fn ord_fn(parameter: By) -> fn(&Key, &Row) -> (u8, u8) {
    match parameter {
        By::Slot => ord_by_slot,
        By::Body => ord_by_body,
        By::BodyThenSlot => ord_by_body_then_slot,
    }
}

/// The rows one parameter's predicate keeps. The operator behind it holds
/// the **whole** collection, which is what the state figure says.
pub struct KeptUnder(pub Keep);

impl Model for KeptUnder {
    type K = Key;
    type V = Row;

    fn recompute(&self, worlds: &[World]) -> BTreeMap<Key, Row> {
        let keep = keep_fn(self.0);
        latest(worlds)
            .into_iter()
            .filter(|(_, row)| keep(row))
            .collect()
    }

    /// The whole collection, failing rows included: a filter that can be
    /// asked again has to be able to name the rows a new predicate lets
    /// in, and those are precisely the ones it is not publishing.
    fn state_rows(&self, worlds: &[World]) -> usize {
        latest(worlds).len()
    }
}

/// Every row in rank order under one parameter's sort key.
pub struct OrderUnder(pub By);

impl OrderModel for OrderUnder {
    fn ordered(&self, worlds: &[World]) -> Vec<(Key, Row)> {
        let sort = sort_fn(self.0);
        let mut rows: Vec<(Key, Row)> = latest(worlds)
            .iter()
            .map(|(key, row)| (*key, *row))
            .collect();
        rows.sort_by_key(|(key, row)| (sort(row), *key));
        rows
    }

    fn state_rows(&self, worlds: &[World]) -> usize {
        latest(worlds).len()
    }
}

/// The winner of each group under one parameter's ordering: the row with
/// the greatest `(ordering key, row key)`.
pub struct WinnersUnder(pub By);

impl Model for WinnersUnder {
    type K = Group;
    type V = (Key, Row);

    fn recompute(&self, worlds: &[World]) -> BTreeMap<Group, (Key, Row)> {
        let order = ord_fn(self.0);
        let mut out: BTreeMap<Group, (Key, Row)> = BTreeMap::new();
        for (key, row) in latest(worlds) {
            let rank = (order(&key, &row), key);
            match out.get(&group_of(&key, &row)) {
                Some((held, held_row)) if (order(held, held_row), *held) >= rank => {}
                _ => {
                    out.insert(group_of(&key, &row), (key, row));
                }
            }
        }
        out
    }

    /// Every row, and one per group with a row in it: when a winner
    /// leaves, the runner-up has to be named, so the rows that are not
    /// winning are held too.
    fn state_rows(&self, worlds: &[World]) -> usize {
        let world = latest(worlds);
        let groups: BTreeSet<Group> = world.iter().map(|(key, row)| group_of(key, row)).collect();
        world.len() + groups.len()
    }
}
