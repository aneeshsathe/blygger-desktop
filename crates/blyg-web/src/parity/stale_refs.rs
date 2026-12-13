//! --- web 0.80 --- Stale Refs: studio 0.79's rename of Updates (the
//! screen's name only; its key stays `updates`), with what 0.79 added
//! (blygger-studio `src/ui/updates.tsx`; quote-refresh-plan §8.4, §9
//! (other repo: blygger-spec)):
//!
//! - **quote refresh** (`blyg_core::quote_refresh`): the schedule as the
//!   settings say it, **Run now** (as the schedule would), **Refresh All**
//!   (`{all: true}`, asked first with what it will do) and the last 30
//!   runs, newest first;
//! - **a row's refresh**: one run naming that thread (`{threads: [id]}`),
//!   and a sentence saying what it did, kept on the row and, as the latest
//!   outcome, at the top of the page;
//! - **the editorial queue** (`blyg_core::editorial`): flags (a quote a run
//!   re-baked, its words before and after as a word diff) with **Fine**
//!   (dismiss), and blocked threads named by class in the warn colour,
//!   with **replace with a notice**, **mark for editing** and **withdraw**
//!   (one at a time), the first two for many threads at once. Notice and
//!   withdraw are asked first (skill `client-security`).
//!
//! Each part is shown where the capabilities list its operation and hidden
//! otherwise; a blyg without `runQuoteRefresh` keeps the older refresh of
//! one thread (`updates.rs`, `refreshItem`). The shapes and the words that
//! the desktop shares live in blyg-core; what is the studio page's own
//! (its sentences for a row's outcome and for Refresh All) is here.

use std::collections::HashMap;

use blyg_core::editorial::{
    ACTION_OPERATION, DISMISS_OPERATION, EditorialAction, EditorialEntry, EntryKind,
    LIST_OPERATION, parse_queue, parse_results,
};
use blyg_core::model::ServerId;
use blyg_core::quote_refresh::{
    LIMITS, QuoteRefreshSettings, RUN_OPERATION, RUNS_OPERATION, RefreshRun, RunScope, Schedule,
    SkipReason, Trigger, parse_runs,
};
use blyg_core::upkeep::ThreadFreshness;
use serde::Serialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use super::{err_out, err_text};
use crate::api::{self, ApiError, Request, enc};
use crate::{Burrow, at, json, vm};

pub const RUNS_PATH: &str = "/api/quote-refresh/runs";
pub const RUN_PATH: &str = "/api/quote-refresh/run";
pub const QUEUE_PATH: &str = "/api/editorial-queue";
pub const ACTIONS_PATH: &str = "/api/editorial-queue/actions";

/// The page's note (studio's `UPDATES_NOTE`).
pub const NOTE: &str = "Quotes in your threads whose sources have changed since you published. \
     Quote refresh re-bakes them (Settings › Housekeeping), or press Refresh All or a row's \
     refresh. What needs your judgment waits here, for you or an agent you have given a token.";

/// What a run did, in a sentence; `judgment`: it needs you (the warn
/// colour, never a failure).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    pub text: String,
    pub judgment: bool,
}

/// The latest outcome, at the top of the page.
#[derive(Debug, Clone, Serialize)]
struct Latest {
    title: String,
    text: String,
    judgment: bool,
}

