//! --- reading cadence --- What a background pull costs the blyg, and why
//! the expensive read waits for a cheap one.
//!
//! A studio from 0.65 up answers every private `GET` with an `ETag` and a
//! bodyless 304, but it only *short-circuits* the operations in its
//! `revisionReads` allow-list: for those the handler never runs, so a 304
//! costs a counter read and nothing more. `listReading` (`GET /api/reading`,
//! the Background and mentions lenses) is deliberately left out, because the
//! lens can depend on an import backfill that advances no counter — it is
//! built and hashed in full before the `ETag` check, so a 304 saves Burrow
//! the body and costs the blyg every row it walked (studio#180).
//!
//! Burrow's reading-list walk reads `GET /api/reading/imported`
//! (`listImportedReading`), which *is* short-circuited. So the cheap read is
//! the oracle: while its first page comes back as the page last read, the
//! blyg's own poll has landed nothing, and nothing worked out from the
//! reading list needs re-reading. The studio polls followed blygs about every
//! half hour, so on a quiet blyg the expensive read happens about as often as
//! that poll lands something, instead of on a fixed clock.
//!
//! These tests run against a blyg with no `GET /api/changes`, which is every
//! studio from 0.67 up: there are no counters to ask, so the conditional read
//! is all Burrow has (`Engine::validating`). A pull the user asked for reads
//! the lens whatever Burrow worked out.
//!
//! What isn't here: the owner's own moves marking the lens stale where they
//! are made (`Engine::lens_moved`, called from the placement, Background and
//! rule writes and from publish, withdraw, restore and refresh-quotes). Each
//! of those routes is newer than contract 5.0.0, which is what this mock
//! validates against, so it refuses the bodies. Those paths are tested
//! against a real studio instead, in
//! `crates/blyg-core/tests/it/e2e/lens_arming.rs`
//! (`skills/real-server-testing`), which counts the lens reads of the pull
//! after each write and keeps a control backend beside the one that wrote,
//! so a read that discovery would have made anyway can't pass for arming.

use std::time::Duration;

use crate::common::*;
use blyg_core::*;
use serde_json::{Value, json};

fn lens_entry(rid: &str) -> Value {
    json!({
        "imported": { "subscriptionId": "S1", "remoteId": rid },
        "background": { "reasons": ["minor"] }
    })
}

fn reading_item(rid: &str, obs: &str) -> Value {
    json!({
        "subscription_id": "S1", "remote_id": rid, "subscription_title": "Them",
        "origin": "https://them.example/", "kind": "fragment", "state": "current",
        "version": 1, "created": null, "updated": null, "observed_at": obs,
        "content_md": rid, "content_html": format!("<p>{rid}</p>"),
        "author": { "name": "Them", "url": null }, "page": null, "thumb": null,
        "hoppers": []
    })
}

/// A studio 0.75 blyg: contract 7, no change counters, one followed blyg
/// with two imported posts, a Background lens over them, and
/// and a Background lens over them.
fn env_with_lens() -> Env {
    let env = Env::new();
    {
        let mut st = env.mock.state();
        st.contract_version = Some("7.3.0".into());
        // The shape every studio from 0.67 up has: no change counters, and
        // conditional reads instead (`Engine::validating`).
        st.changes_gone = true;
        st.etags = true;
        st.subs = vec![json!({
            "id": "S1", "kind": "blyg", "origin": "https://them.example/",
            "feed_url": "https://them.example/feed.xml", "title": "Them",
            "status": "active", "in_blogroll": true
        })];
        st.reading = Some(vec![
            reading_item("R1", "2030-01-02T00:00:00Z"),
            reading_item("R0", "2030-01-01T00:00:00Z"),
        ]);
        st.background_lens = Some(vec![lens_entry("R1")]);
    }
    env
}

