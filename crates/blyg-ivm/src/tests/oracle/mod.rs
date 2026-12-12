//! The oracle: the property tests that decide whether the operators can be
//! trusted.
//!
//! A history is an initial world plus a sequence of small random edits.
//! The worlds are the fold of those edits; **the batch delivered at step
//! `i` is `diff(world i, world i + 1)`, never the edits themselves**. The
//! engine is shown only differences, the model is shown only whole worlds,
//! and neither can borrow the other's reasoning. The model lives in its own
//! file ([`model`]) and names nothing from [`crate::ops`];
//! [`independence_tests`] reads its source and fails if it ever does.
//!
//! Every history starts with an empty world and ends by departing the whole
//! collection, which is what makes law (d)'s closing assertion possible.
//!
//! # The laws
//!
//! Each assertion below names its letter, and nothing is asserted that is
//! not one of these.
//!
//! - **(a) delta.** `step(d).canonical()` is the difference of two
//!   from-scratch recomputations:
//!   `diff(recompute(w_i), recompute(w_i+1)).canonical()`. Canonical form
//!   on both sides is what makes `==` mean "means the same thing" rather
//!   than "was built the same way". [`ops::Ordered`](crate::ops::Ordered)
//!   publishes ranks rather than deltas, so for it (a) reads as the exact
//!   claim it does make about the collection:
//!   [`len_before`](crate::ops::OrderChange::len_before) and
//!   [`len_after`](crate::ops::OrderChange::len_after) against the model's
//!   two lengths.
//!
//! - **(b) materialised.** Applying every batch so far to an empty map
//!   gives exactly `recompute(w_i+1)`. This is the law that catches an
//!   operator whose stream is self-consistent and wrong — every step's
//!   difference agreeing with its own previous answer while the total
//!   drifts from the collection — which (a) alone cannot see. For the
//!   ordered index the consumer *is* the operator's own published order, so
//!   (b) is `rows()` and the length it reports against the model's order.
//!
//! - **(c) partitioned.** One batch delivered in several sub-batches ends
//!   at the same accumulated output **and the same operator state** as the
//!   same batch delivered atomically, and the fork runs to the end of the
//!   history rather than to the checkpoint, so divergence in state nobody
//!   publishes is still seen. The split is anywhere: with at most one delta
//!   per key there is no prefix of a canonical batch that is illegal, which
//!   is the whole point of the keyed-delta design, so there is no
//!   split-legality rule here and must not be one.
//!
//! - **(d) state size.** `state_rows()` equals a figure the model computed
//!   without asking the operator anything, at every checkpoint, and every
//!   history ends with the whole world departed and every operator holding
//!   **zero** rows. An operator can be output-correct for ever while its
//!   state grows by an entry per edit ever made; (a), (b) and (c) are all
//!   blind to that, and `oracle::fault_tests`'s `LeakState` is the proof
//!   that they are.
//!
//! - **(e) minimal output.** A step's output has **no duplicate keys** and
//!   **no no-op delta** (none whose `old == new`). Not sortedness:
//!   [`canonical`](crate::delta::Batch::canonical) sorts, and the oracle
//!   sorts before comparing. Duplicate keys would make a consumer's
//!   map-application order-dependent, which is exactly what the keyed-delta
//!   shape exists to rule out, and a no-op delta is a repaint of a row that
//!   did not change.
//!
//!   (e) is stated of an operator **given canonical input**, and the
//!   harness asserts its input is canonical before every step so the
//!   precondition cannot quietly lapse. It has to be: `Filter` and
//!   `MapValue` are documented as "as canonical as the input", and handed a
//!   no-op update they rightly hand one on. Fed canonical input — which
//!   every batch built by [`model::diff`] is — they must emit none, and
//!   `MapValue` did when its rewrite was not injective. That is fixed here
//!   (`W: PartialEq`, and an update whose mapped sides are equal dropped),
//!   test first.
//!
//! - **(f) `dirty()` is sound.** Every rank whose occupant changed between
//!   before and after is inside the range
//!   [`OrderChange::dirty`](crate::ops::OrderChange::dirty) reports, and
//!   when it reports `None` no rank changed at all. **Soundness, not
//!   minimality**: `ops.rs` documents the range as the smallest one the
//!   operator *computes*, not always the smallest that exists. It reports
//!   the span from the lowest `(sort key, key)` the batch disturbed to the
//!   highest, because proving which of the ranks between those two moved
//!   costs more than redrawing them — so two in-place value changes with
//!   untouched ranks between them report the lot, and a batch that removes
//!   one row and adds another further down reports everything from the
//!   first. A minimality law would fail here against correct code;
//!   `law_a_conservative_dirty_range_is_sound_and_not_minimal` pins the
//!   first of those cases down rather than leaving it implied. Soundness is what the UI depends on: it redraws only `dirty()`,
//!   so a rank left out is a stale row on screen.
//!
//! - **(g) reparameterise.** `reparameterise(p2)` emits exactly
//!   `diff(recompute(world, p1), recompute(world, p2))`, over an
//!   **unchanged world**. It is (a) with the world standing still and the
//!   query moving, which is the one transition a delta cannot express at
//!   all: `Smart::Today` changes its answer at midnight with no input
//!   delta anywhere. Only the parameterised operators can fail it, and
//!   [`param`] is where it is stated, along with the interleaving claim
//!   that goes with it — a `reparameterise` and a `step` compose in either
//!   order.
//! # The replay law — the same six, (a) to (f), over a different model
//!
//! Six and not all seven, and not because anything is skipped: the
//! operators in [`crate::history`] have no `reparameterise`, so (g) is
//! not a claim that can be made about them at all.
//!
//! Laws (a) and (b) above are stated against `recompute(w_i)`, a function
//! of the latest world. The operators in [`crate::history`] are not
//! functions of the latest world, so for them the model is a from-scratch
//! **replay of every world so far** ([`replay`]) rather than a recompute
//! of the last one, and the equation reads
//! `step(d) == replay(h + d) − replay(h)`. Nothing else changes:
//! [`laws_of_stage`] and [`laws_of_order`] take a model as a parameter and
//! [`model::Model`]/[`model::OrderModel`] are handed `&[World]`, so the
//! second law is a second model and not a second harness.
//!
//! Two of the claims here are claims *about* world functions, and
//! `history_law_tests` holds the counterexample for each rather than
//! leaving the deviation to a comment:
//!
//! - **(c)** is false of `keep_order`: splitting a refresh makes the first
//!   piece's newcomers *held* for the second, and held rows do not
//!   re-sort, so a split batch is a different history. The law that
//!   replaces it — the operator agrees with the replay of the *split*
//!   history — is `a_split_refresh_is_a_different_history`. (c) does hold
//!   of the pace-layered order.
//! - **Refusal's [`Refusal::Nothing`]** is false of both: `keep_order` is
//!   not idempotent under a duplicated row identity, and in the pace order
//!   an update is a publication whether or not its bytes changed. The
//!   `Refusal::Raises` half — illegal input refused, nothing landing —
//!   holds of both and is asserted as everywhere else.
//!
//! # Refusal — a precondition of all seven, not an eighth law
//!
//! Input that is not a legal change to the state an operator holds is
//! refused ([`Illegal`]) and **nothing lands**: the harness replays a fresh
//! operator to the step in question, offers it the bad input, and asserts
//! both the variant raised and that the operator's state and `state_rows()`
//! are exactly what they were. A half-applied batch would leave the
//! operator and the collection disagreeing with nothing to say so. Every
//! `Illegal` variant is reachable from the generator, and
//! `census_tests::every_refusal_is_reachable` is the count that proves
//! it.
//!
//! Where an operator *cannot* see a problem it is not offered one:
//! [`CountBy`](crate::ops::CountBy) holds counts and nothing else, so it
//! has no way to tell a double arrival from two different rows, and its
//! docs say so. Offering it that batch would corrupt it and the probe would
//! then be comparing a corrupted operator against itself.
//!
//! # Where each law's promise is written, and what it does not check
//!
//! A law is only as good as the promise it holds the engine to, so each
//! one names where that promise is written. The authority is always a doc
//! comment in the crate, never an operator's behaviour: an operator is
//! never consulted about the right answer, and production output is
//! evidence, not authority. (This repo is public and names no people, so
//! a decision's authority is the doc comment that records it.)
//!
//! | law | authority | does not check |
//! |---|---|---|
//! | (a) | the crate docs' "The law" (`step(d) == diff(f(s), f(s + d))`) | a stream that agrees with itself and drifts — (b); what is held — (d) |
//! | (b) | the crate docs' "The law" (`apply(f(s), step(d)) == f(s + d)`) | each step's own difference — (a) |
//! | (c) | the crate docs' "The law" and `Batch::canonical`: one delta per key, so no prefix of a canonical batch is illegal | `KeepOrder`, for which a split is a different history (`crate::history`'s docs) |
//! | (d) | each operator's `state_rows` doc, and the crate docs' "being right and being cheap are two claims" | work done: a rescan holds no extra row; `work_tests` count that |
//! | (e) | `Batch::canonical` (no duplicate key, no `old == new`) | sortedness; and input that is not canonical, since `Filter` is "as canonical as the input" |
//! | (f) | `OrderChange::dirty` ("every rank outside it is guaranteed to hold the same key and the same value") | minimality: the range is the one the operator computes |
//! | (g) | `ops`'s "The query changing, rather than the data" and each `reparameterise` | `CountBy`, which has none on purpose |
//! | refusal | `Illegal`'s doc ("a batch is checked whole before any of it lands") | a problem the operator cannot see (`CountBy` and a double arrival); "means nothing" for the history operators |
//! | replay | `crate::history`'s "The law" (`step(d) == replay(h + d) − replay(h)`) | what the studio's pace order reads that this leaf cannot (the list in `PaceLayered`'s docs) |
//!
//! # Seeds, and the histories no seed is trusted to find
//!
//! Every property runs as a [`campaign`]: seeds 1, 2 and 3 and one random
//! seed, a quarter of the budget each. A failure prints its seed and the
//! line that runs it again,
//! `PROPTEST_RNG_SEED=<seed> cargo test -p blyg-ivm --locked <test path> -- --exact`,
//! and with that variable set a campaign runs that seed alone.
//!
//! A seed is still a sample, so the laws also run over every [`fixed`]
//! history on every run: the cases a sample is not trusted to reach
//! (twenty rows with the top removed each time, the conservative dirty
//! range, the counterexamples below), and a history built to enter each
//! state the census counts and each refusal ([`reach`]). The census's
//! floors are **measured** reach — the generator is pointed the right way
//! — and `reach_tests` is **declared** reach: every state is entered on
//! every run, and the census's own reading says so.
//!
//! # What an oracle file holds
//!
//! Laws, and the tests that keep the laws honest — nothing that is one
//! history's answer written out by hand:
//!
//! - the laws over generated histories (the campaigns) and over the fixed
//!   ones, in `law_tests`, `history_law_tests` and `param_tests`;
//! - calibration: `fault_tests`, with the bent operators;
//! - coverage: `census_tests` (measured) and `reach_tests` (declared);
//! - self-tests of the harness: `independence_tests`, `campaign_tests`,
//!   and the law scan in `fault_tests`;
//! - counterexamples, each pinned to a fixed history, where a law is
//!   false of an operator or deliberately not minimal:
//!   `a_split_refresh_is_not_the_same_as_an_atomic_one`,
//!   `a_no_op_refresh_still_converges_a_duplicated_identity`,
//!   `a_no_op_update_is_a_new_version_and_climbs`,
//!   `law_a_conservative_dirty_range_is_sound_and_not_minimal` and
//!   `history_a_dirty_span_is_the_span_of_the_deltas`.
//!
//! Examples — one hand-written history and its answer — are in the
//! operators' own test files (`ops_tests.rs`, `history_tests.rs`).
//!
//! **Exempt: `work_tests` and `history_work_tests`.** They are cost
//! tests, not examples: what they bound is the work a step does, counted
//! from inside the element type, and **no law can state that** — the laws
//! are blind to cost by design, because an operator that rescans
//! everything passes every one of them. A cost bound is the second of the
//! two claims the crate docs say an operator makes, and these files are
//! where it is made, beside the first. (`work_tests`' path is also what
//! `skills/work-counting` points at for the per-bit bound.)
//!
//! # Where these files live
//!
//! Under `src/tests/`, reached by a `#[path]` in `lib.rs` so that the
//! module is still `crate::oracle`. The oracle is test-only from top to
//! bottom — every file here is behind `#[cfg(test)]` — and
//! `scripts/test-first.sh` classifies a `.rs` file under `crates/*/src/`
//! as product code unless it is under a `tests/` directory or named
//! `*_tests.rs`. The harness, the model, the generator and the bent
//! operators are not product code, so they are where the check reads them
//! as what they are, and a commit that adds a red law is a commit of tests
//! alone.
//!
//! # Running it
//!
//! `cargo test -p blyg-ivm law` runs the default case count, in well under
//! a minute. `cargo test -p blyg-ivm law_long -- --ignored` runs many more,
//! longer histories, as `blyg-core`'s `model_long_histories` does. A
//! failure's own replay line runs just its seed.

