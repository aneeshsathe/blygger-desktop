//! --- optimistic overlay --- The overlay against a from-scratch
//! recompute, and against the leak law (d).
//!
//! Five claims, and they fail for different reasons:
//!
//! 1. **The overlaid view is the view.** What the overlay published,
//!    applied to a map, is what a recompute of "the confirmed collection
//!    with the pending set laid over it" answers — after *every* step of
//!    a sequence that mixes confirmations, supersessions, partial answers
//!    and failures. The model ([`Run::recompute`]) names nothing from
//!    [`crate::overlay`]: it folds two plain maps the test itself keeps.
//! 2. **Reconciliation is total, per change.** Every pending change ends
//!    confirmed, superseded or rolled back, and a run that ends with
//!    every write answered leaves nothing pending and no state held.
//!    This is law (d) in the overlay's terms, and it is the claim the
//!    first one cannot see: an overlay that published the right rows for
//!    ever while a retired change sat in its ledger would pass (1) every
//!    time.
//! 3. **Reconciliation is total, per transaction.** The same claim one
//!    level up, and it is the one a transaction can newly get wrong:
//!    every transaction ends confirmed, superseded, rolled back or
//!    retired by a whole read, exactly once, and a transaction that
//!    retired while one of its rows was still unanswered would strand
//!    that row with nothing left that could retire it
//!    ([`Run::every_transaction_ended`]).
//! 4. **A transaction is undone as a unit, and exactly.** Rolling one
//!    back restores every row it **still holds**, to the value that row
//!    had, in one batch. A row the collection has already answered is not
//!    restored and must not be: the overlay would be putting back a value
//!    nothing holds any more. See the module docs' argument.
//! 5. **Showing a transaction costs its changes.** The overlay holds the
//!    pending set and nothing else, so a transaction of three changes
//!    costs the same over a view of a hundred rows and one of two and a
//!    half thousand, and about three times what one change costs.
//!    Counted inside the structures that do the work ([`Counted`], whose
//!    `Ord` and `Clone` bump a shared [`Tally`]), not reported by the
//!    overlay about itself.

use std::collections::{BTreeMap, BTreeSet};

use crate::delta::{Batch, Delta};
use crate::ops::Ordered;
use crate::overlay::{Answer, Ask, Drift, End, Outcome, Overlay, Shown, Ticket};
use crate::work::{Counted, Tally};

type Key = u32;
type Row = String;

fn row(n: u32, mark: &str) -> Row {
    format!("post {n}{mark}")
}

/// What the test meant by one transaction: the rows it still has pending,
/// whether any answer disagreed, and how it ended.
///
/// The model's own record. The overlay is never asked what a transaction
/// is doing — it is told, and its answers are compared with this.
#[derive(Debug, Default)]
struct Meant {
    keys: BTreeSet<Key>,
    disagreed: bool,
    /// How it ended, or `None` while it is still live.
    end: Option<End>,
    /// Whether a whole read retired it. A read publishes nothing and
    /// reports nothing — the view it would patch is gone — so it is the
    /// one end the overlay does not name, and the model names it here.
    read: bool,
}

/// One run of the overlay, with the maps the model keeps beside it.
///
/// The overlay is shown proposals and authoritative changes; the model is
/// shown the same facts as whole maps. Neither can borrow the other's
/// reasoning: the view is built **only** from the batches the overlay
/// published, and the answer it is compared with is a fold of the two
/// maps.
struct Run {
    overlay: Overlay<Key, Row>,
    /// The authoritative collection, as the test wrote it.
    confirmed: BTreeMap<Key, Row>,
    /// The changes proposed that nothing has retired, as the test meant
    /// them.
    pending: BTreeMap<Key, Shown<Row>>,
    /// The view: every batch the overlay published, applied in order.
    view: BTreeMap<Key, Row>,
    tickets: BTreeMap<Key, Ticket<Key>>,
    /// Every transaction the run opened, by the id the overlay gave it.
    meant: BTreeMap<u64, Meant>,
}

impl Run {
    /// A run over a confirmed collection of `n` rows, with the view
    /// primed from it the way a consumer is after a whole read.
    fn new(n: u32) -> Self {
        let confirmed: BTreeMap<Key, Row> = (0..n).map(|k| (k, row(k, ""))).collect();
        Self {
            overlay: Overlay::new(),
            view: confirmed.clone(),
            confirmed,
            pending: BTreeMap::new(),
            tickets: BTreeMap::new(),
            meant: BTreeMap::new(),
        }
    }

    /// The view a from-scratch recompute answers: the confirmed
    /// collection with every pending change laid over it, the pending
    /// side winning per key. The authority, and it knows nothing about
    /// how the overlay reached it.
    fn recompute(&self) -> BTreeMap<Key, Row> {
        let mut out = self.confirmed.clone();
        for (key, want) in &self.pending {
            match want {
                Shown::Row(value) => out.insert(*key, value.clone()),
                Shown::Gone => out.remove(key),
            };
        }
        out
    }

