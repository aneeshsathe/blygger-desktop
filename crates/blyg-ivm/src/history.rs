//! Operators whose answer is a function of the **history**, not of the
//! latest collection.
//!
//! Every operator in [`ops`](crate::ops) is a *world function*: hand it
//! the whole collection and it computes its answer, and the law it is
//! accountable to compares its output against exactly that
//! (`step(d) == f(s + d) − f(s)`). Two of Burrow's most important orders
//! are not world functions at all, and no law stated about the latest
//! collection can be right about them:
//!
//! - **[`KeepOrder`]** maintains `blyg_app::reading::keep_order`: posts
//!   not held before go on top in the incoming order, the held ones stay
//!   **where they were** with their fresh data, and the ones gone are
//!   dropped. Its purpose is to be stable under the cursor — the row you
//!   are reading does not move when the list refreshes — so the order on
//!   screen is a function of the sequence of refreshes. A law defined on
//!   the latest collection would demand the row move on every edit, which
//!   is the exact thing the function exists to prevent.
//!
//! - **[`PaceLayered`]** maintains the pace-layered reader order
//!   (`blyg_core::pace`, the studio's `paceLayeredOrder`/`readerPositions`;
//!   `docs/SPEC.md`, `readerOrder`), in the reduced form this crate can
//!   hold as a leaf — see [`PaceLayered`] for exactly what is modelled and
//!   what is not. An item arriving is a *tick* that sinks every other
//!   entry by `2^-layer`; a new version climbs a place. The entry clock is
//!   the arrival order, which is where the history comes in: the studio's
//!   `clampedTime` reads an item's time as `min(asserted, observed)`, and
//!   `observed` is when **this reader** first saw it.
//!
//! # The law
//!
//! The crate's law reads, for a world function `f` and the state `s` an
//! operator has been shown:
//!
//! ```text
//! step(d)  ==  f(s + d) − f(s)
//! ```
//!
//! For the operators here it reads, for a history `h` of everything the
//! operator has been shown, in the order it was shown:
//!
//! ```text
//! step(d)  ==  replay(h + d) − replay(h)
//! ```
//!
//! `replay` is a from-scratch fold over the whole history, not a
//! recompute of the latest collection, and the oracle's second model
//! (`crates/blyg-ivm/src/tests/oracle/replay.rs`, test-only) is exactly
//! that fold. That the oracle could take one at all is why its `Model` and
//! `OrderModel` are handed `&[World]` — every world so far — rather than
//! the latest one.
//!
//! ## What the replay law costs, and what it buys
//!
//! Two of the claims the oracle makes of every world function turn out to
//! be claims *about* world functions, and a history operator cannot make
//! either. Neither is weakened here; both are named, and the deviation is
//! proven rather than asserted.
//!
//! - **(c) split delivery** — "one batch delivered in several sub-batches
//!   ends where the atomic one did" — is false of [`KeepOrder`], because
//!   the step boundary *is* part of its input: splitting a refresh in two
//!   makes the first piece's newcomers *held* for the second, and held
//!   rows do not re-sort. The oracle's `history_law_tests` holds the
//!   three-row counterexample, and the law that replaces it: the operator
//!   stepped on the pieces agrees with the replay of the **split**
//!   history, which is a different history and the right one.
//!   [`PaceLayered`] does satisfy (c) as stated: a tick is a tick wherever
//!   the batch is cut.
//!
//! - **The refusal precondition's "means nothing" case** — a legal input
//!   that changes nothing leaves the operator exactly as it was — is
//!   false of **both**, and for two different reasons. `keep_order` is
//!   **not idempotent** when one row identity reaches it twice (see
//!   [`KeepOrder`] on a duplicated identity), so a refresh that says
//!   nothing still converges the second rank. In [`PaceLayered`] a new
//!   version *is* an event whether or not its bytes changed — a
//!   publication is a publication — so an update whose value is equal to
//!   the one held still climbs a place. Illegal input is refused with
//!   nothing landing, exactly as everywhere else; it is only the "a no-op
//!   refresh is not a refresh" reading that does not hold.
//!
//! # What a step publishes
//!
//! Both operators publish an order addressed by rank, because the consumer
//! is: `crates/blyg-app/src/reading/list.rs` is a `uniform_list` with a
//! count, a `|range|` the window fills and `scroll_to_item(ix)`. So a step
//! answers with an [`OrderStep`], which carries both shapes a list can
//! use — an [`OrderChange`], the two lengths and the span to redraw, as
//! [`ops::Ordered`](crate::ops::Ordered) reports; and the exact
//! rank-keyed deltas, for a consumer that would rather apply changes than
//! re-read a range.
//!
//! The dirty span here is the span of the deltas the step emitted, so it
//! is tight rather than merely sound — these operators work the changed
//! ranks out anyway, which `Ordered` (whose answer is a sorted `Vec` it
//! never diffs) does not.
//!
//! ## The key a step publishes under
//!
//! A batch holds at most one delta per key
//! ([`Batch::canonical`](crate::delta::Batch::canonical)), so an operator
//! owes an answer to what happens when two input rows want one output
//! key. [`ops`](crate::ops)'s module docs hold the same table for the
//! world functions, in the same three columns:
//!
//! | operator | publishes | re-keying |
//! |---|---|---|
//! | [`KeepOrder`] | `Batch<usize, (K, V)>` | ranks |
//! | [`PaceLayered`] | `Batch<usize, (K, V)>` | ranks |
//!
//! **Ranks** is its own case rather than a re-keying, and it is the one
//! place in the crate where the published key is neither the input key
//! nor built from it. It loses nothing, for two reasons that have to hold
//! together: a rank is an **index into the order the step publishes**, so
//! it holds exactly one row by construction and two rows cannot meet on
//! one; and the delta's **value carries the row's own key**, so a
//! consumer reading rank 3 can still say *which* row now sits there. That
//! is [`ops::ArgMax`](crate::ops::ArgMax)'s reason — a new key whose
//! value names the row it stands for — for a key that is a position
//! rather than a group. Drop either half and the shape breaks: a
//! `Batch<usize, V>` would publish a position holding an anonymous row,
//! and nothing downstream could retract it.
//!
//! `ops_tests`'s `every_operator_says_what_key_it_publishes` keeps this
//! table true of the file, and `no_operator_lives_outside_the_scan` is
//! what makes an operator added to a *third* file fail rather than go
//! unclassified. `crate::delta`'s note on weights is the argument the
//! table belongs to.
//!
//! **One cost of carrying both readings, stated plainly.** A step always
//! works the deltas out, which means copying the ranks it may disturb
//! before it mutates. For a step that only rewrites values in place that
//! is `O(k)` and free; for a `PaceLayered` tick, or a `KeepOrder` refresh
//! with a newcomer, it is `O(n)` — and a windowed list that reads only
//! `dirty()` would have been happy with the span alone and a look-up per
//! rank it has on screen. Splitting the two readings into two entry
//! points would buy that back; it is not done here, and the oracle's
//! `history_work_tests` measures what it costs rather than leaving it
//! implied.