/// Stale Refs' own state. Nothing here is persisted.
#[derive(Default)]
pub struct StaleRefs {
    /// `GET /api/quote-refresh/runs`, once read (or why not).
    runs: Option<Result<Vec<RefreshRun>, String>>,
    /// `GET /api/editorial-queue`, once read (or why not).
    queue: Option<Result<Vec<EditorialEntry>, String>>,
    /// What each row's last refresh said, by server id.
    rows: HashMap<String, Said>,
    latest: Option<Latest>,
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn plural_s(n: usize, one: &str) -> String {
    plural(n, one, &format!("{one}s"))
}

/// Studio's `rowOutcome`: what one row's refresh did.
pub fn row_outcome(run: &RefreshRun) -> Said {
    let said = |text: String, judgment| Said { text, judgment };
    if run.threads > 0 {
        return said(
            format!(
                "Refreshed: {} re-baked and republished, flagged below for a second look.",
                plural_s(run.quotes as usize, "quote")
            ),
            false,
        );
    }
    match run.skipped.first().map(|s| s.reason) {
        Some(SkipReason::Blocked) => {
            return said(
                "Needs your judgment: a quoted source is gone or changed under it. Moved to your queue."
                    .into(),
                true,
            );
        }
        Some(SkipReason::UnpublishedEdits) => {
            return said(
                "Needs your judgment: it has unpublished edits. Publish or discard them, then refresh."
                    .into(),
                true,
            );
        }
        _ => {}
    }
    if !run.deferred.is_empty() {
        return said(
            "Held back: it would notify a blyg more than this run allows. Try again later.".into(),
            false,
        );
    }
    if let Some(e) = run.errors.first() {
        return said(format!("Could not refresh: {}", e.error), false);
    }
    said(
        "Nothing to refresh: its quotes are current now.".into(),
        false,
    )
}

/// Studio's `refreshAllPrompt`: what Refresh All will do, from the counts
/// on the page. `(title, body)`.
pub fn refresh_all_prompt(rows: &[ThreadFreshness]) -> (String, String) {
    let ready: Vec<&ThreadFreshness> = rows
        .iter()
        .filter(|r| r.blocking == 0 && !r.dirty)
        .collect();
    let quotes: usize = ready.iter().map(|r| r.stale as usize).sum();
    let edited = rows.iter().filter(|r| r.blocking == 0 && r.dirty).count();
    let blocked = rows.iter().filter(|r| r.blocking > 0).count();
    let one = |n: usize, a: &'static str, b: &'static str| if n == 1 { a } else { b };
    let mut body = vec![format!(
        "{} {} ready to republish, re-baking {}.",
        plural_s(ready.len(), "thread"),
        one(ready.len(), "is", "are"),
        plural_s(quotes, "stale quote")
    )];
    if blocked > 0 {
        body.push(format!(
            "{} {} your judgment and {} to your queue.",
            plural_s(blocked, "thread"),
            one(blocked, "needs", "need"),
            one(blocked, "goes", "go")
        ));
    }
    if edited > 0 {
        body.push(format!(
            "{} with unpublished edits {} left alone.",
            plural_s(edited, "thread"),
            one(edited, "is", "are")
        ));
    }
    body.push(
        "Each thread becomes a new version with a generated note and notifies the blygs it \
         quotes. This can take a while: a second or two per thread. A blyg quoted more than 20 \
         times waits for the next run."
            .into(),
    );
    (
        format!("Refresh {}?", plural_s(ready.len(), "thread")),
        body.join(" "),
    )
}

/// What Refresh All did (studio's toast).
pub fn all_toast(run: &RefreshRun) -> String {
    let mut parts = vec![format!(
        "Re-baked {} in {}.",
        plural_s(run.quotes as usize, "quote"),
        plural_s(run.threads as usize, "thread")
    )];
    if !run.skipped.is_empty() {
        parts.push(format!("{} need your judgment.", run.skipped.len()));
    }
    if !run.deferred.is_empty() {
        parts.push(format!("{} wait for the next run.", run.deferred.len()));
    }
    if !run.errors.is_empty() {
        parts.push(format!("{}.", plural_s(run.errors.len(), "error")));
    }
    parts.join(" ")
}

/// What Run now did (studio's toast).
pub fn run_now_toast(run: &RefreshRun) -> String {
    if run.threads > 0 {
        format!("Re-baked {}.", plural_s(run.threads as usize, "thread"))
    } else {
        "Nothing to re-bake.".into()
    }
}

/// Studio's `runLine`: when, what started it, and what it did, leaving out
/// zeros.
pub fn run_line(run: &RefreshRun, now: chrono::DateTime<chrono::Utc>) -> String {
    let mut parts = vec![
        vm::relative_time(&run.started, now),
        match run.trigger {
            Trigger::Manual => "run now",
            _ => "scheduled",
        }
        .to_string(),
        format!("{} re-baked", plural_s(run.threads as usize, "thread")),
    ];
    if run.flags > 0 {
        parts.push(plural_s(run.flags as usize, "flag"));
    }
    if !run.skipped.is_empty() {
        parts.push(format!("{} left for you", run.skipped.len()));
    }
    if !run.deferred.is_empty() {
        parts.push(format!("{} deferred", run.deferred.len()));
    }
    if !run.errors.is_empty() {
        parts.push(plural_s(run.errors.len(), "error"));
    }
    if let Some(ms) = run.largest_gap_ms {
        parts.push(format!("largest gap {:.1} s", ms as f64 / 1000.0));
    }
    parts.retain(|p| !p.is_empty());
    parts.join(" · ")
}

/// "Daily at 07:00, up to 25 threads a run"; off, in studio's words
/// (`FREQUENCY_LABEL.manual`), "Off: runs only when you press Run now".
pub fn schedule_line(s: &QuoteRefreshSettings) -> String {
    let how = match s.schedule.unwrap_or(Schedule::Manual) {
        Schedule::Manual => "Off: runs only when you press Run now",
        other => other.label(),
    };
    format!(
        "{how}, up to {} threads a run",
        s.limit.unwrap_or(blyg_core::quote_refresh::DEFAULT_LIMIT)
    )
}

/// What an editorial action did, said of the threads it was done to.
fn acted_words(action: EditorialAction) -> &'static str {
    match action {
        EditorialAction::Notice => "Blocked quotes replaced with notices, and republished.",
        EditorialAction::Mark => "Marked for editing (on the editing backlog).",
        EditorialAction::Withdraw => "Withdrawn; its page now says so.",
    }
}