    /// One published batch, into the view. Also holds the shape every
    /// batch must have: at most one delta per key, and no delta that says
    /// nothing — the engine's law (e), restated here because a consumer
    /// applying a batch to a map is exactly what it protects.
    fn apply(&mut self, batch: Batch<Key, Row>, what: &str) {
        let mut seen: Vec<Key> = batch.iter().map(|d| d.key).collect();
        let before = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), before, "{what}: a key twice in one batch");
        for delta in batch.iter() {
            assert_ne!(delta.old, delta.new, "{what}: a delta that changes nothing");
        }
        for delta in batch {
            match delta.new {
                Some(value) => self.view.insert(delta.key, value),
                None => self.view.remove(&delta.key),
            };
        }
    }

    fn check(&self, what: &str) {
        assert_eq!(
            self.view,
            self.recompute(),
            "{what}: the overlaid view is not what a recompute answers"
        );
    }

    /// The user asked for `key` to go. The view must show it gone at
    /// once.
    fn propose_delete(&mut self, key: Key) {
        self.propose(key, Shown::Gone);
    }

    /// The user edited `key`.
    fn propose_edit(&mut self, key: Key, mark: &str) {
        self.propose(key, Shown::Row(row(key, mark)));
    }

    /// One change, through the one-key door: a transaction of one, and it
    /// must behave as one.
    fn propose(&mut self, key: Key, want: Shown<Row>) -> u64 {
        let held = self.confirmed.get(&key).cloned();
        let (ticket, batch) = self
            .overlay
            .propose(key, held, want.clone())
            .expect("a key with nothing pending takes a proposal");
        let id = ticket.txn();
        self.pending.insert(key, want);
        self.tickets.insert(key, ticket);
        self.meant.entry(id).or_default().keys.insert(key);
        self.apply(batch, "a proposal");
        self.check("a proposal");
        id
    }

    /// Several changes as **one transaction**. Answers its id and how
    /// many deltas it published, which is the batch a consumer applies in
    /// one step.
    fn transact(&mut self, asks: Vec<(Key, Shown<Row>)>) -> (u64, usize) {
        let built: Vec<Ask<Key, Row>> = asks
            .iter()
            .map(|(key, want)| Ask::new(*key, self.confirmed.get(key).cloned(), want.clone()))
            .collect();
        let (txn, batch) = self
            .overlay
            .transact(built)
            .expect("keys with nothing pending take a transaction");
        let published = batch.len();
        let id = txn.id();
        let mut meant = Meant::default();
        for (ticket, (key, want)) in txn.tickets().zip(asks) {
            assert_eq!(*ticket.key(), key, "a ticket for another row");
            assert_eq!(ticket.txn(), id, "a ticket of another transaction");
            self.pending.insert(key, want);
            self.tickets.insert(key, ticket);
            meant.keys.insert(key);
        }
        assert!(
            self.meant.insert(id, meant).is_none(),
            "the overlay gave two transactions one id"
        );
        self.apply(batch, "a transaction");
        self.check("a transaction");
        (id, published)
    }

    /// The authoritative collection moved: `key` is now `new`. Retires
    /// whatever was pending on that key, whether or not it agrees, and
    /// ends the transaction that change belonged to when it was its last
    /// pending row.
    fn authoritative(&mut self, key: Key, new: Option<Row>) -> Answer {
        let old = self.confirmed.get(&key).cloned();
        let (answer, batch) = self
            .overlay
            .confirmed(key, old, new.clone())
            .expect("a change the overlay can read");
        match new {
            Some(value) => self.confirmed.insert(key, value),
            None => self.confirmed.remove(&key),
        };
        self.pending.remove(&key);
        // The model's own fold, from the record it keeps: the row leaves
        // the transaction, and the transaction ends when it was the last.
        if let Some(outcome) = answer.row {
            let id = self
                .txn_of(key)
                .expect("an answered row is in a transaction");
            let meant = self
                .meant
                .get_mut(&id)
                .expect("a transaction the run opened");
            meant.keys.remove(&key);
            meant.disagreed |= outcome == Outcome::Superseded;
            let last = meant.keys.is_empty();
            let want = if meant.disagreed {
                End::Superseded
            } else {
                End::Confirmed
            };
            assert_eq!(
                answer.txn,
                last.then_some(want),
                "the transaction ended at the wrong time, or in the wrong way"
            );
            if last {
                self.ended(id, want);
            }
        } else {
            assert_eq!(
                answer.txn, None,
                "a key with nothing pending ended a transaction"
            );
        }
        self.apply(batch, "an authoritative change");
        self.check("an authoritative change");
        answer
    }

    /// A write of the transaction this key belongs to failed: the whole
    /// transaction goes. Answers how many deltas the undo published.
    fn fail(&mut self, key: Key) -> usize {
        let Some(ticket) = self.tickets.get(&key).cloned() else {
            return 0;
        };
        let id = ticket.txn();
        // What the model says is still pending, from its own record.
        let mine: Vec<Key> = self
            .meant
            .get(&id)
            .map(|m| m.keys.iter().copied().collect())
            .unwrap_or_default();
        let (end, batch) = self.overlay.rolled_back(&ticket).expect("a rollback");
        if mine.is_empty() {
            assert_eq!(end, None, "a stale rollback ended a transaction again");
            assert!(batch.is_empty(), "a stale rollback changed the view");
        } else {
            assert_eq!(end, Some(End::RolledBack));
            for key in &mine {
                self.pending.remove(key);
                self.meant
                    .get_mut(&id)
                    .expect("its record")
                    .keys
                    .remove(key);
            }
            self.ended(id, End::RolledBack);
        }
        let published = batch.len();
        self.apply(batch, "a failed write");
        self.check("a failed write");
        published
    }

    /// A whole read of the authoritative collection: every pending change
    /// goes, and so does every transaction.
    fn forget(&mut self) -> usize {
        let n = self.overlay.forget();
        self.pending.clear();
        for meant in self.meant.values_mut() {
            if meant.end.is_none() && !meant.keys.is_empty() {
                meant.keys.clear();
                meant.read = true;
            }
        }
        self.view = self.confirmed.clone();
        self.check("a whole read");
        n
    }

    /// The transaction a pending key belongs to, as the model recorded
    /// it.
    fn txn_of(&self, key: Key) -> Option<u64> {
        self.meant
            .iter()
            .find(|(_, m)| m.keys.contains(&key))
            .map(|(id, _)| *id)
    }

    fn ended(&mut self, id: u64, end: End) {
        let meant = self
            .meant
            .get_mut(&id)
            .expect("a transaction the run opened");
        assert_eq!(meant.end, None, "transaction {id} ended twice");
        assert!(
            !meant.read,
            "transaction {id} ended after a read retired it"
        );
        meant.end = Some(end);
    }

    fn nothing_is_pending(&self, what: &str) {
        assert_eq!(self.overlay.pending(), 0, "{what}: a change left pending");
        assert_eq!(self.overlay.txns(), 0, "{what}: a transaction left pending");
        assert_eq!(
            self.overlay.state_rows(),
            0,
            "{what}: the overlay still holds state"
        );
        assert!(
            self.pending.is_empty(),
            "{what}: the model still means a change"
        );
    }

    /// Claim 3: every transaction the run opened ended exactly once —
    /// confirmed, superseded, rolled back, or retired by a whole read.
    /// A transaction with no end is one nothing retired, which is the
    /// leak a transaction can newly have.
    fn every_transaction_ended(&self) {
        for (id, meant) in &self.meant {
            assert!(
                meant.end.is_some() || meant.read,
                "transaction {id} never ended: {meant:?}"
            );
            assert!(
                meant.keys.is_empty(),
                "transaction {id} ended holding rows: {meant:?}"
            );
        }
        assert!(
            self.meant.len() >= 3,
            "the run opened too few transactions to mean anything"
        );
    }
}

