//! The real operators, dressed as the laws read them.
//!
//! One struct per thing under test: four bare operators, the counting one,
//! the ordered index, two chains — because a law that holds of one
//! operator and not of two composed is not a law of the engine — the two
//! joins, the union, the winner-per-group, and the two parameterised
//! operators. Each is a thin shell: `step` is the operator's own, and the
//! rest is what [`Stage`] and [`OrderedLike`] need to read.
//!
//! The two-input operators are given **one world cut in two by key**
//! ([`join_sides`], [`union_sides`]). That is how a join's right side
//! moves as often as its left: the generator's ordinary edits land on
//! whichever side the key they name is on, so a history exercises both
//! without the generator knowing a join exists. `model::JOIN_SPLIT` says
//! where the cut is, and `oracle::census` measures what it reaches.
//!
//! The chains put a filter in front, which is the pipeline Burrow's reading
//! list is (unread rows, in reading order). A filter in front also rewrites
//! what reaches the operator behind it, so a chain is [`Refusal::Blind`] to
//! the generator's hand-built illegal inputs: the batch the index is
//! offered is no longer the batch the generator built, and which `Illegal`
//! it should raise would depend on whether the row happened to be live.
//! The bare index is where refusal is proven.

use crate::Illegal;
use crate::delta::{Batch, Delta};
use crate::ops::{
    ArgMax, CountBy, Filter, FlatMapKeys, Join, LeftJoin, MapValue, OrderChange, Ordered,
    ParamFilter, Side, Union, Which,
};

use super::model::{self, Group, Key, Row};
use super::{Bad, OrderedLike, Refusal, Stage, param};

/// What a stateless operator does with a hand-built input: it holds
/// nothing, so there is nothing for an illegal change to be illegal
/// *against*, and it is not offered one. A no-op update is another matter:
/// it must mean nothing, and that is a claim worth making of every
/// operator.
fn stateless_refusal(bad: &Bad) -> Refusal {
    match bad.by_order {
        Refusal::Nothing => Refusal::Nothing,
        _ => Refusal::Blind,
    }
}

/// [`Filter`] over a row's liveness.
pub struct Kept(Filter<fn(&Row) -> bool>);

impl Kept {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(Filter::new(model::lives as fn(&Row) -> bool))
    }
}

impl Stage for Kept {
    type K = Key;
    type V = Row;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Key, Row>, Illegal<Key>> {
        Ok(self.0.step(input))
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    fn state(&self) -> Vec<(Key, Row)> {
        Vec::new()
    }

    fn refusal(bad: &Bad) -> Refusal {
        stateless_refusal(bad)
    }
}

/// [`MapValue`] to a bucket. The rewrite is **not injective**, which is
/// law (e)'s one real case: two bodies map to one bucket, so an edit
/// between them is an update whose mapped sides are equal and which must
/// not be emitted.
pub struct Mapped(MapValue<fn(&Row) -> u8>);

impl Mapped {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(MapValue::new(model::bucket_of as fn(&Row) -> u8))
    }
}

impl Stage for Mapped {
    type K = Key;
    type V = u8;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Key, u8>, Illegal<Key>> {
        Ok(self.0.step(input))
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    fn state(&self) -> Vec<(Key, u8)> {
        Vec::new()
    }

    fn refusal(bad: &Bad) -> Refusal {
        stateless_refusal(bad)
    }
}

/// A filter feeding a rewrite: two operators under the laws one is.
pub struct KeptMapped {
    keep: Filter<fn(&Row) -> bool>,
    rewrite: MapValue<fn(&Row) -> u8>,
}

impl KeptMapped {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self {
            keep: Filter::new(model::lives as fn(&Row) -> bool),
            rewrite: MapValue::new(model::bucket_of as fn(&Row) -> u8),
        }
    }
}

impl Stage for KeptMapped {
    type K = Key;
    type V = u8;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Key, u8>, Illegal<Key>> {
        let kept = self.keep.step(input);
        Ok(self.rewrite.step(&kept))
    }

    fn state_rows(&self) -> usize {
        self.keep.state_rows() + self.rewrite.state_rows()
    }