/// A flagged quote whose words are the same (a partial quote whose passage
/// held while the post around it changed): the diff would show nothing.
pub const UNCHANGED: &str = "The passage is unchanged; the post around it changed.";

/// A flag's judgement, in studio's words.
pub fn judgement(label: &str) -> String {
    match label {
        // Studio says "not judged"; plainer here (the 0.34.0 web pass, P4).
        "not-judged" => "meaning not checked".into(),
        "same-meaning" => "same meaning".into(),
        "meaning-changed" => "meaning changed".into(),
        "reversed" => "reversed".into(),
        "error" => "could not judge".into(),
        other => other.into(),
    }
}

/// The question an action asks first (notice and withdraw), studio's words.
fn confirm(action: EditorialAction, n: usize) -> Option<Value> {
    match action {
        EditorialAction::Notice => Some(json!({
            "title": if n == 1 {
                "Replace the blocked quotes with notices?".to_string()
            } else {
                format!("Replace the blocked quotes in {} with notices?", plural_s(n, "thread"))
            },
            "body": "Each blocked quote becomes one line saying a quotation stood here and why, \
                     marked as generated text, and the thread is republished. The quoted words \
                     are not kept.",
            "ok": "Replace and republish",
            "danger": false,
        })),
        EditorialAction::Withdraw => Some(json!({
            "title": "Withdraw this thread?",
            "body": "Withdrawal is permanent: its page will say it was withdrawn, and its \
                     pinned versions stay.",
            "ok": "Withdraw",
            "danger": true,
        })),
        EditorialAction::Mark => None,
    }
}

fn action_of(word: &str) -> Option<EditorialAction> {
    Some(match word {
        "notice" => EditorialAction::Notice,
        "mark" => EditorialAction::Mark,
        "withdraw" => EditorialAction::Withdraw,
        _ => return None,
    })
}

fn req(r: Request) -> String {
    json(&json!({ "req": r }))
}

