//! Studio 0.79 and 0.80 (contracts 7.6.0 and 7.7.0) in blyg-core: quote
//! refresh's runs and settings, the editorial queue, a blocked refresh
//! naming each quote's class, "in response to", and the scope Burrow asks
//! for. Shapes are the studio's own (`openapi-current.json`); the e2e
//! (`e2e/studio080.rs`) reads them from a real studio.

use blyg_core::editorial::{
    EditorialAction, EditorialEntry, EntryKind, parse_queue, parse_results,
};
use blyg_core::in_response_to::{Held, describe, target};
use blyg_core::quote_refresh::{
    QuoteRefreshSettings, RefreshRun, RunScope, Schedule, SkipReason, Trigger, parse_runs,
};
use blyg_core::upkeep::{BlockerClass, QuoteFreshness, QuoteStatus, blocked_quotes};
use blyg_core::*;
use serde_json::json;

/// A `RefreshRunRecord` as the studio writes it, `largestGapMs` included.
#[test]
fn a_refresh_run_reads_as_the_studio_writes_it() {
    // A RefreshRunRecord: a skipped thread's quotes each carry a "class".
    let v = json!({ "runs": [{
        "id": "r2", "trigger": "manual", "started": "2026-12-12T07:00:00Z",
        "finished": "2026-12-12T07:00:03Z", "threads": 2, "quotes": 3, "flags": 3,
        "skipped": [
            { "thread": "t-blocked", "reason": "blocked", "quotes": [
                { "id": "q1", "origin": "https://lin.blyg.example.com/", "class": "passage-removed" },
                { "id": "q2", "class": "source-withdrawn" } ] },
            { "thread": "t-dirty", "reason": "unpublished edits" }
        ],
        "deferred": ["t-later"],
        "errors": [{ "thread": "t-bad", "error": "publish failed" }],
        "largestGapMs": 1200
    }, {
        "id": "r1", "trigger": "schedule", "started": "2026-12-11T07:00:00Z",
        "finished": "2026-12-11T07:00:00Z", "threads": 0, "quotes": 0, "flags": 0,
        "skipped": [], "deferred": [], "errors": [], "largestGapMs": null
    }]});
    let runs = parse_runs(&v).expect("runs");
    assert_eq!(runs.len(), 2);
    let r: &RefreshRun = &runs[0];
    assert_eq!(r.trigger, Trigger::Manual);
    assert_eq!((r.threads, r.quotes, r.flags), (2, 3, 3));
    assert_eq!(r.largest_gap_ms, Some(1200));
    assert_eq!(r.skipped[0].reason, SkipReason::Blocked);
    assert_eq!(r.skipped[0].quotes[0].class, BlockerClass::PassageRemoved);
    assert_eq!(r.skipped[0].quotes[1].class, BlockerClass::SourceWithdrawn);
    assert_eq!(r.skipped[1].reason, SkipReason::UnpublishedEdits);
    assert_eq!(r.deferred, [ServerId("t-later".into())]);
    assert_eq!(r.needs_you().count(), 1);
    assert_eq!(
        r.line(),
        "2 threads republished · 3 quotes re-baked · 1 needs you · \
         1 left with unpublished edits · 1 held for the next run · 1 failed"
    );
    assert_eq!(runs[1].trigger, Trigger::Schedule);
    assert_eq!(runs[1].largest_gap_ms, None);
    assert_eq!(runs[1].line(), "nothing to refresh");
}

/// Run now's three bodies (runQuoteRefresh): none (as the schedule
/// would), `{all}`, and `{threads}`.
#[test]
fn a_run_says_what_it_covers() {
    // runQuoteRefresh's body names its "threads" (up to 50).
    assert_eq!(blyg_core::quote_refresh::MAX_THREADS, 50);
    assert_eq!(RunScope::Scheduled.body(), None);
    assert_eq!(RunScope::All.body(), Some(json!({ "all": true })));
    assert_eq!(
        RunScope::Threads(vec![ServerId("t1".into()), ServerId("t2".into())]).body(),
        Some(json!({ "threads": ["t1", "t2"] }))
    );
}