use std::collections::BTreeMap;
use std::fmt;
use std::fmt::Debug;

use crate::Illegal;
use crate::delta::{Batch, Delta};
use crate::ops::OrderChange;

pub mod bent;
pub mod campaign;
pub mod census;
pub mod domain;
pub mod fixed;
pub mod model;
pub mod pipes;
pub mod reach;

mod campaign_tests;
mod census_tests;
mod fault_tests;
mod independence_tests;
mod law_tests;
mod reach_tests;
mod work_tests;

// --- the relational wave: joins, a union, a winner per group, and law (g)
pub mod param;
mod param_tests;
// --- end of the relational wave
// --- the history operators (`crate::history`) --------------------------
pub mod history_bent;
pub mod history_pipes;
pub mod replay;

mod history_law_tests;
mod history_work_tests;
// ----------------------------------------------------------------------

use model::{Key, Model, OrderModel, Row, World};

/// One of the seven laws — (a) to (g) — or the refusal precondition they
/// all stand on.
///
/// A fault test asserts *which* letter fired, because a law that catches
/// everything has told you nothing about what it is for.
///
/// Not every letter is checked by every harness, which is why the counts
/// elsewhere in this file are smaller and still right: (g) needs a
/// schedule of parameter changes as well as a history, so [`param`]
/// states it and [`laws_of_stage`] and [`laws_of_order`] check (a) to (f).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Law {
    /// (a) delta: the emitted batch is the difference of two recomputes.
    A,
    /// (b) materialised: every batch so far, applied, is the recompute.
    B,
    /// (c) partitioned: a split batch ends where the atomic one did.
    C,
    /// (d) state size: `state_rows()` is the model's figure, and zero at
    /// the end of every history.
    D,
    /// (e) minimal output: no duplicate keys, no no-op delta.
    E,
    /// (f) `dirty()` is sound: every changed rank is inside it.
    F,
    /// (g) reparameterise: a parameter change emits the difference of two
    /// recomputes of **one** world under the two parameters. It is
    /// checked by [`param::laws_of_param`] and its ordered twin, and no
    /// operator without a parameter can fail it.
    G,
    /// Illegal input is refused and nothing lands. Not one of the seven,
    /// and not an eighth: a precondition of all of them, which is why
    /// [`Laws::only`] cannot switch it off.
    Refusal,
}