fn error(words: &str) -> String {
    json(&json!({ "error": words }))
}

#[derive(Serialize)]
struct Flag {
    id: String,
    /// The thread, by server id, and here (to open it), when held.
    thread: String,
    open: Option<String>,
    title: String,
    judged: String,
    /// The quote's words before and after, as escaped HTML with `<del>` and
    /// `<ins>` (`writing::diff_html`).
    diff: String,
    /// [`UNCHANGED`] when the words before and after are the same.
    unchanged: Option<&'static str>,
}

/// What `upd_view` adds to a row: its blocking quotes' classes, whether
/// it's on the editing backlog, and what its last refresh said.
#[derive(Serialize, Default)]
pub struct RowExtra {
    pub classes: Vec<&'static str>,
    pub marked: bool,
    pub outcome: Option<Said>,
}

impl Burrow {
    fn sr_queue(&self) -> &[EditorialEntry] {
        match &self.parity.refs.queue {
            Some(Ok(q)) => q,
            _ => &[],
        }
    }

    /// The row's extras (`updates.rs` `upd_view`).
    pub(crate) fn sr_row_extra(&self, t: &ThreadFreshness) -> RowExtra {
        let queued = self
            .sr_queue()
            .iter()
            .find(|e| e.kind == EntryKind::Blocked && e.thread.0 == t.id);
        let mut classes: Vec<&'static str> = t
            .quotes
            .iter()
            .filter(|q| q.status.is_blocking())
            .filter_map(|q| q.class())
            .map(|c| c.words())
            .collect();
        if classes.is_empty()
            && t.blocking > 0
            && let Some(e) = queued
        {
            classes = e.blockers.iter().map(|b| b.class.words()).collect();
        }
        RowExtra {
            classes,
            marked: queued.is_some(),
            outcome: self.parity.refs.rows.get(&t.id).cloned(),
        }
    }

    /// The listed threads' reports (empty until read).
    fn sr_listed(&self) -> &[ThreadFreshness] {
        match &self.parity.stale {
            Some(Ok(l)) => l,
            _ => &[],
        }
    }

    fn sr_title(&self, sid: &str) -> String {
        self.store
            .by_server(sid)
            .and_then(|l| self.store.item(&l))
            .map(|i| vm::item_title(&i))
            .or_else(|| {
                self.sr_queue()
                    .iter()
                    .find(|e| e.thread.0 == sid && !e.title.is_empty())
                    .map(|e| e.title.clone())
            })
            .unwrap_or_else(|| format!("Thread {}", sid.chars().take(8).collect::<String>()))
    }

    /// Read them all again when next shown: after a run or an action, the
    /// stale list, the runs and the queue have all moved.
    fn sr_forget(&mut self) {
        self.parity.stale = None;
        self.parity.probed.clear();
        self.parity.refs.runs = None;
        self.parity.refs.queue = None;
    }
}

#[wasm_bindgen]
impl Burrow {
    /// What Stale Refs still has to read: `{runs, queue}`, each a path, or
    /// null when read already or not offered.
    pub fn sr_paths(&self) -> String {
        let live = self.is_live();
        let runs = (live && self.can(RUNS_OPERATION) && self.parity.refs.runs.is_none())
            .then_some(RUNS_PATH);
        let queue = (live && self.can(LIST_OPERATION) && self.parity.refs.queue.is_none())
            .then_some(QUEUE_PATH);
        json(&json!({ "runs": runs, "queue": queue }))
    }

    /// `GET /api/quote-refresh/runs`'s answer: `{n}` or `{error, code}`.
    pub fn sr_runs_loaded(&mut self, status: u16, body: &str) -> String {
        match api::read(status, body, None) {
            Ok(v) => match parse_runs(&v) {
                Some(runs) => {
                    let n = runs.len();
                    self.parity.refs.runs = Some(Ok(runs));
                    json(&json!({ "n": n }))
                }
                None => {
                    let e = "The blyg's answer wasn't a list of runs";
                    self.parity.refs.runs = Some(Err(e.into()));
                    error(e)
                }
            },
            Err(e) => {
                self.parity.refs.runs = Some(Err(err_text(&e)));
                err_out(&e)
            }
        }
    }