    fn state(&self) -> Vec<(Key, u8)> {
        Vec::new()
    }

    fn refusal(bad: &Bad) -> Refusal {
        stateless_refusal(bad)
    }
}

/// The groups a row is in at once, as a function pointer so the operator's
/// type can be named.
type GroupsOf = fn(&Key, &Row) -> Vec<Group>;

/// [`FlatMapKeys`] over the groups a row is in at once.
pub struct Grouped(FlatMapKeys<Group, GroupsOf>);

impl Grouped {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(FlatMapKeys::new(model::groups_of as GroupsOf))
    }
}

impl Stage for Grouped {
    type K = (Group, Key);
    type V = Row;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<(Group, Key), Row>, Illegal<Key>> {
        Ok(self.0.step(input))
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    fn state(&self) -> Vec<((Group, Key), Row)> {
        Vec::new()
    }

    fn refusal(bad: &Bad) -> Refusal {
        stateless_refusal(bad)
    }
}

/// [`CountBy`] over a row's slot: `Backend::unread_count` in miniature.
pub struct Counting(CountBy<Group, fn(&Key, &Row) -> Group>);

impl Counting {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(CountBy::new(model::group_of as fn(&Key, &Row) -> Group))
    }
}

impl Stage for Counting {
    type K = Group;
    type V = u64;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Group, u64>, Illegal<Key>> {
        self.0.step(input)
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    /// The counts, group by group. The group domain is the model's, so
    /// reading the state asks the operator nothing it does not publish.
    fn state(&self) -> Vec<(Group, u64)> {
        (0..model::SLOTS)
            .filter_map(|group| self.0.count(&group).map(|count| (group, count)))
            .collect()
    }

    fn refusal(bad: &Bad) -> Refusal {
        bad.by_count.clone()
    }
}

/// The real [`Ordered`], sorting by slot so that ties are common.
pub struct Index(Ordered<Key, Row, u8, fn(&Row) -> u8>);

impl Index {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(Ordered::new(model::slot_of as fn(&Row) -> u8))
    }
}

impl OrderedLike for Index {
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<OrderChange, Illegal<Key>> {
        self.0.step(input)
    }

    fn reported_len(&self) -> usize {
        self.0.len()
    }

    fn rows(&self) -> Vec<(Key, Row)> {
        self.0.range(0..self.0.len())
    }

    fn rank(&self, key: &Key) -> Option<usize> {
        self.0.rank(key)
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    fn refusal(bad: &Bad) -> Refusal {
        bad.by_order.clone()
    }
}

/// A filter feeding the ordered index: the reading list's own shape.
pub struct KeptIndex {
    keep: Filter<fn(&Row) -> bool>,
    index: Ordered<Key, Row, u8, fn(&Row) -> u8>,
}

impl KeptIndex {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self {
            keep: Filter::new(model::lives as fn(&Row) -> bool),
            index: Ordered::new(model::slot_of as fn(&Row) -> u8),
        }
    }
}

impl OrderedLike for KeptIndex {
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<OrderChange, Illegal<Key>> {
        let kept = self.keep.step(input);
        self.index.step(&kept)
    }

    fn reported_len(&self) -> usize {
        self.index.len()
    }

    fn rows(&self) -> Vec<(Key, Row)> {
        self.index.range(0..self.index.len())
    }

    fn rank(&self, key: &Key) -> Option<usize> {
        self.index.rank(key)
    }

    fn state_rows(&self) -> usize {
        self.index.state_rows()
    }

    /// See the module docs: the filter rewrites the input, so which
    /// `Illegal` the index behind it should raise is not a property of the
    /// batch the generator built.
    fn refusal(_bad: &Bad) -> Refusal {
        Refusal::Blind
    }
}

// ---- two inputs, out of one world ---------------------------------------

/// The join key each side takes from a row, as a function pointer so the
/// operator's type can be named.
type JoinKey = fn(&Key, &Row) -> u8;

