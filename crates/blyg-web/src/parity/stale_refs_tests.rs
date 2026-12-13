//! --- web 0.80 --- Stale Refs (studio 0.79's rename of Updates), driven as
//! `www/parity.js` drives it, with the blyg's answers written out by hand
//! (shapes from blygger-studio 0.80.0, contract 7.7.0): quote refresh (its
//! schedule, Run now, the last runs), a row's refresh and Refresh All (asked
//! first), the latest outcome on top, and the editorial queue (flags with a
//! word diff, blocked threads by class, notice / mark / withdraw, dismiss).
//! Each part is gated on its own operation.

use serde_json::{Value, json};

use super::tests::{NOW, own, report, v};

const P: &str = "p000000000000000000000000p";
const C: &str = "c000000000000000000000000c";

const ALL_OPS: &[&str] = &[
    "listStaleThreads",
    "refreshItem",
    "getItemFreshness",
    "listRefreshRuns",
    "runQuoteRefresh",
    "listEditorialQueue",
    "dismissEditorialEntry",
    "editorialAction",
];

fn run(threads: u32, quotes: u32, skipped: Value) -> Value {
    json!({
        "id": "r1", "trigger": "manual", "started": "2026-11-06T11:00:00Z",
        "finished": "2026-11-06T11:00:03Z", "threads": threads, "quotes": quotes,
        "flags": quotes, "skipped": skipped, "deferred": [], "errors": [],
        "largestGapMs": 1200,
    })
}

fn blocked(id: &str) -> Value {
    let mut r = report(id, 0, 1, false);
    r["behind"] = json!(0);
    r["quotes"][0]["status"] = json!("passage-missing");
    r
}

/// The stale list: `p` ready (2 stale quotes), `c` blocked.
fn listed(ops: &[&str]) -> crate::Burrow {
    let mut b = own(ops);
    let body = json!({ "items": [report(P, 2, 0, false), blocked(C)] });
    b.upd_loaded(200, &body.to_string());
    b
}

#[test]
fn each_part_of_stale_refs_follows_its_own_operation() {
    let b = listed(&["listStaleThreads", "refreshItem"]);
    let paths = v(b.sr_paths());
    assert_eq!(paths["runs"], Value::Null);
    assert_eq!(paths["queue"], Value::Null);
    let view = v(b.sr_view(NOW));
    for k in ["canRuns", "canRun", "canQueue", "canAct", "canDismiss"] {
        assert_eq!(view[k], false, "{k}");
    }
    let r = v(b.sr_run_request("all"));
    assert!(r["error"].is_string(), "{r}");
    let a = v(b.sr_action_request("mark", &json!([C]).to_string()));
    assert!(a["error"].is_string(), "{a}");

    let b = listed(ALL_OPS);
    let paths = v(b.sr_paths());
    assert_eq!(paths["runs"], "/api/quote-refresh/runs");
    assert_eq!(paths["queue"], "/api/editorial-queue");
    let view = v(b.sr_view(NOW));
    for k in ["canRuns", "canRun", "canQueue", "canAct", "canDismiss"] {
        assert_eq!(view[k], true, "{k}");
    }
}