    /// `GET /api/editorial-queue`'s answer: `{n}` or `{error, code}`.
    pub fn sr_queue_loaded(&mut self, status: u16, body: &str) -> String {
        match api::read(status, body, None) {
            Ok(v) => match parse_queue(&v) {
                Some(q) => {
                    let n = q.len();
                    self.parity.refs.queue = Some(Ok(q));
                    json(&json!({ "n": n }))
                }
                None => {
                    let e = "The blyg's answer wasn't the editorial queue";
                    self.parity.refs.queue = Some(Err(e.into()));
                    error(e)
                }
            },
            Err(e) => {
                self.parity.refs.queue = Some(Err(err_text(&e)));
                err_out(&e)
            }
        }
    }

    /// Stale Refs beside the stale list (`upd_view`): `{note, canRuns,
    /// canRun, canQueue, canAct, canDismiss, schedule, runs, runsError,
    /// outcome, flags, queueError}`. `schedule` is null until the settings
    /// are read; `runs` are lines, newest first.
    pub fn sr_view(&self, now_ms: f64) -> String {
        let now = at(now_ms);
        let live = self.is_live();
        let can = |op| live && self.can(op);
        let settings = QuoteRefreshSettings::from_settings(&self.w_settings());
        let (runs, runs_error) = match &self.parity.refs.runs {
            Some(Ok(r)) => (r.iter().map(|r| run_line(r, now)).collect::<Vec<_>>(), None),
            Some(Err(e)) => (vec![], Some(e.clone())),
            None => (vec![], None),
        };
        let flags: Vec<Flag> = self
            .sr_queue()
            .iter()
            .filter(|e| e.kind == EntryKind::Flag)
            .map(|e| Flag {
                id: e.id.clone(),
                thread: e.thread.0.clone(),
                open: self.store.by_server(&e.thread.0).map(|l| l.0),
                // As the rows name it (the queue's own title, which quotes
                // a heading-less thread, only when this browser has none).
                title: self.sr_title(&e.thread.0),
                judged: judgement(e.quote.as_ref().map_or("not-judged", |q| q.label.as_str())),
                diff: e
                    .quote
                    .as_ref()
                    .map(|q| crate::writing::diff_html(&q.old_text, &q.new_text))
                    .unwrap_or_default(),
                unchanged: e
                    .quote
                    .as_ref()
                    .filter(|q| same_words(&q.old_text, &q.new_text))
                    .map(|_| UNCHANGED),
            })
            .collect();
        let queue_error = match &self.parity.refs.queue {
            Some(Err(e)) => Some(e.clone()),
            _ => None,
        };
        json(&json!({
            "note": NOTE,
            "canRuns": can(RUNS_OPERATION),
            "canRun": can(RUN_OPERATION),
            "canQueue": can(LIST_OPERATION),
            "canAct": can(ACTION_OPERATION),
            "canDismiss": can(DISMISS_OPERATION),
            "schedule": settings.as_ref().filter(|_| can(RUNS_OPERATION)).map(schedule_line),
            "runs": runs,
            "runsError": runs_error,
            "outcome": self.parity.refs.latest,
            "flags": flags,
            "queueError": queue_error,
        }))
    }

    /// Check again: the runs and the queue are read again when next shown.
    pub fn sr_forget_all(&mut self) {
        self.parity.refs.runs = None;
        self.parity.refs.queue = None;
    }