// ----------------------------------------------------------------- claim 1

/// The law: the overlaid view is what a recompute of the same pending set
/// would show, at every step of a sequence that mixes all three outcomes.
#[test]
fn an_overlaid_view_is_what_a_recompute_of_the_pending_set_would_show() {
    let mut run = Run::new(6);

    // A pending deletion is visible at once.
    run.propose_delete(2);
    assert!(!run.view.contains_key(&2), "the row is gone from the view");
    assert!(
        run.confirmed.contains_key(&2),
        "and still in the collection"
    );

    // It lands: the authoritative departure agrees with what is shown.
    assert_eq!(run.authoritative(2, None).row, Some(Outcome::Confirmed));

    // A pending deletion a newer authoritative value beats.
    run.propose_delete(3);
    assert_eq!(
        run.authoritative(3, Some(row(3, " (edited elsewhere)")))
            .row,
        Some(Outcome::Superseded)
    );
    assert_eq!(
        run.view.get(&3),
        Some(&row(3, " (edited elsewhere)")),
        "the authoritative value won"
    );

    // A pending deletion whose write failed.
    run.propose_delete(4);
    run.fail(4);
    assert_eq!(run.view.get(&4), Some(&row(4, "")), "the row came back");

    // A pending edit, confirmed, superseded and rolled back in turn.
    run.propose_edit(0, " (mine)");
    assert_eq!(
        run.authoritative(0, Some(row(0, " (mine)"))).row,
        Some(Outcome::Confirmed)
    );
    run.propose_edit(1, " (mine)");
    assert_eq!(
        run.authoritative(1, Some(row(1, " (theirs)"))).row,
        Some(Outcome::Superseded)
    );
    run.propose_edit(5, " (mine)");
    run.fail(5);
    assert_eq!(run.view.get(&5), Some(&row(5, "")));

    // A change on a key nothing is pending on goes through untouched, so
    // a consumer can route every authoritative change through the layer.
    let answer = run.authoritative(1, Some(row(1, " (later)")));
    assert_eq!(answer.row, None);
    assert_eq!(answer.txn, None);
    run.nothing_is_pending("the end of the run");
}

