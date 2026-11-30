//! --- optimistic overlay --- The overlay against a from-scratch
//! recompute, and against the leak law (d).
//!
//! Three claims, and they fail for different reasons:
//!
//! 1. **The overlaid view is the view.** What the overlay published,
//!    applied to a map, is what a recompute of "the confirmed collection
//!    with the pending set laid over it" answers — after *every* step of
//!    a sequence that mixes confirmations, supersessions and failures.
//!    The model ([`Run::recompute`]) names nothing from
//!    [`crate::overlay`]: it folds two plain maps the test itself keeps.
//! 2. **Reconciliation is total.** Every pending change ends confirmed,
//!    superseded or rolled back, and a run that ends with every write
//!    answered leaves nothing pending and no state held. This is law (d)
//!    in the overlay's terms, and it is the claim the first one cannot
//!    see: an overlay that published the right rows for ever while a
//!    retired change sat in its ledger would pass (1) every time.
//! 3. **Showing a pending change costs the change.** The overlay holds
//!    the pending set and nothing else, so one pending change costs the
//!    same over a view of a hundred rows and one of two and a half
//!    thousand. Counted inside the structures that do the work
//!    ([`Counted`], whose `Ord` and `Clone` bump a shared [`Tally`]), not
//!    reported by the overlay about itself.

use std::collections::BTreeMap;

use crate::delta::{Batch, Delta};
use crate::ops::Ordered;
use crate::overlay::{Drift, Outcome, Overlay, Shown, Ticket};
use crate::work::{Counted, Tally};

type Key = u32;
type Row = String;

fn row(n: u32, mark: &str) -> Row {
    format!("post {n}{mark}")
}

/// One run of the overlay, with the two maps the model keeps beside it.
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

    fn propose(&mut self, key: Key, want: Shown<Row>) {
        let held = self.confirmed.get(&key).cloned();
        let (ticket, batch) = self
            .overlay
            .propose(key, held, want.clone())
            .expect("a key with nothing pending takes a proposal");
        self.pending.insert(key, want);
        self.tickets.insert(key, ticket);
        self.apply(batch, "a proposal");
        self.check("a proposal");
    }

    /// The authoritative collection moved: `key` is now `new`. Retires
    /// whatever was pending on that key, whether or not it agrees.
    fn authoritative(&mut self, key: Key, new: Option<Row>) -> Option<Outcome> {
        let old = self.confirmed.get(&key).cloned();
        let (outcome, batch) = self
            .overlay
            .confirmed(key, old, new.clone())
            .expect("a change the overlay can read");
        match new {
            Some(value) => self.confirmed.insert(key, value),
            None => self.confirmed.remove(&key),
        };
        self.pending.remove(&key);
        self.apply(batch, "an authoritative change");
        self.check("an authoritative change");
        outcome
    }

    /// The write failed.
    fn fail(&mut self, key: Key) {
        let Some(ticket) = self.tickets.get(&key).cloned() else {
            return;
        };
        let live = self.overlay.is_live(&ticket);
        let batch = self.overlay.rolled_back(&ticket).expect("a rollback");
        if live {
            self.pending.remove(&key);
        }
        self.apply(batch, "a failed write");
        self.check("a failed write");
    }

    fn nothing_is_pending(&self, what: &str) {
        assert_eq!(self.overlay.pending(), 0, "{what}: a change left pending");
        assert_eq!(
            self.overlay.state_rows(),
            0,
            "{what}: the overlay still holds state"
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
    assert_eq!(run.authoritative(2, None), Some(Outcome::Confirmed));

    // A pending deletion a newer authoritative value beats.
    run.propose_delete(3);
    assert_eq!(
        run.authoritative(3, Some(row(3, " (edited elsewhere)"))),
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
        run.authoritative(0, Some(row(0, " (mine)"))),
        Some(Outcome::Confirmed)
    );
    run.propose_edit(1, " (mine)");
    assert_eq!(
        run.authoritative(1, Some(row(1, " (theirs)"))),
        Some(Outcome::Superseded)
    );
    run.propose_edit(5, " (mine)");
    run.fail(5);
    assert_eq!(run.view.get(&5), Some(&row(5, "")));

    // A change on a key nothing is pending on goes through untouched, so
    // a consumer can route every authoritative change through the layer.
    assert_eq!(run.authoritative(1, Some(row(1, " (later)"))), None);
    run.nothing_is_pending("the end of the run");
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

    let (outcome, batch) = overlay.confirmed(7, Some(row(7, "")), None).unwrap();
    assert_eq!(outcome, Some(Outcome::Confirmed));
    assert!(
        batch.is_empty(),
        "a confirmation is a no-op in the view: {batch:?}"
    );

    // And an edit confirmed to exactly the pending value.
    let (_, batch) = overlay
        .propose(8, Some(row(8, "")), Shown::Row(row(8, " (mine)")))
        .unwrap();
    assert_eq!(batch.len(), 1);
    let (outcome, batch) = overlay
        .confirmed(8, Some(row(8, "")), Some(row(8, " (mine)")))
        .unwrap();
    assert_eq!(outcome, Some(Outcome::Confirmed));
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
    let (outcome, batch) = overlay
        .confirmed(1, Some(row(1, "")), Some(row(1, " (someone else's edit)")))
        .unwrap();
    assert_eq!(
        outcome,
        Some(Outcome::Superseded),
        "the collection did not do what the view was showing"
    );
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
    assert_eq!(run.overlay.forget(), 2, "a whole read retires both");
    run.nothing_is_pending("after a whole read");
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

/// The same laws over short random runs: the directed cases above are the
/// ones worth naming, and a small search is what finds the interleaving
/// nobody thought of. Deliberately modest — a few dozen short runs, no
/// proptest and no window — because a large generated suite in this
/// workspace has hung a platform's whole test binary.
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
        let mut run = Run::new(5);
        for step in 0..24 {
            let key = next() % 5;
            match next() % 5 {
                0 if !run.overlay.is_pending(&key) => run.propose_delete(key),
                1 if !run.overlay.is_pending(&key) => run.propose_edit(key, " (mine)"),
                2 => {
                    run.authoritative(key, Some(row(key, " (pulled)")));
                }
                3 => {
                    run.authoritative(key, None);
                }
                _ => run.fail(key),
            }
            assert!(
                run.overlay.state_rows() <= 4 * run.overlay.pending(),
                "seed {seed} step {step}: the overlay holds more than the pending set"
            );
        }
        // Answer every write still out, then there must be nothing left.
        for key in 0..5 {
            run.fail(key);
        }
        run.nothing_is_pending(&format!("seed {seed}"));
    }
}

// ----------------------------------------------------------------- claim 3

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
        let sort_by = {
            let tally = tally.clone();
            Box::new(move |post: &Post| Counted::new(post.0, &tally))
                as Box<dyn Fn(&Post) -> Counted<Key>>
        };
        let mut overlay: Overlay<Counted<Key>, Post> = Overlay::new();
        let mut index: Ordered<Counted<Key>, Post, Counted<Key>, _> = Ordered::new(sort_by);

        // Primed from one whole read, which costs the collection once and
        // is the figure this test is not about.
        for n in 0..rows {
            index
                .step(&Batch::from_deltas(vec![Delta::arrive(
                    key(n),
                    (n, row(n, "")),
                )]))
                .expect("one arrival per key");
        }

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
        let batch = overlay.rolled_back(&ticket).expect("a rollback");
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