#[test]
fn quote_refresh_shows_its_schedule_and_its_runs_newest_first() {
    let mut b = listed(ALL_OPS);
    // The schedule comes from the settings as read.
    b.w_set_settings(&json!({ "quoteRefresh": "daily", "quoteRefreshLimit": 25 }).to_string());
    let mut older = run(0, 0, json!([]));
    older["id"] = json!("r0");
    older["trigger"] = json!("schedule");
    let skipped = json!([{ "thread": C, "reason": "blocked",
        "quotes": [{ "id": "q1", "origin": "https://b.example.com", "class": "passage-removed" }] }]);
    let body = json!({ "runs": [run(2, 3, skipped), older] });
    assert_eq!(v(b.sr_runs_loaded(200, &body.to_string()))["n"], 2);
    assert_eq!(v(b.sr_paths())["runs"], Value::Null, "read once");
    let view = v(b.sr_view(NOW));
    assert_eq!(view["schedule"], "Daily at 07:00, up to 25 threads a run");
    let runs = view["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    let last = runs[0].as_str().unwrap();
    assert!(
        last.contains(
            "run now · 2 threads re-baked · 3 flags · 1 left for you · largest gap 1.2 s"
        ),
        "{last}"
    );
    assert!(
        runs[1]
            .as_str()
            .unwrap()
            .contains("scheduled · 0 threads re-baked")
    );
    // No settings read: no schedule line, rather than a guess.
    let b = listed(ALL_OPS);
    assert_eq!(v(b.sr_view(NOW))["schedule"], Value::Null);
}

/// Studio 0.79's row refresh: one run naming that thread, and a sentence
/// saying what it did, kept on the row and at the top of the page.
#[test]
fn a_rows_refresh_runs_that_thread_and_says_what_happened() {
    let mut b = listed(ALL_OPS);
    let r = v(b.sr_run_request(P));
    assert_eq!(r["req"]["method"], "POST");
    assert_eq!(r["req"]["path"], "/api/quote-refresh/run");
    assert_eq!(r["req"]["body"], json!({ "threads": [P] }));
    let out = v(b.sr_ran(P, 200, &run(1, 2, json!([])).to_string()));
    assert_eq!(
        out["outcome"]["text"],
        "Refreshed: 2 quotes re-baked and republished, flagged below for a second look."
    );
    // The list, the runs and the queue are read again.
    assert_eq!(v(b.upd_view())["loaded"], false);
    assert_eq!(v(b.sr_paths())["runs"], "/api/quote-refresh/runs");
    let top = v(b.sr_view(NOW))["outcome"].clone();
    assert_eq!(top["title"], "Sample public note on harbours");
    assert_eq!(top["judgment"], false);

    // A blocked thread: it needs your judgment, and goes to the queue.
    let skipped = json!([{ "thread": C, "reason": "blocked", "quotes": [] }]);
    let out = v(b.sr_ran(C, 200, &run(0, 0, skipped).to_string()));
    assert_eq!(
        out["outcome"]["text"],
        "Needs your judgment: a quoted source is gone or changed under it. Moved to your queue."
    );
    assert_eq!(out["outcome"]["judgment"], true);
    // The row keeps what its refresh said once the list is back.
    b.upd_loaded(200, &json!({ "items": [blocked(C)] }).to_string());
    let row = &v(b.upd_view())["rows"][0];
    assert_eq!(row["outcome"]["judgment"], true);
    // Unpublished edits.
    let skipped = json!([{ "thread": P, "reason": "unpublished edits" }]);
    let out = v(b.sr_ran(P, 200, &run(0, 0, skipped).to_string()));
    assert_eq!(
        out["outcome"]["text"],
        "Needs your judgment: it has unpublished edits. Publish or discard them, then refresh."
    );
    // A refusal is said, not thrown.
    let out = v(b.sr_ran(
        P,
        403,
        r#"{"code":"forbidden","message":"insufficient scope"}"#,
    ));
    assert!(out["error"].is_string(), "{out}");
}

/// Refresh All says first what it will do, from the counts on the page,
/// then runs once with no per-run limit (`{all: true}`).
#[test]
fn refresh_all_asks_first_with_what_it_will_do() {
    let mut b = own(ALL_OPS);
    let body = json!({ "items": [
        report(P, 2, 0, false),
        report("d000000000000000000000000d", 1, 0, true),
        blocked(C),
    ]});
    b.upd_loaded(200, &body.to_string());
    let ask = v(b.sr_all_prompt());
    assert_eq!(ask["title"], "Refresh 1 thread?");
    let text = ask["body"].as_str().unwrap();
    for want in [
        "1 thread is ready to republish, re-baking 2 stale quotes.",
        "1 thread needs your judgment and goes to your queue.",
        "1 thread with unpublished edits is left alone.",
        "This can take a while",
    ] {
        assert!(text.contains(want), "{want:?} in {text}");
    }
    assert_eq!(
        v(b.sr_run_request("all"))["req"]["body"],
        json!({ "all": true })
    );
    let skipped = json!([{ "thread": C, "reason": "blocked", "quotes": [] }]);
    let out = v(b.sr_ran("all", 200, &run(2, 3, skipped).to_string()));
    assert_eq!(
        out["toast"],
        "Re-baked 3 quotes in 2 threads. 1 need your judgment."
    );
    // Run now: as the schedule would (no body).
    let r = v(b.sr_run_request("now"));
    assert_eq!(r["req"]["path"], "/api/quote-refresh/run");
    assert_eq!(r["req"]["body"], Value::Null);
    let out = v(b.sr_ran("now", 200, &run(0, 0, json!([])).to_string()));
    assert_eq!(out["toast"], "Nothing to re-bake.");
    let out = v(b.sr_ran("now", 200, &run(1, 1, json!([])).to_string()));
    assert_eq!(out["toast"], "Re-baked 1 thread.");
}

/// The queue: flags with their quote's words before and after, marked
/// word by word (escaped: the text is someone else's), and blocked
/// threads named by class, in the warn colour, marked when on the backlog.
#[test]
fn the_queue_shows_flags_with_a_word_diff_and_blocked_threads_by_class() {
    let mut b = listed(ALL_OPS);
    let body = json!({ "entries": [
        { "id": "e1", "kind": "flag", "thread": P, "title": "Harbours", "runId": "r1",
          "created": "2026-11-06T11:00:01Z",
          "quote": { "id": "q1", "origin": "https://b.example.com",
                     "oldText": "The tide was low <b>.", "newText": "The tide was high <b>.",
                     "label": "not-judged" } },
        { "id": "e2", "kind": "blocked", "thread": C, "title": "Gulls", "runId": "r1",
          "created": "2026-11-06T11:00:02Z",
          "blockers": [{ "id": "q1", "origin": "https://b.example.com", "class": "passage-removed" }] },
    ]});
    assert_eq!(v(b.sr_queue_loaded(200, &body.to_string()))["n"], 2);
    let view = v(b.sr_view(NOW));
    let flags = view["flags"].as_array().unwrap();
    assert_eq!(flags.len(), 1, "blocked entries aren't flags");
    assert_eq!(flags[0]["id"], "e1");
    assert_eq!(flags[0]["judged"], "meaning not checked");
    let diff = flags[0]["diff"].as_str().unwrap();
    assert!(
        diff.contains("<del>low</del>") || diff.contains("<del>low "),
        "{diff}"
    );
    assert!(diff.contains("<ins>high"), "{diff}");
    assert!(
        diff.contains("&lt;b&gt;") && !diff.contains("<b>"),
        "escaped: {diff}"
    );
    // The blocked row: its class, and on the backlog.
    let rows = v(b.upd_view())["rows"].clone();
    let c = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["sid"] == C)
        .unwrap()
        .clone();
    assert_eq!(c["classes"], json!(["quoted passage removed"]));
    assert_eq!(c["marked"], true);
}

