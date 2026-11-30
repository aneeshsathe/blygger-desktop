//! The operators: a batch of keyed changes in, the changes it caused out.
//!
//! Each `step` takes `&mut self` — they all count what they cost, and two
//! of them hold state — and returns only the difference its input made.
//! None of them ever returns a from-scratch answer, and none of them is the
//! authority on what the right answer is: that is always a recompute over
//! the whole collection, which is what the crate's oracle does.
//!
//! [`Filter`], [`MapValue`], [`FlatMapKeys`] and [`Union`] hold nothing,
//! so they cannot be given illegal input and return a plain [`Batch`].
//! [`CountBy`], [`Ordered`], [`Join`], [`LeftJoin`], [`ArgMax`] and
//! [`ParamFilter`] hold state, so they return `Result<_, Illegal<K>>` and
//! check a batch whole before any of it lands.
//!
//! [`Join`] and [`LeftJoin`] take **two** inputs, so their step takes a
//! batch for each (and their refusals name the [`Side`] the key is on);
//! [`Union`] does too. See [`Join`] on why one step for both sides rather
//! than an entry point per side.
//!
//! Every operator exposes [`Work`] (what it says it touched) and
//! `state_rows` (how much it holds). The second is as load-bearing as the
//! first: an operator can be output-correct forever while its state grows
//! by an entry per edit ever made, and no law stated about output could see
//! it.
//!
//! # The key an operator publishes, and why one delta per key is enough
//!
//! A batch holds at most one delta per key ([`Batch::canonical`]), so an
//! operator that re-keys owes an answer to what happens when two input
//! rows want one output key. None of these owes it, and the third column
//! is why rather than an assurance that they do not:
//!
//! | operator | publishes | re-keying |
//! |---|---|---|
//! | [`Filter`] | `Batch<K, V>` | keeps |
//! | [`MapValue`] | `Batch<K, W>` | keeps |
//! | [`ParamFilter`] | `Batch<K, V>` | keeps |
//! | [`Ordered`] | `OrderChange` | ranks |
//! | [`FlatMapKeys`] | `Batch<(G, K), V>` | extends |
//! | [`Join`] | `Batch<(KL, KR), (VL, VR)>` | extends |
//! | [`LeftJoin`] | `Batch<(KL, Option<KR>), (VL, Option<VR>)>` | extends |
//! | [`Union`] | `Batch<(Which, K), V>` | extends |
//! | [`CountBy`] | `Batch<G, u64>` | groups |
//! | [`ArgMax`] | `Batch<G, (K, V)>` | groups |
//!
//! **Keeps** is the trivial case: nothing is re-keyed, so nothing can
//! meet. **Extends** is the load-bearing one — the input key is still a
//! *component* of the output key, so the re-keying is injective and two
//! input rows cannot land on one output key. A left row matching three
//! right rows is three pair keys; two posts in one hopper are
//! `(hopper, p1)` and `(hopper, p2)`. **Groups** is an aggregate, where
//! one row per group is the answer by definition and the multiplicity
//! lives in the **value**: [`CountBy`]'s value *is* the count, and
//! [`ArgMax`]'s carries the winning row's own key, so a group can say
//! which of its rows it is publishing.
//!
//! What no row here is, and what would overturn the argument, is a key
//! that **projects** the input key while the output is still a collection
//! of input rows rather than an aggregate — a `MapKeys`, a [`Union`] keyed
//! by the row key, a semijoin keyed by the left key alone. That is the
//! shape where two input rows do meet, and where a weight per row would be
//! the only thing that knew. `ops_tests`'s
//! `every_operator_says_what_key_it_publishes` is what keeps this table
//! true of the file, and [`crate::delta`]'s note on weights is the
//! argument it belongs to.
//!
//! # The query changing, rather than the data
//!
//! Several of Burrow's filters are not pure functions of a row.
//! `Smart::Today` is `is_today(row, now)`: at midnight the predicate's
//! answer changes with **no input delta at all**, so a row retracted after
//! midnight was inserted under yesterday's predicate and nothing
//! downstream can ever be put right. Switching source, typing in the
//! omnibar and changing a sort order are the same shape.
//!
//! [`ParamFilter`], [`Ordered`] and [`ArgMax`] answer it with an explicit
//! `reparameterise`, which emits what a from-scratch recompute under the
//! new parameter would differ by — law (g) in the oracle's lettering. The
//! parameter is whatever the operator's own closure captured, so there is
//! no parameter type anywhere in these signatures; each
//! `reparameterise` says why under its own name. [`CountBy`] has none on
//! purpose: a count holds counts, so it could not name the rows a new
//! grouping moves — put a [`ParamFilter`] in front of it and reparameterise
//! that.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::ops::Range;

use crate::Illegal;
use crate::delta::{Batch, Delta};
use crate::work::Work;

/// Rows whose value passes a predicate.
///
/// Stateless, but *not* a pass-through, and that is the whole operator: the
/// predicate is applied to `old` and to `new` separately, and which of them
/// passed decides what the change is downstream. A row absent from the
/// filtered view is `false` whether it failed the predicate or was not
/// there at all, which is what collapses the table to four cases:
///
/// | `old` passes | `new` passes | emitted |
/// |---|---|---|
/// | no | no | nothing |
/// | no | yes | an arrival |
/// | yes | no | a departure |
/// | yes | yes | an update |
///
/// An unread row being marked read leaves an unread-only view through the
/// third line, which is the case a pass-through filter gets wrong: it would
/// forward the update and leave a read row in a list of unread ones.
///
/// The output is as canonical as the input: two deltas on one key in, two
/// out. [`Batch::canonical`] is the caller's to apply.
///
/// Work: one row per delta read, and one per delta emitted. A step costs
/// the batch; the collection it is a view of never enters the count,
/// because the operator holds none of it.
pub struct Filter<F> {
    keep: F,
    work: Work,
}

