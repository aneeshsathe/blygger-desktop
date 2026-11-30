//! --- optimistic overlay --- What the user just did, laid over what the
//! collection says, so a view can show the result of a write before the
//! write lands — and be put right exactly when it doesn't.
//!
//! # It is a layer, not a mutation of the index
//!
//! The cheap thing to do is reach into the kept view and edit the row.
//! That cannot be undone: once the pending value has replaced the
//! confirmed one there is nothing left that says what the row was, so a
//! failure has to guess, and a confirmation has to compare the row
//! against itself. Everything here follows from refusing that. The
//! confirmed row and the pending row are **two rows under one key**, and
//! what the view shows is whichever wins.
//!
//! # Why this is a `Union` and an `ArgMax`
//!
//! Two inputs with the same key type, one row per key on each side, and
//! the pending side winning per key, is [`Union`] followed by
//! [`ArgMax`]:
//!
//! - [`Union`] puts the side **into the key** (`(Which, key)`), which is
//!   what lets a keyed collection hold both rows at once, and needs no
//!   state at all to do it.
//! - [`ArgMax`] takes the greatest `(ordering key, row key)` per group.
//!   The group is the row's key and the ordering key is the side, and
//!   [`Which`] orders `Left < Right`, so the pending side wins by being
//!   greater. With at most two rows per group the trailing row key never
//!   settles anything.
//! - [`MapValue`] then drops the side from the value, and **this is
//!   where a confirmation becomes a no-op**: when the authoritative value
//!   turns out to be the pending one, the winner moves from the pending
//!   row to the confirmed row, which is a real change to `ArgMax`'s
//!   output and no change at all to the value — and `MapValue` is
//!   documented to drop an update its rewrite flattened. Nothing
//!   downstream repaints a row that did not move.
//! - [`Filter`] turns [`Shown::Gone`] — a pending **deletion** — into a
//!   row that is not there, through the third line of its four-case
//!   table (the old value passed, the new one does not, so it is a
//!   departure). A pending deletion of a row the view is showing is a
//!   departure in the view; the failure of that write is an arrival of
//!   exactly the row that left.
//!
//! So the undo is not something this module computes. It is `ArgMax`
//! naming the runner-up when the winner leaves, which is the operator's
//! own business and is covered by the oracle's laws (a) to (f). That is
//! the whole reason for building it this way rather than keeping a
//! `(was, wanted)` pair and subtracting: a hand-rolled undo would be a
//! correctness claim with no law behind it.
//!
//! What is *not* an operator is the **ledger** — the decision about when
//! a pending change stops being pending. No operator could make it: it is
//! driven by events from outside the collection (a write returning, a
//! read landing), and it is exactly where the leak law (d) bites.
//!
//! # Reconciliation is total
//!
//! Every pending change ends in exactly one of three states, and the
//! rules that make that true are short enough to state here:
//!
//! - **confirmed** — an authoritative change arrived on the key and
//!   agrees with what the view is showing ([`Outcome::Confirmed`]);
//! - **superseded** — an authoritative change arrived on the key and
//!   says something else ([`Outcome::Superseded`]); the authoritative
//!   value wins and the view is put right;
//! - **rolled back** — the write failed ([`Overlay::rolled_back`]).
//!
//! The rule that makes it total is that **any** authoritative change on a
//! key retires that key's pending change, agreeing or not. An overlay
//! that retired only the agreeing ones would leave a change pending for
//! ever with nothing left that could ever retire it — visible in no
//! output-correctness check, which is why
//! `nothing_is_left_pending_after_a_run_of_writes_and_outcomes` is its
//! own test. A whole read of the authoritative collection is every
//! authoritative value arriving at once, so it retires everything
//! ([`Overlay::forget`]); and a second change on a key that already has
//! one pending is refused ([`Drift::AlreadyPending`]), because with two
//! live on a key one outcome would have to retire a change it was not
//! about.
//!
//! # One transaction, not N changes
//!
//! A user action that touches several rows is **one** transaction
//! ([`Overlay::transact`]): one batch out, and one decision to undo.
//! Without that, N rows would be N tickets confirming and rolling back
//! independently, and the failure of the third write would leave the
//! first two rows showing a change that never happened.
//!
//! A transaction is a **ledger** idea, and that is why none of it is an
//! operator. Every row's arithmetic is still the pipeline's: the pending
//! row and the confirmed row are two rows under one key, [`ArgMax`] names
//! the runner-up when the pending row goes, and a transaction's rollback
//! is exactly that undo done for each of its rows and published as one
//! batch. Nothing here computes a value, an undo or a difference —
//! [`Overlay::transact`] is [`Overlay::propose`] N times with one
//! admission check in front and one ledger entry behind, so the
//! transaction inherits the oracle's laws (a) to (f) rather than making a
//! correctness claim of its own. A transaction with a *layer* of its own
//! — the obvious shape, with [`ArgMax`] ordering by layer rather than by
//! [`Which`] — would be the design for *stacked* transactions, two of
//! them live on one key at once. That is refused instead, below, so the
//! second layer would never hold a row.
//!
//! [`Overlay::propose`] is the transaction door with one ask. There is no
//! second path to keep in step: a one-row transaction *is* a proposal,
//! and `a_transaction_of_one_change_is_a_proposal` holds the two to the
//! same batch, the same ticket and the same undo.
//!
//! A transaction is admitted **whole or not at all**. If any of its rows
//! already has a change pending — including a row it names twice — the
//! whole transaction is [`Drift::AlreadyPending`] and not one of its rows
//! lands, because a transaction that landed in part is the inconsistency
//! it exists to prevent. That is also where the one-key rule above goes
//! when a transaction has several: overlapping transactions on one key
//! are refused, not stacked, so a row's outcome never has to retire a
//! change it was not about.
//!
//! # What a partial authoritative answer means
//!
//! A transaction proposes changes to rows A, B and C, and an
//! authoritative change arrives for B alone. The choice made here:
//! **each row settles independently against the collection, and the
//! rollback stays all-or-nothing over whatever is still pending.** B is
//! retired, confirmed or superseded as it would be on its own; A and C
//! stay pending; the transaction ends when its last row is answered
//! ([`End`]), or when a failure retires every row it still holds.
//!
//! The argument, against the two alternatives:
//!
//! - *Keep the whole transaction pending until every row is answered.*
//!   Then B's authoritative value is held back, and the view goes on
//!   showing a row the collection has already replaced, for an interval
//!   nothing bounds. Worse, if the transaction then rolled back, it would
//!   "restore" B to a value nothing holds any more: the undo would be
//!   exact about the wrong thing. The authority is **per row** and
//!   arrives per row — `blyg_core::live`'s precise emitter sends one row
//!   at a time (`item_moved`), and there is no authoritative event about
//!   a transaction at all — so this option asks the overlay to wait for
//!   an answer that is not coming in that shape.
//! - *Let a disagreement on any row supersede the whole transaction.*
//!   Then B's supersession retracts A's and C's pending rows although
//!   nothing said those writes failed. The view would show the old
//!   confirmed A and C, and then move them again when each write's own
//!   authoritative change arrived: two visible moves per row instead of
//!   none, to buy an atomicity the collection never offered.
//!
//! What *can* be made all-or-nothing is the overlay's own optimism, and
//! it is: a rollback retires every row the transaction still holds in
//! **one** batch, so a consumer never applies half an undo. A row the
//! collection has already answered is not restored, and must not be.
//! So the exactness claim, stated precisely: **rolling a transaction
//! back restores every row it still holds to the value that row had, and
//! leaves no trace of its optimism on the rows already answered** — on
//! those, the answer published the authoritative value when it arrived.
//!
//! Two consequences worth naming. The order the answers arrive in cannot
//! matter, because each is independent of the others
//! (`answers_in_any_order_leave_the_same_view_and_the_same_end`). And a
//! rollback quoted through *any* of the transaction's tickets rolls the
//! whole of it back, including the siblings of a row that was answered
//! already — the ticket says which write failed, and the transaction says
//! what that costs.
//!
//! # A key enters and leaves the layer, and the view never sees it
//!
//! The overlay holds only the keys it has a pending change on, plus the
//! confirmed row for each — so its state is the pending set, not the
//! collection, and an authoritative change on any other key passes
//! through unaltered ([`Overlay::confirmed`]). The price is that a key
//! *entering* the layer looks like an arrival in the overlay's own little
//! collection, and *leaving* it looks like a departure, while the view
//! has the row either way. Those two batches are therefore not published
//! — and rather than say so in a comment, each is checked: it has to be
//! exactly the arrival or departure of the row the layer was told about,
//! or the call is refused ([`Drift::NotInvisible`]).