/// The same law through a transaction: three rows changed as one, then
/// answered one at a time, with the view checked against a recompute
/// after every step.
#[test]
fn an_overlaid_view_is_a_recompute_while_a_transaction_is_answered() {
    let mut run = Run::new(8);

    let (id, published) = run.transact(vec![
        (1, Shown::Gone),
        (2, Shown::Row(row(2, " (mine)"))),
        (5, Shown::Gone),
    ]);
    assert_eq!(published, 3, "one batch, one delta per row changed");
    assert_eq!(run.overlay.pending(), 3);
    assert_eq!(run.overlay.txns(), 1, "and one transaction holding them");

    // Answered out of order, and one of them by something else entirely.
    assert_eq!(run.authoritative(5, None).txn, None);
    assert_eq!(
        run.authoritative(2, Some(row(2, " (theirs)"))).row,
        Some(Outcome::Superseded)
    );
    let last = run.authoritative(1, None);
    assert_eq!(last.row, Some(Outcome::Confirmed));
    assert_eq!(
        last.txn,
        Some(End::Superseded),
        "one row disagreed, so the transaction did"
    );
    assert_eq!(run.meant[&id].end, Some(End::Superseded));
    run.nothing_is_pending("every row answered");
    assert_eq!(
        run.view, run.confirmed,
        "with nothing pending the view is the collection"
    );
}

/// A failure is an **exact** undo: the view is the one it was before the
/// proposal, value for value, not merely a view with the row back.
#[test]
fn a_failed_write_is_an_exact_undo() {
    let mut run = Run::new(5);
    let before = run.view.clone();

    run.propose_delete(3);
    assert_ne!(run.view, before, "the proposal really changed the view");
    run.fail(3);
    assert_eq!(run.view, before, "and the failure put it back exactly");

    // An edit, too: the undo restores the value, not just the key.
    run.propose_edit(1, " (half-written)");
    run.fail(1);
    assert_eq!(run.view, before);
    run.nothing_is_pending("after two rollbacks");
}

/// A confirmation that agrees publishes **nothing**: the pending row and
/// the authoritative one are the same row, so there is no change to make
/// and no row for a consumer to repaint.
#[test]
fn a_confirmation_that_agrees_changes_nothing_in_the_view() {
    let mut overlay: Overlay<Key, Row> = Overlay::new();
    let (_, batch) = overlay.propose(7, Some(row(7, "")), Shown::Gone).unwrap();
    assert_eq!(batch.len(), 1, "the proposal took the row out of the view");

    let (answer, batch) = overlay.confirmed(7, Some(row(7, "")), None).unwrap();
    assert_eq!(answer.row, Some(Outcome::Confirmed));
    assert_eq!(
        answer.txn,
        Some(End::Confirmed),
        "and so did its transaction"
    );
    assert!(
        batch.is_empty(),
        "a confirmation is a no-op in the view: {batch:?}"
    );

    // And an edit confirmed to exactly the pending value.
    let (_, batch) = overlay
        .propose(8, Some(row(8, "")), Shown::Row(row(8, " (mine)")))
        .unwrap();
    assert_eq!(batch.len(), 1);
    let (answer, batch) = overlay
        .confirmed(8, Some(row(8, "")), Some(row(8, " (mine)")))
        .unwrap();
    assert_eq!(answer.row, Some(Outcome::Confirmed));
    assert!(batch.is_empty(), "no repaint of a row that did not move");
}

/// A confirmation that disagrees is a supersession, and says so: the
/// caller that showed the user a pending change needs to know the
/// collection decided otherwise.
#[test]
fn a_confirmation_that_disagrees_is_a_supersession() {
    let mut overlay: Overlay<Key, Row> = Overlay::new();
    overlay
        .propose(1, Some(row(1, "")), Shown::Gone)
        .expect("a proposal");
    let (answer, batch) = overlay
        .confirmed(1, Some(row(1, "")), Some(row(1, " (someone else's edit)")))
        .unwrap();
    assert_eq!(
        answer.row,
        Some(Outcome::Superseded),
        "the collection did not do what the view was showing"
    );
    assert_eq!(answer.txn, Some(End::Superseded));
    assert_eq!(batch.len(), 1, "and the view is put right");
    assert_eq!(
        batch.iter().next().unwrap().new.as_deref(),
        Some("post 1 (someone else's edit)")
    );
}

// ----------------------------------------------------------------- claim 2

/// Law (d) in the overlay's terms: a run of writes and outcomes leaves
/// **nothing pending**. Every path that can retire a change is driven,
/// including the two that retire one nobody asked about: a whole read,
/// and an authoritative change that disagrees.
#[test]
fn nothing_is_left_pending_after_a_run_of_writes_and_outcomes() {
    let mut run = Run::new(8);

    run.propose_delete(0);
    run.authoritative(0, None); // confirmed
    run.propose_delete(1);
    run.authoritative(1, Some(row(1, " (moved)"))); // superseded
    run.propose_delete(2);
    run.fail(2); // rolled back
    run.propose_edit(3, " (mine)");
    run.authoritative(3, Some(row(3, " (mine)"))); // confirmed
    run.propose_edit(4, " (mine)");
    run.fail(4); // rolled back
    run.nothing_is_pending("every write answered");

    // A late outcome on a change already retired is not a second
    // retirement, and does not disturb the view.
    let before = run.view.clone();
    run.fail(0);
    run.fail(3);
    assert_eq!(run.view, before, "a stale outcome changed the view");
    run.nothing_is_pending("after two stale outcomes");

    // A whole read of the authoritative collection retires what is
    // pending, because it is every authoritative value arriving at once.
    run.propose_delete(5);
    run.propose_edit(6, " (mine)");
    assert_eq!(run.overlay.pending(), 2);
    assert_eq!(run.forget(), 2, "a whole read retires both");
    run.nothing_is_pending("after a whole read");
    run.every_transaction_ended();
}