impl Law {
    /// Its place in a [`Laws`] set.
    fn bit(self) -> u8 {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::C => 2,
            Self::D => 3,
            Self::E => 4,
            Self::F => 5,
            Self::G => 6,
            Self::Refusal => 7,
        }
    }

    /// Every law, for a test that wants to ask each one on its own.
    pub fn all() -> [Self; 8] {
        [
            Self::A,
            Self::B,
            Self::C,
            Self::D,
            Self::E,
            Self::F,
            Self::G,
            Self::Refusal,
        ]
    }
}

impl fmt::Display for Law {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refusal => f.write_str("refusal"),
            law => write!(f, "({})", format!("{law:?}").to_lowercase()),
        }
    }
}

/// Which laws a run checks.
///
/// [`ALL`](Self::ALL) is what the property tests use. `only` is what the
/// fault tests use: running a deliberately-wrong operator against one law
/// at a time is the only way to say that `LeakState` is caught by (d) *and
/// nothing else*, which is the claim that justifies (d) existing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Laws(u8);

impl Laws {
    /// Every law.
    pub const ALL: Self = Self(0xff);

    /// Just one law, plus refusal, which cannot be switched off: a step
    /// that refuses a legal batch returns no output for any other law to
    /// read.
    pub fn only(law: Law) -> Self {
        Self((1 << law.bit()) | (1 << Law::Refusal.bit()))
    }

