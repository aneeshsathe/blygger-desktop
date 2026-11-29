//! --- reading cadence --- e2e: the owner's own moves arm the Background
//! lens where they are made.
//!
//! Burrow reads the studio's Background lens (`GET
//! /api/reading?background=true`) only when something it is worked out from
//! has been *shown* to move. The cheap oracle is `GET
//! /api/reading/imported`, which a studio short-circuits on a 304, so
//! watching with it costs the blyg a counter read. But **your own posts are
//! not on that list**, while the studio's lens does hold them, and nothing
//! on that list shows a placement or a rule either. So every owner write
//! the lens's reasons follow says so where it is made
//! (`Engine::lens_moved`) and the next pull settles it.
//!
//! Each of those routes is newer than contract 5.0.0, which is what the
//! in-process mock validates against, so it refuses their bodies: the mock
//! can't reach them (see `crates/blyg-core/tests/it/reading_cadence.rs`,
//! which tests the discovery half against it). These run against a real
//! studio and count what Burrow asks of it, through the logging [`Proxy`].
//!
//! **A control backend.** Counting the armed backend's reads alone would
//! pass for the wrong reason if the write happened to move something the
//! cheap read *can* see. So every test runs a second backend of its own,
//! which makes no write and pulls over the same change: its count is what
//! discovery alone sees. `(1, 0)` is arming; `(1, 1)` says the write is
//! discoverable anyway and arming only makes it immediate.
//!
//! **Why each test seeds an imported post.** The head probe is a probe only
//! once the reading-list walk has a head mark to probe against
//! (`sync::walk::start`: `moved && gap_open` with no mark is `Start::Whole`,
//! and a walk is a reason to read the lens of its own). The mark is the
//! newest row's `observedAt`, so a blyg with nothing imported never gets
//! one and reads its lens every pull. A test blyg starts empty, so each
//! test subscribes to a one-post feed served here first.

use std::path::Path;

use super::*;
use blyg_core::background::{LENS_QUERY, Placement};

/// Sync timings for these tests: the lens's own floor is open and the
/// safety net is an hour away, so what holds the lens read back is the
/// signal alone. (The floor is `sync::BACKGROUND_GAP` in the shipped
/// cadences, and has tests of its own.)
fn lens_opts() -> SyncOptions {
    SyncOptions {
        background_gap: Duration::ZERO,
        full_pull_every: Duration::from_secs(3600),
        full_pull_max: Duration::from_secs(3600),
        ..opts(false)
    }
}

/// A backend of its own behind a proxy that logs what it asks the blyg.
struct Watched {
    be: LiveBackend,
    proxy: Proxy,
}

impl Watched {
    fn open(dir: &Path) -> Watched {
        let e = e2e();
        let proxy = Proxy::start(&e.url);
        let be = LiveBackend::open_with(dir, &proxy.url, e.cred.clone(), lens_opts())
            .expect("open LiveBackend");
        Watched { be, proxy }
    }

    /// The requests logged since the last call.
    fn asked(&self) -> Vec<String> {
        self.proxy.take_full()
    }

    /// Pull as the worker until two pulls running leave the lens alone, so
    /// a test starts from a settled blyg and not from the first pull's
    /// safety net or an import still landing.
    fn settle(&self, what: &str) {
        let mut quiet = 0;
        for _ in 0..40 {
            let _ = self.asked();
            self.be.pull_as_worker().unwrap();
            let asked = self.asked();
            quiet = if reads(&asked).0 == 0 { quiet + 1 } else { 0 };
            if quiet == 2 {
                return;
            }
        }
        panic!(
            "the lens never settled for {what}; last pull:\n{:?}",
            self.asked()
        );
    }
}