use std::collections::{BTreeMap, BTreeSet};

use crate::Illegal;
use crate::delta::{Batch, Delta};
use crate::ops::{ArgMax, Filter, MapValue, Union, Which};
use crate::work::Work;

/// What one side of the overlay says about a row: the row, or that it is
/// not there.
///
/// Only the **pending** side ever says [`Gone`](Self::Gone): on the
/// confirmed side a row that is not there is a key the layer does not
/// hold. A pending `Gone` is how a deletion can be a row — which is what
/// it has to be, for the confirmed row underneath it to survive the wait
/// and be there to come back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown<V> {
    /// The row, as this side has it.
    Row(V),
    /// This side says the row is not there.
    Gone,
}

impl<V> Shown<V> {
    /// `Some` becomes [`Row`](Self::Row), `None` [`Gone`](Self::Gone):
    /// how an authoritative value is read as something to compare a
    /// pending one with.
    pub fn of(value: Option<V>) -> Self {
        match value {
            Some(value) => Self::Row(value),
            None => Self::Gone,
        }
    }

    /// The row, or nothing.
    pub fn row(self) -> Option<V> {
        match self {
            Self::Row(value) => Some(value),
            Self::Gone => None,
        }
    }

    /// Whether there is a row here. [`Filter`]'s predicate.
    fn is_row(&self) -> bool {
        matches!(self, Self::Row(_))
    }
}