    /// Everything but one law.
    pub fn without(self, law: Law) -> Self {
        Self(self.0 & !(1 << law.bit()))
    }

    /// Whether this set checks `law`.
    pub fn has(self, law: Law) -> bool {
        self.0 & (1 << law.bit()) != 0
    }
}

/// A law that did not hold, and enough of the step to shrink from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    /// Which letter fired.
    pub law: Law,
    /// What went wrong, in the terms the law is stated in.
    pub why: String,
}

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.law, self.why)
    }
}

impl Broken {
    fn new(law: Law, why: String) -> Self {
        Self { law, why }
    }
}

/// Fails `law` with `why` when the set is checking it.
fn require(
    laws: Laws,
    law: Law,
    held: bool,
    why: impl FnOnce() -> String,
) -> Result<(), Box<Broken>> {
    if laws.has(law) && !held {
        return Err(Box::new(Broken::new(law, why())));
    }
    Ok(())
}

/// What one operator must do with an input that is not a legal change to
/// what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It must raise this, and its state must be untouched.
    Raises(Illegal<Key>),
    /// The input is legal for it and means nothing: its canonical output is
    /// empty and its state does not move.
    Nothing,
    /// It cannot see the problem, so it is not offered this input. See the
    /// module docs.
    Blind,
}

/// An input the generator builds by hand, because a difference of two
/// worlds can never be one: an illegal batch, or a legal batch that means
/// nothing.
#[derive(Clone, Debug)]
pub struct Bad {
    /// What this input is, for a failure message.
    pub what: &'static str,
    /// The input itself, verbatim.
    pub batch: Batch<Key, Row>,
    /// What an ordered index must do with it.
    pub by_order: Refusal,
    /// What a count must do with it.
    pub by_count: Refusal,
}