use std::cmp::Ordering;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::Illegal;
use crate::delta::{Batch, Delta};
use crate::ops::OrderChange;
use crate::work::Work;

/// What a step did to a published order.
///
/// Two readings of one answer, for the two shapes a virtualised list comes
/// in. [`change`](Self::change) is what
/// [`ops::Ordered`](crate::ops::Ordered) reports — the lengths and the
/// ranks to redraw — for a list that re-reads a range.
/// [`moved`](Self::moved) is the same step as keyed deltas, one per rank
/// whose occupant changed, for a list that holds rows and applies changes
/// to them.
///
/// The two never disagree: the span is the span of the deltas, so
/// `dirty()` is `None` exactly when `moved()` is empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderStep<K, V> {
    change: OrderChange,
    moved: Batch<usize, (K, V)>,
}

impl<K, V> OrderStep<K, V> {
    /// The lengths and the span to redraw.
    pub fn change(&self) -> &OrderChange {
        &self.change
    }

    /// The ranks whose occupant changed, in ascending rank order.
    pub fn moved(&self) -> &Batch<usize, (K, V)> {
        &self.moved
    }

    /// The deltas, out of the step.
    pub fn into_moved(self) -> Batch<usize, (K, V)> {
        self.moved
    }

    /// The ranks a list should redraw. See
    /// [`OrderChange::dirty`](crate::ops::OrderChange::dirty); here it is
    /// the span of [`moved`](Self::moved), so a rank inside it is
    /// unchanged only when another rank in the same step moved past it.
    pub fn dirty(&self) -> Option<Range<usize>> {
        self.change.dirty()
    }

    /// How many ranks there were before the step.
    pub fn len_before(&self) -> usize {
        self.change.len_before()
    }

    /// How many there are now.
    pub fn len_after(&self) -> usize {
        self.change.len_after()
    }

    /// Whether the step changed nothing a list could see.
    pub fn is_empty(&self) -> bool {
        self.change.is_empty()
    }
}

/// The ranks a step may change, snapshotted before it lands.
///
/// A step works out the window it can disturb *first*, copies those ranks,
/// mutates, and compares. That is what keeps a step's cost the change
/// rather than the collection: a refresh that only rewrites values in
/// place copies those ranks and no others, while one that inserts a row at
/// the top copies the list — which is honest, because inserting at the top
/// shifts every rank below it and the step's own output is that large.
///
/// `hi` is exclusive and may be [`usize::MAX`] for "everything from `lo`
/// down". The caller promises that no rank at or past `hi`, and none below
/// `lo`, changed. A window that is too narrow is unsound, and law (f) is
/// what says so.
struct Patch<K, V> {
    lo: usize,
    hi: usize,
    before: Vec<Option<(K, V)>>,
}

impl<K: Clone + Ord, V: Clone + PartialEq> Patch<K, V> {
    /// The ranks `lo..hi` of a list of `len` ranks, as they are now.
    fn take(lo: usize, hi: usize, len: usize, at: impl Fn(usize) -> Option<(K, V)>) -> Self {
        let end = hi.min(len);
        let lo = lo.min(end);
        Self {
            lo,
            hi,
            before: (lo..end).map(at).collect(),
        }
    }