/// The settings are read from `GET /settings` and written partially: only
/// the keys set, so every other setting stays as it is.
#[test]
fn quote_refresh_settings_are_written_partially() {
    let read = QuoteRefreshSettings::from_settings(&json!({
        "title": "A blyg", "quoteRefresh": "every-6-hours", "quoteRefreshLimit": 50
    }))
    .expect("0.79 settings");
    assert_eq!(read.schedule, Some(Schedule::Every6Hours));
    assert_eq!(read.limit, Some(50));
    assert_eq!(
        QuoteRefreshSettings::from_settings(&json!({ "title": "An older blyg" })),
        None
    );
    let only_schedule = QuoteRefreshSettings {
        schedule: Some(Schedule::Weekly),
        limit: None,
    };
    assert_eq!(only_schedule.to_json(), json!({ "quoteRefresh": "weekly" }));
    let only_limit = QuoteRefreshSettings {
        schedule: None,
        limit: Some(250),
    };
    assert_eq!(only_limit.to_json(), json!({ "quoteRefreshLimit": 250 }));
    // A limit off the studio's list, or a schedule this build can't name,
    // is never sent.
    let odd = QuoteRefreshSettings {
        schedule: Some(Schedule::Other),
        limit: Some(30),
    };
    assert_eq!(odd.to_json(), json!({}));
    let words: Vec<&str> = Schedule::ALL.iter().map(|s| s.as_str()).collect();
    assert_eq!(
        words,
        ["manual", "hourly", "every-6-hours", "daily", "weekly"]
    );
    assert_eq!(Schedule::Manual.label(), "Run now only");
}

/// An `EditorialQueueEntry` of each kind, and an action's results in the
/// order the threads were sent.
#[test]
fn the_editorial_queue_reads_as_the_studio_writes_it() {
    // An EditorialQueueEntry: a blocked one's blockers each carry a "class".
    let entries = parse_queue(&json!({ "entries": [
        { "id": "e2", "kind": "blocked", "thread": "t2", "title": "On benches",
          "runId": null, "created": "2026-12-12T07:00:01Z",
          "blockers": [{ "id": "q9", "origin": "https://rue.blyg.example.com/",
                         "class": "ambiguous-source" }] },
        { "id": "e1", "kind": "flag", "thread": "t1", "title": "On gates",
          "runId": "r1", "created": "2026-12-12T07:00:00Z",
          "quote": { "id": "q1", "origin": "https://lin.blyg.example.com/",
                     "oldText": "The gate was green.", "newText": "The gate is blue.",
                     "label": "not-judged" } }
    ]}))
    .expect("entries");
    let blocked: &EditorialEntry = &entries[0];
    assert_eq!(blocked.kind, EntryKind::Blocked);
    assert_eq!(blocked.run_id, None);
    assert_eq!(blocked.blockers[0].class, BlockerClass::AmbiguousSource);
    let flag = &entries[1];
    assert_eq!(flag.kind, EntryKind::Flag);
    assert_eq!(flag.run_id.as_deref(), Some("r1"));
    let q = flag.quote.as_ref().expect("a flag's quote");
    assert_eq!(
        (q.old_text.as_str(), q.new_text.as_str()),
        ("The gate was green.", "The gate is blue.")
    );
    assert!(!q.judged());

    // editorialAction's answer: "results", one per "thread", in order.
    let results = parse_results(&json!({ "results": [
        { "thread": "t2", "ok": true, "version": 4 },
        { "thread": "nope", "ok": false, "error": "nope is not a published thread" },
        { "thread": "t3", "ok": true }
    ]}))
    .expect("results");
    let threads: Vec<&str> = results.iter().map(|r| r.thread.0.as_str()).collect();
    assert_eq!(threads, ["t2", "nope", "t3"], "in the order sent");
    assert_eq!(results[0].outcome, Ok(Some(4)));
    assert!(results[1].outcome.is_err());
    assert_eq!(results[2].outcome, Ok(None));

    let t = [ServerId("a".into())];
    assert_eq!(
        EditorialAction::Notice.body(&t),
        json!({ "action": "notice", "threads": ["a"] })
    );
    assert!(EditorialAction::Withdraw.takes(1));
    assert!(!EditorialAction::Withdraw.takes(2), "one thread at a time");
    assert!(EditorialAction::Mark.takes(250));
    assert!(!EditorialAction::Mark.takes(0));
}

