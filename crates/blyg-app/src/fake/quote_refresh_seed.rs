//! --- quote refresh --- The sample blyg's quote refresh and editorial
//! queue (studio 0.79; `blyg_core::quote_refresh`, `blyg_core::editorial`),
//! for `BLYGGER_FAKE=1` and the UI tests.
//!
//! The daemon runs daily, 25 threads a run; two earlier runs are listed
//! (a scheduled one that re-baked a quote, and one that had nothing to
//! do), and the queue holds the flag the first one left. A run now works
//! over the sample's stale quotes (`upkeep_seed`): a clean stale thread is
//! refreshed and flagged, a blocked one is skipped with each quote's class
//! and put on the queue. The queue's blocked entries are the posts the
//! `upkeep-needs-you` scene and tests block (`FakeUpkeep::add_blocked`);
//! a notice or a withdrawal takes one off.
//!
//! The TK records' gate answers "by position" unless a test says
//! otherwise, so the position warning's scene keeps its warning.

use std::collections::HashSet;

use blyg_core::editorial::{ActionResult, EditorialAction, EditorialEntry, EntryKind, FlagQuote};
use blyg_core::quote_refresh::{
    QuoteRefreshSettings, RefreshRun, RunScope, Schedule, SkipReason, Skipped, Trigger,
};
use blyg_core::upkeep::BlockedQuote;
use blyg_core::{CoreError, LocalId, Result, ServerId, Status};
use chrono::Utc;

use super::State;

/// What the fake remembers.
#[derive(Debug)]
pub struct Seed {
    pub settings: QuoteRefreshSettings,
    /// Newest first.
    pub runs: Vec<RefreshRun>,
    /// Flags, newest first.
    pub flags: Vec<EditorialEntry>,
    /// Entries dismissed (blocked entries are made on each read).
    pub dismissed: HashSet<String>,
    /// Threads marked for editing (they stay on the queue).
    pub marked: HashSet<LocalId>,
    /// Tests: the blyg keeps TK records with their scopes (studio 0.79.1+).
    pub tk_records_follow_content: bool,
    /// Quote refresh is offered (a blyg before studio 0.79 answers no).
    pub served: bool,
    /// The editorial queue is offered to this sign-in (`owner:editorial`).
    pub editorial: bool,
    /// How many times "in response to" has been asked (a test counts it
    /// where it is answered).
    pub irt_calls: u64,
    seq: u32,
}

impl Default for Seed {
    fn default() -> Self {
        let flag = EditorialEntry {
            id: "flag-1".into(),
            kind: EntryKind::Flag,
            thread: ServerId(super::upkeep_seed::STALE_THREAD_SID.into()),
            title: "Notes on The Field Guide to Small Gardens".into(),
            run_id: Some("run-2".into()),
            created: "2026-12-11T07:00:04Z".into(),
            quote: Some(FlagQuote {
                id: super::reading_seed::LIN_BENCH.into(),
                origin: Some(super::reading_seed::LIN.into()),
                old_text: "A bench under the pear tree, where the light stays longest.".into(),
                new_text: "A bench under the pear tree, repainted green, where the light stays."
                    .into(),
                label: "not-judged".into(),
            }),
            blockers: Vec::new(),
        };
        Seed {
            settings: QuoteRefreshSettings {
                schedule: Some(Schedule::Daily),
                limit: Some(blyg_core::quote_refresh::DEFAULT_LIMIT),
            },
            runs: vec![
                run("run-2", Trigger::Schedule, "2026-12-11T07:00:00Z", 1, 1),
                run("run-1", Trigger::Schedule, "2026-12-10T07:00:00Z", 0, 0),
            ],
            flags: vec![flag],
            dismissed: HashSet::new(),
            marked: HashSet::new(),
            tk_records_follow_content: false,
            served: true,
            editorial: true,
            irt_calls: 0,
            seq: 2,
        }
    }
}

fn run(id: &str, trigger: Trigger, started: &str, threads: u32, quotes: u32) -> RefreshRun {
    RefreshRun {
        id: id.into(),
        trigger,
        started: started.into(),
        finished: started.into(),
        threads,
        quotes,
        flags: quotes,
        skipped: Vec::new(),
        deferred: Vec::new(),
        errors: Vec::new(),
        largest_gap_ms: None,
    }
}

fn local_of(st: &State, sid: &ServerId) -> Option<LocalId> {
    st.items
        .iter()
        .find(|i| i.server_id.as_ref() == Some(sid))
        .map(|i| i.local_id.clone())
}

/// The blocked quotes of a freshness report, each with its class.
fn blockers(t: &blyg_core::upkeep::ThreadFreshness) -> Vec<BlockedQuote> {
    t.quotes
        .iter()
        .filter_map(|q| {
            Some(BlockedQuote {
                id: q.id.clone(),
                origin: q.origin.clone(),
                class: q.class()?,
                reason: None,
            })
        })
        .collect()
}