/// One row a transaction asks for: the three arguments of
/// [`Overlay::propose`], for a proposal that is one of several.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask<K, V> {
    /// The row the change is about.
    pub key: K,
    /// The row the view is showing for this key, or `None` when there is
    /// none (a row being created).
    pub confirmed: Option<V>,
    /// What the view should show while the write is out —
    /// [`Shown::Gone`] for a deletion.
    pub want: Shown<V>,
}

impl<K, V> Ask<K, V> {
    /// One row of a transaction.
    pub fn new(key: K, confirmed: Option<V>, want: Shown<V>) -> Self {
        Self {
            key,
            confirmed,
            want,
        }
    }
}

/// One pending change, named so that a late outcome cannot retire a newer
/// one.
///
/// A ticket goes stale the moment its change is retired by anything else
/// — an authoritative event, or a whole read — and an outcome quoting a
/// stale ticket is a no-op rather than a second retirement. What names it
/// is the **transaction** it belongs to, because a key can be in only one
/// live transaction at a time ([`Drift::AlreadyPending`]): so the pair
/// (key, transaction) is as discriminating as a sequence number of its
/// own, and a rollback quoting it has the transaction to roll back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket<K> {
    key: K,
    txn: u64,
}

impl<K> Ticket<K> {
    /// The row this change is about.
    pub fn key(&self) -> &K {
        &self.key
    }

    /// The transaction this change is part of — [`Txn::id`], so a
    /// consumer holding several can find the one a ticket came from.
    pub fn txn(&self) -> u64 {
        self.txn
    }
}

/// One transaction: the changes [`Overlay::transact`] admitted together,
/// to be confirmed or rolled back as a unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Txn<K> {
    seq: u64,
    keys: Vec<K>,
}

impl<K: Clone> Txn<K> {
    /// Its own name, which a ticket also carries ([`Ticket::txn`]).
    pub fn id(&self) -> u64 {
        self.seq
    }

    /// The rows it changed, in the order asked.
    pub fn keys(&self) -> &[K] {
        &self.keys
    }

    /// A ticket per row, to quote when that row's write returns
    /// ([`Overlay::settled`]) or fails ([`Overlay::rolled_back`], which
    /// takes any one of them and rolls back the whole transaction).
    pub fn tickets(&self) -> impl Iterator<Item = Ticket<K>> + '_ {
        self.keys.iter().map(|key| Ticket {
            key: key.clone(),
            txn: self.seq,
        })
    }
}

/// How an authoritative change answered a pending one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The collection did what the view was showing. Nothing to publish.
    Confirmed,
    /// The collection says something else, and that value wins.
    Superseded,
}

/// How a transaction ended: the fold of its rows' answers, published the
/// moment its last pending row is retired.
///
/// There is a fourth way for one to end and it is not here: a whole read
/// ([`Overlay::forget`]) retires every pending change, and reports
/// nothing, because the view those batches would patch is not there any
/// more. A consumer in the middle of a whole read has nothing to put
/// right either way, which is the same reason `forget` drops the batches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Every one of its rows was answered, and every answer agreed.
    Confirmed,
    /// Every one of its rows was answered and at least one of them
    /// disagreed ([`Outcome::Superseded`]): the collection did something
    /// other than what the user was shown.
    Superseded,
    /// A write failed, so every row the transaction still held went back
    /// ([`Overlay::rolled_back`]).
    RolledBack,
}

/// What an authoritative change answered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// How it answered the pending change on its row, or `None` when the
    /// row had none.
    pub row: Option<Outcome>,
    /// How the transaction that change belonged to ended, when this was
    /// its last pending row — `None` while it still has others. The row
    /// names the transaction: a consumer holds the [`Txn`], and
    /// [`Ticket::txn`] is its id.
    pub txn: Option<End>,
}