/// The two sides of a join, out of one batch: the deltas on keys below
/// [`model::JOIN_SPLIT`] and the deltas on the rest.
///
/// This is where the harness's single world becomes two collections. The
/// split preserves order inside each side, so a sub-batch of a canonical
/// batch stays a canonical sub-batch of each side, which is what law (c)
/// needs.
pub fn join_sides(input: &Batch<Key, Row>) -> (Batch<Key, Row>, Batch<Key, Row>) {
    split_at(
        input,
        |key| key < model::JOIN_SPLIT,
        |key| key >= model::JOIN_SPLIT,
    )
}

/// The two inputs of a union: they **overlap**, so a delta on a key
/// between [`model::UNION_RIGHT_START`] and [`model::UNION_LEFT_END`] is
/// handed to both.
pub fn union_sides(input: &Batch<Key, Row>) -> (Batch<Key, Row>, Batch<Key, Row>) {
    split_at(
        input,
        |key| key < model::UNION_LEFT_END,
        |key| key >= model::UNION_RIGHT_START,
    )
}

/// A batch's deltas under two predicates, in order. A delta both accept is
/// in both batches; one neither accepts is in neither.
fn split_at(
    input: &Batch<Key, Row>,
    left: impl Fn(Key) -> bool,
    right: impl Fn(Key) -> bool,
) -> (Batch<Key, Row>, Batch<Key, Row>) {
    let mut sides = (Batch::new(), Batch::new());
    for delta in input.iter() {
        if left(delta.key) {
            sides.0.push(delta.clone());
        }
        if right(delta.key) {
            sides.1.push(delta.clone());
        }
    }
    sides
}

/// A refusal with its side forgotten: both sides are keyed the same way
/// here, so the key the generator named is the key that comes back, and
/// the laws can read it as `Illegal<Key>` like everything else.
fn one_key(refused: Illegal<Side<Key, Key>>) -> Illegal<Key> {
    let flat = |side| match side {
        Side::Left(key) | Side::Right(key) => key,
    };
    match refused {
        Illegal::AlreadyHeld(side) => Illegal::AlreadyHeld(flat(side)),
        Illegal::NotHeld(side) => Illegal::NotHeld(flat(side)),
        Illegal::StaleOld(side) => Illegal::StaleOld(flat(side)),
        Illegal::EmptyDelta(side) => Illegal::EmptyDelta(flat(side)),
        Illegal::CountBelowZero => Illegal::CountBelowZero,
    }
}

/// A two-input operator's held rows, rendered as output keys so law (c)
/// can compare two instances row by row.
///
/// (c) is about "a divergence in state nobody publishes", so it wants the
/// rows themselves, not the pairs they imply: two instances holding
/// different unmatched rows publish the same pairs. The keys are
/// `(key, Key::MAX)` for a left row and `(Key::MAX, key)` for a right one,
/// which no real pair can be — a real pair's left key is below
/// [`model::JOIN_SPLIT`] and its right key below [`model::KEYS`], and
/// `Key::MAX` is neither.
pub fn held_sides<'a>(
    left: impl Iterator<Item = (&'a Key, &'a Row)>,
    right: impl Iterator<Item = (&'a Key, &'a Row)>,
) -> Vec<((Key, Key), (Row, Row))> {
    left.map(|(key, row)| ((*key, Key::MAX), (*row, *row)))
        .chain(right.map(|(key, row)| ((Key::MAX, *key), (*row, *row))))
        .collect()
}

/// [`Join`] over the two sides of a world, matching on the sort slot.
pub struct Joining(Join<Key, Row, Key, Row, u8, JoinKey, JoinKey>);

impl Joining {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(Join::new(
            model::join_key as JoinKey,
            model::join_key as JoinKey,
        ))
    }
}

impl Stage for Joining {
    type K = (Key, Key);
    type V = (Row, Row);