impl<F> Filter<F> {
    /// Keeps the rows whose value satisfies `keep`.
    pub fn new(keep: F) -> Self {
        Self {
            keep,
            work: Work::default(),
        }
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held: none, ever. A filter that grew state would be a
    /// filter with a bug.
    pub fn state_rows(&self) -> usize {
        0
    }

    /// The changes the input caused in the filtered view.
    pub fn step<K: Clone, V: Clone>(&mut self, input: &Batch<K, V>) -> Batch<K, V>
    where
        F: Fn(&V) -> bool,
    {
        let mut out = Batch::new();
        for delta in input.iter() {
            // A value that fails the predicate is, to everything
            // downstream, a value that is not there.
            let old = delta.old.as_ref().filter(|value| (self.keep)(value));
            let new = delta.new.as_ref().filter(|value| (self.keep)(value));
            self.work.touch(1);
            if old.is_none() && new.is_none() {
                continue;
            }
            self.work.touch(1);
            out.push(Delta {
                key: delta.key.clone(),
                old: old.cloned(),
                new: new.cloned(),
            });
        }
        out
    }
}

/// Rewrites each value, keeping its key. Stateless.
///
/// `old` and `new` go through the same function, so an arrival stays an
/// arrival and a departure stays a departure.
///
/// A rewrite that is not injective can flatten an update into no change —
/// mapping a post to its word count, when an edit did not change the count
/// — and such an update is **dropped here**, which is why `step` asks for
/// `W: PartialEq`. Leaving it to [`Batch::canonical`] is not enough: a
/// step's output goes to the operator downstream verbatim, and
/// [`Ordered`] handed a no-op update files the value again and reports the
/// rank dirty, so a list repaints a row that did not change. The oracle's
/// law (e) — no duplicate keys, no delta whose `old == new` — is the
/// general statement, and this operator was its one real case.
///
/// Work: one row per delta read, and one per delta emitted. A flattened
/// update is read and not emitted.
pub struct MapValue<F> {
    rewrite: F,
    work: Work,
}

impl<F> MapValue<F> {
    /// Rewrites each value with `f`.
    pub fn new(f: F) -> Self {
        Self {
            rewrite: f,
            work: Work::default(),
        }
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held: none, ever.
    pub fn state_rows(&self) -> usize {
        0
    }

    /// The same changes, with every value rewritten, and an update the
    /// rewrite flattened dropped as the no change it is.
    pub fn step<K: Clone, V, W: PartialEq>(&mut self, input: &Batch<K, V>) -> Batch<K, W>
    where
        F: Fn(&V) -> W,
    {
        let mut out = Batch::new();
        for delta in input.iter() {
            self.work.touch(1);
            let old = delta.old.as_ref().map(&self.rewrite);
            let new = delta.new.as_ref().map(&self.rewrite);
            // Both `None` is the delta that says nothing; `old == new` with
            // both there is an update the rewrite flattened. Neither is a
            // change, and emitting one makes a consumer repaint a row.
            if old == new {
                continue;
            }
            self.work.touch(1);
            out.push(Delta {
                key: delta.key.clone(),
                old,
                new,
            });
        }
        out
    }
}

/// One row to many group keys, for a row that belongs to several groups at
/// once (`ReadingItem::hoppers` is a `Vec<String>`). The output key is
/// `(group, row key)`, so a row leaving one group and joining another is a
/// departure and an arrival, not an update.
///
/// The groups a row is leaving are worked out from the delta's `old`, which
/// is the clearest case for why a change carries what the row was: with
/// only the new value there would be no way to say which hopper a post had
/// been taken out of.
///
/// A group named twice by one call is read as one group, and the output is
/// in group order, so a step is deterministic however the caller's `Vec` is
/// built. Stateless.
///
/// Work: one row per delta read, one per group the row is in before or
/// after, and one per delta emitted.
pub struct FlatMapKeys<G, F> {
    groups: F,
    work: Work,
    // `G` is only in `F`'s return type, and the operator is named for it.
    group: PhantomData<fn() -> G>,
}

impl<G: Ord + Clone, F> FlatMapKeys<G, F> {
    /// Sends each row to every group `groups` names for it.
    pub fn new(groups: F) -> Self {
        Self {
            groups,
            work: Work::default(),
            group: PhantomData,
        }
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held: none, ever.
    pub fn state_rows(&self) -> usize {
        0
    }

    /// The changes the input caused to each group's membership.
    pub fn step<K: Clone, V: Clone>(&mut self, input: &Batch<K, V>) -> Batch<(G, K), V>
    where
        F: Fn(&K, &V) -> Vec<G>,
    {
        let mut out = Batch::new();
        for delta in input.iter() {
            self.work.touch(1);
            let before = self.groups_of(&delta.key, delta.old.as_ref());
            let after = self.groups_of(&delta.key, delta.new.as_ref());
            self.work.touch((before.len() + after.len()) as u64);
            for group in before.union(&after) {
                let old = if before.contains(group) {
                    delta.old.clone()
                } else {
                    None
                };
                let new = if after.contains(group) {
                    delta.new.clone()
                } else {
                    None
                };
                if old.is_none() && new.is_none() {
                    continue;
                }
                self.work.touch(1);
                out.push(Delta {
                    key: (group.clone(), delta.key.clone()),
                    old,
                    new,
                });
            }
        }
        out
    }

    /// The groups one side of a delta is in, deduplicated. Nothing at all
    /// for a side that is not there.
    fn groups_of<K, V>(&self, key: &K, value: Option<&V>) -> BTreeSet<G>
    where
        F: Fn(&K, &V) -> Vec<G>,
    {
        value
            .map(|value| (self.groups)(key, value).into_iter().collect())
            .unwrap_or_default()
    }
}

/// The size of each group, as a keyed delta of counts.
///
/// Holds a count per group; a group that reaches zero is a departure, not a
/// row holding `0`. This is `Backend::unread_count` in the shape that costs
/// the change: the count is a row, so a count that moves is a row that
/// moved, and the groups a batch did not touch are never looked at.
///
/// A count is never negative. If a held count would go below zero the input
/// was illegal ([`Illegal::CountBelowZero`]), because the operator was
/// asked to take out a row it was never given. It cannot raise the other
/// variants: a count is all it holds, so it has no way to tell a double
/// arrival from two different rows — the count going under is the symptom
/// it *can* see. An operator that must catch those belongs in front of it.
///
/// The whole batch is netted and checked before any count moves, so a step
/// that returns an error leaves every count exactly as it was.
///
/// Work: one row per delta in the batch, and three per group the batch
/// moved (the held count read, the held count written, the delta emitted).
/// Groups the batch did not move cost nothing.
pub struct CountBy<G, F> {
    group: F,
    counts: BTreeMap<G, u64>,
    work: Work,
}

impl<G: Ord + Clone, F> CountBy<G, F> {
    /// Counts rows by the group `group` puts each one in.
    pub fn new(group: F) -> Self {
        Self {
            group,
            counts: BTreeMap::new(),
            work: Work::default(),
        }
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held: one per group with a count above zero. A group
    /// that empties is removed, so this comes back to zero when the whole
    /// collection departs.
    pub fn state_rows(&self) -> usize {
        self.counts.len()
    }

    /// The count of one group, or `None` when it holds nothing.
    pub fn count(&self, group: &G) -> Option<u64> {
        self.counts.get(group).copied()
    }

    /// The changes the input caused to the group counts.
    pub fn step<K: Clone, V>(&mut self, input: &Batch<K, V>) -> Result<Batch<G, u64>, Illegal<K>>
    where
        F: Fn(&K, &V) -> G,
    {
        let moves = self.moves(input)?;
        self.work.touch(input.len() as u64);

        let mut out = Batch::new();
        for (group, before, after) in moves {
            self.work.touch(3);
            if after == 0 {
                self.counts.remove(&group);
            } else {
                self.counts.insert(group.clone(), after);
            }
            match (before, after) {
                (0, after) => out.arrive(group, after),
                (before, 0) => out.depart(group, before),
                (before, after) => out.update(group, before, after),
            }
        }
        Ok(out)
    }

    /// Each group the batch moves, with the count before and after, or the
    /// first reason the batch cannot be read. It touches nothing, so a
    /// caller that gets an error has a `CountBy` it can go on using.
    fn moves<K: Clone, V>(&self, input: &Batch<K, V>) -> Result<Vec<(G, u64, u64)>, Illegal<K>>
    where
        F: Fn(&K, &V) -> G,
    {
        let mut net: BTreeMap<G, i64> = BTreeMap::new();
        for delta in input.iter() {
            if delta.old.is_none() && delta.new.is_none() {
                return Err(Illegal::EmptyDelta(delta.key.clone()));
            }
            // A row that moved group leaves one and joins the other; a row
            // that stayed nets to nothing and is never mentioned again.
            if let Some(old) = delta.old.as_ref() {
                let slot = net.entry((self.group)(&delta.key, old)).or_insert(0);
                *slot = slot.saturating_sub(1);
            }
            if let Some(new) = delta.new.as_ref() {
                let slot = net.entry((self.group)(&delta.key, new)).or_insert(0);
                *slot = slot.saturating_add(1);
            }
        }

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
        Ok(moves)
    }
}

/// What a step did to the ranks of an ordered index.
///
/// It is what a virtualised list needs and nothing more: how long the list
/// is now, and which ranks it should redraw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderChange {
    dirty: Option<Range<usize>>,
    len_before: usize,
    len_after: usize,
}

impl OrderChange {
    /// Spelled out, for a test writing down what it expects.
    pub fn new(dirty: Option<Range<usize>>, len_before: usize, len_after: usize) -> Self {
        Self {
            dirty,
            len_before,
            len_after,
        }
    }

    /// Ranks whose occupant changed, as a half-open range: a list need
    /// only redraw rows it has on screen that fall inside it.
    ///
    /// It is the smallest range the operator *computes*, not always the
    /// smallest range that exists. Every rank outside it is guaranteed to
    /// hold the same key and the same value as before. Inside it, a rank
    /// may well be unchanged — when a batch removes one row and adds
    /// another further down the list, the ranks between them shift, and
    /// reporting the span from the lowest rank touched is cheaper than
    /// proving which of them moved. A step that only changed values where
    /// they sat reports just those ranks.
    pub fn dirty(&self) -> Option<Range<usize>> {
        self.dirty.clone()
    }

    /// How many rows the index held before the step.
    pub fn len_before(&self) -> usize {
        self.len_before
    }

    /// How many rows it holds now.
    pub fn len_after(&self) -> usize {
        self.len_after
    }