/// Open with both gaps already open, so what holds a read back is the
/// signal and not a clock (the clock has its own test in `private_scope`).
fn open(env: &Env) -> LiveBackend {
    env.open(SyncOptions {
        start_worker: false,
        reading_gap: Duration::ZERO,
        background_gap: Duration::ZERO,
        ..fast()
    })
}

/// `(expensive lens reads, cheap reading-list reads)` since `from`.
fn reads(env: &Env, from: usize) -> (usize, usize) {
    let log = env.mock.state().log.clone();
    let mut lens = 0;
    let mut cheap = 0;
    for l in log.iter().skip(from) {
        if l.starts_with("GET /api/reading?") && l.contains("background=true") {
            lens += 1;
        } else if l.starts_with("GET /api/reading/imported") {
            cheap += 1;
        }
    }
    (lens, cheap)
}

/// Pull as the worker does until the lens is left alone, so a test starts
/// from a settled blyg rather than from the first pull's safety net.
fn settle(env: &Env, b: &LiveBackend) {
    for _ in 0..12 {
        let from = env.mock.state().log.len();
        b.pull_as_worker().unwrap();
        if reads(env, from).0 == 0 {
            return;
        }
    }
    panic!("the lens never settled");
}

#[test]
fn a_quiet_blyg_is_asked_the_cheap_read_and_not_the_expensive_one() {
    let env = env_with_lens();
    let b = open(&env);
    b.sync_now().unwrap();
    assert!(b.background_served(), "the blyg serves the lens");
    assert!(b.background_set().is_some(), "and the first pull read it");
    settle(&env, &b);

    // Nothing happens on the blyg. Background pulls keep watch with the
    // cheap read and don't pay for the lens again.
    let from = env.mock.state().log.len();
    for _ in 0..5 {
        b.pull_as_worker().unwrap();
    }
    let (lens, cheap) = reads(&env, from);
    assert_eq!(
        lens, 0,
        "a blyg with nothing new is not asked to build its lens again: the read \
         a studio doesn't short-circuit is the one to hold back"
    );
    assert!(
        cheap > 0,
        "and the read it does short-circuit is what keeps watch"
    );
    // The premise, shown rather than assumed: this blyg has no counters and
    // is being read conditionally, which is the only shape where the old
    // revision test answered "moved" to everything and left the lens read
    // on a timer alone.
    assert_eq!(
        env.mock.state().count("GET /api/changes"),
        1,
        "asked once, 404, and not asked again (CHANGES_RECHECK)"
    );
    assert!(
        env.mock.state().not_modified > 0,
        "and the blyg answered 304 to Burrow's validators"
    );
}

#[test]
fn the_blygs_own_poll_is_what_asks_for_the_lens() {
    let env = env_with_lens();
    let b = open(&env);
    b.sync_now().unwrap();
    settle(&env, &b);

    // The blyg polls a followed blyg and a post lands: the cheap read's
    // first page is no longer the page last read at that URL.
    {
        let mut st = env.mock.state();
        st.reading
            .as_mut()
            .unwrap()
            .insert(0, reading_item("R2", "2030-01-03T00:00:00Z"));
        st.background_lens = Some(vec![lens_entry("R2"), lens_entry("R1")]);
    }
    let from = env.mock.state().log.len();
    b.pull_as_worker().unwrap();
    assert_eq!(
        reads(&env, from).0,
        1,
        "the lens is read once the cheap read says the blyg's poll landed something"
    );
}

#[test]
fn a_pull_the_user_asked_for_reads_the_lens_whatever_burrow_worked_out() {
    let env = env_with_lens();
    let b = open(&env);
    b.sync_now().unwrap();
    settle(&env, &b);

    let from = env.mock.state().log.len();
    b.sync_now().unwrap();
    assert!(
        reads(&env, from).0 >= 1,
        "Sync now doesn't hold back: a signal Burrow worked out can be wrong \
         (a rule changed in the web studio on a blyg with no counters), and this \
         is the way out of that"
    );
}