/// Input the overlay could not read, with nothing landed: the consumer's
/// answer to every one of these is a whole read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drift<K> {
    /// A change proposed on a key that already has one pending — or a
    /// transaction naming such a key, or naming one key twice, in which
    /// case **none** of its changes landed. See the module docs on why a
    /// second one is refused rather than queued or layered.
    AlreadyPending(K),
    /// A change that is not a change to the row the layer was told
    /// about: the authoritative `old` is not what the layer holds, or a
    /// row arrived that was already there. [`ArgMax`]'s own refusal,
    /// which leaves it exactly as it was.
    Illegal(Illegal<(Which, K)>),
    /// A key entering or leaving the layer changed the view, which it
    /// must not. See the module docs' last section.
    NotInvisible(K),
}

impl<K: std::fmt::Debug> std::fmt::Display for Drift<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyPending(key) => write!(f, "a change is already pending on {key:?}"),
            Self::Illegal(why) => write!(f, "{why}"),
            Self::NotInvisible(key) => write!(f, "{key:?} entering the layer moved the view"),
        }
    }
}

impl<K: std::fmt::Debug> std::error::Error for Drift<K> {}

/// The group a side's row is in: the row's own key.
fn group_of<K: Clone, V>(key: &(Which, K), _: &Shown<V>) -> K {
    key.1.clone()
}

/// What decides the winner: the side. [`Which`] orders `Left < Right`,
/// and [`ArgMax`] takes the greatest, so the pending side wins.
fn side_of<K, V>(key: &(Which, K), _: &Shown<V>) -> Which {
    key.0
}

/// The winning row's value, without the side it came from. Dropping the
/// side is what makes a confirmation a no-op: see the module docs.
fn value_of<K, V: Clone>(winner: &((Which, K), Shown<V>)) -> Shown<V> {
    winner.1.clone()
}

/// What a proposal answers: the ticket to quote when the write returns,
/// and the view's own change.
pub type Proposed<K, V> = Result<(Ticket<K>, Batch<K, V>), Drift<K>>;

/// What a transaction answers: the transaction, and the view's own change
/// — one batch, one delta per row, whatever the number of rows.
pub type Transacted<K, V> = Result<(Txn<K>, Batch<K, V>), Drift<K>>;

/// What reconciling an authoritative value answers: how it answered what
/// was pending ([`Answer`]), and the view's change.
pub type Reconciled<K, V> = Result<(Answer, Batch<K, V>), Drift<K>>;

/// What an undo answers: how the transaction ended (`None` when nothing
/// of it was left pending), and the view's change.
pub type Undone<K, V> = Result<(Option<End>, Batch<K, V>), Drift<K>>;

/// What one step of the pipeline answers: the view's change, or the input
/// the layer could not read.
type Patched<K, V> = Result<Batch<K, V>, Drift<K>>;

/// The winner's value with the side it came from dropped.
type Strip<K, V> = MapValue<fn(&((Which, K), Shown<V>)) -> Shown<V>>;

type Winner<K, V> = ArgMax<
    (Which, K),
    Shown<V>,
    K,
    Which,
    fn(&(Which, K), &Shown<V>) -> K,
    fn(&(Which, K), &Shown<V>) -> Which,
>;

/// What the layer holds about one key.
struct Pending<V> {
    /// The transaction this change was admitted in.
    txn: u64,
    /// What the view is showing for this row while the write is out.
    want: Shown<V>,
}

/// What the layer holds about one transaction: the rows of it nothing has
/// retired, and whether any answer so far disagreed.
///
/// The rows are held here rather than found by walking the ledger, so a
/// rollback costs the transaction's rows and not the pending set.
struct Live<K> {
    keys: BTreeSet<K>,
    disagreed: bool,
}

/// Pending changes laid over a confirmed collection, published as changes
/// to the view.
///
/// See the module docs for the design. In one line: the confirmed row and
/// the pending row are two rows under one key, [`ArgMax`] publishes the
/// winner, and the ledger decides when a pending row goes.
///
/// Work: one row per ledger entry read or written, plus what the four
/// operators counted inside themselves. A transaction costs its rows: the
/// admission check reads one ledger entry per row, and nothing walks the
/// ledger or the collection. The overlay holds the pending set, so none
/// of it grows with the collection — `state_rows` is what says so, and
/// `overlay_tests` measures the rest with
/// [`Counted`](crate::work::Counted) rather than taking this figure's
/// word for it.
pub struct Overlay<K, V> {
    both: Union,
    winner: Winner<K, V>,
    value: Strip<K, V>,
    present: Filter<fn(&Shown<V>) -> bool>,
    /// The ledger: the changes proposed that nothing has retired.
    pending: BTreeMap<K, Pending<V>>,
    /// The transactions those changes were admitted in. A transaction
    /// leaves the moment its last row is retired, so this is never larger
    /// than the ledger.
    txns: BTreeMap<u64, Live<K>>,
    next: u64,
    work: Work,
}