    /// A run now: `scope` is `now` (as the schedule would), `all` (Refresh
    /// All) or a thread's server id (its row). `{req}` or `{error}`.
    pub fn sr_run_request(&self, scope: &str) -> String {
        if !(self.is_live() && self.can(RUN_OPERATION)) {
            return error(if self.can(RUNS_OPERATION) {
                "This sign-in can't publish, so it can't refresh quotes"
            } else {
                "Your blyg doesn't refresh quotes on a schedule"
            });
        }
        if self.offline {
            return error("Refreshing quotes needs a connection");
        }
        let scope = match scope {
            "now" => RunScope::Scheduled,
            "all" => RunScope::All,
            sid => RunScope::Threads(vec![ServerId(sid.to_string())]),
        };
        req(Request {
            method: "POST",
            path: RUN_PATH.into(),
            body: scope.body(),
        })
    }

    /// Refresh All's question: `{title, body}`.
    pub fn sr_all_prompt(&self) -> String {
        let (title, body) = refresh_all_prompt(self.sr_listed());
        json(&json!({ "title": title, "body": body }))
    }

    /// What a run did, for the `scope` it was asked with: `{toast}` (Run
    /// now, Refresh All), `{outcome}` (a row: kept on it and at the top),
    /// or `{error, code}`. Everything is read again after.
    pub fn sr_ran(&mut self, scope: &str, status: u16, body: &str) -> String {
        let run = match api::read(status, body, None) {
            Ok(v) => match serde_json::from_value::<RefreshRun>(v) {
                Ok(r) => r,
                Err(_) => return error("The blyg's answer wasn't a run"),
            },
            Err(e) => {
                if !matches!(scope, "now" | "all") {
                    self.parity.refs.rows.insert(
                        scope.to_string(),
                        Said {
                            text: err_text(&e),
                            judgment: false,
                        },
                    );
                }
                return err_out(&e);
            }
        };
        self.sr_forget();
        // Run now and Refresh All are kept at the top too, as a row's
        // refresh is (the 0.34.0 web pass, I1: a toast can be missed).
        let ran = |title: &str, text: String| Latest {
            title: title.into(),
            text,
            judgment: false,
        };
        match scope {
            "now" => {
                let t = run_now_toast(&run);
                self.parity.refs.latest = Some(ran("Run now", t.clone()));
                json(&json!({ "toast": t }))
            }
            "all" => {
                let t = all_toast(&run);
                self.parity.refs.latest = Some(ran("Refresh All", t.clone()));
                json(&json!({ "toast": t }))
            }
            sid => {
                let said = row_outcome(&run);
                self.parity.refs.latest = Some(Latest {
                    title: self.sr_title(sid),
                    text: said.text.clone(),
                    judgment: said.judgment,
                });
                self.parity.refs.rows.insert(sid.to_string(), said.clone());
                json(&json!({ "outcome": said }))
            }
        }
    }

    /// An action on blocked threads (`notice`, `mark`, `withdraw`) for the
    /// server ids in `sids_json`: `{req, confirm}` (`confirm`: what to ask
    /// first, or null) or `{error}`.
    pub fn sr_action_request(&self, action: &str, sids_json: &str) -> String {
        let Some(action) = action_of(action) else {
            return error("That isn't an action on the queue");
        };
        if !(self.is_live() && self.can(ACTION_OPERATION)) {
            return error("This sign-in can't work the editorial queue");
        }
        if self.offline {
            return error("This needs a connection");
        }
        let sids: Vec<ServerId> = serde_json::from_str::<Vec<String>>(sids_json)
            .unwrap_or_default()
            .into_iter()
            .map(ServerId)
            .collect();
        if !action.takes(sids.len()) {
            return error(match action {
                EditorialAction::Withdraw => "Withdraw one thread at a time",
                _ if sids.is_empty() => "Choose a thread first",
                _ => "Too many threads at once: choose fewer",
            });
        }
        json(&json!({
            "req": Request { method: "POST", path: ACTIONS_PATH.into(), body: Some(action.body(&sids)) },
            "confirm": confirm(action, sids.len()),
        }))
    }