/// `POST /quote-refresh/run`.
pub(super) fn run_now(st: &mut State, scope: &RunScope) -> Result<RefreshRun> {
    let started = Utc::now().to_rfc3339();
    st.quote_refresh.seq += 1;
    let id = format!("run-{}", st.quote_refresh.seq);
    let mut out = run(&id, Trigger::Manual, &started, 0, 0);
    let limit = match scope {
        RunScope::Scheduled => st.quote_refresh.settings.limit.unwrap_or(25) as usize,
        _ => usize::MAX,
    };
    let stale = super::upkeep_seed::stale(st);
    for t in stale {
        let sid = ServerId(t.id.clone());
        if let RunScope::Threads(only) = scope
            && !only.contains(&sid)
        {
            continue;
        }
        if t.blocking > 0 {
            out.skipped.push(Skipped {
                thread: sid,
                reason: SkipReason::Blocked,
                quotes: blockers(&t),
            });
            continue;
        }
        if t.dirty {
            out.skipped.push(Skipped {
                thread: sid,
                reason: SkipReason::UnpublishedEdits,
                quotes: Vec::new(),
            });
            continue;
        }
        if out.threads as usize >= limit {
            out.deferred.push(sid);
            continue;
        }
        let Some(local) = local_of(st, &sid) else {
            continue;
        };
        let note = format!("Quotes refreshed: {}", t.stale);
        match super::upkeep_seed::refresh(st, &local, Some(&note)) {
            Ok(r) => {
                out.threads += 1;
                out.quotes += r.refreshed.len() as u32;
                for q in t.quotes.iter().filter(|q| q.status.is_stale()) {
                    out.flags += 1;
                    st.quote_refresh.seq += 1;
                    let n = st.quote_refresh.seq;
                    st.quote_refresh.flags.insert(
                        0,
                        EditorialEntry {
                            id: format!("flag-{n}"),
                            kind: EntryKind::Flag,
                            thread: sid.clone(),
                            title: String::new(),
                            run_id: Some(id.clone()),
                            created: started.clone(),
                            quote: Some(FlagQuote {
                                id: q.id.clone(),
                                origin: q.origin.clone(),
                                old_text: format!("(as baked at v{})", q.baked),
                                new_text: format!("(as baked at v{})", q.newest()),
                                label: "not-judged".into(),
                            }),
                            blockers: Vec::new(),
                        },
                    );
                }
            }
            Err(e) => out.errors.push(blyg_core::quote_refresh::RunError {
                thread: sid,
                error: e.to_string(),
            }),
        }
    }
    if out.threads >= 2 {
        out.largest_gap_ms = Some(1_000);
    }
    out.finished = Utc::now().to_rfc3339();
    st.quote_refresh.runs.insert(0, out.clone());
    st.quote_refresh.runs.truncate(30);
    Ok(out)
}

/// `GET /editorial-queue`: the blocked threads, then the flags, newest first.
pub(super) fn queue(st: &State) -> Vec<EditorialEntry> {
    let qr = &st.quote_refresh;
    let mut out: Vec<EditorialEntry> = super::upkeep_seed::stale(st)
        .iter()
        .filter(|t| t.blocking > 0)
        .map(|t| EditorialEntry {
            id: format!("blocked-{}", t.id),
            kind: EntryKind::Blocked,
            thread: ServerId(t.id.clone()),
            title: String::new(),
            run_id: None,
            created: Utc::now().to_rfc3339(),
            quote: None,
            blockers: blockers(t),
        })
        .collect();
    out.extend(qr.flags.iter().cloned());
    out.retain(|e| !qr.dismissed.contains(&e.id));
    for e in &mut out {
        if e.title.is_empty()
            && let Some(i) = st
                .items
                .iter()
                .find(|i| i.server_id.as_ref() == Some(&e.thread))
        {
            e.title = blyg_core::plain_title(&i.content_md).unwrap_or_else(|| "a thread".into());
        }
    }
    out
}

/// `POST /editorial-queue/{id}/dismiss`.
pub(super) fn dismiss(st: &mut State, id: &str) -> Result<()> {
    if !queue(st).iter().any(|e| e.id == id) {
        return Err(CoreError::NotFound);
    }
    st.quote_refresh.dismissed.insert(id.to_string());
    Ok(())
}

/// `POST /editorial-queue/actions`: one result per thread, in order.
pub(super) fn act(
    st: &mut State,
    action: EditorialAction,
    threads: &[ServerId],
) -> Result<Vec<ActionResult>> {
    if !action.takes(threads.len()) {
        return Err(CoreError::Rejected {
            status: 400,
            message: "withdraw one thread at a time".into(),
            details: vec![],
        });
    }
    let blocked: HashSet<String> = super::upkeep_seed::stale(st)
        .into_iter()
        .filter(|t| t.blocking > 0)
        .map(|t| t.id)
        .collect();
    let mut out = Vec::new();
    for sid in threads {
        let refuse = |e: &str| ActionResult {
            thread: sid.clone(),
            outcome: Err(e.to_string()),
        };
        let Some(local) = local_of(st, sid) else {
            out.push(refuse(&format!("{} is not a published thread", sid.0)));
            continue;
        };
        let outcome = match action {
            EditorialAction::Mark if blocked.contains(&sid.0) => {
                st.quote_refresh.marked.insert(local);
                Ok(None)
            }
            EditorialAction::Notice if blocked.contains(&sid.0) => {
                st.upkeep.unblock(&local);
                let item = st.items.iter_mut().find(|i| i.local_id == local);
                Ok(item.map(|i| {
                    i.version += 1;
                    i.version
                }))
            }
            EditorialAction::Withdraw => {
                st.upkeep.unblock(&local);
                let item = st.items.iter_mut().find(|i| i.local_id == local);
                Ok(item.map(|i| {
                    i.version += 1;
                    i.status = Status::Withdrawn;
                    i.version
                }))
            }
            _ => Err("nothing in this thread is blocked".to_string()),
        };
        out.push(ActionResult {
            thread: sid.clone(),
            outcome,
        });
    }
    Ok(out)
}
