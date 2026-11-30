//! blyg-ivm: incremental view maintenance for Burrow's live queries.
//!
//! Burrow's `Backend` is pull-shaped today: the UI asks for a whole
//! collection (`reading`, `items`, `unread_count`) and sorts and filters it
//! again whenever a coarse `ItemsChanged` or `ReadingChanged` arrives, so
//! one edited row costs a walk of everything on screen. The operators here
//! are the other shape. Each takes a [`Batch`](delta::Batch) of keyed
//! [`Delta`](delta::Delta)s — what a row was, and what it became — and
//! answers with the changes its input caused, so a changed row costs the
//! change.
//!
//! It is still a **leaf** in the dependency graph — it depends on nothing
//! (`crates/blyg-core/tests/it/crate_graph.rs` is what says so) — and what
//! proves it on its own is its oracle, not the absence of anything using
//! it. `blyg-app` does: the Posts list is kept as an ordered index and a
//! precise change is patched into it rather than read again
//! (`crates/blyg-app/src/vm.rs`, decided in
//! `crates/blyg-app/src/app/posts_index.rs`).
//!
//! # The law
//!
//! Everything here is accountable to one equation, and every test in the
//! crate checks a corollary of it. For a pipeline `f`, the state `s` an
//! operator has already been shown, and a batch of changes `d`, the batch
//! the operators emit is the difference of two from-scratch recomputations:
//!
//! ```text
//! step(d)  ==  diff( f(s), f(s + d) )
//! ```
//!
//! and what a consumer holds, having applied every batch so far, is the
//! latest recomputation:
//!
//! ```text
//! apply( f(s), step(d) )  ==  f(s + d)
//! ```
//!
//! Both sides are compared as [canonical](delta::Batch::canonical) batches,
//! which is what makes `==` mean "means the same thing" rather than "was
//! built the same way".
//!
//! A canonical batch holds **at most one delta per key**, which is the
//! whole reason the second line can be read as written: with one delta per
//! key, `apply` is order-blind. A batch that could hold a key's departure
//! and its arrival separately would have an order that matters, and a
//! consumer that applied them the wrong way round would drop a row that
//! should have stayed — on an update, every time, and invisibly to any law
//! stated about sums, because addition does not care about order.
//!
//! # Why an operator is never the authority
//!
//! An operator may hold state, but it must never be consulted about what
//! the right answer is. The right answer is always a from-scratch recompute
//! over the whole collection; the operator's job is only to reach it
//! without doing one. So the crate's oracle keeps the *collection* — a
//! history of whole worlds, which no operator ever sees — recomputes `f`
//! over two of them, and asserts the difference against what the operator
//! emitted when it was shown nothing but the difference between those two
//! worlds. Its model is in its own file and names nothing from [`ops`],
//! and a scan of that file's source is what says so.
//!
//! The equation above is the first of seven laws the oracle states,
//! lettered (a) to (g); each of the others is something the first cannot
//! see. Their statements, and the deliberately-wrong operators that show
//! each one can fail, are in the oracle's module docs
//! (`crates/blyg-ivm/src/tests/oracle`, test-only), which is the one place
//! they are written out.
//!
//! # Two shapes of operator, and two laws
//!
//! Everything in [`ops`] is a **world function**: its answer is a function
//! of the latest collection, so `f(s + d)` above means exactly that.
//! [`history`] holds the operators whose answer is not — Burrow's
//! `keep_order`, which leaves an already-held row where it was so the list
//! does not move under the cursor, and the pace-layered reader order,
//! whose entry clock is when this reader first saw an item. For those the
//! law is the same equation over a from-scratch **replay of the whole
//! history** rather than a recompute of the latest world:
//!
//! ```text
//! step(d)  ==  replay(h + d) − replay(h)
//! ```
//!
//! The oracle's models are handed every world so far rather than the
//! latest one so that the second law needs a second model and not a second
//! harness, and [`history`]'s module docs name the two claims a history
//! operator provably *cannot* make.
//!
//! Being right and being cheap are two claims, and the law settles only the
//! first. An operator that rescans everything it holds on every step passes
//! the law; so does one whose held state grows by an entry per edit ever
//! made. [`Work`](work::Work) and `state_rows` are the second claim: what a
//! step touched, and how much is held. `Work` is what an operator says
//! about itself, so the measurement that matters comes from counting inside
//! the element type instead — see [`work`].
//!
//! # Illegal input is loud
//!
//! A delta says what a row was, so an operator can tell a batch that does
//! not fit the state it holds: an arrival of a row already there, a
//! departure of one that is not, an `old` that is not what is held. Those
//! are [`Illegal`], not rows — absorbing them quietly would leave the
//! operator's state and the collection's disagreeing with nothing to say
//! so. A failed step leaves the operator exactly as it was.
//!
//! # What the user just did, before the collection agrees
//!
//! [`overlay`] is the one thing here built *out of* the operators rather
//! than beside them: a pending write laid over the confirmed collection
//! as a [`Union`](ops::Union) of two sides with an
//! [`ArgMax`](ops::ArgMax) picking the pending one, so that a
//! confirmation publishes nothing and a failure is the runner-up the
//! argmax already holds. Its own law is the leak law (d) in another
//! shape: every pending change ends confirmed, superseded or rolled back,
//! and a run that answers every write leaves nothing held.
//!
//! Several changes can be one **transaction**, confirmed or undone as a
//! unit. That part is ledger rather than operator — it decides which
//! rows retire together, and computes no row, no undo and no difference
//! of its own — so the rows' arithmetic stays the pipeline's and the
//! laws above still cover it. The leak law applies a level up as well:
//! every transaction ends, and `overlay`'s docs argue what a partial
//! authoritative answer means.

#![forbid(unsafe_code)]

pub mod delta;
pub mod history;
pub mod ops;
pub mod overlay;
pub mod work;

#[cfg(test)]
mod delta_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod ops_tests;
#[cfg(test)]
#[path = "tests/oracle/mod.rs"]
mod oracle;
#[cfg(test)]
mod overlay_tests;

/// Input an operator cannot read as a change to the state it holds.
///
/// Every stateful operator's `step` returns this rather than absorbing the
/// input, and leaves its state untouched when it does: a batch is checked
/// whole before any of it lands, so a step either happens or does not.
///
/// The key named is the key of the delta that could not be read, in the
/// terms the *input* uses — an operator that re-keys its output
/// ([`ops::CountBy`], [`ops::FlatMapKeys`]) still names the key it was
/// given, because that is the one the caller can go and look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Illegal<K> {
    /// An arrival of a key the operator already holds.
    AlreadyHeld(K),
    /// A departure or update of a key the operator does not hold.
    NotHeld(K),
    /// The old value given does not match the one held.
    StaleOld(K),
    /// A group's count would go below zero.
    ///
    /// It names no key, because a count is all [`ops::CountBy`] holds: it
    /// cannot tell which of a group's rows it was never told about. The
    /// count going under is the symptom it *can* see.
    CountBelowZero,
    /// A delta with no old and no new.
    EmptyDelta(K),
}

impl<K: std::fmt::Debug> std::fmt::Display for Illegal<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyHeld(key) => write!(f, "arrival of a row already held: {key:?}"),
            Self::NotHeld(key) => write!(f, "change to a row that is not held: {key:?}"),
            Self::StaleOld(key) => write!(f, "old value is not the one held: {key:?}"),
            Self::CountBelowZero => write!(f, "a group's count would go below zero"),
            Self::EmptyDelta(key) => write!(f, "a delta with no old and no new: {key:?}"),
        }
    }
}

impl<K: std::fmt::Debug> std::error::Error for Illegal<K> {}
