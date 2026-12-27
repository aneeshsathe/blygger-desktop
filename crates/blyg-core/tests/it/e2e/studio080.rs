//! Studio 0.79 and 0.80 e2e (contracts 7.6.0 and 7.7.0): quote refresh
//! run now and its runs list (`runQuoteRefresh`, `listRefreshRuns`), the
//! editorial queue (`listEditorialQueue`, `dismissEditorialEntry`,
//! `editorialAction`), its settings (`quoteRefresh`, `quoteRefreshLimit`),
//! a blocked refresh's classes, and "in response to" as Burrow reads it
//! beside the studio's own `GET /reading`.
//!
//! The queue's tests need a token with `owner:editorial`
//! (`scripts/e2e-wrangler.sh` asks for it first); without one they say so
//! and skip that part.

use blyg_core::editorial::{EditorialAction, EntryKind};
use blyg_core::quote_refresh::{QuoteRefreshSettings, RunScope, Schedule, SkipReason};
use blyg_core::upkeep::BlockerClass;

use super::*;

fn skip_before_079(b: &LiveBackend) -> bool {
    b.sync_now().unwrap();
    if !b.quote_refresh_served() {
        eprintln!("skipped: this studio has no quote refresh (before 0.79)");
        return true;
    }
    false
}

fn queue_or_skip(b: &LiveBackend) -> Option<Vec<blyg_core::editorial::EditorialEntry>> {
    if !b.editorial_served() {
        eprintln!("skipped the queue: the e2e token lacks owner:editorial");
        return None;
    }
    Some(b.editorial_queue().unwrap().expect("the queue is served"))
}

/// A thread quoting a fragment by a passage (`![[id]]` then `> passage`),
/// both published: the fragment's local id, the thread's, and their ids.
fn quoting(b: &LiveBackend, t: &str) -> (LocalId, String, LocalId, String) {
    let (frag, frag_sid) = published(
        b,
        Kind::Fragment,
        &format!("{t} the bench by the pear tree. It is painted green."),
        None,
    );
    let text = format!(
        "{t} on benches\n\n![[{frag_sid}]]\n> It is painted green.\n\nA good colour for it."
    );
    let (thread, thread_sid) = published(b, Kind::Thread, &text, None);
    (frag, frag_sid, thread, thread_sid)
}

fn same(a: &ServerId, b: &str) -> bool {
    a.0.eq_ignore_ascii_case(b)
}

/// Run now on one stale thread: it's republished, the run is listed first
/// with what it did, and the quote it re-baked is flagged on the queue
/// with its old and new words; a flag dismissed leaves the queue, and a
/// second dismissal is a 404.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn run_now_refreshes_a_thread_and_flags_its_quote() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    if skip_before_079(&b) {
        return;
    }
    assert!(b.quote_refresh_runnable(), "the e2e token may publish");
    let t = tag("qr-run");
    let (frag, frag_sid, thread, thread_sid) = quoting(&b, &t);
    b.save(
        &frag,
        &format!("{t} the bench by the pear tree. It is painted green. Freshly."),
    )
    .unwrap();
    b.publish(&frag, None).unwrap();

    let run = b
        .run_quote_refresh(&RunScope::Threads(vec![ServerId(thread_sid.clone())]))
        .unwrap();
    assert_eq!(run.threads, 1, "{run:?}");
    assert!(run.quotes >= 1, "{run:?}");
    assert!(run.skipped.is_empty() && run.errors.is_empty(), "{run:?}");
    assert!(run.deferred.is_empty(), "{run:?}");
    assert_eq!(run.largest_gap_ms, None, "one thread has no gap: {run:?}");
    wait_until("the thread's v2", Duration::from_secs(20), || {
        b.sync_now().unwrap();
        b.item(&thread).is_some_and(|i| i.version == 2)
    });
    let runs = b.refresh_runs().unwrap().expect("the runs list");
    assert_eq!(runs[0].id, run.id, "newest first");
    assert_eq!(runs[0].threads, 1);
    let (st, raw) = owner("GET", &e2e().url, "/api/quote-refresh/runs", None);
    assert_eq!(st, 200);
    assert!(raw["runs"][0].get("largestGapMs").is_some(), "{raw}");

    let Some(queue) = queue_or_skip(&b) else {
        return;
    };
    let flag = queue
        .iter()
        .find(|e| e.kind == EntryKind::Flag && same(&e.thread, &thread_sid))
        .unwrap_or_else(|| panic!("the re-bake is flagged: {queue:?}"));
    assert_eq!(flag.run_id.as_deref(), Some(run.id.as_str()));
    let q = flag.quote.as_ref().expect("a flag's quote");
    assert!(q.id.eq_ignore_ascii_case(&frag_sid), "{q:?}");
    // A partial quote's flag holds the passage, before and after: here
    // the passage stayed as it was while the source around it moved on.
    assert_eq!(q.old_text, "It is painted green.", "{q:?}");
    assert_eq!(q.new_text, q.old_text, "{q:?}");
    assert_eq!(q.origin, None, "your own fragment: no origin");
    let (_, raw) = owner("GET", &e2e().url, "/api/editorial-queue", None);
    let entry = raw["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == flag.id.as_str())
        .expect("the studio's list names it")
        .clone();
    for key in ["runId", "oldText", "newText"] {
        assert!(
            entry.get(key).or_else(|| entry["quote"].get(key)).is_some(),
            "{key}: {entry}"
        );
    }

    b.dismiss_editorial_entry(&flag.id).unwrap();
    assert!(
        !b.editorial_queue()
            .unwrap()
            .unwrap()
            .iter()
            .any(|e| e.id == flag.id)
    );
    assert!(matches!(
        b.dismiss_editorial_entry(&flag.id),
        Err(CoreError::NotFound)
    ));
}