/// A history: the worlds, the differences between them, and the awkward
/// inputs to offer along the way.
#[derive(Clone, Debug)]
pub struct History {
    /// `worlds[0]` is empty and so is the last: every history begins with
    /// nothing held and ends with the whole collection departed, which is
    /// what law (d)'s closing assertion needs.
    pub worlds: Vec<World>,
    /// `batches[i] == model::diff(&worlds[i], &worlds[i + 1])`.
    pub batches: Vec<Batch<Key, Row>>,
    /// Per step, how many deltas the split fork is handed at a time.
    /// `0` means the whole batch at once, so some steps are atomic on both
    /// forks and some are not.
    pub chunks: Vec<usize>,
    /// Per step, an input to offer a fresh operator replayed to that point.
    pub bad: Vec<Option<Bad>>,
}

impl History {
    /// Every key any world of the history ever held. A directed history
    /// uses more keys than the generator's domain, so a per-key comparison
    /// asks the history rather than assuming [`model::KEYS`].
    pub fn keys(&self) -> Vec<Key> {
        let mut keys: std::collections::BTreeSet<Key> = std::collections::BTreeSet::new();
        for world in &self.worlds {
            keys.extend(world.keys());
        }
        keys.into_iter().collect()
    }
}

/// One keyed operator under the laws.
///
/// `step` is the operator's own; everything else is what the laws need to
/// read from it. The stateless operators cannot fail, so they answer `Ok`.
pub trait Stage {
    /// The key the operator publishes under.
    type K: Ord + Clone + Debug;
    /// The value it publishes.
    type V: Clone + PartialEq + Debug;

    /// The operator's step.
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<Self::K, Self::V>, Illegal<Key>>;

    /// What the operator says it holds.
    fn state_rows(&self) -> usize;

    /// The rows it holds, for (c)'s state comparison. A stateless operator
    /// holds none, and (d) is what says so.
    fn state(&self) -> Vec<(Self::K, Self::V)>;

    /// What this operator must do with a hand-built input.
    fn refusal(bad: &Bad) -> Refusal;
}

/// One ordered index under the laws. Implemented by the real
/// [`ops::Ordered`](crate::ops::Ordered) (through [`pipes`]) and by the
/// deliberately-wrong [`bent::BentOrdered`], so the same laws read both.
pub trait OrderedLike {
    /// The index's step.
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<OrderChange, Illegal<Key>>;

    /// The count a virtualised list would use.
    fn reported_len(&self) -> usize;

    /// Every row it would draw, in rank order. Shorter than
    /// [`reported_len`](Self::reported_len) when a rank has no row behind
    /// it, which is how a ghost shows up.
    fn rows(&self) -> Vec<(Key, Row)>;

    /// The rank of a key, or `None` when it is not held.
    fn rank(&self, key: &Key) -> Option<usize>;

    /// What it says it holds.
    fn state_rows(&self) -> usize;

    /// What this index must do with a hand-built input.
    fn refusal(bad: &Bad) -> Refusal;
}

/// A batch in pieces of `chunk` deltas, in order. `0`, or a chunk no
/// smaller than the batch, is the whole batch at once.
///
/// An empty batch splits into one empty piece, so a step over nothing is
/// still taken: a batch that says nothing must change nothing, which is a
/// case worth delivering rather than skipping.
fn split<K: Clone, V: Clone>(batch: &Batch<K, V>, chunk: usize) -> Vec<Batch<K, V>> {
    if chunk == 0 || batch.len() <= chunk {
        return vec![batch.clone()];
    }
    batch
        .iter()
        .cloned()
        .collect::<Vec<_>>()
        .chunks(chunk)
        .map(|piece| Batch::from_deltas(piece.to_vec()))
        .collect()
}

/// (e)'s precondition, and the harness checking itself: a batch built by
/// [`model::diff`] holds at most one delta per key and none that changes
/// nothing. If this ever fires the generator is broken, not the engine, so
/// it panics rather than returning a law.
fn assert_canonical_input(batch: &Batch<Key, Row>) {
    let mut seen: BTreeMap<Key, ()> = BTreeMap::new();
    for delta in batch.iter() {
        assert!(
            seen.insert(delta.key, ()).is_none(),
            "the generator fed a batch with two deltas on key {}: {batch:?}",
            delta.key
        );
        assert_ne!(
            delta.old, delta.new,
            "the generator fed a no-op delta on key {}: {batch:?}",
            delta.key
        );
    }
}