/// A second change on a key that already has one pending is refused.
/// That is what makes each pending change's outcome exactly one of the
/// three: with two live on a key, one outcome would have to retire a
/// change it was not about, or leave it to leak.
#[test]
fn a_second_change_on_one_key_is_refused() {
    let mut overlay: Overlay<Key, Row> = Overlay::new();
    overlay.propose(1, Some(row(1, "")), Shown::Gone).unwrap();
    assert!(matches!(
        overlay.propose(1, Some(row(1, "")), Shown::Row(row(1, " (again)"))),
        Err(Drift::AlreadyPending(1))
    ));
    assert_eq!(overlay.pending(), 1, "and the first one is untouched");
}

// ----------------------------------------------------------------- claim 3

/// Claim 3: every transaction of a run ends, exactly once, and the run
/// drives every path that can end one — including a rollback that comes
/// after one row was already answered, a stale rollback that must not end
/// one twice, and a whole read.
#[test]
fn nothing_is_left_pending_after_a_run_of_transactions_and_outcomes() {
    let mut run = Run::new(12);

    // Confirmed as a unit.
    let a = run.transact(vec![(0, Shown::Gone), (1, Shown::Gone)]).0;
    run.authoritative(0, None);
    run.authoritative(1, None);
    assert_eq!(run.meant[&a].end, Some(End::Confirmed));
    run.nothing_is_pending("a transaction confirmed");

    // Superseded, because one row of it disagreed.
    let b = run
        .transact(vec![(2, Shown::Gone), (3, Shown::Row(row(3, " (mine)")))])
        .0;
    run.authoritative(2, Some(row(2, " (moved)")));
    assert_eq!(run.overlay.txns(), 1, "one row answered is not the end");
    run.authoritative(3, Some(row(3, " (mine)")));
    assert_eq!(run.meant[&b].end, Some(End::Superseded));

    // Rolled back after one row was already answered: the transaction
    // ends once, and the row the collection answered stays answered.
    let c = run
        .transact(vec![(4, Shown::Gone), (5, Shown::Gone), (6, Shown::Gone)])
        .0;
    run.authoritative(4, None);
    assert_eq!(run.fail(5), 2, "the undo put back the two rows still held");
    assert_eq!(run.meant[&c].end, Some(End::RolledBack));
    run.nothing_is_pending("after a rollback");

    // Stale outcomes: neither ends a transaction a second time (the model
    // asserts that inside `fail`), and neither disturbs the view.
    let before = run.view.clone();
    run.fail(4);
    run.fail(0);
    run.fail(5);
    assert_eq!(run.view, before, "a stale rollback changed the view");

    // A whole read ends what is left of a transaction nothing answered.
    run.transact(vec![(7, Shown::Gone), (8, Shown::Gone)]);
    assert_eq!(run.overlay.txns(), 1);
    assert_eq!(run.forget(), 2, "a whole read retires both rows");
    run.nothing_is_pending("after a whole read");
    run.every_transaction_ended();
}

/// A transaction over a key that already has a change pending is refused
/// **whole**: not one of its rows lands, so there is nothing for a
/// consumer to apply and nothing for the layer to hold.
///
/// This is where the one-key rule from claim 2 goes when a transaction
/// has several: a second transaction on one key cannot be let through
/// quietly, because one row's outcome would then have to retire a change
/// it was not about.
#[test]
fn a_second_transaction_on_one_key_is_refused_whole() {
    let mut overlay: Overlay<Key, Row> = Overlay::new();
    let (_, batch) = overlay.propose(1, Some(row(1, "")), Shown::Gone).unwrap();
    assert_eq!(batch.len(), 1);
    let held = overlay.state_rows();

    let refused = overlay.transact(vec![
        Ask::new(2, Some(row(2, "")), Shown::Gone),
        Ask::new(1, Some(row(1, "")), Shown::Gone),
        Ask::new(3, Some(row(3, "")), Shown::Gone),
    ]);
    assert!(
        matches!(refused, Err(Drift::AlreadyPending(1))),
        "a transaction over a pending key was not refused: {refused:?}"
    );
    assert_eq!(overlay.pending(), 1, "a refused transaction left a change");
    assert!(!overlay.is_pending(&2), "and row 2 of it went pending");
    assert_eq!(overlay.txns(), 1, "and a transaction behind it");
    assert_eq!(overlay.state_rows(), held, "and rows in the layer");

    // A key named twice in one transaction is the same refusal: the
    // second ask on it would collide with the first.
    let twice = overlay.transact(vec![
        Ask::new(4, Some(row(4, "")), Shown::Gone),
        Ask::new(4, Some(row(4, "")), Shown::Row(row(4, " (again)"))),
    ]);
    assert!(
        matches!(twice, Err(Drift::AlreadyPending(4))),
        "a key named twice was not refused: {twice:?}"
    );
    assert_eq!(overlay.pending(), 1);
    assert_eq!(overlay.state_rows(), held);
}