    fn step(
        &mut self,
        input: &Batch<Key, Row>,
    ) -> Result<Batch<(Key, Key), (Row, Row)>, Illegal<Key>> {
        let (left, right) = join_sides(input);
        self.0.step(&left, &right).map_err(one_key)
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    fn state(&self) -> Vec<((Key, Key), (Row, Row))> {
        held_sides(self.0.left_rows(), self.0.right_rows())
    }

    fn refusal(bad: &Bad) -> Refusal {
        bad.by_order.clone()
    }
}

/// [`LeftJoin`] over the two sides of a world.
pub struct LeftJoining(LeftJoin<Key, Row, Key, Row, u8, JoinKey, JoinKey>);

impl LeftJoining {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(LeftJoin::new(
            model::join_key as JoinKey,
            model::join_key as JoinKey,
        ))
    }
}

impl Stage for LeftJoining {
    type K = (Key, Option<Key>);
    type V = (Row, Option<Row>);

    fn step(
        &mut self,
        input: &Batch<Key, Row>,
    ) -> Result<Batch<(Key, Option<Key>), (Row, Option<Row>)>, Illegal<Key>> {
        let (left, right) = join_sides(input);
        self.0.step(&left, &right).map_err(one_key)
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    /// The held rows, as [`held_sides`] renders them, with the right half
    /// of each key wrapped: `(key, Some(Key::MAX))` and
    /// `(Key::MAX, Some(key))` are again keys no real row can have, since
    /// a real unmatched row's key is `(key, None)`.
    fn state(&self) -> Vec<((Key, Option<Key>), (Row, Option<Row>))> {
        held_sides(self.0.left_rows(), self.0.right_rows())
            .into_iter()
            .map(|((left, right), (row, _))| ((left, Some(right)), (row, None)))
            .collect()
    }

    fn refusal(bad: &Bad) -> Refusal {
        bad.by_order.clone()
    }
}

/// [`Union`] over two **overlapping** halves of a world, so the keys
/// between them are held by both sides at once.
pub struct Uniting(Union);

impl Uniting {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(Union::new())
    }
}

impl Stage for Uniting {
    type K = (model::Hand, Key);
    type V = Row;

    fn step(
        &mut self,
        input: &Batch<Key, Row>,
    ) -> Result<Batch<(model::Hand, Key), Row>, Illegal<Key>> {
        let (left, right) = union_sides(input);
        let out = self.0.step(&left, &right);
        // The engine's side tag read as the model's. The model may name
        // nothing from `ops`, and the mapping is total and injective, so a
        // row published under the wrong side still shows up as one.
        Ok(out
            .into_iter()
            .map(|delta| {
                let (which, key) = delta.key;
                let hand = match which {
                    Which::Left => model::Hand::Left,
                    Which::Right => model::Hand::Right,
                };
                Delta {
                    key: (hand, key),
                    old: delta.old,
                    new: delta.new,
                }
            })
            .collect())
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    fn state(&self) -> Vec<((model::Hand, Key), Row)> {
        Vec::new()
    }

    fn refusal(bad: &Bad) -> Refusal {
        stateless_refusal(bad)
    }
}

/// The group a row is counted in, and the ordering a winner is picked by,
/// as function pointers so the operator's type can be named and another
/// one of the same type can be handed to `reparameterise`.
type GroupOf = fn(&Key, &Row) -> Group;
type OrdOf = fn(&Key, &Row) -> (u8, u8);

/// [`ArgMax`] over a row's slot, won by the ordering one parameter asks
/// for: the `listed`/`better` dedupe in miniature.
pub struct Winning(ArgMax<Key, Row, Group, (u8, u8), GroupOf, OrdOf>);

impl Winning {
    /// A fresh one at the parameter the laws' model names.
    pub fn new() -> Self {
        Self::with(model::By::Body)
    }