/// `(reads of the Background lens, reads of the cheap imported list)` in
/// `asked`. A lens of several pages is one read, counted at its first page:
/// a later page carries a cursor.
fn reads(asked: &[String]) -> (usize, usize) {
    let mut lens = 0;
    let mut cheap = 0;
    for r in asked {
        if r.starts_with("GET /api/reading?") && r.contains(LENS_QUERY) {
            lens += usize::from(!r.contains("cursor="));
        } else if r.starts_with("GET /api/reading/imported") {
            cheap += 1;
        }
    }
    (lens, cheap)
}

/// One worker pull by each backend, over the same server state: `(lens
/// reads by the armed backend, lens reads by the control)`. `armed` is the
/// one that made the write.
fn pull_both(armed: &Watched, control: &Watched) -> (usize, usize) {
    let _ = armed.asked();
    let _ = control.asked();
    armed.be.pull_as_worker().unwrap();
    control.be.pull_as_worker().unwrap();
    (reads(&armed.asked()).0, reads(&control.asked()).0)
}

/// Two backends on blyg `a`, each behind its own proxy: the one under test
/// and a control that makes no write. `None` (skip) on a blyg that doesn't
/// serve the lens. Neither is settled yet: the caller seeds the reading
/// list first (see the module doc) and then calls [`ready`].
fn pair(armed_dir: &Path, control_dir: &Path) -> Option<(Watched, Watched)> {
    let armed = Watched::open(armed_dir);
    armed.be.sync_now().unwrap();
    if !armed.be.background_served() {
        eprintln!("skipped: this blyg doesn't serve the Background lens");
        return None;
    }
    Some((armed, Watched::open(control_dir)))
}

/// A one-post RSS feed served from here, for the subscription that puts a
/// row on blyg `a`'s imported reading list. `run` keeps each test's
/// subscription its own.
fn seed_feed(run: &str) -> String {
    let feeds: LiveFeeds = std::sync::Arc::new(std::sync::Mutex::new(vec![(
        "/lens.xml",
        many_rss("Lens seed", "https://lens-seed.blyg.example.com/", 1, 0),
    )]));
    format!("{}/lens.xml?run={run}", serve_live_feeds(feeds))
}

/// Both backends settled over a blyg whose reading list holds the seed
/// post, so every later pull probes the list's head instead of walking it.
fn ready(armed: &Watched, control: &Watched) {
    let e = e2e();
    let api = Api::new(&e.url, e.cred.clone());
    wait_every(
        "the seed feed's import",
        Duration::from_secs(120),
        Duration::from_millis(500),
        || !served_reading(&api).is_empty(),
    );
    armed.be.sync_now().unwrap();
    control.be.sync_now().unwrap();
    armed.settle("the backend under test");
    control.settle("the control");
}

/// Your own posts a test made, taken out of the blyg when dropped so later
/// tests don't walk a lens of many pages — the same two steps, for the same
/// reason, as `OwnPostsOut` in this directory's `background.rs`: deleted if
/// the studio lets them go, else given the owner's Foreground choice.
struct MineGone {
    api: Api,
    ids: Vec<String>,
}

impl Drop for MineGone {
    fn drop(&mut self) {
        for id in &self.ids {
            let deleted = self
                .api
                .get_item(id)
                .and_then(|w| self.api.delete_item(id, w.revision))
                .is_ok();
            if !deleted {
                let key = (SubId::from(OWN_SUBSCRIPTION), RemoteId::from(id));
                let _ = self
                    .api
                    .set_reading_placement(&key, Some(Placement::Foreground));
            }
        }
    }
}

fn mine_gone() -> MineGone {
    let e = e2e();
    MineGone {
        api: Api::new(&e.url, e.cred.clone()),
        ids: Vec::new(),
    }
}