/// Notice and withdraw are asked first (withdraw as a danger, one thread
/// at a time); mark is not. One body for many threads; one result each.
#[test]
fn editorial_actions_ask_first_for_what_cant_be_undone() {
    let mut b = listed(ALL_OPS);
    let r = v(b.sr_action_request("notice", &json!([C, P]).to_string()));
    assert_eq!(r["req"]["path"], "/api/editorial-queue/actions");
    assert_eq!(
        r["req"]["body"],
        json!({ "action": "notice", "threads": [C, P] })
    );
    assert_eq!(
        r["confirm"]["title"],
        "Replace the blocked quotes in 2 threads with notices?"
    );
    let one = v(b.sr_action_request("notice", &json!([C]).to_string()));
    assert_eq!(
        one["confirm"]["title"],
        "Replace the blocked quotes with notices?"
    );
    let w = v(b.sr_action_request("withdraw", &json!([C]).to_string()));
    assert_eq!(w["confirm"]["title"], "Withdraw this thread?");
    assert_eq!(w["confirm"]["danger"], true);
    let two = v(b.sr_action_request("withdraw", &json!([C, P]).to_string()));
    assert!(two["error"].is_string(), "one at a time: {two}");
    let m = v(b.sr_action_request("mark", &json!([C]).to_string()));
    assert_eq!(m["confirm"], Value::Null);
    assert_eq!(m["req"]["body"]["action"], "mark");
    let nothing = v(b.sr_action_request("mark", "[]"));
    assert!(nothing["error"].is_string());

    // Results in order: the refusals are said, the queue read again.
    b.sr_queue_loaded(200, &json!({ "entries": [] }).to_string());
    let out = v(b.sr_acted(
        "notice",
        200,
        &json!({ "results": [
            { "thread": C, "ok": true, "version": 3 },
            { "thread": P, "ok": false, "error": "saved since it was read" },
        ]})
        .to_string(),
    ));
    assert!(
        out["error"]
            .as_str()
            .unwrap()
            .contains("saved since it was read"),
        "{out}"
    );
    assert_eq!(v(b.sr_paths())["queue"], "/api/editorial-queue");
    let ok = v(b.sr_acted(
        "mark",
        200,
        &json!({ "results": [{ "thread": C, "ok": true }] }).to_string(),
    ));
    assert!(ok["toast"].is_string(), "{ok}");
}