    /// Whether the step changed nothing a list could see.
    pub fn is_empty(&self) -> bool {
        self.dirty.is_none()
    }
}

/// An incrementally maintained ordered index: rows in sort order, addressed
/// by rank.
///
/// This is the shape Burrow's reading list asks for. The list is a
/// `uniform_list` with a count, a `|range|` the window fills, and
/// `scroll_to_item(ix)` (`crates/blyg-app/src/reading/list.rs`), so what it
/// needs is [`len`](Self::len), [`at`](Self::at), [`rank`](Self::rank) and
/// [`range`](Self::range) — not a pushed window of fixed size, which would
/// have to be as large as the list for the list to scroll and would make
/// any claim about bounded work vacuous.
///
/// Things to know before using it:
///
/// 1. **`S` must carry the whole sort order, tie-breaks included.** Rows
///    sort ascending by `(sort_key(value), key)`, and the trailing `key` is
///    a determinism guarantee of last resort, not the app's tie-break:
///    `blyg_core::order::reading_cmp_at` and
///    `blyg_app::reading::feed_vm::raw_order` break ties **descending** by
///    subscription id then remote id, so ordering on an ascending key would
///    list genuine ties backwards and look almost right. A caller passes
///    the whole key — for the reading list, `Reverse((clamped_at, sub_id,
///    remote_id))` — and `key` then settles only rows whose `S` is really
///    equal.
/// 2. **The sort key is stored, never recomputed on the way out.** It is
///    filed with the row at insertion and read from there when the row
///    moves or leaves. An `F` that is impure, or that reads the clock,
///    would otherwise compute a different place for a row than the one it
///    is in and leave an unremovable ghost in the order.
/// 3. **A value change that leaves `S` unchanged still changes the row**,
///    so its rank is dirty although nothing moved. An implementation that
///    worked out its output by diffing the `(sort key, key)` order would
///    report nothing here and leave a stale row on screen.
/// 4. **The order is a sorted `Vec<(S, K)>`**, because a rank must be an
///    index: a `BTreeSet` has no rank query, so `rank` over one would be a
///    walk of the collection. The costs that follow, honestly:
///    [`at`](Self::at) is one index plus a `BTreeMap` lookup for the value,
///    [`rank`](Self::rank) is a `BTreeMap` lookup plus a binary search, and
///    [`range`](Self::range) is a slice plus one lookup per row — all
///    `O(log n)` in comparisons, none of them a scan. A step is `O(log n)`
///    comparisons per change, and `O(n)` **element moves**, because a
///    `Vec::insert` shifts its tail. Those moves are a `memmove`: they
///    neither compare nor clone, so neither [`Work`] nor
///    [`Counted`](crate::work::Counted) sees them, and this sentence is the
///    only place that says so. An order-statistic tree would make them
///    `O(log n)` at the cost of an allocation per row and a much slower
///    `at`; for a reading list of a few thousand rows the `memmove` is far
///    cheaper than the re-sort it replaces, so the `Vec` stays until a
///    measurement says otherwise.
/// 5. **Edges.** An empty index answers `len() == 0`, `at` and `rank` with
///    `None`, `range` with nothing, and a step over it reports
///    `dirty() == None` unless the batch adds something. A single row sits
///    at rank 0. A batch larger than the collection is ordinary: it is
///    checked whole and lands whole. A batch that changes nothing — an
///    update whose value is identical — reports `dirty() == None` and
///    touches no state.
///
/// Illegal input ([`Illegal`]) is raised before any of the batch lands, so
/// a step that fails leaves the index exactly as it was.
///
/// Work: one row per delta in the batch, counted twice (the batch is read
/// once to check it and once to apply it), plus one or two per change that
/// lands (the row read, and the places it left and took), plus one per
/// `(sort key, key)` the batch disturbed. The collection is not in the
/// count.
pub struct Ordered<K, V, S, F> {
    sort_key: F,
    /// Every row by key, filed under the sort key it was inserted with. See
    /// point 2: that sort key is read from here, never recomputed.
    rows: BTreeMap<K, (S, V)>,
    /// The same rows as `(sort key, key)`, ascending, in a sorted `Vec` so
    /// that a rank is an index. See point 4.
    order: Vec<(S, K)>,
    work: Work,
}

impl<K, V, S, F> Ordered<K, V, S, F>
where
    K: Ord + Clone,
    V: Clone + PartialEq,
    S: Ord + Clone,
    F: Fn(&V) -> S,
{
    /// An empty index that orders rows by `sort_key`. See point 1 on what
    /// that key has to carry.
    pub fn new(sort_key: F) -> Self {
        Self {
            sort_key,
            rows: BTreeMap::new(),
            order: Vec::new(),
            work: Work::default(),
        }
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held. The order holds the same rows as the index — a
    /// test asserts `len() == state_rows()` — so a ghost left behind by a
    /// removal shows up here.
    pub fn state_rows(&self) -> usize {
        self.rows.len()
    }

    /// How many rows the index holds: a virtualised list's count.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// Whether the index holds nothing.
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// The row at a rank, or `None` past the end. One index into the order
    /// and one `BTreeMap` lookup: `O(log n)` comparisons, no scan.
    pub fn at(&self, index: usize) -> Option<(&K, &V)> {
        let (_, key) = self.order.get(index)?;
        let (_, value) = self.rows.get(key)?;
        Some((key, value))
    }

    /// The rank of a key, or `None` when it is not held. A `BTreeMap`
    /// lookup for the key's stored sort key and a binary search for its
    /// place: `O(log n)` comparisons, no scan, and no clone (the search
    /// compares against borrowed halves rather than building a probe).
    pub fn rank(&self, key: &K) -> Option<usize> {
        let (sort, _) = self.rows.get(key)?;
        self.place(sort, key).ok()
    }

    /// The rows in a span of ranks, in order. A span that runs past the end
    /// is cut to what is there, so a list asking for a window it last drew
    /// against a longer collection gets rows rather than a panic.
    pub fn range(&self, r: Range<usize>) -> Vec<(K, V)> {
        let end = r.end.min(self.order.len());
        let start = r.start.min(end);
        self.order[start..end]
            .iter()
            .filter_map(|(_, key)| {
                let (_, value) = self.rows.get(key)?;
                Some((key.clone(), value.clone()))
            })
            .collect()
    }

    /// The changes the input caused to the ranks.
    pub fn step(&mut self, input: &Batch<K, V>) -> Result<OrderChange, Illegal<K>> {
        self.check(input)?;
        self.work.touch(input.len() as u64);

        let len_before = self.order.len();
        // Every `(sort key, key)` the batch disturbed, in order, so the
        // dirty range can be read off the ends of it.
        let mut touched: BTreeSet<(S, K)> = BTreeSet::new();

        for delta in input.iter() {
            self.work.touch(1);
            match (delta.old.as_ref(), delta.new.as_ref()) {
                // `check` has already refused this; nothing to do if a
                // caller got here anyway.
                (None, None) => {}
                (_, Some(value)) => {
                    let sort = (self.sort_key)(value);
                    // One lookup, and what it says: where the row is filed
                    // now, and whether its value is the one arriving.
                    let held = self
                        .rows
                        .get(&delta.key)
                        .map(|(held_sort, held_value)| (held_sort.clone(), held_value == value));
                    match held {
                        Some((held_sort, same_value)) if held_sort == sort => {
                            if same_value {
                                // Nothing changed at all: not a touch.
                                continue;
                            }
                            // Point 3: the row stays where it is, and its
                            // rank is dirty all the same.
                            touched.insert((sort.clone(), delta.key.clone()));
                            self.work.touch(1);
                            self.rows.insert(delta.key.clone(), (sort, value.clone()));
                        }
                        Some((held_sort, _)) => {
                            // The row moved: out of the place it was filed
                            // under, into the one its new value asks for.
                            self.vacate(&held_sort, &delta.key);
                            touched.insert((held_sort, delta.key.clone()));
                            self.occupy(&sort, &delta.key);
                            touched.insert((sort.clone(), delta.key.clone()));
                            self.work.touch(2);
                            self.rows.insert(delta.key.clone(), (sort, value.clone()));
                        }
                        None => {
                            self.occupy(&sort, &delta.key);
                            touched.insert((sort.clone(), delta.key.clone()));
                            self.work.touch(1);
                            self.rows.insert(delta.key.clone(), (sort, value.clone()));
                        }
                    }
                }
                (Some(_), None) => {
                    if let Some((held_sort, _)) = self.rows.remove(&delta.key) {
                        self.vacate(&held_sort, &delta.key);
                        touched.insert((held_sort, delta.key.clone()));
                        self.work.touch(1);
                    }
                }
            }
        }

        let len_after = self.order.len();
        self.work.touch(touched.len() as u64);
        Ok(OrderChange {
            dirty: self.dirty_range(&touched, len_before, len_after),
            len_before,
            len_after,
        })
    }

    /// Hands the index a new sort key, and reports what the change did to
    /// the ranks.
    ///
    /// **This is the hard parameter change, and the honest answer is that
    /// it is a rebuild.** A new sort key can move every rank, so there is
    /// no incremental story to tell: every row's sort key is computed
    /// again, the order is built again, and the comparisons are
    /// `O(n log n)`. Pretending otherwise would be a lie about the one
    /// operator whose cost a reading list really feels.
    ///
    /// What the step *can* say honestly is a narrower dirty range than
    /// "everything", because it has both orders in hand: the range runs
    /// from the first rank whose key changed to the last, and is `None`
    /// when the new sort key lists the rows in the same order as the old
    /// one — switching to an equivalent order, or back to the one already
    /// in force, repaints nothing. For a real change of order it is the
    /// whole index, and the test that says so says it in those words
    /// rather than leaving it implied. The comparison costs one key
    /// comparison per rank, which the rebuild is paying anyway.
    ///
    /// The length cannot change: the same rows are held, in another order.
    /// So [`OrderChange::len_before`] and [`OrderChange::len_after`] are
    /// equal, and a consumer reads the two from the dirty range alone.
    ///
    /// The parameter is **whatever the sort-key closure captured** — see
    /// [`ArgMax::reparameterise`] for why there is no parameter type in
    /// the signature.
    ///
    /// Work: one row per row held (its sort key computed again and its
    /// place taken), and one per rank compared.
    pub fn reparameterise(&mut self, sort_key: F) -> OrderChange {
        let len = self.order.len();
        let was = std::mem::take(&mut self.order);
        self.sort_key = sort_key;
        self.work.touch((self.rows.len() + len) as u64);

        for (key, (sort, value)) in &mut self.rows {
            *sort = (self.sort_key)(value);
            self.order.push((sort.clone(), key.clone()));
        }
        self.order.sort();

        // A rank's occupant changed exactly when the key at it changed:
        // the rows and their values are the same rows and values.
        let moved: Vec<usize> = (0..len)
            .filter(|at| {
                was.get(*at).map(|(_, key)| key) != self.order.get(*at).map(|(_, key)| key)
            })
            .collect();
        OrderChange {
            dirty: moved.first().zip(moved.last()).map(|(lo, hi)| *lo..hi + 1),
            len_before: len,
            len_after: self.order.len(),
        }
    }

    /// Whether the whole batch can be read as a change to what is held, and
    /// if not, the first reason why. It touches nothing.
    ///
    /// The batch is checked against itself as well as against the state: a
    /// key's second delta is read against what its first one would leave,
    /// so a batch that departs a row and brings it back is legal and one
    /// that arrives the same row twice is not.
    fn check(&self, input: &Batch<K, V>) -> Result<(), Illegal<K>> {
        let mut landing: BTreeMap<&K, Option<&V>> = BTreeMap::new();
        for delta in input.iter() {
            let held = match landing.get(&delta.key) {
                Some(slot) => *slot,
                None => self.rows.get(&delta.key).map(|(_, value)| value),
            };
            match (delta.old.as_ref(), delta.new.as_ref()) {
                (None, None) => return Err(Illegal::EmptyDelta(delta.key.clone())),
                (None, Some(_)) if held.is_some() => {
                    return Err(Illegal::AlreadyHeld(delta.key.clone()));
                }
                (Some(_), _) if held.is_none() => return Err(Illegal::NotHeld(delta.key.clone())),
                (Some(old), _) if held != Some(old) => {
                    return Err(Illegal::StaleOld(delta.key.clone()));
                }
                _ => {}
            }
            landing.insert(&delta.key, delta.new.as_ref());
        }
        Ok(())
    }

    /// The place of `(sort, key)` in the order: `Ok(rank)` when it is
    /// there, `Err(rank)` where it would go. The comparison is against
    /// borrowed halves, so finding a place costs no clone.
    fn place(&self, sort: &S, key: &K) -> Result<usize, usize> {
        self.order
            .binary_search_by(|entry| (&entry.0, &entry.1).cmp(&(sort, key)))
    }

    /// Takes a `(sort key, key)` out of the order.
    fn vacate(&mut self, sort: &S, key: &K) {
        if let Ok(at) = self.place(sort, key) {
            self.order.remove(at);
        }
    }

    /// Puts a `(sort key, key)` into the order, in its place.
    fn occupy(&mut self, sort: &S, key: &K) {
        if let Err(at) = self.place(sort, key) {
            self.order.insert(at, (sort.clone(), key.clone()));
        }
    }

    /// The ranks a step may have changed the occupant of. See
    /// [`OrderChange::dirty`] for what the range promises.
    ///
    /// Nothing below the lowest `(sort key, key)` the batch disturbed was
    /// touched, and the count of entries below it is therefore the same
    /// before and after, so that count is the first rank that can have
    /// moved. Above the highest one disturbed, ranks shift by exactly the
    /// change in length — so when the length held, they did not shift at
    /// all and the range can stop there.
    fn dirty_range(
        &self,
        touched: &BTreeSet<(S, K)>,
        len_before: usize,
        len_after: usize,
    ) -> Option<Range<usize>> {
        let (lowest, highest) = (touched.first()?, touched.last()?);
        let lo = self.order.partition_point(|entry| entry < lowest);
        let hi = if len_before == len_after {
            self.order.partition_point(|entry| entry <= highest)
        } else {
            len_before.max(len_after)
        };
        Some(lo..hi.max(lo + 1))
    }
}

// ---- two inputs ---------------------------------------------------------

/// Which input of a two-input operator a key belongs to.
///
/// [`Illegal`] names the key of the delta it could not read *in the terms
/// the input uses*, and a join has two inputs with two key types — so the
/// key it names is one of these. Nothing else needs a side tag: a join's
/// **output** keys are pairs, which already say which row on each side a
/// published row came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side<L, R> {
    /// A key of the left input.
    Left(L),
    /// A key of the right input.
    Right(R),
}

/// The same refusal with its key renamed, so a two-input operator can say
/// which side a one-sided check was reading.
///
/// It reads as if it belonged on [`Illegal`] itself, and it does; it is
/// here because the error type is the crate's published contract and
/// adding a second input to the engine is no reason to move it.
fn rename<K, N>(illegal: Illegal<K>, name: impl FnOnce(K) -> N) -> Illegal<N> {
    match illegal {
        Illegal::AlreadyHeld(key) => Illegal::AlreadyHeld(name(key)),
        Illegal::NotHeld(key) => Illegal::NotHeld(name(key)),
        Illegal::StaleOld(key) => Illegal::StaleOld(name(key)),
        Illegal::EmptyDelta(key) => Illegal::EmptyDelta(name(key)),
        Illegal::CountBelowZero => Illegal::CountBelowZero,
    }
}

/// What one batch does to one input of a join: per key, the value held
/// before and the value and join key arriving. A key the batch leaves as
/// it found it is absent, so nothing downstream looks at it.
type Changes<K, V, J> = BTreeMap<K, (Option<V>, Option<(J, V)>)>;

/// Keys grouped by a join key.
type Buckets<J, K> = BTreeMap<J, BTreeSet<K>>;

/// One input of a join: every row filed under the join key it was
/// inserted with, and the keys filed under each join key.
///
/// The join key is **stored, never recomputed** — [`Ordered`]'s point 2,
/// for the same reason. An extractor that read the clock would compute a
/// different bucket for a departing row than the one it is in, leave the
/// key in the bucket it was filed under, and go on publishing a pair that
/// can never be retracted.
struct JoinSide<K, V, J> {
    rows: BTreeMap<K, (J, V)>,
    by_join: Buckets<J, K>,
}

impl<K: Ord + Clone, V: Clone + PartialEq, J: Ord + Clone> JoinSide<K, V, J> {
    fn new() -> Self {
        Self {
            rows: BTreeMap::new(),
            by_join: BTreeMap::new(),
        }
    }