/// (e), over one emitted batch.
fn minimal<K: Ord + Clone + Debug, V: PartialEq + Debug>(
    laws: Laws,
    step: usize,
    out: &Batch<K, V>,
) -> Result<(), Box<Broken>> {
    let mut seen: BTreeMap<K, ()> = BTreeMap::new();
    for delta in out.iter() {
        require(
            laws,
            Law::E,
            seen.insert(delta.key.clone(), ()).is_none(),
            || {
                format!(
                    "step {step} emitted two deltas on key {:?}: a consumer's map-application \
                 would depend on the order it applied them in",
                    delta.key
                )
            },
        )?;
        require(laws, Law::E, delta.old != delta.new, || {
            format!(
                "step {step} emitted a delta that changes nothing on key {:?} ({:?}): \
                 a consumer repaints a row that did not change",
                delta.key, delta.old
            )
        })?;
    }
    Ok(())
}

/// The refusal precondition, for a keyed operator: a fresh operator
/// replayed to `step`, offered `bad`, must raise what it is meant to raise
/// and be exactly as it was.
fn refusal_of_stage<S: Stage>(
    h: &History,
    step: usize,
    laws: Laws,
    bad: &Bad,
    make: &impl Fn() -> S,
) -> Result<(), Box<Broken>> {
    let expected = S::refusal(bad);
    if expected == Refusal::Blind {
        return Ok(());
    }
    let mut probe = make();
    for batch in &h.batches[..step] {
        probe
            .step(batch)
            .map_err(|e| Box::new(Broken::new(Law::Refusal, format!("replay to {step}: {e}"))))?;
    }
    let was = (probe.state(), probe.state_rows());
    let got = probe.step(&bad.batch);
    let now = (probe.state(), probe.state_rows());

    match (&expected, &got) {
        (Refusal::Raises(want), Ok(out)) => {
            return Err(Box::new(Broken::new(
                Law::Refusal,
                format!(
                    "step {step}: {} was absorbed (emitting {out:?}) instead of raising {want:?}",
                    bad.what
                ),
            )));
        }
        (Refusal::Raises(want), Err(got)) => {
            require(laws, Law::Refusal, want == got, || {
                format!("step {step}: {} raised {got:?}, not {want:?}", bad.what)
            })?;
        }
        (Refusal::Nothing, Err(got)) => {
            return Err(Box::new(Broken::new(
                Law::Refusal,
                format!("step {step}: {} is legal and raised {got:?}", bad.what),
            )));
        }
        (Refusal::Nothing, Ok(out)) => {
            let means = out.clone().canonical();
            require(laws, Law::Refusal, means.is_empty(), || {
                format!(
                    "step {step}: {} means nothing and emitted {means:?}",
                    bad.what
                )
            })?;
        }
        (Refusal::Blind, _) => unreachable!("blind is returned above"),
    }

    require(laws, Law::Refusal, was == now, || {
        format!(
            "step {step}: {} moved the operator's state: {} rows before, {} after",
            bad.what, was.1, now.1
        )
    })?;
    Ok(())
}

/// Laws (a) to (f), over a keyed operator, for the whole of one history.
///
/// Six of the seven: (g) needs a schedule of parameter changes as well as
/// a history, so [`param::laws_of_param`] states it and nothing here
/// asserts [`Law::G`].
///
/// `laws` is which letters to check; the fault tests run one at a time.
pub fn laws_of_stage<S, M>(
    h: &History,
    laws: Laws,
    make: impl Fn() -> S,
    model: &M,
) -> Result<(), Box<Broken>>
where
    S: Stage,
    M: Model<K = S::K, V = S::V>,
{
    let mut op = make();
    let mut forked = make();
    let mut acc: Batch<S::K, S::V> = Batch::new();
    let mut forked_acc: Batch<S::K, S::V> = Batch::new();
    let fork = laws.has(Law::C);

    for (i, batch) in h.batches.iter().enumerate() {
        if let Some(bad) = h.bad[i].as_ref() {
            refusal_of_stage::<S>(h, i, laws, bad, &make)?;
        }
        assert_canonical_input(batch);

        let before = &h.worlds[..=i];
        let after = &h.worlds[..=i + 1];

        let out = op.step(batch).map_err(|e| {
            Box::new(Broken::new(
                Law::Refusal,
                format!("step {i} refused a difference of two worlds: {e}"),
            ))
        })?;

        minimal(laws, i, &out)?;

        let want = model::diff(&model.recompute(before), &model.recompute(after)).canonical();
        let got = out.clone().canonical();
        require(laws, Law::A, got == want, || {
            format!("step {i} emitted {got:?}, and the two recomputes differ by {want:?}")
        })?;

        acc = acc.concat(out);
        let held = acc.to_state();
        let should = model.recompute(after);
        require(laws, Law::B, held == should, || {
            format!(
                "step {i}: every batch so far leaves {held:?}, and a recompute of the \
                 collection is {should:?}"
            )
        })?;

        let rows = model.state_rows(after);
        require(laws, Law::D, op.state_rows() == rows, || {
            format!(
                "step {i}: the operator holds {} rows, the model {rows}",
                op.state_rows()
            )
        })?;

        if fork {
            for piece in split(batch, h.chunks[i]) {
                let out = forked.step(&piece).map_err(|e| {
                    Box::new(Broken::new(
                        Law::C,
                        format!("step {i}: a sub-batch of a canonical batch was refused: {e}"),
                    ))
                })?;
                forked_acc = forked_acc.concat(out);
            }
            let (split_means, whole_means) =
                (forked_acc.clone().canonical(), acc.clone().canonical());
            require(laws, Law::C, split_means == whole_means, || {
                format!(
                    "step {i}: split delivery accumulated {split_means:?}, atomic \
                     delivery {whole_means:?}"
                )
            })?;
            require(laws, Law::C, forked_acc.to_state() == held, || {
                format!(
                    "step {i}: split delivery materialises {:?}, atomic {held:?}",
                    forked_acc.to_state()
                )
            })?;
            require(laws, Law::C, forked.state() == op.state(), || {
                format!(
                    "step {i}: split delivery holds {:?}, atomic {:?} — a divergence in \
                     state nobody publishes",
                    forked.state(),
                    op.state()
                )
            })?;
            require(laws, Law::C, forked.state_rows() == op.state_rows(), || {
                format!(
                    "step {i}: split delivery holds {} rows, atomic {}",
                    forked.state_rows(),
                    op.state_rows()
                )
            })?;
        }
    }

    require(laws, Law::D, op.state_rows() == 0, || {
        format!(
            "the whole collection departed and the operator still holds {} rows",
            op.state_rows()
        )
    })?;
    if fork {
        require(laws, Law::D, forked.state_rows() == 0, || {
            format!(
                "the whole collection departed and the split fork still holds {} rows",
                forked.state_rows()
            )
        })?;
    }
    Ok(())
}

