//! The real operators, dressed as the laws read them.
//!
//! One struct per thing under test: four bare operators, the counting one,
//! the ordered index, and two chains, because a law that holds of one
//! operator and not of two composed is not a law of the engine. Each is a
//! thin shell: `step` is the operator's own, and the rest is what
//! [`Stage`] and [`OrderedLike`] need to read.
//!
//! The chains put a filter in front, which is the pipeline Burrow's reading
//! list is (unread rows, in reading order). A filter in front also rewrites
//! what reaches the operator behind it, so a chain is [`Refusal::Blind`] to
//! the generator's hand-built illegal inputs: the batch the index is
//! offered is no longer the batch the generator built, and which `Illegal`
//! it should raise would depend on whether the row happened to be live.
//! The bare index is where refusal is proven.

use crate::Illegal;
use crate::delta::Batch;
use crate::ops::{CountBy, Filter, FlatMapKeys, MapValue, OrderChange, Ordered};

use super::model::{self, Group, Key, Row};
use super::{Bad, OrderedLike, Refusal, Stage};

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
