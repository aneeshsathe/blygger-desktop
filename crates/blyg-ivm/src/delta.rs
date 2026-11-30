//! Keyed changes, and the batches of them that flow between operators.
//!
//! A change is a key and two values: what the row was, and what it became.
//! An arrival has no `old`, a departure has no `new`, an update has both.
//! That shape is the crate's one real design decision, and it is worth
//! saying what it buys, because the obvious alternative — a row and a
//! weight, `+1` arriving and `-1` leaving — looks simpler and is not.
//!
//! - **An update is one change, not two.** Two weighted changes on one key
//!   have an order, and a consumer that applies them to a map the wrong way
//!   round does insert-then-remove and loses the row. On a count going
//!   `3 -> 2` that happens on every decrement and never on an increment,
//!   and no law stated about sums of weights can see it, because addition
//!   does not care about order. One delta per key, and there is nothing to
//!   get wrong: [`Batch::canonical`] is safe to apply in any order.
//! - **A downstream operator can retract what it published.** An operator
//!   that groups or windows rows has to know which group a row is leaving,
//!   and the only thing that can say is the row as it was. This is the same
//!   reason TanStack DB's sync API refuses an update without its previous
//!   value.
//! - **A weight would be either always one, or a value.** The argument
//!   this once made was that with no join, no union and no re-keying a row
//!   could never arrive twice, so a multiplicity would never exceed one.
//!   All three of those premises are false now — [`crate::ops`] has
//!   `Join`, `LeftJoin`, `Union`, and `FlatMapKeys` re-keys — so the
//!   conclusion is reached from the output keys instead. Every operator's
//!   key either **keeps** the input key, **extends** it (`FlatMapKeys`
//!   publishes `(group, key)`, `Join` `(left key, right key)`, `LeftJoin`
//!   `(left key, Option<right key>)`, `Union` `(side, key)`) or names a
//!   **group** (`CountBy`, `ArgMax`). An extension is injective — the
//!   input key is still a component of the output key — so a left row
//!   matching three right rows is three keys and two posts in one hopper
//!   are two, and a multiplicity above one has nowhere to arise. A group
//!   is an aggregate, one row per group by definition, and that is where
//!   this crate's weight actually is: `CountBy`'s value *is* the count,
//!   which makes a multiplicity a number in a row rather than a
//!   multiplicity in the stream — readable, retractable, and refusable
//!   ([`crate::Illegal::CountBelowZero`]). `ArgMax` carries the winning
//!   row's own key in its value for the same reason. `ops.rs`'s module
//!   docs hold the table, and
//!   `ops_tests::every_operator_says_what_key_it_publishes` is what makes
//!   a new operator answer the question before anything is built on it:
//!   the shape that would break this is a key that **projects** the input
//!   key over a collection of input rows, where two rows do meet.
//!
//!   What the keyed shape genuinely cannot express is a row twice under
//!   one key, and `FlatMapKeys` is the one operator the question reaches:
//!   a group its closure names twice is read as one group. That is a
//!   decision rather than a theorem — the oracle's own model deduplicates
//!   too, so no law can adjudicate it — and
//!   `ops_tests::a_group_named_twice_is_one_group` is where it is written
//!   down, and the control beside it —
//!   `the_group_alone_could_not_be_the_key_and_canonical_is_where_it_would_show`
//!   — is the loss itself, in the batch a projecting key would emit.
//!
//! [`Batch::canonical`] is the canonical form, and the only thing here that
//! decides when two batches mean the same thing. An operator may emit two
//! deltas on one key, or a delta that turns out to change nothing, and
//! still be right; it is the canonical batches that are compared.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

/// A change to one keyed row. `old` is what the row was, `new` what it
/// became: an arrival is `old: None`, a departure is `new: None`, an
/// update is both. Both `None` is illegal and constructors reject it.
///
/// An update carries the old value because a downstream operator cannot
/// retract a row it is not told about — the same reason TanStack DB's
/// sync API refuses an update without `previousValue`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delta<K, V> {
    /// Which row changed. The key is what every operator downstream
    /// groups, orders and republishes by, and it does not change: a row
    /// whose key changed is a departure and an arrival.
    pub key: K,
    /// What the row was, or `None` if it was not there.
    pub old: Option<V>,
    /// What the row became, or `None` if it is gone.
    pub new: Option<V>,
}