/// A publish is the case the cheap read cannot cover: an own post's status
/// and version are what the studio's lens works its reasons out from, and
/// own posts are not on `/api/reading/imported`, so nothing short-circuited
/// shows one. The premise is checked here rather than assumed: the post the
/// test publishes is absent from the cheap list, that list's head still
/// reads as unmoved, and the control backend, which has only that list to
/// go on, doesn't read the lens over the same publish.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_publish_arms_the_lens_where_it_is_made() {
    let e = e2e();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = tag("lens-publish");
    let Some((me, other)) = pair(d1.path(), d2.path()) else {
        return;
    };
    let sub = me.be.subscribe(&seed_feed(&t), Some("Lens seed")).unwrap();
    let _unsub = Unsub(&me.be, sub.id.clone());
    ready(&me, &other);

    let mut made = mine_gone();
    let probe = Api::new(&e.url, e.cred.clone());
    let before = probe
        .reading(100, None)
        .unwrap()
        .expect("the imported list");

    let (_, sid) = published(&me.be, Kind::Fragment, &format!("{t} a new post"), None);
    made.ids.push(sid.clone());

    // The premise: the post isn't on the list the cheap read asks for, and
    // that list's first page is still the page last read there.
    let after = probe
        .reading(100, None)
        .unwrap()
        .expect("the imported list");
    assert!(
        !after.items.iter().any(|i| i.remote_id == sid),
        "your own posts are not on /api/reading/imported, which is why the \
         cheap read can't see this publish"
    );
    assert!(
        after.unchanged,
        "and the cheap read says so: the rows are the page last read \
         ({} rows before, {} after)",
        before.items.len(),
        after.items.len()
    );

    assert_eq!(
        pull_both(&me, &other),
        (1, 0),
        "the publish armed the lens where it was made, and the cheap read \
         alone (the control) had nothing to go on"
    );
}

/// A withdraw is a reason the lens always counts, and a restore moves the
/// working copy of an own post; neither shows on `/api/reading/imported`.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_withdraw_and_a_restore_arm_the_lens() {
    let e = e2e();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = tag("lens-endcap");
    let Some((me, other)) = pair(d1.path(), d2.path()) else {
        return;
    };
    let sub = me.be.subscribe(&seed_feed(&t), Some("Lens seed")).unwrap();
    let _unsub = Unsub(&me.be, sub.id.clone());
    ready(&me, &other);
    let mut made = mine_gone();

    // A post to restore, and one to withdraw. Publishing them arms the
    // lens itself, so settle again before measuring.
    let (back, back_sid) = published(&me.be, Kind::Fragment, &format!("{t} as published"), None);
    let (gone, gone_sid) = published(&me.be, Kind::Fragment, &format!("{t} to withdraw"), None);
    made.ids.push(back_sid);
    made.ids.push(gone_sid);
    me.be.save(&back, &format!("{t} edited since")).unwrap();
    me.be.sync_now().unwrap();
    me.settle("after the publishes and the edit");
    other.settle("the control, after the publishes and the edit");

    let lens_before = studio_background(&e.url).len();
    me.be.restore(&back, 1).unwrap();
    assert_eq!(
        pull_both(&me, &other),
        (1, 0),
        "a restore arms the lens; the cheap read can't see an own post change"
    );
    // The studio's own lens may or may not follow a restore (it restores
    // the working copy, not the published version), so this says what it
    // did rather than asserting either: arming when the lens didn't move
    // costs one read, while not arming when it did would leave Background
    // stale until the safety net.
    eprintln!(
        "reading cadence: the studio's lens held {lens_before} rows before the restore \
         and {} after",
        studio_background(&e.url).len()
    );

    me.be.withdraw(&gone, Some("a test withdrawing")).unwrap();
    assert_eq!(
        pull_both(&me, &other),
        (1, 0),
        "a withdraw arms the lens (withdrawn is a reason it always counts)"
    );
}