/// A transaction of one change is a proposal: same ticket, same batch,
/// same end. The one-key door is the transaction door with one ask, so
/// there is no second path to keep in step.
#[test]
fn a_transaction_of_one_change_is_a_proposal() {
    let mut one: Overlay<Key, Row> = Overlay::new();
    let (ticket, direct) = one.propose(3, Some(row(3, "")), Shown::Gone).unwrap();

    let mut many: Overlay<Key, Row> = Overlay::new();
    let (txn, through) = many
        .transact(vec![Ask::new(3, Some(row(3, "")), Shown::Gone)])
        .unwrap();

    assert_eq!(direct, through, "the two doors published different batches");
    assert_eq!(txn.keys(), [3]);
    let only = txn.tickets().next().expect("one ask, one ticket");
    assert_eq!(only.key(), ticket.key());
    assert_eq!(one.pending(), many.pending());
    assert_eq!(one.txns(), 1, "a proposal is a transaction of one");
    assert_eq!(many.pending_in(&txn), 1, "one row of it is pending");
    assert_eq!(one.state_rows(), many.state_rows());

    // And it rolls back the same way, through either handle.
    let (end, undo_one) = one.rolled_back(&ticket).unwrap();
    let (end_many, undo_many) = many.rolled_back(&only).unwrap();
    assert_eq!(end, Some(End::RolledBack));
    assert_eq!(end, end_many);
    assert_eq!(undo_one, undo_many);
    assert_eq!(many.pending_in(&txn), 0, "and nothing of it is left");
    assert_eq!(one.state_rows(), 0);
    assert_eq!(many.state_rows(), 0);
}

// ----------------------------------------------------------------- claim 4

/// Claim 4: a rollback restores every row the transaction still holds, to
/// the value it had, in **one** batch — so a consumer never applies half
/// an undo.
#[test]
fn a_rolled_back_transaction_puts_back_every_row_it_still_holds() {
    let mut run = Run::new(7);
    let before = run.view.clone();

    let (_, published) = run.transact(vec![
        (1, Shown::Gone),
        (2, Shown::Row(row(2, " (half-written)"))),
        (4, Shown::Gone),
    ]);
    assert_eq!(published, 3);
    assert_ne!(run.view, before, "the transaction really changed the view");

    // Any one of its tickets says the transaction failed, and the whole
    // of it goes back in one batch.
    assert_eq!(run.fail(2), 3, "the undo was not one batch of three rows");
    assert_eq!(
        run.view, before,
        "the rollback did not put every row back exactly"
    );
    run.nothing_is_pending("after the rollback");
}

/// Claim 4's hard half, and the decision the module docs argue for: a row
/// the collection has already answered is **not** restored by the
/// rollback. Restoring it would put back a value nothing holds any more.
#[test]
fn a_rollback_after_a_partial_answer_restores_only_what_is_still_pending() {
    let mut run = Run::new(7);
    let before = run.view.clone();

    run.transact(vec![(1, Shown::Gone), (2, Shown::Gone), (3, Shown::Gone)]);
    // Row 2's write landed, and the collection says so.
    assert_eq!(run.authoritative(2, None).row, Some(Outcome::Confirmed));
    // Then another of the transaction's writes failed.
    assert_eq!(run.fail(1), 2, "the undo is of the two rows still held");

    let mut want = before.clone();
    want.remove(&2);
    assert_eq!(
        run.view, want,
        "the rollback either kept a row out or put back one the collection has not got"
    );
    run.nothing_is_pending("after a partial answer and a rollback");
}

/// The answers can arrive in any order, and nothing depends on it: each
/// row settles against the collection on its own, so every order leaves
/// the same view, the same end and nothing pending.
#[test]
fn answers_in_any_order_leave_the_same_view_and_the_same_end() {
    let mut views = Vec::new();
    for order in [[1u32, 2, 3], [3, 1, 2], [2, 3, 1]] {
        let mut run = Run::new(6);
        let id = run
            .transact(vec![
                (1, Shown::Gone),
                (2, Shown::Row(row(2, " (mine)"))),
                (3, Shown::Gone),
            ])
            .0;
        for key in order {
            // What the collection ends up saying is the same in every
            // order; only the order it says it in changes.
            let new = match key {
                2 => Some(row(2, " (theirs)")),
                _ => None,
            };
            run.authoritative(key, new);
        }
        assert_eq!(
            run.meant[&id].end,
            Some(End::Superseded),
            "order {order:?}: the end depended on the order"
        );
        run.nothing_is_pending(&format!("order {order:?}"));
        views.push(run.view.clone());
    }
    assert_eq!(views[0], views[1], "the view depended on the order");
    assert_eq!(views[1], views[2], "the view depended on the order");
}