impl<K: Ord + Clone, V: Clone + PartialEq> Default for Overlay<K, V> {
    fn default() -> Self {
        Self {
            both: Union::new(),
            winner: ArgMax::new(
                group_of as fn(&(Which, K), &Shown<V>) -> K,
                side_of as fn(&(Which, K), &Shown<V>) -> Which,
            ),
            value: MapValue::new(value_of as fn(&((Which, K), Shown<V>)) -> Shown<V>),
            present: Filter::new(Shown::is_row as fn(&Shown<V>) -> bool),
            pending: BTreeMap::new(),
            txns: BTreeMap::new(),
            next: 0,
            work: Work::default(),
        }
    }
}

impl<K, V> std::fmt::Debug for Overlay<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Overlay({} pending in {} transactions)",
            self.pending.len(),
            self.txns.len()
        )
    }
}

impl<K: Ord + Clone, V: Clone + PartialEq> Overlay<K, V> {
    /// An overlay with nothing pending.
    pub fn new() -> Self {
        Self::default()
    }

    /// How many changes are pending. Zero is the state the leak law asks
    /// for once every write has been answered.
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// Whether this row's key has a change pending — what keeps a pending
    /// change distinguishable from confirmed state while it is on screen.
    pub fn is_pending(&self, key: &K) -> bool {
        self.pending.contains_key(key)
    }

    /// How many transactions have a change still pending. Zero is the
    /// state the leak law asks for once every write has been answered,
    /// one level up from [`Self::pending`] — and the level a transaction
    /// can newly leak at.
    pub fn txns(&self) -> usize {
        self.txns.len()
    }

    /// How many of this transaction's changes are still pending: how much
    /// of it a rollback would undo, and zero once it has ended.
    pub fn pending_in(&self, txn: &Txn<K>) -> usize {
        self.txns.get(&txn.seq).map_or(0, |live| live.keys.len())
    }

    /// Whether this ticket still names the pending change it was given
    /// for. `false` once anything else has retired it.
    ///
    /// Not what [`Self::rolled_back`] asks: a failed write undoes its
    /// whole transaction, including the rows of it this ticket is not
    /// about, so that door asks whether the *transaction* has anything
    /// left.
    pub fn is_live(&self, ticket: &Ticket<K>) -> bool {
        self.pending.get(&ticket.key).map(|p| p.txn) == Some(ticket.txn)
    }

    /// Rows of state held: the pending changes, what [`ArgMax`] holds for
    /// them (each key's pending row, its confirmed row, and its group),
    /// and each live transaction with its rows. Six rows per pending
    /// change, none of which grows with the collection — and it comes
    /// back to zero when every write has been answered, which is law (d)
    /// in the overlay's terms.
    pub fn state_rows(&self) -> usize {
        self.winner.state_rows()
            + self.pending.len()
            + self
                .txns
                .values()
                .map(|live| live.keys.len() + 1)
                .sum::<usize>()
    }

    /// What this overlay says it has touched. See [`Work`], and this
    /// type's docs for what the figure is made of.
    pub fn work(&self) -> Work {
        let mut work = self.work;
        for rows in [
            self.both.work().rows(),
            self.winner.work().rows(),
            self.value.work().rows(),
            self.present.work().rows(),
        ] {
            work.touch(rows);
        }
        work
    }

    /// The user did something that will be written: show it now.
    ///
    /// `confirmed` is the row the view is showing for this key, or `None`
    /// when there is none (a row being created). `want` is what the view
    /// should show while the write is out — [`Shown::Gone`] for a
    /// deletion.
    ///
    /// Answers the ticket to quote when the write returns, and the view's
    /// own change. Refused ([`Drift::AlreadyPending`]) when a change is
    /// already pending on the key.
    ///
    /// A transaction of one, and not a path of its own: see
    /// [`Self::transact`].
    pub fn propose(&mut self, key: K, confirmed: Option<V>, want: Shown<V>) -> Proposed<K, V> {
        let (txn, out) = self.transact(vec![Ask::new(key.clone(), confirmed, want)])?;
        Ok((Ticket { key, txn: txn.seq }, out))
    }