/// A placement on one row and a whole blyg sent to Background. The
/// placement is made on an own post, which is not on
/// `/api/reading/imported` at all, so the control has nothing to see.
/// Sending a whole blyg to Background is stored against the subscription,
/// so it looked as though the subscription list would show it and arming
/// would only save the wait. It doesn't: measured against studio 0.75 the
/// control reads the lens not at all, so this write too is Background's
/// only way back in step before the safety net. If a studio ever does
/// report it on a read Burrow takes as a move, the control's count here is
/// what says so.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_placement_and_a_blyg_sent_to_background_arm_the_lens() {
    let e = e2e();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = tag("lens-place");
    let Some((me, other)) = pair(d1.path(), d2.path()) else {
        return;
    };
    if !me.be.background_placing() {
        eprintln!("skipped: this sign-in may not place posts in Background");
        return;
    }
    let sub = me.be.subscribe(&seed_feed(&t), Some("Lens seed")).unwrap();
    let _unsub = Unsub(&me.be, sub.id.clone());
    ready(&me, &other);
    let mut made = mine_gone();
    let (_, sid) = published(&me.be, Kind::Fragment, &format!("{t} to place"), None);
    made.ids.push(sid.clone());
    me.settle("after the publish");
    other.settle("the control, after the publish");

    let key = (SubId::from(OWN_SUBSCRIPTION), RemoteId::from(&sid));
    me.be
        .set_reading_placement(&key, false, Some(Placement::Background))
        .unwrap();
    assert_eq!(
        pull_both(&me, &other),
        (1, 0),
        "a placement arms the lens; it is stored in the reading collection, \
         and no cheap read of ours shows it"
    );
    me.be.set_reading_placement(&key, false, None).unwrap();
    me.settle("after clearing the placement");
    other.settle("the control, after clearing the placement");

    me.be.set_blyg_background(&sub.id, true).unwrap();
    assert_eq!(
        pull_both(&me, &other),
        (1, 0),
        "a blyg sent to Background arms the lens where the write is made, \
         and the control doesn't read it: the subscription list read does \
         not report this write as a move, so arming is the only thing that \
         brings Background in step before the safety net"
    );
    me.be.set_blyg_background(&sub.id, false).unwrap();
    assert!(
        !studio_background(&e.url).contains(&key),
        "the test's own post is left unplaced"
    );
}

/// A Background rule is one of the three things the lens is worked out
/// from, and the only read that could show it is `GET /api/settings` —
/// which, on a blyg with no change counters, says nothing about the lens
/// (`validating`: `stale` is true every pull and is not read as a signal).
/// So a rule write is the case where arming is the *only* thing that brings
/// the lens back in step before the safety net.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_background_rule_arms_the_lens() {
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = tag("lens-rule");
    let Some((me, other)) = pair(d1.path(), d2.path()) else {
        return;
    };
    if !me.be.background_placing() {
        eprintln!("skipped: this sign-in may not write Background rules");
        return;
    }
    let Some(rules) = me.be.background_rules().unwrap() else {
        eprintln!("skipped: this blyg serves no Background rules");
        return;
    };
    let sub = me.be.subscribe(&seed_feed(&t), Some("Lens seed")).unwrap();
    let _unsub = Unsub(&me.be, sub.id.clone());
    ready(&me, &other);

    let was = rules.on("minor");
    let _back = RuleBack(&me.be, "minor", was);
    me.be.save_background_rule("minor", !was).unwrap();
    assert_eq!(
        pull_both(&me, &other),
        (1, 0),
        "a rule write arms the lens; nothing short-circuited shows a rule"
    );
    me.be.save_background_rule("minor", was).unwrap();
    assert_eq!(
        pull_both(&me, &other),
        (1, 0),
        "and turning it back is a write of its own"
    );
}