    /// Rows of state held: the rows, and one per join key with at least
    /// one row under it. The bucket index is state too, and a bucket that
    /// is never emptied is a leak a law stated about rows alone could not
    /// see.
    fn state_rows(&self) -> usize {
        self.rows.len() + self.by_join.len()
    }

    /// The value held under a key.
    fn value(&self, key: &K) -> Option<&V> {
        self.rows.get(key).map(|(_, value)| value)
    }

    /// The join key a row is filed under. Read, never recomputed.
    fn filed(&self, key: &K) -> Option<&J> {
        self.rows.get(key).map(|(join, _)| join)
    }

    /// A row as the step reads it: its filed join key and its value.
    fn pair(&self, key: &K) -> Option<(&J, &V)> {
        self.rows.get(key).map(|(join, value)| (join, value))
    }

    /// Whether the whole batch reads as a change to what this side holds,
    /// and if not, the first reason why. It touches nothing, so a caller
    /// that gets an error has a join it can go on using.
    ///
    /// The batch is checked against itself as well as against the state,
    /// exactly as [`Ordered`]'s own check is: a key's second delta is read
    /// against what its first would leave.
    fn check(&self, input: &Batch<K, V>) -> Result<(), Illegal<K>> {
        let mut landing: BTreeMap<&K, Option<&V>> = BTreeMap::new();
        for delta in input.iter() {
            let held = match landing.get(&delta.key) {
                Some(slot) => *slot,
                None => self.value(&delta.key),
            };
            match (delta.old.as_ref(), delta.new.as_ref()) {
                (None, None) => return Err(Illegal::EmptyDelta(delta.key.clone())),
                (None, Some(_)) if held.is_some() => {
                    return Err(Illegal::AlreadyHeld(delta.key.clone()));
                }
                (Some(_), _) if held.is_none() => return Err(Illegal::NotHeld(delta.key.clone())),
                (Some(old), _) if held != Some(old) => {
                    return Err(Illegal::StaleOld(delta.key.clone()));
                }
                _ => {}
            }
            landing.insert(&delta.key, delta.new.as_ref());
        }
        Ok(())
    }

    /// Files a row under `join`, taking it out of the bucket it was in.
    fn put(&mut self, key: K, join: J, value: V) {
        if let Some((was, _)) = self.rows.insert(key.clone(), (join.clone(), value))
            && was != join
        {
            self.unbucket(&was, &key);
        }
        self.by_join.entry(join).or_default().insert(key);
    }

    /// Takes a row out, bucket and all.
    fn take(&mut self, key: &K) {
        if let Some((was, _)) = self.rows.remove(key) {
            self.unbucket(&was, key);
        }
    }

    /// Takes one key out of one bucket, and the bucket out of the index
    /// when it empties.
    fn unbucket(&mut self, join: &J, key: &K) {
        if let Some(bucket) = self.by_join.get_mut(join) {
            bucket.remove(key);
            if bucket.is_empty() {
                self.by_join.remove(join);
            }
        }
    }

    /// The keys under a join key now: the state before a step.
    fn matching(&self, join: &J) -> BTreeSet<K> {
        self.by_join.get(join).cloned().unwrap_or_default()
    }

    /// The keys that will be under a join key once `changes` land: the
    /// ones there now that the batch does not move, plus the ones it
    /// brings.
    fn matching_after(
        &self,
        changes: &Changes<K, V, J>,
        coming: &Buckets<J, K>,
        join: &J,
    ) -> BTreeSet<K> {
        let mut out = self.matching(join);
        out.retain(|key| !changes.contains_key(key));
        if let Some(coming) = coming.get(join) {
            out.extend(coming.iter().cloned());
        }
        out
    }