#[test]
fn a_flag_dismissed_leaves_the_queue() {
    let mut b = listed(ALL_OPS);
    let body = json!({ "entries": [
        { "id": "e1", "kind": "flag", "thread": P, "title": "Harbours",
          "created": "2026-11-06T11:00:01Z",
          "quote": { "id": "q1", "oldText": "a", "newText": "b", "label": "not-judged" } },
    ]});
    b.sr_queue_loaded(200, &body.to_string());
    let r = v(b.sr_dismiss_request("e1"));
    assert_eq!(r["req"]["path"], "/api/editorial-queue/e1/dismiss");
    assert_eq!(r["req"]["method"], "POST");
    assert_eq!(v(b.sr_dismissed("e1", 200, "{}"))["gone"], true);
    assert!(v(b.sr_view(NOW))["flags"].as_array().unwrap().is_empty());
    // Not open any more (404): gone here too, nothing to say.
    b.sr_queue_loaded(200, &body.to_string());
    assert_eq!(
        v(b.sr_dismissed("e1", 404, r#"{"code":"not_found"}"#))["gone"],
        true
    );
    assert!(v(b.sr_view(NOW))["flags"].as_array().unwrap().is_empty());
    // Without the operation: refused here.
    let b = listed(&["listStaleThreads", "listEditorialQueue"]);
    assert!(v(b.sr_dismiss_request("e1"))["error"].is_string());
}

// ------------------------------------------------------------ settings

/// Settings › Housekeeping: how often, and re-bakes per run, shown where
/// the blyg serves quote refresh; a save sends only what changed.
#[test]
fn housekeeping_settings_send_only_what_changed() {
    let mut b = own(ALL_OPS);
    let cur = json!({
        "quoteRefresh": "manual", "quoteRefreshLimit": 25,
        "showResponsesDefault": false, "highlightGeneratedDefault": false,
    });
    b.w_set_settings(&cur.to_string());
    let f = v(b.w_settings_form());
    let h = &f["housekeeping"];
    assert_eq!(h["schedule"], "manual");
    assert_eq!(h["limit"], 25);
    assert!(
        h["options"]
            .as_array()
            .unwrap()
            .contains(&json!(["daily", "Daily at 07:00"])),
        "{h}"
    );
    assert_eq!(h["limits"], json!([10, 25, 50, 100, 250]));
    let form = json!({
        "quoteRefresh": "daily", "quoteRefreshLimit": 25,
        "showResponsesDefault": false, "highlightGeneratedDefault": false,
    });
    let r = v(b.w_settings_save(&form.to_string()));
    assert_eq!(r["req"]["method"], "PATCH");
    assert_eq!(r["req"]["body"], json!({ "quoteRefresh": "daily" }));
    // A limit off the studio's list is never sent.
    let form = json!({
        "quoteRefresh": "manual", "quoteRefreshLimit": 7,
        "showResponsesDefault": false, "highlightGeneratedDefault": false,
    });
    assert!(v(b.w_settings_save(&form.to_string()))["nothing"].is_string());

    // A blyg without quote refresh: no Housekeeping.
    let mut b = own(&["listStaleThreads"]);
    b.w_set_settings(&cur.to_string());
    assert_eq!(v(b.w_settings_form())["housekeeping"], Value::Null);
}

// ------------------------------------------------------------ the 0.34.0 web pass

/// I1: what Run now, Refresh All and an action did is kept at the top of
/// the page, as a row's own refresh is, not only in a toast; P3: an action
/// says what it did ("Marked for editing"), not "Done for 1 thread".
#[test]
fn every_run_and_action_leaves_its_outcome_on_the_page() {
    let mut b = listed(ALL_OPS);
    let out = v(b.sr_ran("now", 200, &run(0, 0, json!([])).to_string()));
    assert_eq!(out["toast"], "Nothing to re-bake.");
    let top = v(b.sr_view(NOW))["outcome"].clone();
    assert_eq!(top["title"], "Run now");
    assert_eq!(top["text"], "Nothing to re-bake.");
    v(b.sr_ran("all", 200, &run(2, 3, json!([])).to_string()));
    let top = v(b.sr_view(NOW))["outcome"].clone();
    assert_eq!(top["title"], "Refresh All");
    assert_eq!(top["text"], "Re-baked 3 quotes in 2 threads.");

    for (action, words) in [
        ("mark", "Marked for editing (on the editing backlog)."),
        (
            "notice",
            "Blocked quotes replaced with notices, and republished.",
        ),
        ("withdraw", "Withdrawn; its page now says so."),
    ] {
        let ok = v(b.sr_acted(
            action,
            200,
            &json!({ "results": [{ "thread": C, "ok": true }] }).to_string(),
        ));
        let toast = ok["toast"].as_str().unwrap();
        assert!(toast.ends_with(words), "{action}: {toast}");
        assert!(!toast.contains("Done for"), "{toast}");
        let top = v(b.sr_view(NOW))["outcome"].clone();
        assert_eq!(top["text"], words, "{action}");
        assert_eq!(
            top["title"], "Sample changed thread on gulls",
            "the thread's title"
        );
    }
    let many = v(b.sr_acted(
        "mark",
        200,
        &json!({ "results": [{ "thread": C, "ok": true }, { "thread": P, "ok": true }] })
            .to_string(),
    ));
    assert!(
        many["toast"].as_str().unwrap().starts_with("2 threads: "),
        "{many}"
    );
}

/// P2: studio's words for a schedule that's off.
#[test]
fn a_schedule_thats_off_says_how_it_runs() {
    let mut b = listed(ALL_OPS);
    b.w_set_settings(&json!({ "quoteRefresh": "manual", "quoteRefreshLimit": 25 }).to_string());
    assert_eq!(
        v(b.sr_view(NOW))["schedule"],
        "Off: runs only when you press Run now, up to 25 threads a run"
    );
}

/// I7: a partial quote flagged though its passage didn't change showed an
/// empty diff; P4: "not judged" in plainer words.
#[test]
fn a_flag_whose_passage_didnt_change_says_so() {
    let mut b = listed(ALL_OPS);
    let body = json!({ "entries": [
        { "id": "e1", "kind": "flag", "thread": P, "title": "Harbours", "created": "2026-11-06T11:00:01Z",
          "quote": { "id": "q1", "oldText": "The tide was low.", "newText": "The tide  was low.", "label": "not-judged" } },
        { "id": "e2", "kind": "flag", "thread": P, "title": "Harbours", "created": "2026-11-06T11:00:02Z",
          "quote": { "id": "q2", "oldText": "a cat", "newText": "two cats", "label": "same-meaning" } },
    ]});
    b.sr_queue_loaded(200, &body.to_string());
    let flags = v(b.sr_view(NOW))["flags"].clone();
    assert_eq!(
        flags[0]["unchanged"],
        "The passage is unchanged; the post around it changed."
    );
    assert_eq!(flags[0]["judged"], "meaning not checked");
    assert_eq!(flags[1]["unchanged"], Value::Null);
}

/// P1: a blocked row named its reason twice, in its line and as a chip.
#[test]
fn a_blocked_rows_reason_is_said_once() {
    let mut b = own(ALL_OPS);
    let body = json!({
        "items": [blocked(C)],
        "summary": { "threads": 1, "quotes": 1, "current": 0, "refreshable": 0, "retained": 0,
                     "passageMissing": 1, "unresolvable": 0, "affected": 1 },
    });
    b.upd_loaded(200, &body.to_string());
    let rows = v(b.upd_view())["rows"].clone();
    assert_eq!(rows[0]["needsYou"], true, "{rows}");
    assert_eq!(rows[0]["line"], "quoted passage removed");
    assert_eq!(rows[0]["classes"], json!([]), "said in the line already");
}

/// P4: a flag's title is the thread's as the rows name it (the blyg's
/// queue quotes a heading-less one, “like this”), so one thread reads the
/// same everywhere on the page.
#[test]
fn a_flag_is_titled_as_its_row_is() {
    let mut b = listed(ALL_OPS);
    let body = json!({ "entries": [
        { "id": "e1", "kind": "flag", "thread": C, "title": "“Quoted by the queue.”", "created": "2026-11-06T11:00:01Z",
          "quote": { "id": "q1", "oldText": "a", "newText": "b", "label": "same-meaning" } },
    ]});
    b.sr_queue_loaded(200, &body.to_string());
    let row = v(b.upd_view())["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["sid"] == C)
        .unwrap()["title"]
        .clone();
    assert_eq!(v(b.sr_view(NOW))["flags"][0]["title"], row);
}