/// A quoted passage removed from its source: a refresh is refused with the
/// quote's class (`passage-removed`), a run skips the thread as blocked,
/// and the queue holds it with its blockers. Mark keeps it there; a notice
/// republishes it; results come back per thread in the order sent, a
/// thread that isn't one refused on its own.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_removed_passage_blocks_the_thread_until_an_editor_decides() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    if skip_before_079(&b) {
        return;
    }
    let t = tag("qr-blocked");
    let (frag, frag_sid, thread, thread_sid) = quoting(&b, &t);
    b.save(&frag, &format!("{t} the bench by the pear tree, gone now."))
        .unwrap();
    b.publish(&frag, None).unwrap();

    match b.refresh_quotes(&thread, None) {
        Err(CoreError::QuotesBlocked { quotes }) => {
            let q = quotes
                .iter()
                .find(|q| q.id.eq_ignore_ascii_case(&frag_sid))
                .unwrap_or_else(|| panic!("{quotes:?}"));
            assert_eq!(q.class, BlockerClass::PassageRemoved);
        }
        other => panic!("a blocked refresh: {other:?}"),
    }
    let run = b
        .run_quote_refresh(&RunScope::Threads(vec![ServerId(thread_sid.clone())]))
        .unwrap();
    let skip = run
        .skipped
        .iter()
        .find(|s| same(&s.thread, &thread_sid))
        .unwrap_or_else(|| panic!("skipped: {run:?}"));
    assert_eq!(skip.reason, SkipReason::Blocked);
    assert_eq!(skip.quotes[0].class, BlockerClass::PassageRemoved);
    assert_eq!(run.threads, 0);

    let Some(queue) = queue_or_skip(&b) else {
        return;
    };
    let blocked = queue
        .iter()
        .find(|e| e.kind == EntryKind::Blocked && same(&e.thread, &thread_sid))
        .unwrap_or_else(|| panic!("on the queue: {queue:?}"));
    assert_eq!(blocked.blockers[0].class, BlockerClass::PassageRemoved);

    let marked = b
        .editorial_action(EditorialAction::Mark, &[ServerId(thread_sid.clone())])
        .unwrap();
    assert!(marked[0].outcome.is_ok(), "{marked:?}");
    let bogus = ServerId("01k2n0tathread000000000001".into());
    let noticed = b
        .editorial_action(
            EditorialAction::Notice,
            &[bogus.clone(), ServerId(thread_sid.clone())],
        )
        .unwrap();
    assert_eq!(noticed.len(), 2);
    assert_eq!(noticed[0].thread, bogus, "in the order sent");
    assert!(noticed[0].outcome.is_err(), "{noticed:?}");
    assert!(same(&noticed[1].thread, &thread_sid));
    assert!(noticed[1].outcome.is_ok(), "{noticed:?}");
    wait_until("the noticed version", Duration::from_secs(20), || {
        b.sync_now().unwrap();
        b.item(&thread).is_some_and(|i| i.version >= 2)
    });
}

