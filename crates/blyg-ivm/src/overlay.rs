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

use std::collections::BTreeMap;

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

/// One pending change, named so that a late outcome cannot retire a newer
/// one.
///
/// A ticket goes stale the moment its change is retired by anything else
/// — an authoritative event, or a whole read — and an outcome quoting a
/// stale ticket is a no-op rather than a second retirement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket<K> {
    key: K,
    seq: u64,
}

impl<K> Ticket<K> {
    /// The row this change is about.
    pub fn key(&self) -> &K {
        &self.key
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

/// Input the overlay could not read, with nothing landed: the consumer's
/// answer to every one of these is a whole read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drift<K> {
    /// A change proposed on a key that already has one pending. See the
    /// module docs on why a second one is refused rather than queued.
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

/// What reconciling an authoritative value answers: how it answered the
/// pending change (`None` when the key had none), and the view's change.
pub type Reconciled<K, V> = Result<(Option<Outcome>, Batch<K, V>), Drift<K>>;

/// What an undo answers: the view's change, or the input the layer could
/// not read.
pub type Undone<K, V> = Result<Batch<K, V>, Drift<K>>;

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
    seq: u64,
    /// What the view is showing for this row while the write is out.
    want: Shown<V>,
}

/// Pending changes laid over a confirmed collection, published as changes
/// to the view.
///
/// See the module docs for the design. In one line: the confirmed row and
/// the pending row are two rows under one key, [`ArgMax`] publishes the
/// winner, and the ledger decides when a pending row goes.
///
/// Work: one row per ledger entry read or written, plus what the four
/// operators counted inside themselves. The overlay holds the pending
/// set, so none of it grows with the collection — `state_rows` is what
/// says so, and `overlay_tests` measures the rest with
/// [`Counted`](crate::work::Counted) rather than taking this figure's
/// word for it.
pub struct Overlay<K, V> {
    both: Union,
    winner: Winner<K, V>,
    value: Strip<K, V>,
    present: Filter<fn(&Shown<V>) -> bool>,
    /// The ledger: the changes proposed that nothing has retired.
    pending: BTreeMap<K, Pending<V>>,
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
            next: 0,
            work: Work::default(),
        }
    }
}

impl<K, V> std::fmt::Debug for Overlay<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Overlay({} pending)", self.pending.len())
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

    /// Whether this ticket still names the pending change it was given
    /// for. `false` once anything else has retired it.
    pub fn is_live(&self, ticket: &Ticket<K>) -> bool {
        self.pending.get(&ticket.key).map(|p| p.seq) == Some(ticket.seq)
    }

    /// Rows of state held: the pending changes, and what [`ArgMax`] holds
    /// for them (each key's pending row, its confirmed row, and its
    /// group). It comes back to zero when every write has been answered,
    /// which is law (d) in the overlay's terms.
    pub fn state_rows(&self) -> usize {
        self.winner.state_rows() + self.pending.len()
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
    pub fn propose(&mut self, key: K, confirmed: Option<V>, want: Shown<V>) -> Proposed<K, V> {
        self.work.touch(1);
        if self.pending.contains_key(&key) {
            return Err(Drift::AlreadyPending(key));
        }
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
                return Err(Drift::NotInvisible(key));
            }
        }
        let mut side = Batch::new();
        side.arrive(key.clone(), want.clone());
        let out = self.pass(&Batch::new(), &side)?;
        self.next += 1;
        self.work.touch(1);
        self.pending.insert(
            key.clone(),
            Pending {
                seq: self.next,
                want,
            },
        );
        Ok((
            Ticket {
                key,
                seq: self.next,
            },
            out,
        ))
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
                None,
                Batch::from_deltas(Delta::new(key, old, new).into_iter().collect()).canonical(),
            ));
        };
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
        Ok((Some(outcome), out))
    }

    /// The write this ticket names failed: undo it.
    ///
    /// The batch is the exact undo — the confirmed row the layer has been
    /// holding all along, back in the view. An empty batch when the
    /// ticket is stale: something else has already retired that change,
    /// and the view is already showing what the collection says.
    pub fn rolled_back(&mut self, ticket: &Ticket<K>) -> Undone<K, V> {
        self.work.touch(1);
        if !self.is_live(ticket) {
            return Ok(Batch::new());
        }
        self.retire(&ticket.key)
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
    pub fn settled(&mut self, ticket: &Ticket<K>, now: Option<V>) -> Reconciled<K, V> {
        if !self.is_live(ticket) {
            return Ok((None, Batch::new()));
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
    /// any more.
    pub fn forget(&mut self) -> usize {
        let keys: Vec<K> = self.pending.keys().cloned().collect();
        let n = keys.len();
        for key in keys {
            let _ = self.retire(&key);
        }
        n
    }

    /// One pending change out of the ledger, and its key out of the
    /// layer. Answers the view's change: the undo, or the authoritative
    /// value that beat it, or nothing when the two agree.
    fn retire(&mut self, key: &K) -> Undone<K, V> {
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
    fn pass(&mut self, left: &Batch<K, Shown<V>>, right: &Batch<K, Shown<V>>) -> Undone<K, V> {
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