/// The refusal precondition, for an ordered index.
fn refusal_of_order<O: OrderedLike>(
    h: &History,
    step: usize,
    laws: Laws,
    bad: &Bad,
    make: &impl Fn() -> O,
) -> Result<(), Box<Broken>> {
    let expected = O::refusal(bad);
    if expected == Refusal::Blind {
        return Ok(());
    }
    let mut probe = make();
    for batch in &h.batches[..step] {
        probe
            .step(batch)
            .map_err(|e| Box::new(Broken::new(Law::Refusal, format!("replay to {step}: {e}"))))?;
    }
    let was = (probe.rows(), probe.reported_len(), probe.state_rows());
    let got = probe.step(&bad.batch);
    let now = (probe.rows(), probe.reported_len(), probe.state_rows());

    match (&expected, &got) {
        (Refusal::Raises(want), Ok(change)) => {
            return Err(Box::new(Broken::new(
                Law::Refusal,
                format!(
                    "step {step}: {} was absorbed (reporting {change:?}) instead of \
                     raising {want:?}",
                    bad.what
                ),
            )));
        }
        (Refusal::Raises(want), Err(got)) => {
            require(laws, Law::Refusal, want == got, || {
                format!("step {step}: {} raised {got:?}, not {want:?}", bad.what)
            })?;
        }
        (Refusal::Nothing, Err(got)) => {
            return Err(Box::new(Broken::new(
                Law::Refusal,
                format!("step {step}: {} is legal and raised {got:?}", bad.what),
            )));
        }
        // An index publishes ranks, so "means nothing" is read off the
        // state: `dirty()` may be wider than it needs to be ((f) is
        // soundness, not minimality), and nothing may move.
        (Refusal::Nothing, Ok(_)) => {}
        (Refusal::Blind, _) => unreachable!("blind is returned above"),
    }

    require(laws, Law::Refusal, was == now, || {
        format!(
            "step {step}: {} moved the index: {:?} before, {:?} after",
            bad.what, was, now
        )
    })?;
    Ok(())
}

/// (f): every rank whose occupant changed is inside `dirty()`, and a
/// `dirty()` of `None` means no rank changed.
///
/// Ranks past the end of one side count as changed: a rank that existed
/// before and does not now, or the other way round, is a row a list must
/// stop or start drawing.
fn dirty_is_sound(
    laws: Laws,
    step: usize,
    change: &OrderChange,
    before: &[(Key, Row)],
    after: &[(Key, Row)],
) -> Result<(), Box<Broken>> {
    let changed: Vec<usize> = (0..before.len().max(after.len()))
        .filter(|i| before.get(*i) != after.get(*i))
        .collect();
    match change.dirty() {
        None => require(laws, Law::F, changed.is_empty(), || {
            format!(
                "step {step}: dirty() is None and ranks {changed:?} changed \
                 ({before:?} -> {after:?})"
            )
        }),
        Some(range) => {
            let missed: Vec<usize> = changed
                .iter()
                .copied()
                .filter(|i| !range.contains(i))
                .collect();
            require(laws, Law::F, missed.is_empty(), || {
                format!(
                    "step {step}: ranks {missed:?} changed and dirty() is {range:?} — \
                     a list that redraws only dirty() leaves them stale \
                     ({before:?} -> {after:?})"
                )
            })
        }
    }
}