/// The same laws over short random runs of transactions: the directed
/// cases above are the ones worth naming, and a small search is what
/// finds the interleaving nobody thought of. Deliberately modest — a few
/// dozen short runs, no proptest and no window — because a large
/// generated suite in this workspace has hung a platform's whole test
/// binary.
#[test]
fn short_random_runs_agree_with_a_recompute_and_leave_nothing_pending() {
    // A plain linear congruential generator: the runs are the same on
    // every machine and in every order, so a failure can be reproduced
    // from the seed printed with it.
    let mut state: u64 = 0x5DEE_CE66_D123_4567;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as u32
    };

    for seed in 0..48u32 {
        let mut run = Run::new(6);
        for step in 0..24 {
            let key = next() % 6;
            match next() % 6 {
                0 if !run.overlay.is_pending(&key) => run.propose_delete(key),
                1 if !run.overlay.is_pending(&key) => run.propose_edit(key, " (mine)"),
                2 => {
                    // A transaction over up to three free rows.
                    let asks: Vec<(Key, Shown<Row>)> = (0..6)
                        .map(|k| (key + k) % 6)
                        .filter(|k| !run.overlay.is_pending(k))
                        .take(1 + (next() % 3) as usize)
                        .map(|k| {
                            if next() % 2 == 0 {
                                (k, Shown::Gone)
                            } else {
                                (k, Shown::Row(row(k, " (ours)")))
                            }
                        })
                        .collect();
                    if !asks.is_empty() {
                        run.transact(asks);
                    }
                }
                3 => {
                    run.authoritative(key, Some(row(key, " (pulled)")));
                }
                4 => {
                    run.authoritative(key, None);
                }
                _ => {
                    run.fail(key);
                }
            }
            assert!(
                run.overlay.state_rows() <= 6 * run.overlay.pending(),
                "seed {seed} step {step}: the overlay holds more than the pending set"
            );
        }
        // Answer every write still out, then there must be nothing left.
        for key in 0..6 {
            run.fail(key);
        }
        run.nothing_is_pending(&format!("seed {seed}"));
        run.every_transaction_ended();
    }
}

// ----------------------------------------------------------------- claim 5

/// A row of the collection the work test lays a view over: its number,
/// which the index sorts by, and its text.
type Post = (Key, String);

/// Showing a pending change costs the change, not the collection: one
/// propose / confirm / propose / roll-back cycle over a view of a hundred
/// rows and one of two and a half thousand.
///
/// Three figures, about three things. The overlay's and the index's own
/// [`crate::work::Work`] are each counted **inside** the operator that
/// does the filing, and both are flat: the overlay holds only the pending
/// set, and a step of the index costs the change. The third figure comes
/// from [`Counted`], inside the key type, which is what a step walking
/// the collection while reporting one row touched could not hide; it is
/// bounded per bit of collection size rather than by a constant, because
/// the ordered index below is `O(log n)` by nature
/// (`skills/work-counting`).
///
/// What none of the three covers: a sorted `Vec`'s insert shifts its tail
/// with a `memmove`, which neither compares nor clones, so the index's
/// element moves are in no figure here — [`Ordered`]'s own docs say so
/// and nothing below claims otherwise.
#[test]
fn showing_a_pending_change_costs_the_change_and_not_the_collection() {
    let mut overlay_work = Vec::new();
    let mut index_work = Vec::new();
    let mut per_bit = Vec::new();
    for rows in [100u32, 2500u32] {
        let tally = Tally::new();
        let key = |n: u32| Counted::new(n, &tally);
        let mut overlay: Overlay<Counted<Key>, Post> = Overlay::new();
        let mut index = index_of(rows, &tally);

        let overlay_before = overlay.work().rows();
        let index_before = index.work().rows();
        tally.reset();

        // One row deleted optimistically and confirmed.
        let (_, batch) = overlay
            .propose(key(7), Some((7, row(7, ""))), Shown::Gone)
            .expect("a proposal");
        index.step(&batch).expect("the view's own change");
        let (_, batch) = overlay
            .confirmed(key(7), Some((7, row(7, ""))), None)
            .expect("the authoritative departure");
        index.step(&batch).expect("a confirmation changes nothing");
        // And one edited optimistically, whose write then failed.
        let (ticket, batch) = overlay
            .propose(
                key(9),
                Some((9, row(9, ""))),
                Shown::Row((9, row(9, " (mine)"))),
            )
            .expect("a proposal");
        index.step(&batch).expect("the view's own change");
        let (_, batch) = overlay.rolled_back(&ticket).expect("a rollback");
        index.step(&batch).expect("an exact undo");

        overlay_work.push(overlay.work().rows() - overlay_before);
        index_work.push(index.work().rows() - index_before);
        // Per bit of collection size, as the oracle's own work tests do
        // it (`tests/oracle/work_tests.rs`): integer, so the figure reads
        // the same everywhere.
        let bits = u64::from(rows.ilog2()) + 1;
        per_bit.push((tally.compares() + tally.clones()) / bits);

        assert_eq!(overlay.pending(), 0, "nothing left pending");
        assert_eq!(overlay.state_rows(), 0);
        assert_eq!(
            index.len(),
            rows as usize - 1,
            "one row deleted, one edit undone"
        );
    }
    eprintln!(
        "one optimistic cycle: overlay rows {overlay_work:?} · index rows {index_work:?} \
         · compares+clones per bit {per_bit:?}"
    );
    assert_eq!(
        overlay_work[0], overlay_work[1],
        "the overlay's work grew with the collection: {overlay_work:?}"
    );
    assert_eq!(
        index_work[0], index_work[1],
        "and so did the index's: {index_work:?}"
    );
    assert!(
        per_bit[1] <= per_bit[0] * 2,
        "the cycle is scanning the collection: {per_bit:?} per bit"
    );
}