    /// Several changes the user asked for as **one transaction**: show
    /// them all now, and confirm or undo them as a unit.
    ///
    /// Answers the transaction — a ticket per row, to quote when that
    /// row's write returns — and **one** batch for the view, with one
    /// delta per row changed, so a consumer applies the whole action in
    /// one step and never shows half of it.
    ///
    /// Admitted whole or not at all: if any row already has a change
    /// pending, or the same row is named twice, nothing lands and the
    /// answer is [`Drift::AlreadyPending`] naming that row. The same goes
    /// for a row the pipeline refuses ([`Drift::Illegal`],
    /// [`Drift::NotInvisible`]) — the rows already laid are taken back
    /// before the refusal is returned, so `Drift`'s "with nothing landed"
    /// holds for a transaction as it does for a proposal.
    ///
    /// Work: one row per ask read, one per ask written and one for the
    /// transaction, plus what the operators counted for the two sides of
    /// each row. Nothing walks the ledger, and nothing reads the
    /// collection.
    pub fn transact(&mut self, asks: Vec<Ask<K, V>>) -> Transacted<K, V> {
        self.work.touch(asks.len() as u64);
        // Checked whole before any of it lands, as a stateful operator
        // checks a batch: a transaction that landed in part would be the
        // inconsistency it exists to prevent.
        let mut named: BTreeSet<&K> = BTreeSet::new();
        for ask in &asks {
            if self.pending.contains_key(&ask.key) || !named.insert(&ask.key) {
                return Err(Drift::AlreadyPending(ask.key.clone()));
            }
        }
        self.next += 1;
        let seq = self.next;
        let mut out = Batch::new();
        let mut keys: Vec<K> = Vec::with_capacity(asks.len());
        for ask in asks {
            let Ask {
                key,
                confirmed,
                want,
            } = ask;
            match self.lay(&key, confirmed, want.clone()) {
                Ok(batch) => out = out.concat(batch),
                Err(why) => {
                    self.unwind(&keys);
                    return Err(why);
                }
            }
            self.work.touch(1);
            self.pending.insert(key.clone(), Pending { txn: seq, want });
            keys.push(key);
        }
        self.work.touch(1);
        self.txns.insert(
            seq,
            Live {
                keys: keys.iter().cloned().collect(),
                disagreed: false,
            },
        );
        Ok((Txn { seq, keys }, out.canonical()))
    }

    /// One row into the layer: the confirmed row under the pending one.
    /// Answers the view's change — and on a refusal takes back whatever
    /// of the row it had already laid, so the caller can be told nothing
    /// landed.
    fn lay(&mut self, key: &K, confirmed: Option<V>, want: Shown<V>) -> Patched<K, V> {
        // The key enters the layer: the confirmed row the view already
        // shows. Not the view's change, and checked rather than claimed.
        if let Some(row) = confirmed {
            let mut side = Batch::new();
            side.arrive(key.clone(), Shown::Row(row.clone()));
            let seen = self.pass(&side, &Batch::new())?;
            let enrolled = seen.len() == 1
                && seen
                    .iter()
                    .all(|d| d.old.is_none() && d.new.as_ref() == Some(&row));
            if !enrolled {
                self.withdraw(key);
                return Err(Drift::NotInvisible(key.clone()));
            }
        }
        let mut side = Batch::new();
        side.arrive(key.clone(), want);
        match self.pass(&Batch::new(), &side) {
            Ok(out) => Ok(out),
            Err(why) => {
                self.withdraw(key);
                Err(why)
            }
        }
    }

    /// A transaction that is not going to land, out of the layer again:
    /// the rows already laid, and their ledger entries. What it publishes
    /// is dropped, because the caller is told nothing landed and so
    /// applies nothing.
    fn unwind(&mut self, keys: &[K]) {
        for key in keys {
            self.pending.remove(key);
            self.withdraw(key);
        }
    }

    /// One key right out of the layer, both sides, dropping what that
    /// publishes. Only for unwinding; [`Self::retire`] is the door that
    /// publishes the undo.
    fn withdraw(&mut self, key: &K) {
        for which in [Which::Right, Which::Left] {
            let Some(held) = self.winner.row(&(which, key.clone())).cloned() else {
                continue;
            };
            let mut side = Batch::new();
            side.depart(key.clone(), held);
            let (left, right) = match which {
                Which::Left => (side, Batch::new()),
                Which::Right => (Batch::new(), side),
            };
            let _ = self.pass(&left, &right);
        }
    }

