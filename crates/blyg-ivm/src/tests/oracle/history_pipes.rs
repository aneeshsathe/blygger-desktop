//! The history operators, dressed as the laws read them.
//!
//! Each of [`crate::history`]'s two operators appears twice, because it
//! publishes two readings of one answer and the harness has a trait for
//! each:
//!
//! - as an [`OrderedLike`] — the ranks, the two lengths and the dirty
//!   span — which is laws (a), (b), (d) and (f);
//! - as a [`Stage`] **keyed by rank**, which is the same step as deltas a
//!   virtualised list could apply, and which is the only way laws (a),
//!   (b) and (e) say anything at all about an operator that publishes an
//!   order. (e) in particular: "no duplicate keys and no delta that
//!   changes nothing" reads, of a rank-keyed batch, as *no rank is
//!   reported twice and no rank is reported unchanged* — exactly the claim
//!   a list repainting rows depends on, and one nothing else here makes.
//!
//! # Where these differ from `pipes`
//!
//! Two of the harness's claims are claims about world functions, and
//! [`crate::history`]'s module docs say why neither holds of a history
//! operator. Both are handled here rather than by weakening a law:
//!
//! - **Law (c)**, split delivery, is left out of the runs of
//!   [`Keep`]/[`KeepRanks`] by `history_law_tests`, which holds the
//!   counterexample and the law that replaces it. (c) is run for
//!   [`Pace`]/[`PaceRanks`], which do satisfy it.
//! - **The refusal precondition's `Refusal::Nothing`** — a legal input
//!   that means nothing moves nothing — is [`Refusal::Blind`] for all
//!   four, and the reason is per operator:
//!   - `keep_order` is not idempotent under a duplicated identity, so a
//!     refresh that says nothing still converges one;
//!   - in the pace order a *publication* is the event, and an update is a
//!     publication whether or not its bytes changed, so a no-op update is
//!     a new version and climbs.
//!
//!   `history_law_tests` proves both rather than asserting them. The
//!   `Refusal::Raises` half — illegal input refused with nothing landing —
//!   is unchanged and is where these operators are held to the same
//!   standard as every other.

use crate::Illegal;
use crate::delta::Batch;
use crate::history::{KeepOrder, PaceLayered};
use crate::ops::OrderChange;

use super::model::{self, Ident, Key, Row};
use super::{Bad, OrderedLike, Refusal, Stage};

/// The row identity, as a function pointer so the operator's type can be
/// named.
type IdentOf = fn(&Key, &Row) -> Ident;
/// The incoming order a refresh offers its rows in.
type FreshOf = fn(&Row) -> u8;
/// An entry's pace layer.
type LayerOf = fn(&Row) -> usize;
/// Whether a new version was maintenance.
type MaintOf = fn(&Row) -> bool;

/// The real `keep_order` operator, over the oracle's world.
type Keeper = KeepOrder<Key, Row, Ident, u8, IdentOf, FreshOf>;
/// The real pace-layered operator, over the oracle's world.
type Pacer = PaceLayered<Key, Row, LayerOf, MaintOf>;

fn keeper() -> Keeper {
    KeepOrder::new(model::ident_of as IdentOf, model::slot_of as FreshOf)
}

fn pacer() -> Pacer {
    PaceLayered::new(model::layer_of as LayerOf, model::maintenance_of as MaintOf)
}

/// What a history operator does with a hand-built input: it refuses what
/// is illegal, and the "means nothing" case is not one it can answer. See
/// the module docs.
fn history_refusal(bad: &Bad) -> Refusal {
    match &bad.by_order {
        Refusal::Raises(illegal) => Refusal::Raises(illegal.clone()),
        Refusal::Nothing | Refusal::Blind => Refusal::Blind,
    }
}

/// The ranks of an order, as a rank-keyed state.
fn ranks<T>(len: usize, at: impl Fn(usize) -> Option<T>) -> Vec<(usize, T)> {
    (0..len)
        .filter_map(|rank| at(rank).map(|row| (rank, row)))
        .collect()
}

// ---- keep_order ---------------------------------------------------------

/// `keep_order`'s order, read as ranks.
pub struct Keep(Keeper);

impl Keep {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(keeper())
    }
}

impl OrderedLike for Keep {
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<OrderChange, Illegal<Key>> {
        self.0.step(input).map(|step| step.change().clone())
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
        history_refusal(bad)
    }
}

/// `keep_order`'s order, read as the deltas a list would apply: one per
/// rank whose occupant changed.
pub struct KeepRanks(Keeper);

impl KeepRanks {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(keeper())
    }
}

impl Stage for KeepRanks {
    type K = usize;
    type V = (Key, Row);

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<usize, (Key, Row)>, Illegal<Key>> {
        self.0
            .step(input)
            .map(crate::history::OrderStep::into_moved)
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    fn state(&self) -> Vec<(usize, (Key, Row))> {
        ranks(self.0.len(), |rank| self.0.at(rank))
    }

    fn refusal(bad: &Bad) -> Refusal {
        history_refusal(bad)
    }
}

// ---- the pace-layered order --------------------------------------------

/// The pace-layered order, read as ranks.
pub struct Pace(Pacer);

impl Pace {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(pacer())
    }
}

impl OrderedLike for Pace {
    fn step(&mut self, input: &Batch<Key, Row>) -> Result<OrderChange, Illegal<Key>> {
        self.0.step(input).map(|step| step.change().clone())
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
        history_refusal(bad)
    }
}

/// The pace-layered order, read as the deltas a list would apply.
pub struct PaceRanks(Pacer);

impl PaceRanks {
    /// A fresh one, for the split fork and the refusal probe.
    pub fn new() -> Self {
        Self(pacer())
    }
}

impl Stage for PaceRanks {
    type K = usize;
    type V = (Key, Row);

    fn step(&mut self, input: &Batch<Key, Row>) -> Result<Batch<usize, (Key, Row)>, Illegal<Key>> {
        self.0
            .step(input)
            .map(crate::history::OrderStep::into_moved)
    }

    fn state_rows(&self) -> usize {
        self.0.state_rows()
    }

    fn state(&self) -> Vec<(usize, (Key, Row))> {
        ranks(self.0.len(), |rank| self.0.at(rank))
    }

    fn refusal(bad: &Bad) -> Refusal {
        history_refusal(bad)
    }
}