    /// The step, read off the window: a delta per rank whose occupant
    /// changed, and the span of them.
    ///
    /// A rank with no row behind it reads as empty, so a ghost left in the
    /// order is a departure nobody asked for rather than a panic — the
    /// same choice [`ops::Ordered::range`](crate::ops::Ordered::range)
    /// makes.
    fn settle(
        self,
        len_before: usize,
        len_after: usize,
        at: impl Fn(usize) -> Option<(K, V)>,
    ) -> OrderStep<K, V> {
        let end_before = self.lo + self.before.len();
        let end_after = self.hi.min(len_after);
        let mut moved = Batch::new();
        let mut span: Option<Range<usize>> = None;
        for rank in self.lo..end_before.max(end_after) {
            let old = self.before.get(rank - self.lo).cloned().flatten();
            let new = if rank < end_after { at(rank) } else { None };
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
        OrderStep {
            change: OrderChange::new(span, len_before, len_after),
            moved,
        }
    }
}

/// Whether a whole batch can be read as a change to the rows `held` names,
/// and if not, the first reason why.
///
/// The same reading [`ops::Ordered`](crate::ops::Ordered) does, and for
/// the same reason: the batch is checked against itself as well as against
/// what is held, so a row departing and arriving again in one batch is
/// legal and the same row arriving twice is not. It touches nothing, so a
/// caller that gets an error has an operator it can go on using.
fn check<'held, K: Ord + Clone, V: PartialEq + 'held>(
    input: &Batch<K, V>,
    held: impl Fn(&K) -> Option<&'held V>,
) -> Result<(), Illegal<K>> {
    let mut landing: BTreeMap<&K, Option<&V>> = BTreeMap::new();
    for delta in input.iter() {
        let now = match landing.get(&delta.key) {
            Some(slot) => *slot,
            None => held(&delta.key),
        };
        match (delta.old.as_ref(), delta.new.as_ref()) {
            (None, None) => return Err(Illegal::EmptyDelta(delta.key.clone())),
            (None, Some(_)) if now.is_some() => {
                return Err(Illegal::AlreadyHeld(delta.key.clone()));
            }
            (Some(_), _) if now.is_none() => return Err(Illegal::NotHeld(delta.key.clone())),
            (Some(old), _) if now != Some(old) => {
                return Err(Illegal::StaleOld(delta.key.clone()));
            }
            _ => {}
        }
        landing.insert(&delta.key, delta.new.as_ref());
    }
    Ok(())
}

// ---- keep_order ---------------------------------------------------------

/// One row of the collection, as [`KeepOrder`] files it.
struct Filed<I, S, V> {
    /// The identity the row was filed under. Read, never recomputed: an
    /// `ident` that answered differently later would leave a rank pointing
    /// at a row the operator can no longer find.
    ident: I,
    /// The incoming-order key it was filed under, for the same reason.
    fresh: S,
    value: V,
}

/// `blyg_app::reading::keep_order`, maintained incrementally: the order on
/// screen, stable under the cursor.
///
/// ```text
/// posts not held before, on top, in the incoming order;
/// then the held ones where they were, with their fresh data;
/// the ones gone are dropped.
/// ```
///
/// # Keys, identities and the incoming order
///
/// Three things, and keeping them apart is the whole of the duplicate
/// case:
///
/// - **`K`, the collection key.** Unique, as every operator in this crate
///   requires: one row per key, and a batch holds at most one delta per
///   key.
/// - **`I`, the row identity**, from `ident(&K, &V)`. What the *list*
///   treats as one row. It need not be unique, and in Burrow it is not:
///   the fresh list a refresh is built from is `reading_with_own()` — the
///   reading rows **and** your own posts — so one post can reach
///   `keep_order` from two places at once, which is exactly the "a key
///   appearing twice in `fresh`" that function handles. Here those two
///   arrivals are two collection keys carrying one identity.
/// - **`S`, the incoming-order key**, from `fresh_key(&V)`. The order a
///   refresh offers its rows in: ascending by
///   `(fresh_key(value), key)` — for the reading list,
///   `blyg_core::order::reading_cmp`'s key. As with
///   [`ops::Ordered`](crate::ops::Ordered), `S` must carry the whole
///   incoming order; the trailing `K` is a determinism guarantee of last
///   resort, not the app's tie-break.
///
/// # A duplicated identity, which is specification
///
/// `keep_order` says "the first of a key wins, as a search from the top
/// would", and the exact behaviour is worth writing out, because it is
/// strange and it is what the function does:
///
/// 1. On the refresh where an identity is **new**, *every* row carrying it
///    takes a rank on top, each showing **its own** row.
/// 2. On every refresh after that, those ranks are held, and each shows
///    the **first** row of the identity in the incoming order. So the
///    second rank's data changes — to the first row's — without anything
///    at all having changed in the collection.
///
/// Two consequences, neither of them this operator's invention:
///
/// - **`keep_order` is not idempotent.** `keep(keep(held, fresh), fresh)`
///   is not `keep(held, fresh)` when an identity is duplicated, so a
///   refresh that says nothing can still change the list. It is why the
///   refusal precondition's "a no-op input moves nothing" is not a claim
///   this operator makes (see the module docs).
/// - **A collection key can occupy two ranks**, and another none: once
///   converged, both ranks of a duplicated identity show the first row,
///   and the second row is held by the operator and drawn nowhere.
///
/// The function also *moves* rows rather than copying them, taking a copy
/// only where one index is picked twice. That is an allocation
/// optimisation with no semantic content — the answer is
/// `picks.map(|i| fresh[i])` either way — and this operator says so here
/// rather than reproducing the bookkeeping.
///
/// # What a step costs
///
/// - A refresh that only **rewrites values in place** — the common one —
///   costs `O(k log n)` for `k` changed rows, and emits `k` deltas. The
///   ranks are found through an index of them, never by a scan.
/// - A refresh that **adds or removes a row identity** is `O(n)`: new
///   ranks go on top, so every rank below shifts, and the step's own
///   output is that large. No implementation can be cheaper than its own
///   output.
/// - A **duplicated identity** costs its ranks again on every refresh,
///   because of point 2 above. Nothing is duplicated in an ordinary
///   collection, so this is nothing.
///
/// Element moves — the `Vec::splice` that puts new ranks on top — are a
/// `memmove`: they neither compare nor clone, so neither [`Work`] nor
/// `work::Counted` sees them, exactly as for
/// [`ops::Ordered`](crate::ops::Ordered), and this sentence is the only
/// place that says so.
pub struct KeepOrder<K, V, I, S, FI, FS> {
    ident: FI,
    fresh_key: FS,
    /// The collection as the operator was told it.
    rows: BTreeMap<K, Filed<I, S, V>>,
    /// The rows carrying each identity, in incoming order, so "the first
    /// of a key" is a look-up and not a scan. An identity with no rows is
    /// removed, so `contains_key` reads as "this identity is in the
    /// collection".
    by_ident: BTreeMap<I, BTreeSet<(S, K)>>,
    /// The order on screen: per rank, the identity it holds and the
    /// collection key whose value it shows.
    slots: Vec<(I, K)>,
    /// The ranks each identity occupies, so a value change finds its rank
    /// without a scan. Read off the ranks again whenever they shift, which
    /// is only on a step that is `O(n)` anyway.
    places: BTreeMap<I, BTreeSet<usize>>,
    /// The identities holding more than one rank: the ones that have to be
    /// converged on every refresh (point 2 above). Normally empty.
    dups: BTreeSet<I>,
    work: Work,
}

impl<K, V, I, S, FI, FS> KeepOrder<K, V, I, S, FI, FS>
where
    K: Ord + Clone,
    V: Clone + PartialEq,
    I: Ord + Clone,
    S: Ord + Clone,
    FI: Fn(&K, &V) -> I,
    FS: Fn(&V) -> S,
{
    /// An empty order. `ident` says which rows the list treats as one row,
    /// `fresh_key` the order a refresh offers them in.
    pub fn new(ident: FI, fresh_key: FS) -> Self {
        Self {
            ident,
            fresh_key,
            rows: BTreeMap::new(),
            by_ident: BTreeMap::new(),
            slots: Vec::new(),
            places: BTreeMap::new(),
            dups: BTreeSet::new(),
            work: Work::default(),
        }
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held: one per row of the collection, and one per rank
    /// on screen. They are not the same figure — a duplicated identity has
    /// more ranks than rows behind them — so both are counted, and both
    /// come back to zero when the whole collection departs.
    pub fn state_rows(&self) -> usize {
        self.rows.len() + self.slots.len()
    }

    /// How many ranks the list has.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether the list has no ranks.
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// The row at a rank, or `None` past the end — or, if this operator
    /// ever had a bug, at a rank with no row behind it.
    pub fn at(&self, rank: usize) -> Option<(K, V)> {
        let (_, key) = self.slots.get(rank)?;
        let filed = self.rows.get(key)?;
        Some((key.clone(), filed.value.clone()))
    }

    /// The first rank a key is drawn at, or `None` when it is drawn
    /// nowhere — which a key the operator *holds* can be, when another row
    /// of its identity came first.
    pub fn rank(&self, key: &K) -> Option<usize> {
        let filed = self.rows.get(key)?;
        self.places
            .get(&filed.ident)?
            .iter()
            .copied()
            .find(|rank| self.slots.get(*rank).is_some_and(|(_, at)| at == key))
    }

    /// The rows in a span of ranks, in order. A span past the end is cut
    /// to what is there.
    pub fn range(&self, ranks: Range<usize>) -> Vec<(K, V)> {
        let end = ranks.end.min(self.slots.len());
        let start = ranks.start.min(end);
        (start..end).filter_map(|rank| self.at(rank)).collect()
    }

    /// The changes the input caused to the order on screen.
    pub fn step(&mut self, input: &Batch<K, V>) -> Result<OrderStep<K, V>, Illegal<K>> {
        check(input, |key| self.rows.get(key).map(|filed| &filed.value))?;
        self.work.touch(input.len() as u64);
        let len_before = self.slots.len();

        // A pre-pass that changes nothing.
        //
        // The window has to be snapshotted while the operator still holds
        // the rows the list is showing: read after the batch landed, a
        // departed row reads as empty and an edited one reads as its new
        // value, so the step would report that nothing changed. But the
        // window is not known until the batch's net effect on each
        // identity is. So the net effect is worked out by counting rather
        // than by doing, and the batch lands below, once the window has
        // been taken.
        let mut net: BTreeMap<I, i64> = BTreeMap::new();
        for delta in input.iter() {
            self.work.touch(1);
            if delta.old.is_some()
                && let Some(filed) = self.rows.get(&delta.key)
            {
                *net.entry(filed.ident.clone()).or_default() -= 1;
            }
            if let Some(value) = delta.new.as_ref() {
                *net.entry((self.ident)(&delta.key, value)).or_default() += 1;
            }
        }

        // An identity that will have rows and has no ranks is new; one
        // that will have none and has ranks has left. Both are read from
        // the **whole** batch's net effect, so an identity whose every row
        // departs and one of whose rows arrives again in the same refresh
        // is neither, and keeps its ranks — which is what `keep_order`
        // does with it.
        //
        // Sets, not lists: a refresh that brings a whole collection in
        // asks "is this identity new?" once per identity, and a scan of a
        // list of them would make that step quadratic.
        let mut new: BTreeSet<I> = BTreeSet::new();
        let mut gone: BTreeSet<I> = BTreeSet::new();
        for (ident, change) in &net {
            let after = self.by_ident.get(ident).map_or(0, |rows| rows.len() as i64) + change;
            match (after > 0, self.places.contains_key(ident)) {
                (true, false) => new.insert(ident.clone()),
                (false, true) => gone.insert(ident.clone()),
                _ => false,
            };
        }
        let structural = !new.is_empty() || !gone.is_empty();

        // The window: the ranks of every identity whose rows this step
        // will rewrite, plus rank 0 when anything goes on top, and
        // everything below when a rank is added or removed. Nothing else
        // can move, because a rank shows the first row of its identity and
        // only a touched identity's first row can change.
        let mut lo = if new.is_empty() { usize::MAX } else { 0 };
        let mut hi = 0usize;
        for ident in net.keys().chain(self.dups.iter()) {
            let Some(ranks) = self.places.get(ident) else {
                continue;
            };
            if let Some(first) = ranks.first() {
                lo = lo.min(*first);
            }
            if let Some(last) = ranks.last() {
                hi = hi.max(last + 1);
            }
        }
        if structural {
            hi = usize::MAX;
        }
        let lo = lo.min(hi);
        let patch = Patch::take(lo, hi, len_before, |rank| self.at(rank));

        // And now the batch lands on the collection.
        for delta in input.iter() {
            if delta.old.is_some()
                && let Some(filed) = self.rows.remove(&delta.key)
            {
                self.unfile(&filed.ident, &filed.fresh, &delta.key);
            }
            if let Some(value) = delta.new.as_ref() {
                let ident = (self.ident)(&delta.key, value);
                let fresh = (self.fresh_key)(value);
                self.by_ident
                    .entry(ident.clone())
                    .or_default()
                    .insert((fresh.clone(), delta.key.clone()));
                self.rows.insert(
                    delta.key.clone(),
                    Filed {
                        ident,
                        fresh,
                        value: value.clone(),
                    },
                );
            }
        }

        // The ranks of an identity that has left go with it.
        if !gone.is_empty() {
            self.slots.retain(|(ident, _)| !gone.contains(ident));
        }
        // New identities take ranks on top, in the incoming order, each
        // rank showing its own row: step 1 of the duplicate case.
        if !new.is_empty() {
            let mut arriving: Vec<(S, K, I)> = Vec::new();
            for ident in &new {
                for (fresh, key) in self.by_ident.get(ident).into_iter().flatten() {
                    arriving.push((fresh.clone(), key.clone(), ident.clone()));
                }
            }
            arriving.sort();
            self.work.touch(arriving.len() as u64);
            self.slots.splice(
                0..0,
                arriving.into_iter().map(|(_, key, ident)| (ident, key)),
            );
        }
        if structural {
            self.reindex();
        }

        // Every rank of an identity the refresh touched, and every rank of
        // a duplicated one, shows the first row of its identity: step 2 of
        // the duplicate case, and the reason a no-op refresh is still a
        // refresh. The identities that only just arrived are left alone —
        // their ranks already show their own rows.
        let converge: BTreeSet<I> = net
            .keys()
            .chain(self.dups.iter())
            .filter(|ident| !new.contains(*ident))
            .cloned()
            .collect();
        for ident in converge {
            let Some(first) = self
                .by_ident
                .get(&ident)
                .and_then(|rows| rows.iter().next())
                .map(|(_, key)| key.clone())
            else {
                continue;
            };
            let ranks: Vec<usize> = self
                .places
                .get(&ident)
                .into_iter()
                .flatten()
                .copied()
                .collect();
            self.work.touch(ranks.len() as u64);
            for rank in ranks {
                if let Some(slot) = self.slots.get_mut(rank) {
                    slot.1 = first.clone();
                }
            }
        }

        let len_after = self.slots.len();
        let step = patch.settle(len_before, len_after, |rank| self.at(rank));
        self.work.touch(step.moved().len() as u64);
        Ok(step)
    }

    /// Takes a row out of its identity's incoming order, and the identity
    /// out of the collection when it was its last row.
    fn unfile(&mut self, ident: &I, fresh: &S, key: &K) {
        if let Some(rows) = self.by_ident.get_mut(ident) {
            rows.remove(&(fresh.clone(), key.clone()));
            if rows.is_empty() {
                self.by_ident.remove(ident);
            }
        }
    }

    /// Reads the rank index off the ranks again.
    ///
    /// Only a step that added or removed a rank needs it, and such a step
    /// has already shifted every rank below and emits a delta for each, so
    /// this walk is not what makes it `O(n)`.
    fn reindex(&mut self) {
        self.places.clear();
        self.dups.clear();
        for (rank, (ident, _)) in self.slots.iter().enumerate() {
            self.places.entry(ident.clone()).or_default().insert(rank);
        }
        for (ident, ranks) in &self.places {
            if ranks.len() > 1 {
                self.dups.insert(ident.clone());
            }
        }
        self.work.touch(self.slots.len() as u64);
    }
}

// ---- the pace-layered order --------------------------------------------

/// How many pace layers there are (the studio's `LAYERS`): the fastest
/// sinks a whole place per tick, the slowest `2^-5` of one.
pub const LAYERS: usize = 6;

/// Depth is counted in `1 / PLACES` of a place, so that the whole order is
/// exact integer arithmetic.
///
/// The studio computes depth in `f64` and sinks by `2^-layer`. Every one of
/// those speeds is a negative power of two, and so is every sum of them, so
/// the `f64` is exact — and an integer in thirty-seconds of a place is the
/// *same* number, not an approximation of it, with no float comparison in
/// the ordering.
const PLACES: i64 = 1 << (LAYERS - 1);

/// How deep an entry of `layer` sinks per tick (the studio's `sinkSpeed`),
/// in `1 / PLACES` of a place. A layer past the last reads as the last, as
/// the studio's `layerFor` clamps it.
pub fn sink_speed(layer: usize) -> i64 {
    PLACES >> layer.min(LAYERS - 1)
}

/// One entry of the pace-layered order.
struct Entry<V> {
    /// How far down it has sunk, in `1 / PLACES` of a place.
    depth: i64,
    /// When it entered, as a tick count. At equal depth the later entrant
    /// is on top, which is the studio's tie-break, and a climb inside an
    /// equal-depth class works by re-stamping this.
    entered: u64,
    /// Its pace layer, read when it was filed and when a new version
    /// arrived — never recomputed on the way out.
    layer: usize,
    value: V,
}

/// An entry's place in the order: shallowest first, and at equal depth the
/// later entrant on top. The key settles nothing (one entrant per tick) and
/// is compared last, so that the ordering is total without having to.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place<K> {
    depth: i64,
    entered: u64,
    layer: usize,
    key: K,
}

impl<K: Ord> Place<K> {
    /// Its place against a spelled-out one, comparing borrowed halves so
    /// that a search costs no clone.
    fn cmp_to(&self, depth: i64, entered: u64, key: &K) -> Ordering {
        (self.depth, Reverse(self.entered), &self.key).cmp(&(depth, Reverse(entered), key))
    }
}

/// The pace-layered reader order, maintained incrementally.
///
/// The shape of `blyg_core::pace`'s `paceLayeredOrder` (itself a
/// step-for-step port of the studio's), reduced to what a leaf crate can
/// hold. The rules modelled, and they are the ones that decide the order:
///
/// - **An arrival is a tick.** Every other entry sinks by [`sink_speed`]
///   of its layer, and the newcomer enters on top, at depth zero, as the
///   latest entrant.
/// - **An update is a new version**, and climbs one place — none when
///   `maintenance` says the version was maintenance. A climb swaps depths
///   with the entry above; when their depths are equal the swap changes no
///   number and the climber is re-stamped as the latest entrant instead,
///   which — worth knowing, and it is the studio's behaviour rather than
///   an approximation of it — takes it to the **top of its whole
///   equal-depth class**, not up one rank.
/// - **A departure** takes its entry out and ticks nothing.
/// - **The order** is by depth ascending, and at equal depth the later
///   entrant first.
///
/// # What is not modelled, deliberately
///
/// `blyg-ivm` is a leaf and depends on neither `blyg-core` nor `blyg-app`
/// (`crates/blyg-core/tests/it/crate_graph.rs` is what says so), so the
/// inputs the studio's order reads from its own tables are given to this
/// operator instead of derived. Left out, each of them something the
/// caller resolves before a row reaches here:
///
/// - **Pin weight and its propagation.** The studio's layer is an item's
///   pin weight floored — own pins plus half of each quoting pinned item's,
///   over six hops, same blyg only (decision #73). Here the layer is read
///   straight from the value, so the caller computes it.
/// - **Changelogs.** An item's versions are, in `pace.rs`, its cached
///   changelog or else its first and latest versions. Here one row is one
///   current version and an update is one new version.
/// - **Thread bursts** (RFC-3 R3: a thread and the parts it first names
///   within fifteen minutes enter together, the thread on top).
/// - **The replay window.** `reader_positions` ranks the newest 500 live
///   entries and lets the rest follow newest first, withdrawn last. Here
///   every entry is in the order.
/// - **`clampedTime`.** The studio reads an item's time as
///   `min(asserted, observed)`. The entry clock here *is* the arrival
///   order, which is what the clamp amounts to for an item whose asserted
///   time is ahead of when the reader saw it.
///
/// A faithful subset with a stated boundary beats an unfaithful whole, and
/// the boundary is the list above. What is inside it is exact: the tick,
/// the layered sink, the climb, the tie-break and the order.
///
/// # What a step costs — and what cannot be made cheaper
///
/// **A tick is `O(n)`, and no implementation of this order can be
/// sublinear in the collection.** A tick sinks every other entry by its
/// own layer's speed, so entries in different layers cross, and the number
/// of ranks whose occupant changes is `Θ(n)`. The step's *output* is
/// therefore `Θ(n)`, and an output-size argument settles it: no operator
/// can emit `Θ(n)` deltas in less than `Θ(n)`. The oracle's
/// `history_work_tests` measures that rather than taking it on trust.
///
/// What incremental maintenance does buy, and it is not nothing:
///
/// - **A new version costs `O(log n)`.** It climbs, and nothing else
///   moves: two ranks change and two deltas are emitted. A recompute —
///   the studio's, and `pace.rs`'s — replays every version of every item
///   instead. For the reading list `docs/SPEC.md` records that recompute
///   at about 30 ms at 4,000 rows in a release build
///   (`timing_pace_layered_feed_at_scale`); a climb here touches a handful
///   of ranks.
/// - **A tick costs `O(n)`, not the replay.** The replay's inputs — every
///   entry's depth, layer and entry stamp — are what this operator holds,
///   so a tick advances them rather than recomputing them from the event
///   history. That is the honest shape of the win: the order itself stays
///   linear per tick, and the replay it replaces does not have to happen
///   at all.
///
/// And two things that are **not** cheap, measured rather than hoped:
///
/// - **A departure is `O(n)`, not `O(log n)`.** Finding the entry is a
///   search, but taking a rank out shifts every rank below it, so the
///   output is linear and so is the step. Only a version is cheap.
/// - **A batch carrying more than one tick, climb or departure costs the
///   collection**, because this operator's `window` then declines to name
///   a window and snapshots the whole order. The span the step reports is
///   still exactly the ranks that changed — it is worked out from the
///   deltas — so this is a cost and not a loss of precision. A refresh
///   carrying one change keeps the named window.
///
/// The `Vec` the order lives in makes a rank an index, and an insertion or
/// a removal shifts its tail with a `memmove` that neither compares nor
/// clones, so neither [`Work`] nor `work::Counted` sees it — the same
/// blind spot [`ops::Ordered`](crate::ops::Ordered) documents.
pub struct PaceLayered<K, V, FL, FM> {
    layer: FL,
    maintenance: FM,
    /// Every entry by key.
    rows: BTreeMap<K, Entry<V>>,
    /// The same entries in rank order, so a rank is an index.
    order: Vec<Place<K>>,
    /// Entrants so far, which is also the next entry stamp.
    clock: u64,
    work: Work,
}

impl<K, V, FL, FM> PaceLayered<K, V, FL, FM>
where
    K: Ord + Clone,
    V: Clone + PartialEq,
    FL: Fn(&V) -> usize,
    FM: Fn(&V) -> bool,
{
    /// An empty order. `layer` is an entry's pace layer (its pin weight,
    /// floored, already resolved by the caller), `maintenance` whether a
    /// new version of it was maintenance and so climbs no place.
    pub fn new(layer: FL, maintenance: FM) -> Self {
        Self {
            layer,
            maintenance,
            rows: BTreeMap::new(),
            order: Vec::new(),
            clock: 0,
            work: Work::default(),
        }
    }

    /// What this operator says it has touched. See [`Work`].
    pub fn work(&self) -> Work {
        self.work
    }

    /// Rows of state held: one per entry. The order holds the same
    /// entries, so a ghost left behind by a removal shows up here.
    pub fn state_rows(&self) -> usize {
        self.rows.len()
    }

    /// How many ranks the order has.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// Whether the order has no ranks.
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// The entry at a rank, or `None` past the end.
    pub fn at(&self, rank: usize) -> Option<(K, V)> {
        let place = self.order.get(rank)?;
        let entry = self.rows.get(&place.key)?;
        Some((place.key.clone(), entry.value.clone()))
    }

    /// The rank of a key, or `None` when it is not held. A `BTreeMap`
    /// look-up for its depth and stamp, and a binary search for its place.
    pub fn rank(&self, key: &K) -> Option<usize> {
        let entry = self.rows.get(key)?;
        self.place(entry.depth, entry.entered, key).ok()
    }

    /// The entries in a span of ranks, in order.
    pub fn range(&self, ranks: Range<usize>) -> Vec<(K, V)> {
        let end = ranks.end.min(self.order.len());
        let start = ranks.start.min(end);
        (start..end).filter_map(|rank| self.at(rank)).collect()
    }

    /// How deep an entry is, in `1 / PLACES` of a place, for a test that
    /// wants the replay's own state rather than its answer.
    pub fn depth(&self, key: &K) -> Option<i64> {
        self.rows.get(key).map(|entry| entry.depth)
    }

    /// The changes the input caused to the order.
    pub fn step(&mut self, input: &Batch<K, V>) -> Result<OrderStep<K, V>, Illegal<K>> {
        check(input, |key| self.rows.get(key).map(|entry| &entry.value))?;
        self.work.touch(input.len() as u64);
        let len_before = self.order.len();
        let (lo, hi) = self.window(input);
        let patch = Patch::take(lo, hi, len_before, |rank| self.at(rank));

        // The batch is replayed delta by delta, in the order the batch
        // holds them, which is what makes a tick a tick wherever the batch
        // was cut (law (c)).
        for delta in input.iter() {
            self.work.touch(1);
            match (delta.old.as_ref(), delta.new.as_ref()) {
                (None, Some(value)) => self.enter(&delta.key, value),
                (Some(_), None) => self.leave(&delta.key),
                (Some(_), Some(value)) => self.version(&delta.key, value),
                (None, None) => {}
            }
        }

        let len_after = self.order.len();
        let step = patch.settle(len_before, len_after, |rank| self.at(rank));
        self.work.touch(step.moved().len() as u64);
        Ok(step)
    }

    /// The ranks a batch can disturb, worked out before any of it lands.
    ///
    /// An arrival ticks the whole order, so its window is the collection;
    /// a departure shifts every rank below it; a climb swaps two depths,
    /// so it reaches both of their classes; a maintenance version reaches
    /// its own rank alone. A batch carrying more than one of the three
    /// that move an entry gets the whole order, for the reason the body
    /// gives — this function names a window or admits it cannot, and it
    /// does not guess.
    ///
    /// An earlier version of it guessed: it took the window to be the
    /// ranks named plus the batch's length at each end, on the reasoning
    /// that a delta shifts any one entry by at most a rank. That is false
    /// — a climb's *displaced* entry drops to the end of a depth class,
    /// which is as many ranks as the class is long — and the oracle's
    /// long run found it as both an (f) and a (c) failure. Being wrong
    /// here does not show up in the order, only in what the step says
    /// changed, which is why (f) is a law and not a comment.
    fn window(&self, input: &Batch<K, V>) -> (usize, usize) {
        let mut lo = usize::MAX;
        let mut hi = 0usize;
        // How many of the batch's deltas can move an entry. One tick's
        // window can be named exactly; two of them in one batch cannot,
        // because the second one's window would be read off an order the
        // first already changed. See below.
        let mut moving = 0usize;
        for delta in input.iter() {
            match (delta.old.as_ref(), delta.new.as_ref()) {
                (None, Some(_)) => {
                    moving += 1;
                    lo = 0;
                    hi = usize::MAX;
                }
                (Some(_), None) => {
                    moving += 1;
                    if let Some(rank) = self.rank(&delta.key) {
                        lo = lo.min(rank);
                    }
                    hi = usize::MAX;
                }
                (Some(_), Some(value)) => {
                    let Some(rank) = self.rank(&delta.key) else {
                        continue;
                    };
                    lo = lo.min(rank);
                    hi = hi.max(rank + 1);
                    if (self.maintenance)(value) || rank == 0 {
                        // Moves nobody: either it climbs no place, or it
                        // is already on top.
                        continue;
                    }
                    moving += 1;
                    // A climb **swaps two depths**, which is not the same
                    // as moving up a rank, and the difference is what a
                    // narrower window gets wrong. The climber takes the
                    // depth of the entry above and lands somewhere in
                    // *that* depth's class; the entry above takes the
                    // climber's and lands somewhere in its class — which
                    // can be several ranks down, since a class holds
                    // however many entries have sunk to the same depth.
                    // So the window is the two classes, from the start of
                    // the shallower to the end of the deeper, and both
                    // ends are found by the same search that reads the
                    // order.
                    let own = self.order[rank].depth;
                    let above = self.order[rank - 1].depth;
                    lo = lo.min(self.order.partition_point(|place| place.depth < above));
                    hi = hi.max(self.order.partition_point(|place| place.depth <= own));
                }
                (None, None) => {}
            }
        }
        // More than one moving delta, and the honest window is the whole
        // order.
        //
        // A swap leaves the *multiset* of depths alone, so the classes
        // keep their rank ranges across a batch of climbs — but an
        // entry's own depth does not, so a second climb's two classes
        // would be read off the wrong order, and a window that is wrong
        // is worse than one that is wide. The step then costs the
        // collection and reports a span that is still exactly the ranks
        // that changed, because `Patch::settle` works the span out from
        // the deltas and not from the window. A refresh carrying one
        // change keeps the named window, and `history_work_tests`
        // measures both.
        if moving > 1 {
            return (0, usize::MAX);
        }
        if lo == usize::MAX && hi == 0 {
            return (0, 0);
        }
        (lo, hi)
    }

    /// `(depth, stamp, key)`'s place in the order: `Ok(rank)` when it is
    /// there, `Err(rank)` where it would go.
    fn place(&self, depth: i64, entered: u64, key: &K) -> Result<usize, usize> {
        self.order
            .binary_search_by(|place| place.cmp_to(depth, entered, key))
    }

    /// Where `(depth, stamp, key)` belongs, whether or not it is there.
    fn slot(&self, depth: i64, entered: u64, key: &K) -> usize {
        match self.place(depth, entered, key) {
            Ok(at) | Err(at) => at,
        }
    }

    /// A tick: every entry but the newcomer sinks by its layer's speed,
    /// and the newcomer enters on top.
    fn enter(&mut self, key: &K, value: &V) {
        let layer = (self.layer)(value).min(LAYERS - 1);
        self.sink_all_but(key);
        let entered = self.clock;
        self.clock += 1;
        self.rows.insert(
            key.clone(),
            Entry {
                depth: 0,
                entered,
                layer,
                value: value.clone(),
            },
        );
        let at = self.slot(0, entered, key);
        self.order.insert(
            at,
            Place {
                depth: 0,
                entered,
                layer,
                key: key.clone(),
            },
        );
    }

    /// Every entry but `but` sinks by its layer's speed.
    ///
    /// The order after it is a merge of [`LAYERS`] runs rather than a
    /// re-sort: every entry of one layer sinks by the same amount, so a
    /// layer's entries keep their places among each other and only the
    /// layers cross. That is `O(n)` where a re-sort would be `O(n log n)`,
    /// and a tick's `O(n)` is the floor (see the type's docs).
    fn sink_all_but(&mut self, but: &K) {
        self.work.touch(self.rows.len() as u64);
        for (key, entry) in self.rows.iter_mut() {
            if key != but {
                entry.depth += sink_speed(entry.layer);
            }
        }
        let mut runs: Vec<Vec<Place<K>>> = (0..LAYERS).map(|_| Vec::new()).collect();
        for mut place in self.order.drain(..) {
            if &place.key != but {
                place.depth += sink_speed(place.layer);
            }
            runs[place.layer].push(place);
        }
        // Each run is reversed so that its head is its last element: a
        // merge then pops rather than cloning, and a tick clones nothing.
        for run in runs.iter_mut() {
            run.reverse();
        }
        let total: usize = runs.iter().map(Vec::len).sum();
        let mut merged: Vec<Place<K>> = Vec::with_capacity(total);
        for _ in 0..total {
            let mut pick: Option<usize> = None;
            for layer in 0..LAYERS {
                let Some(head) = runs[layer].last() else {
                    continue;
                };
                let better = match pick {
                    None => true,
                    Some(best) => match runs[best].last() {
                        Some(held) => head.cmp_to(held.depth, held.entered, &held.key).is_lt(),
                        None => true,
                    },
                };
                if better {
                    pick = Some(layer);
                }
            }
            let Some(layer) = pick else { break };
            if let Some(head) = runs[layer].pop() {
                merged.push(head);
            }
        }
        self.order = merged;
    }

    /// An entry leaves. Nothing ticks: a tick is a publication, and this is
    /// the opposite of one.
    fn leave(&mut self, key: &K) {
        let Some(entry) = self.rows.remove(key) else {
            return;
        };
        if let Ok(at) = self.place(entry.depth, entry.entered, key) {
            self.order.remove(at);
        }
    }

    /// A new version: it climbs one place, none when it was maintenance.
    fn version(&mut self, key: &K, value: &V) {
        let layer = (self.layer)(value).min(LAYERS - 1);
        let climbs = !(self.maintenance)(value);
        let Some(entry) = self.rows.get_mut(key) else {
            return;
        };
        entry.value = value.clone();
        entry.layer = layer;
        let (depth, entered) = (entry.depth, entry.entered);
        let Ok(rank) = self.place(depth, entered, key) else {
            return;
        };
        self.order[rank].layer = layer;
        if !climbs || rank == 0 {
            return;
        }
        let above = self.order[rank - 1].clone();
        let (theirs, own) = (above.depth, depth);
        // The studio swaps the two depths, and at equal depths — where the
        // swap changes no number — re-stamps the climber as the latest
        // entrant instead, so that the tie-break carries it.
        let stamp = if theirs == own {
            let stamp = self.clock;
            self.clock += 1;
            stamp
        } else {
            entered
        };
        if let Some(entry) = self.rows.get_mut(key) {
            entry.depth = theirs;
            entry.entered = stamp;
        }
        if let Some(entry) = self.rows.get_mut(&above.key) {
            entry.depth = own;
        }
        // Both places come out and go back in by their new keys, which is
        // the only reading that stays right when three or more entries
        // share a depth.
        self.order.remove(rank);
        if let Ok(at) = self.place(above.depth, above.entered, &above.key) {
            self.order.remove(at);
        }
        let climber = Place {
            depth: theirs,
            entered: stamp,
            layer,
            key: key.clone(),
        };
        let sunk = Place {
            depth: own,
            ..above
        };
        for place in [climber, sunk] {
            let at = self.slot(place.depth, place.entered, &place.key);
            self.order.insert(at, place);
        }
        self.work.touch(2);
    }
}