/// The laws, over an ordered index, for the whole of one history.
///
/// (a) and (e) are stated of a batch of deltas and an index publishes
/// none; the index's exact claims are the two lengths it reports ((a)) and
/// the soundness of its dirty range ((f)).
pub fn laws_of_order<O, M>(
    h: &History,
    laws: Laws,
    make: impl Fn() -> O,
    model: &M,
) -> Result<(), Box<Broken>>
where
    O: OrderedLike,
    M: OrderModel,
{
    let mut index = make();
    let mut forked = make();
    let fork = laws.has(Law::C);
    let keys = h.keys();

    for (i, batch) in h.batches.iter().enumerate() {
        if let Some(bad) = h.bad[i].as_ref() {
            refusal_of_order::<O>(h, i, laws, bad, &make)?;
        }
        assert_canonical_input(batch);

        let before = &h.worlds[..=i];
        let after = &h.worlds[..=i + 1];
        let was = index.rows();

        let change = index.step(batch).map_err(|e| {
            Box::new(Broken::new(
                Law::Refusal,
                format!("step {i} refused a difference of two worlds: {e}"),
            ))
        })?;
        let now = index.rows();

        let (len_before, len_after) = (model.ordered(before).len(), model.ordered(after).len());
        require(laws, Law::A, change.len_before() == len_before, || {
            format!(
                "step {i}: it reports {} rows before, the model {len_before}",
                change.len_before()
            )
        })?;
        require(laws, Law::A, change.len_after() == len_after, || {
            format!(
                "step {i}: it reports {} rows after, the model {len_after}",
                change.len_after()
            )
        })?;

        let order = model.ordered(after);
        require(laws, Law::B, now == order, || {
            format!("step {i}: it lists {now:?}, a recompute lists {order:?}")
        })?;
        require(laws, Law::B, index.reported_len() == order.len(), || {
            format!(
                "step {i}: it counts {} rows and lists {} — a rank with no row behind it",
                index.reported_len(),
                now.len()
            )
        })?;

        let rows = model.state_rows(after);
        require(laws, Law::D, index.state_rows() == rows, || {
            format!(
                "step {i}: the index holds {} rows, the model {rows}",
                index.state_rows()
            )
        })?;

        dirty_is_sound(laws, i, &change, &was, &now)?;

        if fork {
            for piece in split(batch, h.chunks[i]) {
                forked.step(&piece).map_err(|e| {
                    Box::new(Broken::new(
                        Law::C,
                        format!("step {i}: a sub-batch of a canonical batch was refused: {e}"),
                    ))
                })?;
            }
            require(laws, Law::C, forked.rows() == now, || {
                format!(
                    "step {i}: split delivery lists {:?}, atomic {now:?}",
                    forked.rows()
                )
            })?;
            require(
                laws,
                Law::C,
                forked.reported_len() == index.reported_len(),
                || {
                    format!(
                        "step {i}: split delivery counts {}, atomic {}",
                        forked.reported_len(),
                        index.reported_len()
                    )
                },
            )?;
            require(
                laws,
                Law::C,
                forked.state_rows() == index.state_rows(),
                || {
                    format!(
                        "step {i}: split delivery holds {} rows, atomic {}",
                        forked.state_rows(),
                        index.state_rows()
                    )
                },
            )?;
            let ranks: Vec<Option<usize>> = keys.iter().map(|k| index.rank(k)).collect();
            let forked_ranks: Vec<Option<usize>> = keys.iter().map(|k| forked.rank(k)).collect();
            require(laws, Law::C, ranks == forked_ranks, || {
                format!("step {i}: split delivery ranks {forked_ranks:?}, atomic {ranks:?}")
            })?;
        }
    }

    require(laws, Law::D, index.state_rows() == 0, || {
        format!(
            "the whole collection departed and the index still holds {} rows",
            index.state_rows()
        )
    })?;
    if fork {
        require(laws, Law::D, forked.state_rows() == 0, || {
            format!(
                "the whole collection departed and the split fork still holds {} rows",
                forked.state_rows()
            )
        })?;
    }
    Ok(())
}

/// A delta spelled out, for a hand-built batch.
pub fn delta(key: Key, old: Option<Row>, new: Option<Row>) -> Delta<Key, Row> {
    Delta { key, old, new }
}