impl<K, V> Delta<K, V> {
    /// A change from `old` to `new`, or `None` when it is neither: a delta
    /// with no old and no new says nothing at all, and the operators are
    /// written on the understanding that one cannot be built here.
    ///
    /// The fields are public, so a literal can still spell one out. A
    /// stateless operator skips it, a stateful one raises
    /// [`Illegal::EmptyDelta`](crate::Illegal::EmptyDelta), and
    /// [`Batch::canonical`] drops it as the no-change it is.
    pub fn new(key: K, old: Option<V>, new: Option<V>) -> Option<Self> {
        if old.is_none() && new.is_none() {
            return None;
        }
        Some(Self { key, old, new })
    }

    /// A row that was not there and now is.
    pub fn arrive(key: K, new: V) -> Self {
        Self {
            key,
            old: None,
            new: Some(new),
        }
    }

    /// A row that was there and now is not. It carries what the row was,
    /// which is what lets a grouping or ordering operator take it out of
    /// the right place.
    pub fn depart(key: K, old: V) -> Self {
        Self {
            key,
            old: Some(old),
            new: None,
        }
    }

    /// A row that changed. One delta, not a departure and an arrival: see
    /// the module's note on why.
    pub fn update(key: K, old: V, new: V) -> Self {
        Self {
            key,
            old: Some(old),
            new: Some(new),
        }
    }

    /// Whether the row was not there and now is.
    pub fn is_arrival(&self) -> bool {
        self.old.is_none() && self.new.is_some()
    }

    /// Whether the row was there and now is not.
    pub fn is_departure(&self) -> bool {
        self.old.is_some() && self.new.is_none()
    }

    /// Whether the row was there before and after.
    pub fn is_update(&self) -> bool {
        self.old.is_some() && self.new.is_some()
    }
}

/// A batch of keyed changes: the only thing that flows between operators.
///
/// It holds what it was given, in order, so a test can see the difference
/// between what an operator emitted and what that means
/// ([`canonical`](Self::canonical)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch<K, V> {
    deltas: Vec<Delta<K, V>>,
}

// Written out rather than derived: a derived `Default` would ask `K` and
// `V` for one, and an empty batch needs neither.
impl<K, V> Default for Batch<K, V> {
    fn default() -> Self {
        Self { deltas: Vec::new() }
    }
}

impl<K, V> Batch<K, V> {
    /// An empty batch: what a step with nothing to say returns.
    pub fn new() -> Self {
        Self::default()
    }

    /// Keeps what it is given verbatim, so a test can show that
    /// [`canonical`](Self::canonical) is what fixes a batch up: two deltas
    /// on one key, a delta that changes nothing, a delta with neither old
    /// nor new, all survive this door.
    pub fn from_deltas(deltas: Vec<Delta<K, V>>) -> Self {
        Self { deltas }
    }

    /// Adds one change, verbatim.
    pub fn push(&mut self, delta: Delta<K, V>) {
        self.deltas.push(delta);
    }

    /// Adds [`Delta::arrive`].
    pub fn arrive(&mut self, key: K, new: V) {
        self.push(Delta::arrive(key, new));
    }

    /// Adds [`Delta::depart`].
    pub fn depart(&mut self, key: K, old: V) {
        self.push(Delta::depart(key, old));
    }

    /// Adds [`Delta::update`].
    pub fn update(&mut self, key: K, old: V, new: V) {
        self.push(Delta::update(key, old, new));
    }

    /// The changes in the order the batch holds them.
    pub fn iter(&self) -> impl Iterator<Item = &Delta<K, V>> {
        self.deltas.iter()
    }

    /// How many changes the batch holds — not how much it means, which only
    /// [`canonical`](Self::canonical) can say.
    pub fn len(&self) -> usize {
        self.deltas.len()
    }

    /// Whether the batch holds no changes at all.
    pub fn is_empty(&self) -> bool {
        self.deltas.is_empty()
    }