    /// The authoritative collection moved: `key` was `old` and is now
    /// `new`.
    ///
    /// Every authoritative change goes through here, pending or not: a
    /// key the layer doesn't hold is answered with the same change,
    /// unaltered, so a consumer never has to ask whether to consult the
    /// overlay.
    ///
    /// A key the layer *does* hold has its pending change retired —
    /// [`Outcome::Confirmed`] when the authoritative value is the one the
    /// view is showing, [`Outcome::Superseded`] when it is not — and the
    /// batch is the view's change: nothing at all for a confirmation,
    /// and the authoritative value for a supersession.
    ///
    /// `old` is the agreement check and is not otherwise needed: the
    /// layer holds the confirmed row, so an `old` that isn't the one held
    /// is [`ArgMax`]'s own refusal, with nothing landed.
    ///
    /// A row of a transaction is answered on its own: the rest of the
    /// transaction stays pending, and the transaction ends ([`End`]) when
    /// this was its last pending row. The module docs argue for that
    /// against the two alternatives.
    pub fn confirmed(&mut self, key: K, old: Option<V>, new: Option<V>) -> Reconciled<K, V> {
        self.work.touch(1);
        let Some(held) = self.pending.get(&key) else {
            // Not altered, but not relayed raw either: `canonical` is
            // what drops a change whose two sides are the same row. A
            // precise emitter shouldn't send one
            // (`blyg_core::RowChange::moved` refuses it), and the layer
            // isn't the place to find out — a no-op delta reaching a
            // consumer is law (e)'s repaint of a row that did not move,
            // and the random run that caught this one sent the same
            // authoritative value twice.
            return Ok((
                Answer::default(),
                Batch::from_deltas(Delta::new(key, old, new).into_iter().collect()).canonical(),
            ));
        };
        let txn = held.txn;
        let outcome = if held.want == Shown::of(new.clone()) {
            Outcome::Confirmed
        } else {
            Outcome::Superseded
        };
        // The confirmed side moves under the pending one. The pending row
        // wins before and after, so this publishes nothing — and if the
        // change doesn't fit what the layer holds, this is where it is
        // refused, before the ledger is touched.
        let mut side = Batch::new();
        if let Some(delta) = Delta::new(key.clone(), old.map(Shown::Row), new.map(Shown::Row)) {
            side.push(delta);
        }
        let quiet = self.pass(&side, &Batch::new())?;
        if !quiet.is_empty() {
            return Err(Drift::NotInvisible(key));
        }
        let out = self.retire(&key)?;
        let end = self.answered(&key, txn, outcome);
        Ok((
            Answer {
                row: Some(outcome),
                txn: end,
            },
            out,
        ))
    }

    /// One row of a transaction was answered: out of the transaction's
    /// rows, and — when it was the last of them — the transaction's own
    /// end.
    ///
    /// This is the half of reconciliation no operator could make, one
    /// level up from the ledger: a transaction leaves here or in
    /// [`Self::rolled_back`] or in [`Self::forget`], and there is no
    /// fourth place, which is what stops a row being stranded in a
    /// transaction nothing can retire.
    fn answered(&mut self, key: &K, txn: u64, outcome: Outcome) -> Option<End> {
        self.work.touch(1);
        let live = self.txns.get_mut(&txn)?;
        live.keys.remove(key);
        live.disagreed |= outcome == Outcome::Superseded;
        if !live.keys.is_empty() {
            return None;
        }
        let disagreed = live.disagreed;
        self.txns.remove(&txn);
        Some(if disagreed {
            End::Superseded
        } else {
            End::Confirmed
        })
    }

    /// A write of this ticket's transaction failed: undo the whole
    /// transaction.
    ///
    /// The batch is the exact undo of every row the transaction **still
    /// holds** — each one's confirmed row, which the layer has been
    /// holding all along, back in the view — as one batch, so a consumer
    /// never applies half of it. A row the collection has already
    /// answered is not in it, and must not be: the overlay would be
    /// putting back a value nothing holds any more. The module docs argue
    /// that.
    ///
    /// Any one of the transaction's tickets will do, including one whose
    /// own row was answered already: the ticket says which write failed,
    /// and the transaction says what that costs. `None` and an empty
    /// batch when nothing of the transaction is left pending — something
    /// else has already retired it, and the view is already showing what
    /// the collection says.
    pub fn rolled_back(&mut self, ticket: &Ticket<K>) -> Undone<K, V> {
        self.work.touch(1);
        let Some(live) = self.txns.remove(&ticket.txn) else {
            return Ok((None, Batch::new()));
        };
        let mut out = Batch::new();
        let mut refused = None;
        for key in &live.keys {
            self.work.touch(1);
            // Every row goes, even if one of them cannot be published:
            // the ledger must not keep a row whose transaction has ended,
            // and a `Drift` is answered by reading the whole list again.
            match self.retire(key) {
                Ok(batch) => out = out.concat(batch),
                Err(why) => refused = refused.or(Some(why)),
            }
        }
        match refused {
            Some(why) => Err(why),
            None => Ok((Some(End::RolledBack), out.canonical())),
        }
    }

