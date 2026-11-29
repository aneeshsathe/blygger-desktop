//! The operators: a batch of keyed changes in, the changes it caused out.
//!
//! Each `step` takes `&mut self` — they all count what they cost, and two
//! of them hold state — and returns only the difference its input made.
//! None of them ever returns a from-scratch answer, and none of them is the
//! authority on what the right answer is: that is always a recompute over
//! the whole collection, which is what the crate's oracle does.
//!
//! [`Filter`], [`MapValue`] and [`FlatMapKeys`] hold nothing, so they
//! cannot be given illegal input and return a plain [`Batch`]. [`CountBy`]
//! and [`Ordered`] hold state, so they return
//! `Result<_, Illegal<K>>` and check a batch whole before any of it lands.
//!
//! Every operator exposes [`Work`] (what it says it touched) and
//! `state_rows` (how much it holds). The second is as load-bearing as the
//! first: an operator can be output-correct forever while its state grows
//! by an entry per edit ever made, and no law stated about output could see
//! it.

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