    /// The join keys one changed row sits in before and after: the bucket
    /// it was filed under, and the one its new value asks for.
    fn buckets_of(&self, key: &K, change: &(Option<V>, Option<(J, V)>)) -> BTreeSet<J> {
        let mut out = BTreeSet::new();
        if change.0.is_some()
            && let Some(join) = self.filed(key)
        {
            out.insert(join.clone());
        }
        if let Some((join, _)) = &change.1 {
            out.insert(join.clone());
        }
        out
    }

    /// What `input` does to this side: the first `old` and the last `new`
    /// per key, with the join key the new value asks for worked out once,
    /// and a key the batch leaves as it found it left out entirely.
    fn changes(&self, input: &Batch<K, V>, join_of: impl Fn(&K, &V) -> J) -> Changes<K, V, J> {
        let mut composed: BTreeMap<K, (Option<V>, Option<V>)> = BTreeMap::new();
        for delta in input.iter() {
            match composed.entry(delta.key.clone()) {
                Entry::Occupied(mut slot) => slot.get_mut().1 = delta.new.clone(),
                Entry::Vacant(slot) => {
                    slot.insert((delta.old.clone(), delta.new.clone()));
                }
            }
        }
        composed
            .into_iter()
            .filter(|(_, (old, new))| old != new)
            .map(|(key, (old, new))| {
                let new = new.map(|value| (join_of(&key, &value), value));
                (key, (old, new))
            })
            .collect()
    }
}

/// Changed keys by the join key their new value asks for.
fn coming<K: Ord + Clone, V, J: Ord + Clone>(changes: &Changes<K, V, J>) -> Buckets<J, K> {
    let mut out: Buckets<J, K> = BTreeMap::new();
    for (key, (_, new)) in changes {
        if let Some((join, _)) = new {
            out.entry(join.clone()).or_default().insert(key.clone());
        }
    }
    out
}

/// A join's output: one delta per matched pair of rows.
pub type JoinOut<KL, KR, VL, VR> = Batch<(KL, KR), (VL, VR)>;

/// A left join's output: a matched pair, or a left row with no match at
/// all.
pub type LeftJoinOut<KL, KR, VL, VR> = Batch<(KL, Option<KR>), (VL, Option<VR>)>;

/// Input a two-input operator could not read, naming the [`Side`] the key
/// is on.
pub type JoinRefused<KL, KR> = Illegal<Side<KL, KR>>;

/// What a join's step answers: the pairs it changed, or the input it could
/// not read.
pub type JoinStep<KL, KR, VL, VR> = Result<JoinOut<KL, KR, VL, VR>, JoinRefused<KL, KR>>;

/// What a left join's step answers.
pub type LeftJoinStep<KL, KR, VL, VR> = Result<LeftJoinOut<KL, KR, VL, VR>, JoinRefused<KL, KR>>;

/// An inner join of two keyed collections on an equal key taken from each
/// side. Output key `(left key, right key)`, value `(left row, right row)`.
///
/// Burrow's real need is joining reading rows against subscriptions:
/// `is_l0` reads `subs`, so every reading row's published shape depends on
/// a row of another collection, and today a changed subscription costs a
/// walk of the whole reading list.
///
/// **One step, two batches, and why.** The step takes a batch for each
/// side rather than offering an entry point per side. A step's output must
/// hold at most one delta per key — law (e), and the reason
/// [`Batch::canonical`] exists — and a batch in which *both* sides change
/// can reach one output pair from both directions: a left row moving into
/// a bucket while a right row already in it is edited is **one** change to
/// the pair, not two. Two entry points would either emit two deltas on
/// that key, or have to be called in an order, which is the
/// insert-before-retract hazard the keyed-delta shape exists to rule out.
/// With both batches in hand the step works out every pair the two of them
/// can have disturbed, reads each pair's value before and after, and emits
/// one delta per pair. A change to one side only is the same call with an
/// empty batch for the other, and that is the common case.
///
/// It also keeps the law stated as it is stated everywhere else: the world
/// is the pair of collections, a step is one transition of it, and
/// `step(d) == diff(f(s), f(s + d))` needs no clause about which side
/// moved.
///
/// **Why a join is the hard one.** Everywhere else a delta on a row costs
/// that row. Here one delta produces a delta per matching row on the other
/// side, so:
///
/// - the **work** bound cannot be "the batch". It is the batch *and the
///   rows it matches*, which is the size of the output — a join is never
///   cheaper than what it publishes. What the bound does promise is that
///   the *collections* are not in it: rows under other join keys are never
///   looked at.
/// - the **state** bound is both collections, in full, plus the two bucket
///   indices. There is no smaller answer: a right row arriving must find
///   every left row that matches it, and a left row that matches nothing
///   must still be held for the day something does.
///
/// Illegal input ([`Illegal`], with the side named) is raised before any
/// of either batch lands, so a step that fails leaves the join exactly as
/// it was. Both sides are checked whole before either is applied.
///
/// Work: one row per delta in each batch, counted twice (each batch is
/// read once to check it and once to compose it), one per key the
/// disturbed join keys match on the other side before or after, one per
/// candidate pair read, and one per delta emitted.
pub struct Join<KL, VL, KR, VR, J, FL, FR> {
    left_key: FL,
    right_key: FR,
    left: JoinSide<KL, VL, J>,
    right: JoinSide<KR, VR, J>,
    work: Work,
}

impl<KL, VL, KR, VR, J, FL, FR> Join<KL, VL, KR, VR, J, FL, FR>
where
    KL: Ord + Clone,
    VL: Clone + PartialEq,
    KR: Ord + Clone,
    VR: Clone + PartialEq,
    J: Ord + Clone,
    FL: Fn(&KL, &VL) -> J,
    FR: Fn(&KR, &VR) -> J,
{
    /// A join on the key each side's extractor takes from a row.
    pub fn new(left_key: FL, right_key: FR) -> Self {
        Self {
            left_key,
            right_key,
            left: JoinSide::new(),
            right: JoinSide::new(),
            work: Work::default(),
        }
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held: both collections, and one per join key either
    /// side has a row under. See the type's docs on why there is no
    /// smaller answer.
    pub fn state_rows(&self) -> usize {
        self.left.state_rows() + self.right.state_rows()
    }

    /// The left rows held, by key.
    pub fn left_rows(&self) -> impl Iterator<Item = (&KL, &VL)> {
        self.left.rows.iter().map(|(key, (_, value))| (key, value))
    }

    /// The right rows held, by key.
    pub fn right_rows(&self) -> impl Iterator<Item = (&KR, &VR)> {
        self.right.rows.iter().map(|(key, (_, value))| (key, value))
    }

    /// The changes the two batches caused to the joined pairs.
    pub fn step(
        &mut self,
        left: &Batch<KL, VL>,
        right: &Batch<KR, VR>,
    ) -> JoinStep<KL, KR, VL, VR> {
        self.left.check(left).map_err(|e| rename(e, Side::Left))?;
        self.right
            .check(right)
            .map_err(|e| rename(e, Side::Right))?;
        let mut cost = 2 * (left.len() + right.len()) as u64;

        let lc = self.left.changes(left, &self.left_key);
        let rc = self.right.changes(right, &self.right_key);
        let (la, ra) = (coming(&lc), coming(&rc));

        let out = {
            let (held_l, held_r) = (&self.left, &self.right);
            let mut out = Batch::new();
            for (kl, kr) in candidates(held_l, &lc, &la, held_r, &rc, &ra, &mut cost) {
                cost += 1;
                let was = joined(held_l.pair(&kl), held_r.pair(&kr));
                let is = joined(after(held_l, &lc, &kl), after(held_r, &rc, &kr));
                if was == is {
                    continue;
                }
                cost += 1;
                out.push(Delta {
                    key: (kl, kr),
                    old: was,
                    new: is,
                });
            }
            out
        };

        commit(&mut self.left, lc);
        commit(&mut self.right, rc);
        self.work.touch(cost);
        Ok(out)
    }
}

/// A left (outer) join: every matched pair, and one null-extended row per
/// left row that matches nothing. Output key `(left key, Some(right key))`
/// or `(left key, None)`.
///
/// It is [`Join`] plus one state nothing else here has: **a left row's
/// match count crossing zero**. A right row arriving under a join key that
/// had none does not merely add pairs — it retracts the null-extended row
/// of every left row under that key, and the last right row leaving brings
/// them all back. That is one delta on one side changing a row it never
/// matched, and it is why the null-extended rows are part of the output
/// *key* rather than a flag on the value: a left row with two matches
/// publishes two rows, and when both of them go it publishes a third that
/// is neither.
///
/// Everything else — one step for both batches, the state bound, refusal
/// before anything lands — is [`Join`]'s, for [`Join`]'s reasons.
///
/// Work: [`Join`]'s, plus one per left row under a join key the right
/// batch disturbed (the null-extended rows that key can have gained or
/// lost).
pub struct LeftJoin<KL, VL, KR, VR, J, FL, FR> {
    left_key: FL,
    right_key: FR,
    left: JoinSide<KL, VL, J>,
    right: JoinSide<KR, VR, J>,
    work: Work,
}

impl<KL, VL, KR, VR, J, FL, FR> LeftJoin<KL, VL, KR, VR, J, FL, FR>
where
    KL: Ord + Clone,
    VL: Clone + PartialEq,
    KR: Ord + Clone,
    VR: Clone + PartialEq,
    J: Ord + Clone,
    FL: Fn(&KL, &VL) -> J,
    FR: Fn(&KR, &VR) -> J,
{
    /// A left join on the key each side's extractor takes from a row.
    pub fn new(left_key: FL, right_key: FR) -> Self {
        Self {
            left_key,
            right_key,
            left: JoinSide::new(),
            right: JoinSide::new(),
            work: Work::default(),
        }
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held: both collections, and one per join key either
    /// side has a row under.
    pub fn state_rows(&self) -> usize {
        self.left.state_rows() + self.right.state_rows()
    }

    /// The left rows held, by key.
    pub fn left_rows(&self) -> impl Iterator<Item = (&KL, &VL)> {
        self.left.rows.iter().map(|(key, (_, value))| (key, value))
    }

    /// The right rows held, by key.
    pub fn right_rows(&self) -> impl Iterator<Item = (&KR, &VR)> {
        self.right.rows.iter().map(|(key, (_, value))| (key, value))
    }

    /// The changes the two batches caused to the left-joined rows.
    pub fn step(
        &mut self,
        left: &Batch<KL, VL>,
        right: &Batch<KR, VR>,
    ) -> LeftJoinStep<KL, KR, VL, VR> {
        self.left.check(left).map_err(|e| rename(e, Side::Left))?;
        self.right
            .check(right)
            .map_err(|e| rename(e, Side::Right))?;
        let mut cost = 2 * (left.len() + right.len()) as u64;

        let lc = self.left.changes(left, &self.left_key);
        let rc = self.right.changes(right, &self.right_key);
        let (la, ra) = (coming(&lc), coming(&rc));

        let out = {
            let (held_l, held_r) = (&self.left, &self.right);
            let mut out = Batch::new();

            // The matched pairs, exactly as an inner join reads them.
            for (kl, kr) in candidates(held_l, &lc, &la, held_r, &rc, &ra, &mut cost) {
                cost += 1;
                let was = joined(held_l.pair(&kl), held_r.pair(&kr));
                let is = joined(after(held_l, &lc, &kl), after(held_r, &rc, &kr));
                if was == is {
                    continue;
                }
                cost += 1;
                out.push(Delta {
                    key: (kl, Some(kr)),
                    old: was.map(|(vl, vr)| (vl, Some(vr))),
                    new: is.map(|(vl, vr)| (vl, Some(vr))),
                });
            }

            // The null-extended rows: every left row the batch touched,
            // and every left row under a join key the *right* batch
            // disturbed, because its match count may have crossed zero.
            let mut lonely: BTreeSet<KL> = lc.keys().cloned().collect();
            for (kr, change) in &rc {
                for join in held_r.buckets_of(kr, change) {
                    lonely.extend(held_l.matching(&join));
                    lonely.extend(held_l.matching_after(&lc, &la, &join));
                }
            }
            cost += lonely.len() as u64;
            for kl in lonely {
                let was = lone(held_l.pair(&kl), |join| held_r.matching(join).len());
                let is = lone(after(held_l, &lc, &kl), |join| {
                    held_r.matching_after(&rc, &ra, join).len()
                });
                if was == is {
                    continue;
                }
                cost += 1;
                out.push(Delta {
                    key: (kl, None),
                    old: was,
                    new: is,
                });
            }
            out
        };

        commit(&mut self.left, lc);
        commit(&mut self.right, rc);
        self.work.touch(cost);
        Ok(out)
    }
}

/// Every pair of keys the two batches can have changed the join of: for
/// each changed row, every key the other side has under the join keys that
/// row sits in before or after. Nothing outside those buckets can have
/// moved, which is the whole bound.
///
/// Seven arguments, which is three per side and the work counter; they are
/// not a struct because the two sides' borrows have to stay separate from
/// the operator's.
fn candidates<KL, VL, KR, VR, J>(
    left: &JoinSide<KL, VL, J>,
    lc: &Changes<KL, VL, J>,
    la: &Buckets<J, KL>,
    right: &JoinSide<KR, VR, J>,
    rc: &Changes<KR, VR, J>,
    ra: &Buckets<J, KR>,
    cost: &mut u64,
) -> BTreeSet<(KL, KR)>
where
    KL: Ord + Clone,
    VL: Clone + PartialEq,
    KR: Ord + Clone,
    VR: Clone + PartialEq,
    J: Ord + Clone,
{
    let mut pairs: BTreeSet<(KL, KR)> = BTreeSet::new();
    for (kl, change) in lc {
        for join in left.buckets_of(kl, change) {
            for kr in right
                .matching(&join)
                .into_iter()
                .chain(right.matching_after(rc, ra, &join))
            {
                *cost += 1;
                pairs.insert((kl.clone(), kr));
            }
        }
    }
    for (kr, change) in rc {
        for join in right.buckets_of(kr, change) {
            for kl in left
                .matching(&join)
                .into_iter()
                .chain(left.matching_after(lc, la, &join))
            {
                *cost += 1;
                pairs.insert((kl, kr.clone()));
            }
        }
    }
    pairs
}

/// One side's value and filed join key after a batch lands: what the batch
/// says, or what is held when the batch says nothing about it.
fn after<'a, K: Ord + Clone, V: Clone + PartialEq, J: Ord + Clone>(
    held: &'a JoinSide<K, V, J>,
    changes: &'a Changes<K, V, J>,
    key: &K,
) -> Option<(&'a J, &'a V)> {
    match changes.get(key) {
        Some((_, Some((join, value)))) => Some((join, value)),
        Some((_, None)) => None,
        None => held.rows.get(key).map(|(join, value)| (join, value)),
    }
}

/// Two rows joined, or nothing when either is absent or their join keys
/// differ. The one place the join condition is decided.
fn joined<'a, VL: Clone, VR: Clone, J: Ord>(
    left: Option<(&'a J, &'a VL)>,
    right: Option<(&'a J, &'a VR)>,
) -> Option<(VL, VR)> {
    let ((jl, vl), (jr, vr)) = (left?, right?);
    (jl == jr).then(|| (vl.clone(), vr.clone()))
}

/// A left row with no match: `Some` only when the row is there and the
/// other side has nothing at all under its join key.
fn lone<J, V: Clone, W>(
    row: Option<(&J, &V)>,
    matches: impl Fn(&J) -> usize,
) -> Option<(V, Option<W>)> {
    let (join, value) = row?;
    (matches(join) == 0).then(|| (value.clone(), None))
}

/// Lands one side's composed changes.
fn commit<K: Ord + Clone, V: Clone + PartialEq, J: Ord + Clone>(
    side: &mut JoinSide<K, V, J>,
    changes: Changes<K, V, J>,
) {
    for (key, (_, new)) in changes {
        match new {
            Some((join, value)) => side.put(key, join, value),
            None => side.take(&key),
        }
    }
}

/// Which input of a [`Union`] a published row came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Which {
    /// The left input.
    Left,
    /// The right input.
    Right,
}

/// `UNION ALL` over two inputs with the same key type. Output key
/// `(which side, key)`.
///
/// **What happens when both sides hold the same key is the whole design,
/// so here it is.** `UNION ALL` keeps duplicates: a key held on both sides
/// is two rows, and they are not the same row. A keyed collection cannot
/// hold two rows under one key — that is what lets
/// [`Batch::canonical`] say when two batches mean the same thing, and what
/// makes a consumer's map safe to apply in any order — so the side goes
/// **into the key**. The three alternatives, and why each is worse:
///
/// - *Key by the row key alone and let one side win.* Silent, lossy and
///   order-dependent: whichever side stepped last is the row you see, and
///   the same two batches delivered in two orders leave two different
///   collections. Nothing in the output could say it had happened.
/// - *Key by the row key and emit two deltas.* That is law (e)'s duplicate
///   key: a consumer applying them to a map keeps whichever it applied
///   last, so the answer depends on the order again.
/// - *Key by the row key and publish a multiset.* Then the value is no
///   longer the row, every operator downstream has to know about
///   multiplicities, and the weighted-stream shape [`crate::delta`]
///   rejects is back.
///
/// With the side in the key a union needs **no state at all**: a left
/// delta is the same delta under `(Left, key)`, and whether the right side
/// holds that key is not a question anyone has to ask. The union that
/// keyed by the row key alone would need the other side's keys just to
/// know what it was overwriting — the lossy design is also the expensive
/// one.
///
/// `UNION` (distinct) is a different operator and is not this one: it
/// needs a rule for which copy to publish, which is [`ArgMax`].
///
/// Work: one row per delta read, and one per delta emitted — every delta
/// is emitted, so a step costs twice its input and nothing else, at any
/// collection size.
#[derive(Default)]
pub struct Union {
    work: Work,
}

impl Union {
    /// A union of two inputs.
    pub fn new() -> Self {
        Self::default()
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held: none, ever. See the type's docs — that is what
    /// putting the side in the key buys.
    pub fn state_rows(&self) -> usize {
        0
    }

    /// Both inputs' changes, each under the side it came from.
    ///
    /// The output is as canonical as the inputs: two deltas on one key on
    /// one side in, two out, under that side's key.
    pub fn step<K: Clone, V: Clone>(
        &mut self,
        left: &Batch<K, V>,
        right: &Batch<K, V>,
    ) -> Batch<(Which, K), V> {
        let mut out = Batch::new();
        for (which, input) in [(Which::Left, left), (Which::Right, right)] {
            for delta in input.iter() {
                self.work.touch(2);
                out.push(Delta {
                    key: (which, delta.key.clone()),
                    old: delta.old.clone(),
                    new: delta.new.clone(),
                });
            }
        }
        out
    }
}

// ---- a winner per group -------------------------------------------------

/// Per group, the one row that wins by a caller-supplied ordering. Output
/// key the group, value the winning row's key and value.
///
/// Burrow's real need is the `listed`/`better` dedupe in
/// `crates/blyg-core/src/store/reading.rs`: a blyg row and an RSS row of
/// the same post coexist under one `group_key` (the page URL), and one of
/// them has to be the row the reading list shows. Today that is a walk of
/// every row held, on every read of the list.
///
/// **The tie-break is the specification, and it has to be translated.**
/// `better(a, b)` is `rank(a) > rank(b)` over `(the subscription is a
/// blyg, the version, the date observed)`, and `listed` keeps the row
/// already in the slot when that comparison is not strict — so on a
/// genuine tie the winner is whichever row came *first in the list order*.
/// That order is `blyg_core::order::reading_cmp_at`: descending by
/// `(sort_at, subscription id, remote id)`. First in a descending total
/// order is the **greatest** key, so "keep the incumbent" turns out not to
/// be an arrival-order rule at all — it is `max` over `(better's rank, the
/// row's key)`, a function of the collection and of nothing else. That
/// matters more than it looks: a rule that really depended on the order
/// rows arrived in could not be stated as a law here, because a
/// from-scratch recompute has no arrival order to reproduce.
///
/// So the winner is the row with the greatest `(ordering key, row key)`,
/// both ascending, and a caller folds everything that decides a tie into
/// the ordering key — [`Ordered`]'s point 1, for the same reason. The
/// trailing row key is a determinism guarantee of last resort, not the
/// app's tie-break.
///
/// What it emits:
///
/// - a group whose **winner changes** — for any reason, including a row
///   that was already losing being edited past the winner — is an
///   **update**;
/// - a group's **first** row is an arrival, and the group's **last** row
///   leaving is a departure. A group with no rows is absent, not a row
///   holding nothing.
///
/// Two things to know:
///
/// 1. **The ordering key and the group are stored, never recomputed.**
///    They are filed with the row and read from there when the row moves
///    or leaves — [`Ordered`]'s point 2, and the same consequence: an
///    extractor that read the clock would otherwise compute a different
///    place for a departing row than the one it is in and leave a winner
///    that can never be beaten.
/// 2. **It holds every row of every group**, not just the winners, and
///    there is no smaller answer. When the winner leaves, the runner-up
///    has to be named; an operator holding only winners could not name it,
///    and would have to go back to the collection — which is the walk this
///    operator exists to replace. So `state_rows()` is the collection,
///    plus one per non-empty group.
///
/// Illegal input ([`Illegal`]) is raised before any of the batch lands, so
/// a step that fails leaves every group exactly as it was. Unlike
/// [`CountBy`] it can raise every variant: it holds the rows, so a stale
/// `old` has something to be stale against.
///
/// Work: one row per delta in the batch, counted twice (read once to check
/// it and once to compose it), one per row that moves, two per group the
/// batch touches (the winner read before and after) and one per delta
/// emitted. The rows of a group other than its winner are never read, so a
/// group of a thousand rows costs the same as a group of two.
pub struct ArgMax<K, V, G, O, FG, FO> {
    group_of: FG,
    order_of: FO,
    /// Every row, filed under the group and ordering key it was inserted
    /// with. See point 1: those are read from here, never recomputed.
    rows: BTreeMap<K, (G, O, V)>,
    /// Per group, its rows as `(ordering key, row key)` ascending, so the
    /// last entry is the winner and finding it is one walk to the right
    /// edge of a `BTreeSet`.
    groups: BTreeMap<G, BTreeSet<(O, K)>>,
    work: Work,
}

impl<K, V, G, O, FG, FO> ArgMax<K, V, G, O, FG, FO>
where
    K: Ord + Clone,
    V: Clone + PartialEq,
    G: Ord + Clone,
    O: Ord + Clone,
    FG: Fn(&K, &V) -> G,
    FO: Fn(&K, &V) -> O,
{
    /// Winners of the groups `group_of` puts rows in, by `order_of`.
    pub fn new(group_of: FG, order_of: FO) -> Self {
        Self {
            group_of,
            order_of,
            rows: BTreeMap::new(),
            groups: BTreeMap::new(),
            work: Work::default(),
        }
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held: every row, and one per group with a row in it.
    /// See point 2 on why the rows that are not winning are held too.
    pub fn state_rows(&self) -> usize {
        self.rows.len() + self.groups.len()
    }

    /// The winner of one group, or `None` when it holds nothing.
    pub fn winner(&self, group: &G) -> Option<(K, V)> {
        let (_, key) = self.groups.get(group)?.last()?;
        let (_, _, value) = self.rows.get(key)?;
        Some((key.clone(), value.clone()))
    }

    /// The row held under one key, winning or not, or `None` when it is
    /// not held. A `BTreeMap` lookup: `O(log n)` comparisons, no walk —
    /// which is why it exists beside [`Self::rows`] rather than a caller
    /// searching that iterator for one key.
    pub fn row(&self, key: &K) -> Option<&V> {
        self.rows.get(key).map(|(_, _, value)| value)
    }

    /// Every row held, with the group and ordering key it is filed under.
    pub fn rows(&self) -> impl Iterator<Item = (&K, &G, &O, &V)> {
        self.rows
            .iter()
            .map(|(key, (group, order, value))| (key, group, order, value))
    }

    /// The changes the input caused to the groups' winners.
    pub fn step(&mut self, input: &Batch<K, V>) -> Result<Batch<G, (K, V)>, Illegal<K>> {
        self.check(input)?;
        self.work.touch(2 * input.len() as u64);

        // The last `new` per key, with a key the batch leaves as it found
        // it dropped. With one move per key there is no intermediate group
        // for the batch to pass through, so the groups it can touch are
        // exactly the two ends: the one each row is filed under and the
        // one its new value asks for.
        let mut composed: BTreeMap<K, Option<V>> = BTreeMap::new();
        for delta in input.iter() {
            composed.insert(delta.key.clone(), delta.new.clone());
        }
        let moves: Vec<(K, Option<V>)> = composed
            .into_iter()
            .filter(|(key, new)| self.rows.get(key).map(|(_, _, held)| held) != new.as_ref())
            .collect();

        let mut touched: BTreeSet<G> = BTreeSet::new();
        for (key, new) in &moves {
            if let Some((group, _, _)) = self.rows.get(key) {
                touched.insert(group.clone());
            }
            if let Some(value) = new.as_ref() {
                touched.insert((self.group_of)(key, value));
            }
        }
        let before: Vec<(G, Option<(K, V)>)> = touched
            .iter()
            .map(|group| (group.clone(), self.winner(group)))
            .collect();
        self.work.touch(2 * touched.len() as u64);

        for (key, new) in moves {
            self.work.touch(1);
            self.unfile(&key);
            if let Some(value) = new {
                let (group, order) = ((self.group_of)(&key, &value), (self.order_of)(&key, &value));
                self.groups
                    .entry(group.clone())
                    .or_default()
                    .insert((order.clone(), key.clone()));
                self.rows.insert(key, (group, order, value));
            }
        }

        let mut out = Batch::new();
        for (group, was) in before {
            let is = self.winner(&group);
            if was == is {
                continue;
            }
            self.work.touch(1);
            out.push(Delta {
                key: group,
                old: was,
                new: is,
            });
        }
        Ok(out)
    }

    /// Hands the operator a new ordering, and emits the batch the change
    /// causes.
    ///
    /// Every delta it emits is an **update**: a reordering does not change
    /// which rows are in which group, so no group arrives or departs, and
    /// the only groups mentioned are those whose winner moved. That is the
    /// cheap end of a parameter change — an argmax already holds every
    /// row, so re-judging them costs one pass and publishes only what a
    /// reader could see. Compare [`Ordered::reparameterise`], where every
    /// rank can move and the whole index is dirty.
    ///
    /// The parameter is **whatever the ordering closure captured**, which
    /// is why there is no second type parameter for it. A caller switching
    /// between two named orders passes a `fn` pointer; one that has to
    /// capture a value — a sort direction, a clock reading, a search
    /// string — picks `Box<dyn Fn(&K, &V) -> O>` as `FO` and captures it
    /// there. Holding the parameter costs exactly what the closure costs,
    /// and the operator needs no opinion about its shape.
    ///
    /// Work: one row per row held (its ordering key computed again and its
    /// place taken), two per group (the winner read before and after) and
    /// one per delta emitted. It is linear in the collection by nature —
    /// every row's place can have moved — and that is what a parameter
    /// change costs.
    pub fn reparameterise(&mut self, order_of: FO) -> Batch<G, (K, V)> {
        let before: Vec<(G, Option<(K, V)>)> = self
            .groups
            .keys()
            .cloned()
            .map(|group| {
                let winner = self.winner(&group);
                (group, winner)
            })
            .collect();
        self.work
            .touch((self.rows.len() + 2 * self.groups.len()) as u64);

        self.order_of = order_of;
        let mut filed: BTreeMap<G, BTreeSet<(O, K)>> = BTreeMap::new();
        for (key, (group, order, value)) in &mut self.rows {
            *order = (self.order_of)(key, value);
            filed
                .entry(group.clone())
                .or_default()
                .insert((order.clone(), key.clone()));
        }
        self.groups = filed;

        let mut out = Batch::new();
        for (group, was) in before {
            let is = self.winner(&group);
            if was == is {
                continue;
            }
            self.work.touch(1);
            out.push(Delta {
                key: group,
                old: was,
                new: is,
            });
        }
        out
    }

    /// Takes a row out of the group it is filed under, and the group out
    /// of the index when it empties.
    fn unfile(&mut self, key: &K) {
        let Some((group, order, _)) = self.rows.remove(key) else {
            return;
        };
        if let Some(members) = self.groups.get_mut(&group) {
            members.remove(&(order, key.clone()));
            if members.is_empty() {
                self.groups.remove(&group);
            }
        }
    }

    /// Whether the whole batch reads as a change to what is held, and if
    /// not, the first reason why. It touches nothing.
    fn check(&self, input: &Batch<K, V>) -> Result<(), Illegal<K>> {
        let mut landing: BTreeMap<&K, Option<&V>> = BTreeMap::new();
        for delta in input.iter() {
            let held = match landing.get(&delta.key) {
                Some(slot) => *slot,
                None => self.rows.get(&delta.key).map(|(_, _, value)| value),
            };
            match (delta.old.as_ref(), delta.new.as_ref()) {
                (None, None) => return Err(Illegal::EmptyDelta(delta.key.clone())),
                (None, Some(_)) if held.is_some() => {
                    return Err(Illegal::AlreadyHeld(delta.key.clone()));
                }
                (Some(_), _) if held.is_none() => return Err(Illegal::NotHeld(delta.key.clone())),
                (Some(old), _) if held != Some(old) => {
                    return Err(Illegal::StaleOld(delta.key.clone()));
                }
                _ => {}
            }
            landing.insert(&delta.key, delta.new.as_ref());
        }
        Ok(())
    }
}

// ---- a filter whose predicate can change --------------------------------

/// Rows whose value passes a predicate the caller can **change**, and
/// which says what a change of predicate did.
///
/// This is the operator for the filters that are not pure functions of a
/// row, and in Burrow several are. `Smart::Today` is `is_today(row, now)`:
/// at midnight the predicate's answer changes for rows nothing has
/// touched, with **no input delta at all**. A row retracted after midnight
/// was inserted under yesterday's predicate, the two disagree, and
/// everything downstream is wrong from then on with nothing anywhere to
/// say so. Switching source, typing in the omnibar and changing a sort
/// order are the same shape: **the query changes, not the data**, and a
/// delta model has no way to express that.
/// [`reparameterise`](Self::reparameterise) is the thing that expresses
/// it: it emits what a from-scratch recompute under the new predicate
/// would differ by.
///
/// **What it costs, plainly.** [`Filter`] holds nothing. This one holds
/// **the whole collection**, every row that fails the predicate included,
/// and there is no smaller answer: a predicate change turns rows that were
/// failing into arrivals, and an operator that kept only what passed could
/// not name one of them. So
///
/// - `state_rows()` is the size of the collection, not of the view, and
///   law (d) reads it as such;
/// - a pipeline that can afford that is one where something already holds
///   the collection. In Burrow the reading rows are in SQLite either way,
///   so what this really buys is the **difference**, not the storage;
/// - and it is a separate operator from [`Filter`] on purpose. A filter
///   that *is* a pure function of a row must not pay for a parameter it
///   does not have — the engine would otherwise charge the reading list's
///   unread filter for midnight.
///
/// What the cost buys back is worth naming too: holding the collection
/// means it can **refuse illegal input**, which [`Filter`] cannot. A
/// stateless filter has nothing for a stale `old` to be stale against.
///
/// The filter table is [`Filter`]'s, unchanged — the predicate is applied
/// to `old` and to `new` separately and which of them passed decides what
/// the change is — and so is the note that the output is as canonical as
/// the input.
///
/// Work: one row per delta read, one per delta emitted, and on a
/// reparameterise one per row held.
pub struct ParamFilter<K, V, F> {
    keep: F,
    /// The whole collection, failing rows included. See the type's docs:
    /// this is the cost of being able to be asked again.
    rows: BTreeMap<K, V>,
    work: Work,
}

impl<K, V, F> ParamFilter<K, V, F>
where
    K: Ord + Clone,
    V: Clone + PartialEq,
    F: Fn(&V) -> bool,
{
    /// Keeps the rows whose value satisfies `keep`, until asked again.
    pub fn new(keep: F) -> Self {
        Self {
            keep,
            rows: BTreeMap::new(),
            work: Work::default(),
        }
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held: **the whole collection**, not the view. See the
    /// type's docs.
    pub fn state_rows(&self) -> usize {
        self.rows.len()
    }

    /// Every row held, passing or not.
    pub fn rows(&self) -> impl Iterator<Item = (&K, &V)> {
        self.rows.iter()
    }

    /// The changes the input caused in the filtered view.
    pub fn step(&mut self, input: &Batch<K, V>) -> Result<Batch<K, V>, Illegal<K>> {
        self.check(input)?;
        self.work.touch(input.len() as u64);

        let mut out = Batch::new();
        for delta in input.iter() {
            // A value that fails the predicate is, to everything
            // downstream, a value that is not there.
            let old = delta.old.as_ref().filter(|value| (self.keep)(value));
            let new = delta.new.as_ref().filter(|value| (self.keep)(value));
            let emitted = match (old, new) {
                (None, None) => None,
                (old, new) => Some(Delta {
                    key: delta.key.clone(),
                    old: old.cloned(),
                    new: new.cloned(),
                }),
            };
            match delta.new.as_ref() {
                Some(value) => {
                    self.rows.insert(delta.key.clone(), value.clone());
                }
                None => {
                    self.rows.remove(&delta.key);
                }
            }
            if let Some(delta) = emitted {
                self.work.touch(1);
                out.push(delta);
            }
        }
        Ok(out)
    }

    /// Hands the operator a new predicate, and emits the batch the change
    /// causes.
    ///
    /// Every delta it emits is an **arrival or a departure**: no row's
    /// value changed, only which of them the view holds. A predicate that
    /// keeps the same rows emits nothing at all, so asking again for the
    /// predicate already in force is free to a reader.
    ///
    /// The parameter is **whatever the predicate closure captured**, which
    /// is why there is no second type parameter for it. `Smart::Today` is
    /// `Box<dyn Fn(&Row) -> bool>` capturing `now`; a switch between two
    /// named predicates is a `fn` pointer. Holding the parameter costs
    /// exactly what the closure costs.
    ///
    /// Work: one row per row held — every row has to be re-judged, and
    /// that is what a parameter change costs — and one per delta emitted.
    pub fn reparameterise(&mut self, keep: F) -> Batch<K, V> {
        let mut out = Batch::new();
        self.work.touch(self.rows.len() as u64);
        for (key, value) in &self.rows {
            match ((self.keep)(value), keep(value)) {
                (false, true) => out.arrive(key.clone(), value.clone()),
                (true, false) => out.depart(key.clone(), value.clone()),
                _ => continue,
            }
            self.work.touch(1);
        }
        self.keep = keep;
        out
    }

    /// Whether the whole batch reads as a change to what is held, and if
    /// not, the first reason why. It touches nothing.
    fn check(&self, input: &Batch<K, V>) -> Result<(), Illegal<K>> {
        let mut landing: BTreeMap<&K, Option<&V>> = BTreeMap::new();
        for delta in input.iter() {
            let held = match landing.get(&delta.key) {
                Some(slot) => *slot,
                None => self.rows.get(&delta.key),
            };
            match (delta.old.as_ref(), delta.new.as_ref()) {
                (None, None) => return Err(Illegal::EmptyDelta(delta.key.clone())),
                (None, Some(_)) if held.is_some() => {
                    return Err(Illegal::AlreadyHeld(delta.key.clone()));
                }
                (Some(_), _) if held.is_none() => return Err(Illegal::NotHeld(delta.key.clone())),
                (Some(old), _) if held != Some(old) => {
                    return Err(Illegal::StaleOld(delta.key.clone()));
                }
                _ => {}
            }
            landing.insert(&delta.key, delta.new.as_ref());
        }
        Ok(())
    }
}