    /// The write this ticket names returned without failing, and nothing
    /// has retired it: `now` is the row as the collection has it, read
    /// back.
    ///
    /// This is what makes the three outcomes cover every write rather
    /// than nearly every one. A write whose success is announced by an
    /// authoritative change needs nothing here — the change retires it,
    /// and this call then finds a stale ticket and does nothing. A write
    /// that announces nothing would otherwise leave its change pending
    /// for ever, and that is the leak.
    ///
    /// Unlike [`Self::confirmed`] it cannot drift, because the `old` it
    /// compares against is the one the layer holds rather than one a
    /// caller supplies — so it is also the weaker of the two doors, and
    /// an event is to be preferred where there is one.
    /// It answers **this row**, not the transaction: each write returns
    /// on its own, so each row settles on its own, and the transaction
    /// ends with its last row.
    pub fn settled(&mut self, ticket: &Ticket<K>, now: Option<V>) -> Reconciled<K, V> {
        if !self.is_live(ticket) {
            return Ok((Answer::default(), Batch::new()));
        }
        let held = self
            .winner
            .row(&(Which::Left, ticket.key.clone()))
            .cloned()
            .and_then(Shown::row);
        self.confirmed(ticket.key.clone(), held, now)
    }

    /// A whole read of the authoritative collection replaced the view:
    /// every pending change is retired by it, and how many is answered.
    ///
    /// A read is every authoritative value arriving at once, so this is
    /// [`Self::confirmed`] for all of them and not a fourth outcome. The
    /// batches are dropped because the view they would patch is not there
    /// any more — and so is every transaction's [`End`], for the same
    /// reason: there is nothing left for a consumer to put right.
    pub fn forget(&mut self) -> usize {
        let keys: Vec<K> = self.pending.keys().cloned().collect();
        let n = keys.len();
        for key in keys {
            let _ = self.retire(&key);
        }
        self.txns.clear();
        n
    }

    /// One pending change out of the ledger, and its key out of the
    /// layer. Answers the view's change: the undo, or the authoritative
    /// value that beat it, or nothing when the two agree.
    ///
    /// The transaction's own bookkeeping is not here: a change is retired
    /// by three different things, and only two of them end a transaction
    /// the way the caller is told about ([`Self::answered`],
    /// [`Self::rolled_back`]).
    fn retire(&mut self, key: &K) -> Patched<K, V> {
        let Some(held) = self.pending.remove(key) else {
            return Ok(Batch::new());
        };
        self.work.touch(1);
        // The pending row leaves, so the confirmed row shows through
        // again — and *that* is the view's change.
        let mut side = Batch::new();
        side.depart(key.clone(), held.want);
        let out = self.pass(&Batch::new(), &side)?;
        // Then the key leaves the layer. Not the view's change: the row
        // it names is the one the authoritative stream now carries on its
        // own. Checked, as the enrolment is.
        if let Some(held) = self.winner.row(&(Which::Left, key.clone())).cloned() {
            // The confirmed side never holds `Gone`: there, a row that is
            // not there is a key the layer does not hold.
            let Shown::Row(row) = held.clone() else {
                return Err(Drift::NotInvisible(key.clone()));
            };
            let mut side = Batch::new();
            side.depart(key.clone(), held);
            let seen = self.pass(&side, &Batch::new())?;
            let withdrawn = seen.len() == 1
                && seen
                    .iter()
                    .all(|d| d.new.is_none() && d.old.as_ref() == Some(&row));
            if !withdrawn {
                return Err(Drift::NotInvisible(key.clone()));
            }
        }
        Ok(out)
    }

    /// One step of the pipeline: the two sides in, the view's changes
    /// out.
    ///
    /// The last hop is the only hand-written one, and it is a flatten:
    /// [`Filter`] has just dropped every value that is not a
    /// [`Shown::Row`], so every side still present here holds a row. If
    /// that ever stopped being true the flatten would answer a change
    /// whose `old` says the row was not there, which is the shape a
    /// consumer's own agreement check refuses — it reads the list again
    /// rather than patching a wrong answer in.
    fn pass(&mut self, left: &Batch<K, Shown<V>>, right: &Batch<K, Shown<V>>) -> Patched<K, V> {
        let both = self.both.step(left, right);
        let winners = self.winner.step(&both).map_err(Drift::Illegal)?;
        let values: Batch<K, Shown<V>> = self.value.step(&winners);
        let shown = self.present.step(&values);
        Ok(shown
            .into_iter()
            .filter_map(|delta| {
                Delta::new(
                    delta.key,
                    delta.old.and_then(Shown::row),
                    delta.new.and_then(Shown::row),
                )
            })
            .collect())
    }
}