/// A refresh a blocked quote stops (409, studio 0.79) names each quote's
/// class; one refused for another reason doesn't.
#[test]
fn a_blocked_refresh_names_each_quotes_class() {
    let body = json!({ "code": "conflict", "message": "this thread needs an editorial decision",
    "details": { "error": "…", "errors": [
        { "id": "q1", "reason": "passage-missing", "class": "passage-removed" },
        { "id": "q2", "reason": "item is withdrawn", "class": "source-withdrawn" },
        { "id": "q3", "reason": "?", "class": "some-new-class" }
    ]}});
    let quotes = blocked_quotes(&body).expect("classed quotes");
    let classes: Vec<BlockerClass> = quotes.iter().map(|q| q.class).collect();
    assert_eq!(
        classes,
        [
            BlockerClass::PassageRemoved,
            BlockerClass::SourceWithdrawn,
            BlockerClass::Other
        ]
    );
    let dirty = json!({ "code": "conflict", "message": "unpublished edits",
        "details": { "error": "this thread has unpublished edits" } });
    assert_eq!(blocked_quotes(&dirty), None);
    let e = CoreError::QuotesBlocked { quotes };
    assert!(
        e.to_string()
            .contains("quoted passage removed · source withdrawn"),
        "{e}"
    );
}

/// Studio's `blockerClass`, from a freshness report's quote.
#[test]
fn a_freshness_quote_has_the_studios_class() {
    let q = |status: QuoteStatus, reason: Option<&str>| QuoteFreshness {
        id: "q".into(),
        origin: None,
        baked: 1,
        held: None,
        live: None,
        partial: true,
        status,
        reason: reason.map(str::to_string),
    };
    assert_eq!(
        q(QuoteStatus::PassageMissing, None).class(),
        Some(BlockerClass::PassageRemoved)
    );
    assert_eq!(
        q(
            QuoteStatus::PassageMissing,
            Some("source withdrawn by origin")
        )
        .class(),
        Some(BlockerClass::SourceWithdrawn)
    );
    assert_eq!(
        q(QuoteStatus::Unresolvable, Some("ambiguous id: two items")).class(),
        Some(BlockerClass::AmbiguousSource)
    );
    assert_eq!(
        q(QuoteStatus::Unresolvable, Some("item is withdrawn")).class(),
        Some(BlockerClass::SourceWithdrawn)
    );
    assert_eq!(
        q(QuoteStatus::Unresolvable, Some("not found")).class(),
        Some(BlockerClass::SourceGone)
    );
    assert_eq!(q(QuoteStatus::Refreshable, None).class(), None);
}

/// --- in response to --- `describeTarget` over a held copy: an unquoted
/// reply gets the target's heading and its opening; a quoting one only
/// the label; an unheld target keeps its id and blyg.
#[test]
fn in_response_to_labels_a_reply_from_the_held_copy() {
    let stub = StubOf {
        origin: Some("https://lin.blyg.example.com/".into()),
        id: Some("01k211n0bench0000000000001".into()),
        version: Some(2),
        url: None,
        cited: None,
    };
    let answer = target(&stub).expect("an item target");
    assert_eq!(answer.version, Some(2));
    assert_eq!(answer.url, None);
    let held = Held {
        sub: SubId::from("s-lin"),
        kind: Kind::Thread,
        html: "<h2>On benches</h2>\n<p>A bench under the pear tree.</p>".into(),
        md: "## On benches\n\nA bench under the pear tree.".into(),
    };
    let unquoted = describe(answer.clone(), Some(held.clone()));
    assert_eq!(unquoted.label.as_deref(), Some("On benches"));
    assert_eq!(
        unquoted.excerpt.as_deref(),
        Some("A bench under the pear tree.")
    );
    assert_eq!(
        unquoted.excerpt_md.as_deref(),
        Some("A bench under the pear tree.")
    );
    assert_eq!(unquoted.sub, Some(SubId::from("s-lin")));
    assert!(unquoted.held());

    let quoted = describe(
        blyg_core::in_response_to::InResponseTo {
            quoted: true,
            ..answer.clone()
        },
        Some(held.clone()),
    );
    assert_eq!(quoted.label.as_deref(), Some("On benches"));
    assert_eq!(quoted.excerpt, None, "a quoting reply keeps just the link");

    let no_heading = describe(
        answer.clone(),
        Some(Held {
            html: "<p>Short words.</p>".into(),
            md: "Short words.".into(),
            ..held
        }),
    );
    assert_eq!(no_heading.label.as_deref(), Some("a thread"));
    assert_eq!(no_heading.excerpt.as_deref(), Some("Short words."));

    let unheld = describe(answer, None);
    assert_eq!(unheld.label, None);
    assert_eq!(unheld.sub, None);
    assert!(!unheld.held());

    // A reply to a web page names the page.
    let page = target(&StubOf {
        url: Some("https://tides.example.org/harbour".into()),
        ..StubOf::default()
    })
    .expect("a page target");
    assert_eq!(
        page.url.as_deref(),
        Some("https://tides.example.org/harbour")
    );
    assert_eq!((page.id, page.origin), (None, None));
    assert!(target(&StubOf::default()).is_none());
}