    /// A fresh one ordered by `at`. The parameter is not kept here: the
    /// operator holds it inside the closure it was given, and the law's
    /// harness is what remembers which one is in force.
    pub fn with(at: model::By) -> Self {
        Self(ArgMax::new(model::group_of as GroupOf, model::ord_fn(at)))
    }
}

impl Stage for Winning {
    type K = Group;
    type V = (Key, Row);

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Group, (Key, Row)>, Illegal<Key>> {
        self.0.step(input)
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    /// Every row held, under the group it is filed under — not just the
    /// winners. Two instances that disagree about a row nobody is
    /// publishing are exactly what law (c) is for.
    fn state(&self) -> Vec<(Group, (Key, Row))> {
        self.0
            .rows()
            .map(|(key, group, _, row)| (*group, (*key, *row)))
            .collect()
    }

    fn refusal(bad: &Bad) -> Refusal {
        bad.by_order.clone()
    }
}

/// The predicate a parameterised filter keeps by, as a function pointer.
type KeepRow = fn(&Row) -> bool;

/// [`ParamFilter`] under one parameter's predicate: the same view
/// [`Kept`] publishes, held by an operator that can be asked again.
pub struct ParamKept(ParamFilter<Key, Row, KeepRow>);

impl ParamKept {
    /// A fresh one at the parameter the laws' model names.
    pub fn new() -> Self {
        Self::with(model::Keep::Live)
    }

    /// A fresh one keeping what `at` keeps.
    pub fn with(at: model::Keep) -> Self {
        Self(ParamFilter::new(model::keep_fn(at)))
    }
}

impl Stage for ParamKept {
    type K = Key;
    type V = Row;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Key, Row>, Illegal<Key>> {
        self.0.step(input)
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    /// The whole collection, failing rows included: that is what this
    /// filter holds, and law (d) reads it as such.
    fn state(&self) -> Vec<(Key, Row)> {
        self.0.rows().map(|(key, row)| (*key, *row)).collect()
    }

    fn refusal(bad: &Bad) -> Refusal {
        bad.by_order.clone()
    }
}

/// The sort key an index orders by, as a function pointer.
type SortRow = fn(&Row) -> (u8, u8);

/// [`Ordered`] under one parameter's sort key: the index the sort order
/// can be changed on.
pub struct ParamIndex(Ordered<Key, Row, (u8, u8), SortRow>);

impl ParamIndex {
    /// A fresh one at the parameter the laws' model names.
    pub fn new() -> Self {
        Self::with(model::By::Slot)
    }

    /// A fresh one sorted by `at`.
    pub fn with(at: model::By) -> Self {
        Self(Ordered::new(model::sort_fn(at)))
    }
}

impl OrderedLike for ParamIndex {
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<OrderChange, Illegal<Key>> {
        self.0.step(input)
    }

    fn reported_len(&self) -> usize {
        self.0.len()
    }

    fn rows(&self) -> Vec<(Key, Row)> {
        self.0.range(0..self.0.len())
    }

    fn rank(&self, key: &Key) -> Option<usize> {
        self.0.rank(key)
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    fn refusal(bad: &Bad) -> Refusal {
        bad.by_order.clone()
    }
}

// ---- law (g): the operator's own query can change ----------------------

impl param::ParamStage for ParamKept {
    type K = Key;
    type V = Row;
    type P = model::Keep;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Key, Row>, Illegal<Key>> {
        self.0.step(input)
    }

    fn reparameterise(&mut self, at: model::Keep) -> Batch<Key, Row> {
        self.0.reparameterise(model::keep_fn(at))
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    fn state(&self) -> Vec<(Key, Row)> {
        <Self as Stage>::state(self)
    }
}

impl param::ParamStage for Winning {
    type K = Group;
    type V = (Key, Row);
    type P = model::By;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Group, (Key, Row)>, Illegal<Key>> {
        self.0.step(input)
    }

    fn reparameterise(&mut self, at: model::By) -> Batch<Group, (Key, Row)> {
        self.0.reparameterise(model::ord_fn(at))
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    fn state(&self) -> Vec<(Group, (Key, Row))> {
        <Self as Stage>::state(self)
    }
}

impl param::ParamOrderedLike for ParamIndex {
    type P = model::By;

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<OrderChange, Illegal<Key>> {
        self.0.step(input)
    }

    fn reparameterise(&mut self, at: model::By) -> OrderChange {
        self.0.reparameterise(model::sort_fn(at))
    }

    fn reported_len(&self) -> usize {
        self.0.len()
    }

    fn rows(&self) -> Vec<(Key, Row)> {
        self.0.range(0..self.0.len())
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }
}