/// Claim 5: a transaction costs its **changes**. Three figures again, and
/// the two things they say:
///
/// - over a hundred rows and two and a half thousand, the same work: the
///   overlay holds the pending set, so nothing it does grows with the
///   collection;
/// - a transaction of three changes costs about three times one of one,
///   and nothing like the collection — which is what says the ledger is
///   not walked per change.
///
/// Counted inside [`Ordered`] and inside the key type ([`Counted`]), as
/// the test above; the overlay's own [`crate::work::Work`] is its account
/// of itself and is printed beside them rather than relied on.
#[test]
fn a_transaction_costs_its_changes_and_not_the_collection() {
    let mut three_work = Vec::new();
    let mut one_work = Vec::new();
    let mut per_bit = Vec::new();
    for rows in [100u32, 2500u32] {
        let tally = Tally::new();
        let key = |n: u32| Counted::new(n, &tally);
        let held = |n: u32| Some((n, row(n, "")));
        let mut overlay: Overlay<Counted<Key>, Post> = Overlay::new();
        let mut index = index_of(rows, &tally);
        tally.reset();

        // One transaction over three rows, one row answered by the
        // collection, then the transaction rolled back.
        let before = overlay.work().rows();
        let (txn, batch) = overlay
            .transact(vec![
                Ask::new(key(7), held(7), Shown::Gone),
                Ask::new(key(9), held(9), Shown::Row((9, row(9, " (mine)")))),
                Ask::new(key(11), held(11), Shown::Gone),
            ])
            .expect("three free rows take a transaction");
        assert_eq!(batch.len(), 3, "one batch, three rows");
        assert_eq!(overlay.pending_in(&txn), 3);
        index.step(&batch).expect("the view's own change");
        let (_, batch) = overlay
            .confirmed(key(9), held(9), Some((9, row(9, " (mine)"))))
            .expect("the authoritative edit");
        assert!(batch.is_empty(), "a confirmation moved a row");
        assert_eq!(
            overlay.pending_in(&txn),
            2,
            "one row answered, two still pending"
        );
        let ticket = txn.tickets().next().expect("a ticket per row");
        let (_, batch) = overlay.rolled_back(&ticket).expect("a rollback");
        assert_eq!(batch.len(), 2, "the undo is of the two rows still held");
        index.step(&batch).expect("an exact undo");
        three_work.push(overlay.work().rows() - before);
        assert_eq!(overlay.state_rows(), 0, "nothing left pending");

        // One change through the same doors, for the shape of the figure:
        // three changes must cost about three of these, not the
        // collection.
        let before = overlay.work().rows();
        let (txn, batch) = overlay
            .transact(vec![Ask::new(key(13), held(13), Shown::Gone)])
            .expect("a transaction of one");
        index.step(&batch).expect("the view's own change");
        let (_, batch) = overlay
            .rolled_back(&txn.tickets().next().expect("its ticket"))
            .expect("a rollback");
        index.step(&batch).expect("an exact undo");
        one_work.push(overlay.work().rows() - before);

        let bits = u64::from(rows.ilog2()) + 1;
        per_bit.push((tally.compares() + tally.clones()) / bits);
        assert_eq!(overlay.state_rows(), 0);
        assert_eq!(index.len(), rows as usize, "every row came back");
    }
    eprintln!(
        "a transaction of three: overlay rows {three_work:?} · of one {one_work:?} \
         · compares+clones per bit {per_bit:?}"
    );
    assert_eq!(
        three_work[0], three_work[1],
        "a transaction's work grew with the collection: {three_work:?}"
    );
    assert_eq!(
        one_work[0], one_work[1],
        "and so did a one-row transaction's: {one_work:?}"
    );
    assert!(
        three_work[0] <= 4 * one_work[0],
        "three changes cost more than three: {three_work:?} against {one_work:?}"
    );
    assert!(
        per_bit[1] <= per_bit[0] * 2,
        "the transaction is scanning the collection: {per_bit:?} per bit"
    );
}

/// The index the work tests lay a view over: posts in number order, with
/// a key that counts what is done to it.
type Index = Ordered<Counted<Key>, Post, Counted<Key>, Box<dyn Fn(&Post) -> Counted<Key>>>;

/// An ordered index of `rows` posts, filed one arrival at a time, with
/// every comparison and clone of a key counted into `tally`. The priming
/// read costs the collection once and is the figure the work tests are
/// not about.
fn index_of(rows: Key, tally: &std::rc::Rc<Tally>) -> Index {
    let sort_by = {
        let tally = tally.clone();
        Box::new(move |post: &Post| Counted::new(post.0, &tally))
            as Box<dyn Fn(&Post) -> Counted<Key>>
    };
    let mut index = Ordered::new(sort_by);
    for n in 0..rows {
        index
            .step(&Batch::from_deltas(vec![Delta::arrive(
                Counted::new(n, tally),
                (n, row(n, "")),
            )]))
            .expect("one arrival per key");
    }
    index
}