/// --- editorial queue --- Burrow asks for `owner:editorial` at sign-in,
/// last, as upstream orders the scopes; a studio that doesn't list it isn't
/// asked for it.
#[test]
fn sign_in_asks_for_the_editorial_scope() {
    use blyg_core::api::oauth::{OWNER_SCOPES, SCOPE, scope_for};
    assert_eq!(OWNER_SCOPES.last(), Some(&blyg_core::api::EDITORIAL_SCOPE));
    assert!(SCOPE.contains("owner:editorial"));
    let without: Vec<serde_json::Value> = OWNER_SCOPES
        .iter()
        .filter(|s| **s != "owner:editorial")
        .map(|s| json!(s))
        .chain([json!("offline_access")])
        .collect();
    assert!(!scope_for(Some(&without)).contains("editorial"));
}

/// Every schedule, class and action word reads as the studio writes it, in
/// the property it belongs to.
#[test]
fn every_word_the_studio_writes_reads() {
    for (settings, want) in [
        (json!({ "quoteRefresh": "manual" }), Schedule::Manual),
        (json!({ "quoteRefresh": "hourly" }), Schedule::Hourly),
        (
            json!({ "quoteRefresh": "every-6-hours" }),
            Schedule::Every6Hours,
        ),
        (json!({ "quoteRefresh": "daily" }), Schedule::Daily),
        (json!({ "quoteRefresh": "weekly" }), Schedule::Weekly),
        (json!({ "quoteRefresh": "fortnightly" }), Schedule::Other),
    ] {
        let read = QuoteRefreshSettings::from_settings(&settings).unwrap();
        assert_eq!(read.schedule, Some(want), "{settings}");
        // updateSettings takes the same words back (Other is never sent).
        let sent = QuoteRefreshSettings {
            schedule: Some(want),
            limit: None,
        };
        if want != Schedule::Other {
            assert_eq!(sent.to_json(), settings);
        }
    }
    // EditorialQueueEntry and RefreshRunRecord share the classes.
    for (blocker, want) in [
        (
            json!({ "id": "q", "class": "source-withdrawn" }),
            BlockerClass::SourceWithdrawn,
        ),
        (
            json!({ "id": "q", "class": "source-gone" }),
            BlockerClass::SourceGone,
        ),
        (
            json!({ "id": "q", "class": "passage-removed" }),
            BlockerClass::PassageRemoved,
        ),
        (
            json!({ "id": "q", "class": "ambiguous-source" }),
            BlockerClass::AmbiguousSource,
        ),
    ] {
        let q: blyg_core::upkeep::BlockedQuote = serde_json::from_value(blocker).unwrap();
        assert_eq!(q.class, want);
        assert!(!want.words().is_empty());
    }
    // editorialAction's three actions.
    let t = [ServerId("t".into())];
    for (action, body) in [
        (
            EditorialAction::Notice,
            json!({ "action": "notice", "threads": ["t"] }),
        ),
        (
            EditorialAction::Mark,
            json!({ "action": "mark", "threads": ["t"] }),
        ),
        (
            EditorialAction::Withdraw,
            json!({ "action": "withdraw", "threads": ["t"] }),
        ),
    ] {
        assert_eq!(action.body(&t), body);
    }
}