/// Withdraw goes one thread at a time: Burrow sends one, and the studio
/// refuses two with a 400 (asked directly, since Burrow never sends them).
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn withdraw_from_the_queue_is_one_thread_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    if skip_before_079(&b) || !b.editorial_served() {
        return;
    }
    let t = tag("qr-withdraw");
    let (frag, _, thread, thread_sid) = quoting(&b, &t);
    b.save(&frag, &format!("{t} no passage now.")).unwrap();
    b.publish(&frag, None).unwrap();
    let two = [ServerId(thread_sid.clone()), ServerId("x".into())];
    assert!(b.editorial_action(EditorialAction::Withdraw, &two).is_err());
    let (st, _) = owner(
        "POST",
        &e2e().url,
        "/api/editorial-queue/actions",
        Some(serde_json::json!({ "action": "withdraw", "threads": [thread_sid, "x"] })),
    );
    assert_eq!(st, 400);
    let r = b
        .editorial_action(EditorialAction::Withdraw, &[ServerId(thread_sid.clone())])
        .unwrap();
    assert!(r[0].outcome.is_ok(), "{r:?}");
    wait_until("the withdrawal", Duration::from_secs(20), || {
        b.sync_now().unwrap();
        b.item(&thread)
            .is_some_and(|i| i.status == Status::Withdrawn)
    });
}

/// The settings are written partially: a schedule alone leaves the limit
/// and every other setting as they were.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn quote_refresh_settings_round_trip_and_leave_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    if skip_before_079(&b) {
        return;
    }
    let e = e2e();
    let before = b.quote_refresh_settings().unwrap().expect("0.79 settings");
    let (_, raw_before) = owner("GET", &e.url, "/api/settings", None);
    let saved = b
        .save_quote_refresh_settings(&QuoteRefreshSettings {
            schedule: Some(Schedule::Every6Hours),
            limit: None,
        })
        .unwrap();
    assert_eq!(saved.schedule, Some(Schedule::Every6Hours));
    assert_eq!(saved.limit, before.limit, "the limit stays");
    let saved = b
        .save_quote_refresh_settings(&QuoteRefreshSettings {
            schedule: None,
            limit: Some(100),
        })
        .unwrap();
    assert_eq!(
        (saved.schedule, saved.limit),
        (Some(Schedule::Every6Hours), Some(100))
    );
    let (_, raw) = owner("GET", &e.url, "/api/settings", None);
    assert_eq!(raw["quoteRefresh"], "every-6-hours");
    assert_eq!(raw["quoteRefreshLimit"], 100);
    for (k, v) in raw_before.as_object().unwrap() {
        if !k.starts_with("quoteRefresh") && k != "updated" && k != "revision" {
            assert_eq!(&raw[k], v, "{k} is left as it was");
        }
    }
    b.save_quote_refresh_settings(&before).unwrap();
    let (_, raw) = owner("GET", &e.url, "/api/settings", None);
    assert_eq!(raw["quoteRefresh"], raw_before["quoteRefresh"]);
}