/// The negative case. Nothing moves on the blyg: Background pulls keep
/// watch with the read a studio short-circuits and never ask it to build
/// its lens. Both backends: neither has written anything.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_quiet_blyg_is_not_asked_to_build_its_lens() {
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let t = tag("lens-quiet");
    let Some((me, other)) = pair(d1.path(), d2.path()) else {
        return;
    };
    let sub = me.be.subscribe(&seed_feed(&t), Some("Lens seed")).unwrap();
    let _unsub = Unsub(&me.be, sub.id.clone());
    ready(&me, &other);

    let _ = me.asked();
    let _ = other.asked();
    for _ in 0..5 {
        me.be.pull_as_worker().unwrap();
        other.be.pull_as_worker().unwrap();
    }
    let (mine, theirs) = (me.asked(), other.asked());
    let (lens, cheap) = reads(&mine);
    assert_eq!(
        lens, 0,
        "a blyg with nothing new is not asked to build its lens again: the \
         read a studio doesn't short-circuit is the one to hold back.\n{mine:?}"
    );
    assert_eq!(reads(&theirs).0, 0, "{theirs:?}");
    assert!(
        cheap > 0,
        "and the read it does short-circuit is what keeps watch.\n{mine:?}"
    );
    // The premise, shown rather than assumed: this blyg is being read
    // conditionally, which is the shape where the old revision test
    // answered "moved" to everything and only the timer held the lens back.
    let changes = mine
        .iter()
        .filter(|r| r.starts_with("GET /api/changes"))
        .count();
    assert_eq!(
        changes, 0,
        "a settled pull asks for no change counters (studio 0.67+ has none, \
         and an older one is asked once).\n{mine:?}"
    );
}

/// Burrow's oracle for "the imported list moved", on a live node: the blyg
/// answers 304 to the validator, and an own publish — which moves the
/// blyg's reading collection but puts nothing on this list — is not read as
/// the list moving.
///
/// Only the 304 arm of the oracle is exercised here. The other arm, rows
/// byte-identical to the page last read, needs a validator that moves while
/// the rows don't, and a studio 0.75 answers this list with a hash of the
/// representation it served: the only part of that representation the rows
/// don't fix is the opaque `nextCursor`, so the byte comparison can only
/// ever be reached on an imported list past one page (over
/// `api::wire::IMPORTED_READING_MAX` rows) whose cursor generation moved.
/// Seeding that costs a few hundred imported posts, which
/// `reading_is_walked_only_when_reading_moves` already pays for; this test
/// says plainly that it does not.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_cheap_read_is_an_oracle_a_real_studio_answers() {
    let e = e2e();
    let probe = Api::new(&e.url, e.cred.clone());
    let first = probe
        .reading(100, None)
        .unwrap()
        .expect("the imported list");
    assert!(
        !first.unchanged,
        "the first read of a URL has no page to compare"
    );
    if probe.traffic().etags == 0 {
        eprintln!("skipped: this studio's answers carry no ETag (before 0.65)");
        return;
    }

    // Asked again with nothing moved.
    let at = probe.traffic();
    let quiet = probe
        .reading(100, None)
        .unwrap()
        .expect("the imported list");
    let quiet_cost = probe.traffic().since(&at);
    assert!(quiet.unchanged, "nothing moved, so the list did not");
    assert_eq!(
        quiet_cost.not_modified, 1,
        "and a studio 0.65+ says so with a bodyless 304"
    );
    assert_eq!(quiet_cost.body_bytes, 0, "which costs no body");

    // A move the rows don't show: the owner publishes a post of their own.
    // It joins the blyg's reading collection (the studio's lens holds own
    // posts) but not the imported list, so the validator may move under a
    // page whose rows are as they were.
    let dir = tempfile::tempdir().unwrap();
    let me = manual(dir.path());
    me.sync_now().unwrap();
    let mut made = mine_gone();
    let t = tag("lens-oracle");
    let (_, sid) = published(&me, Kind::Fragment, &format!("{t} not on the list"), None);
    made.ids.push(sid.clone());

    let at = probe.traffic();
    let after = probe
        .reading(100, None)
        .unwrap()
        .expect("the imported list");
    let cost = probe.traffic().since(&at);
    assert!(
        !after.items.iter().any(|i| i.remote_id == sid),
        "an own post is not on the imported list"
    );
    assert!(
        after.unchanged,
        "so the imported list did not move: a validator that moved under \
         rows that didn't is not the list moving"
    );
    eprintln!(
        "reading cadence: after an own publish the oracle answered on {}",
        if cost.not_modified == 1 {
            "a 304"
        } else {
            "rows byte-identical to the page last read"
        }
    );
}