    /// The answer to `action` (`notice`, `mark`, `withdraw`): `{toast}`
    /// saying what was done (also kept at the top of the page), or
    /// `{error}` naming each refusal (one result per thread, in order). The
    /// list and the queue are read again.
    pub fn sr_acted(&mut self, action: &str, status: u16, body: &str) -> String {
        let results = match api::read(status, body, None) {
            Ok(v) => match parse_results(&v) {
                Some(r) => r,
                None => return error("The blyg's answer wasn't a list of results"),
            },
            Err(e) => return err_out(&e),
        };
        self.sr_forget();
        let refused: Vec<String> = results
            .iter()
            .filter_map(|r| {
                r.outcome
                    .as_ref()
                    .err()
                    .map(|e| format!("{}: {e}", self.sr_title(&r.thread.0)))
            })
            .collect();
        if refused.is_empty() {
            let title = match results.as_slice() {
                [one] => self.sr_title(&one.thread.0),
                many => plural_s(many.len(), "thread"),
            };
            let text = action_of(action)
                .map(acted_words)
                .unwrap_or("Done.")
                .to_string();
            let toast = format!("{title}: {text}");
            self.parity.refs.latest = Some(Latest {
                title,
                text,
                judgment: false,
            });
            json(&json!({ "toast": toast }))
        } else {
            error(&refused.join(" · "))
        }
    }

    /// Fine: dismiss entry `id`. `{req}` or `{error}`.
    pub fn sr_dismiss_request(&self, id: &str) -> String {
        if !(self.is_live() && self.can(DISMISS_OPERATION)) {
            return error("This sign-in can't work the editorial queue");
        }
        req(Request {
            method: "POST",
            path: format!("{QUEUE_PATH}/{}/dismiss", enc(id)),
            body: None,
        })
    }

    /// The dismissal's answer: `{gone}` (dismissed, or not open any more),
    /// or `{error, code}`.
    pub fn sr_dismissed(&mut self, id: &str, status: u16, body: &str) -> String {
        match api::read(status, body, None) {
            Ok(_) | Err(ApiError::NotFound) => {
                if let Some(Ok(q)) = &mut self.parity.refs.queue {
                    q.retain(|e| e.id != id);
                }
                json(&json!({ "gone": true }))
            }
            Err(e) => err_out(&e),
        }
    }
}

// ------------------------------------------------------------ settings

/// Settings › Housekeeping as the sheet shows it, or `None` where the blyg
/// doesn't serve quote refresh (or its settings don't carry the keys).
pub(crate) fn housekeeping_form(settings: &Value, served: bool) -> Option<Value> {
    if !served {
        return None;
    }
    let s = QuoteRefreshSettings::from_settings(settings)?;
    Some(json!({
        "schedule": s.schedule.map(Schedule::as_str),
        "limit": s.limit,
        "options": Schedule::ALL.iter().map(|o| json!([o.as_str(), o.label()])).collect::<Vec<_>>(),
        "limits": LIMITS,
    }))
}

/// The keys of a Settings save that change quote refresh: only those that
/// differ from `cur`, and only where `cur` carries them.
pub(crate) fn housekeeping_patch(cur: &Value, form: &Value) -> serde_json::Map<String, Value> {
    let Some(was) = QuoteRefreshSettings::from_settings(cur) else {
        return serde_json::Map::new();
    };
    let new = QuoteRefreshSettings::from_settings(form).unwrap_or_default();
    let changed = QuoteRefreshSettings {
        schedule: new
            .schedule
            .filter(|s| was.schedule.is_some() && Some(*s) != was.schedule),
        limit: new
            .limit
            .filter(|n| was.limit.is_some() && Some(*n) != was.limit),
    };
    match changed.to_json() {
        Value::Object(m) => m,
        _ => serde_json::Map::new(),
    }
}

/// The same words, spacing aside.
fn same_words(a: &str, b: &str) -> bool {
    a.split_whitespace().eq(b.split_whitespace())
}