/// "In response to": a reply from another blyg, one quoting its target
/// and one not, labelled here as the studio labels it in `GET /reading`'s
/// `inResponseTo`: the target's heading, its opening when the reply
/// quotes nothing, and where it reads (`~own` for your own post).
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn in_response_to_reads_as_the_studio_reads_it() {
    let e = e2e();
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    if skip_before_079(&me) {
        return;
    }
    let other = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("irt");
    let (_, mine) = published(
        &me,
        Kind::Thread,
        &format!("# {t} on gates\n\nThe gate was green before the rain."),
        None,
    );
    let back = other.subscribe(&e.url, Some("Back")).unwrap();
    let _unsub_back = Unsub(&other, back.id.clone());
    sync_until_held(&other, &[&mine]);
    let held = reading_item(&other, &mine).unwrap();
    let of = RemoteRef {
        origin: held.origin.clone(),
        id: mine.clone(),
        version: held.version,
        cited: None,
    };
    let mut replies = vec![];
    for body in [
        format!("![[{mine}]]\n\n{t} quoting it."),
        format!("{t} answering without a quote."),
    ] {
        let stub = other.create_stub(&of, &body).unwrap();
        other.sync_now().unwrap();
        other.publish(&stub, None).expect("publish the stub");
        replies.push(sid_of(&other, &stub));
    }

    let sub = me.subscribe(&src_url, Some("Replies")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    let want: Vec<&str> = replies.iter().map(String::as_str).collect();
    sync_until_held(&me, &want);

    // Burrow holds both replies (its sync reads `/reading/imported`), but the
    // studio's Feed lens need not list both: the second reply supersedes the
    // first (studio `settleImportedBackground`: a blyg's item followed by a
    // newer one within three minutes goes to Background), and `created` is
    // kept to the second, so the first leaves the Feed exactly when the two
    // were published in different seconds. The Raw lens (`raw=true`) lists
    // what came in with no Background applied and still answers
    // `inResponseTo`, so it is what is compared; a reply the Feed leaves out
    // must be in Background for that reason.
    let list = |query: &str| {
        let (st, raw) = owner(
            "GET",
            &e.url,
            &format!("/api/reading?sub={}&limit=50{query}", sub.id),
            None,
        );
        assert_eq!(st, 200, "{raw}");
        raw
    };
    let rows_of = |raw: &Value| {
        raw["entries"]
            .as_array()
            .or_else(|| raw["items"].as_array())
            .cloned()
            .unwrap_or_default()
    };
    let row = |rows: &[Value], rid: &str| {
        rows.iter()
            .find(|x| x["imported"]["remoteId"] == rid)
            .cloned()
    };
    let lists_all = |raw: &Value| {
        let rows = rows_of(raw);
        replies.iter().all(|rid| row(&rows, rid).is_some())
    };
    let read = || list("&raw=true");
    if !wait::poll_until(Duration::from_secs(10), Duration::from_millis(100), || {
        lists_all(&read())
    }) {
        let feed = list("");
        let background = list("&background=true");
        let (_, imp) = owner("GET", &e.url, "/api/reading/imported?limit=100", None);
        panic!(
            "the studio's Raw lens never named both replies {replies:?} within 10 s \
             (Burrow held both). Feed: {feed}\nBackground: {background}\n\
             /api/reading/imported: {imp}"
        );
    }
    let (feed, background) = (rows_of(&list("")), rows_of(&list("&background=true")));
    for rid in &replies {
        if row(&feed, rid).is_some() {
            continue;
        }
        let placed = row(&background, rid)
            .unwrap_or_else(|| panic!("{rid} is in neither the Feed nor Background"));
        assert!(
            placed["background"]["reasons"]
                .as_array()
                .is_some_and(|r| r.iter().any(|x| x == "superseded")),
            "{rid} left the Feed for another reason: {placed}"
        );
    }
    let raw = read();
    let entries = raw["entries"]
        .as_array()
        .or_else(|| raw["items"].as_array())
        .unwrap_or_else(|| panic!("{raw}"));
    for (rid, quoted) in replies.iter().zip([true, false]) {
        let theirs = entries
            .iter()
            .find(|x| x["imported"]["remoteId"] == rid.as_str())
            .unwrap_or_else(|| panic!("{rid} in {raw}"))["inResponseTo"]
            .clone();
        let ours = me
            .in_response_to(&sub.id, &RemoteId::from(rid.as_str()))
            .expect("a reply has a target");
        assert_eq!(theirs["quoted"], quoted, "{theirs}");
        assert_eq!(
            theirs["excerpt"].as_str(),
            ours.excerpt.as_deref(),
            "{theirs}"
        );
        assert_eq!(ours.quoted, quoted);
        assert_eq!(theirs["label"].as_str(), ours.label.as_deref(), "{theirs}");
        assert_eq!(
            theirs["sub"].as_str(),
            ours.sub.as_ref().map(|s| s.as_str())
        );
        assert_eq!(ours.sub.as_ref().map(|s| s.as_str()), Some("~own"));
        assert_eq!(theirs["id"].as_str(), ours.id.as_deref());
        assert_eq!(theirs["version"].as_u64(), ours.version.map(u64::from));
    }
}

/// `RunScope::All` asks for every stale thread at once (`{all: true}`),
/// past the schedule's limit; a run with nothing stale says so.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn run_now_over_every_thread() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    if skip_before_079(&b) {
        return;
    }
    let run = b.run_quote_refresh(&RunScope::All).unwrap();
    assert!(run.deferred.is_empty(), "all means past the limit: {run:?}");
    assert!(!run.line().is_empty());
    let again = b.run_quote_refresh(&RunScope::All).unwrap();
    assert_eq!(again.threads, 0, "{again:?}");
}