    /// Both batches' changes, this one's first. Nothing is composed:
    /// `concat` is how a consumer accumulates what an operator emitted, and
    /// [`canonical`](Self::canonical) is what reads the total.
    pub fn concat(mut self, other: Self) -> Self {
        self.deltas.extend(other.deltas);
        self
    }

    /// The changes, out of the batch.
    pub fn into_deltas(self) -> Vec<Delta<K, V>> {
        self.deltas
    }
}

impl<K: Ord + Clone, V: Clone + PartialEq> Batch<K, V> {
    /// Canonical form: **at most one delta per key**, composed in arrival
    /// order (`a` then `b` on one key becomes `{old: a.old, new: b.new}`),
    /// a delta whose `old == new` dropped as no change, and sorted by key.
    ///
    /// This is what makes the law a plain `assert_eq!` and what makes a
    /// batch safe to apply in any order: with one delta per key there is
    /// no insert-before-retract hazard at all.
    ///
    /// Composition falls out of keeping the first `old` and the last `new`:
    ///
    /// - update then update keeps the first `old` and the last `new`, so a
    ///   row edited twice in one batch is one change;
    /// - an arrival then a departure composes to `{None, None}`, which
    ///   `old == new` drops — the row was never there and is not there now,
    ///   so there is nothing to tell anyone, and nothing is better than a
    ///   change of nothing;
    /// - a departure then an arrival composes to an update, which is what a
    ///   row deleted and written again in one batch is;
    /// - a composed delta whose `old == new` is dropped, so a value edited
    ///   back to what it was costs nothing downstream.
    ///
    /// Composing an arrival onto a key that is already *held*, or a
    /// departure of a key that is *absent*, is not this function's business
    /// — it has no idea what is held. That is illegal input, and the
    /// operator that holds the state is the one that raises
    /// [`Illegal`](crate::Illegal) on it.
    pub fn canonical(self) -> Self {
        let mut composed: BTreeMap<K, Delta<K, V>> = BTreeMap::new();
        for delta in self.deltas {
            match composed.entry(delta.key.clone()) {
                // The first `old` and the last `new`: everything the key did
                // in between is what the batch is saving the consumer.
                Entry::Occupied(mut held) => held.get_mut().new = delta.new,
                Entry::Vacant(slot) => {
                    slot.insert(delta);
                }
            }
        }
        Self {
            // `into_values` is in key order, so the result is sorted.
            deltas: composed
                .into_values()
                .filter(|delta| delta.old != delta.new)
                .collect(),
        }
    }

    /// The rows a batch leaves behind, read as the whole of a collection:
    /// every arrival and the `new` of every update, by key.
    ///
    /// This is the shape a from-scratch recompute reads — what the
    /// collection holds, rather than what changed about it — and it ignores
    /// what the deltas claim was there before, so it is the same for a
    /// batch and for its canonical form.
    pub fn to_state(&self) -> BTreeMap<K, V> {
        let mut state = BTreeMap::new();
        for delta in &self.deltas {
            match &delta.new {
                Some(value) => {
                    state.insert(delta.key.clone(), value.clone());
                }
                None => {
                    state.remove(&delta.key);
                }
            }
        }
        state
    }
}

/// Collects changes verbatim, as [`from_deltas`](Batch::from_deltas) does.
impl<K, V> FromIterator<Delta<K, V>> for Batch<K, V> {
    fn from_iter<I: IntoIterator<Item = Delta<K, V>>>(iter: I) -> Self {
        Self {
            deltas: iter.into_iter().collect(),
        }
    }
}

impl<K, V> IntoIterator for Batch<K, V> {
    type Item = Delta<K, V>;
    type IntoIter = std::vec::IntoIter<Delta<K, V>>;

    fn into_iter(self) -> Self::IntoIter {
        self.deltas.into_iter()
    }
}

impl<'a, K, V> IntoIterator for &'a Batch<K, V> {
    type Item = &'a Delta<K, V>;
    type IntoIter = std::slice::Iter<'a, Delta<K, V>>;

    fn into_iter(self) -> Self::IntoIter {
        self.deltas.iter()
    }
}
