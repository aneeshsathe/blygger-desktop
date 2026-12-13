//! --- quote refresh --- What Blyg › Stale Refs… says, as plain functions
//! (studio 0.79's Stale Refs page, blygger-studio `src/ui/updates.tsx`):
//! what one row's refresh did, what Refresh All will do before it asks, a
//! run in a line, the schedule in a line. The sheet (`stale.rs`) and the
//! quote refresh and editorial parts (`housekeeping.rs`) draw these.

use blyg_core::editorial::{EditorialEntry, EntryKind};
use blyg_core::quote_refresh::{QuoteRefreshSettings, RefreshRun, SkipReason, Trigger};
use blyg_core::upkeep::ThreadFreshness;

/// The sheet's name (studio 0.79 renamed *Updates* for what it lists).
/// The menu item is "Stale Refs…"; the action keeps its old name.
pub const TITLE: &str = "Stale Refs";

/// Under the title (studio's `UPDATES_NOTE`, in the desktop's places).
pub const NOTE: &str = "Quotes in your threads whose sources have changed since you published. \
     Quote refresh re-bakes them (Settings › Housekeeping), or press Refresh All or a row's \
     refresh. What needs your judgment waits here, for you or an agent you have given a token.";

/// Under "Needs you" when the editorial queue is offered (studio 0.79's).
pub const NEEDS_YOU_EDITORIAL: &str = "Quotes whose source is gone or changed under them. \
     Nothing is wrong; each thread needs an editorial decision before it can be republished.";

/// Under "Stale now" when quote refresh runs here.
pub const STALE_NOW_HINT: &str = "The next run re-bakes these, oldest first.";

/// Over the flags.
pub const FLAGS_TITLE: &str = "Flagged, for a second look";
pub const FLAGS_HINT: &str = "These quotes were re-baked and their source's words changed. \
     Rewrite your own words around one if they no longer fit, or mark it fine.";

/// What a refresh (a row's, or Refresh All) did, in a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The thread's title (a row's), or "Refresh All".
    pub title: String,
    pub text: String,
    /// It needs your judgment: said in the warn colour, as editorial work.
    pub judgment: bool,
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// Studio's `rowOutcome`: what one row's refresh did.
pub fn row_outcome(title: &str, run: &RefreshRun) -> Outcome {
    let said = |text: String, judgment: bool| Outcome {
        title: title.to_string(),
        text,
        judgment,
    };
    if run.threads > 0 {
        return said(
            format!(
                "Refreshed: {} re-baked and republished, flagged below for a second look.",
                plural(run.quotes as usize, "quote")
            ),
            false,
        );
    }
    match run.skipped.first().map(|s| s.reason) {
        Some(SkipReason::Blocked) => {
            return said(
                "Needs your judgment: a quoted source is gone or changed under it. \
                 Moved to your queue."
                    .into(),
                true,
            );
        }
        Some(SkipReason::UnpublishedEdits) => {
            return said(
                "Needs your judgment: it has unpublished edits. Publish or discard them, \
                 then refresh."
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
/// on the sheet, before it asks. `(title, body)`.
pub fn refresh_all_prompt(rows: &[&ThreadFreshness]) -> (String, String) {
    let ready: Vec<_> = rows
        .iter()
        .filter(|r| r.blocking == 0 && !r.dirty)
        .collect();
    let quotes: u32 = ready.iter().map(|r| r.stale).sum();
    let edited = rows.iter().filter(|r| r.blocking == 0 && r.dirty).count();
    let blocked = rows.iter().filter(|r| r.blocking > 0).count();
    let n = ready.len();
    let mut body = vec![format!(
        "{} {} ready to republish, re-baking {}.",
        plural(n, "thread"),
        if n == 1 { "is" } else { "are" },
        plural(quotes as usize, "stale quote")
    )];
    if blocked > 0 {
        body.push(format!(
            "{} {} your judgment and {} to your queue.",
            plural(blocked, "thread"),
            if blocked == 1 { "needs" } else { "need" },
            if blocked == 1 { "goes" } else { "go" }
        ));
    }
    if edited > 0 {
        body.push(format!(
            "{} with unpublished edits {} left alone.",
            plural(edited, "thread"),
            if edited == 1 { "is" } else { "are" }
        ));
    }
    body.push(
        "Each thread becomes a new version with a generated note and notifies the blygs it \
         quotes. This can take a while: a second or two per thread. A blyg quoted more than \
         20 times waits for the next run."
            .into(),
    );
    (format!("Refresh {}?", plural(n, "thread")), body.join(" "))
}

/// What Refresh All did, in a line (studio's toast).
pub fn all_outcome(run: &RefreshRun) -> Outcome {
    let mut parts = vec![format!(
        "Re-baked {} in {}.",
        plural(run.quotes as usize, "quote"),
        plural(run.threads as usize, "thread")
    )];
    if !run.skipped.is_empty() {
        parts.push(format!("{} need your judgment.", run.skipped.len()));
    }
    if !run.deferred.is_empty() {
        parts.push(format!("{} wait for the next run.", run.deferred.len()));
    }
    if !run.errors.is_empty() {
        parts.push(format!("{}.", plural(run.errors.len(), "error")));
    }
    Outcome {
        title: "Refresh All".into(),
        text: parts.join(" "),
        judgment: false,
    }
}

/// What Run now did (studio's toast).
pub fn run_now_words(run: &RefreshRun) -> String {
    if run.threads > 0 {
        format!("Re-baked {}.", plural(run.threads as usize, "thread"))
    } else {
        "Nothing to re-bake.".into()
    }
}

/// A run in the list: when (local time), what started it, what it did
/// ([`RefreshRun::line`]) and its largest gap between two publishes.
pub fn run_line(run: &RefreshRun) -> String {
    let when = chrono::DateTime::parse_from_rfc3339(&run.started)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%-d %b %H:%M")
                .to_string()
        })
        .unwrap_or_else(|_| run.started.clone());
    let mut parts = vec![
        when,
        match run.trigger {
            Trigger::Manual => "run now",
            _ => "scheduled",
        }
        .to_string(),
        run.line(),
    ];
    if let Some(ms) = run.largest_gap_ms {
        // Tenths rounded half up, as studio's `toFixed(1)` reads 1250 ms.
        let tenths = (ms + 50) / 100;
        parts.push(format!("largest gap {}.{} s", tenths / 10, tenths % 10));
    }
    parts.join(" · ")
}

/// The schedule in a line: "Daily at 07:00, up to 25 threads a run".
pub fn schedule_line(s: &QuoteRefreshSettings) -> String {
    let how = match s.schedule {
        Some(blyg_core::quote_refresh::Schedule::Manual) | None => {
            "Off: runs only when you press Run now"
        }
        Some(other) => other.label(),
    };
    format!(
        "{how}, up to {} threads a run",
        s.limit.unwrap_or(blyg_core::quote_refresh::DEFAULT_LIMIT)
    )
}

/// A flag's judgement, in words (not judged until a decision model exists).
pub fn judgement(label: &str) -> String {
    match label {
        "not-judged" => "not judged",
        "same-meaning" => "same meaning",
        "meaning-changed" => "meaning changed",
        "reversed" => "reversed",
        "error" => "could not judge",
        other => other,
    }
    .to_string()
}

/// The queue's flags, newest first as the blyg lists them.
pub fn flags(queue: &[EditorialEntry]) -> Vec<&EditorialEntry> {
    queue.iter().filter(|e| e.kind == EntryKind::Flag).collect()
}

/// A thread is on the editing backlog: the queue holds a blocked entry for
/// it (server ids compare without case).
pub fn on_backlog(queue: &[EditorialEntry], sid: &str) -> bool {
    queue
        .iter()
        .any(|e| e.kind == EntryKind::Blocked && e.thread.0.eq_ignore_ascii_case(sid))
}

/// What one editorial action did to one thread, in words.
pub fn action_words(
    action: blyg_core::editorial::EditorialAction,
    outcome: &Result<Option<u32>, String>,
) -> String {
    use blyg_core::editorial::EditorialAction as A;
    match (action, outcome) {
        (A::Notice, Ok(Some(v))) => format!("Notice in place: republished as v{v}."),
        (A::Notice, Ok(None)) => "Notice in place.".into(),
        (A::Mark, Ok(_)) => "On the editing backlog.".into(),
        (A::Withdraw, Ok(_)) => "Withdrawn.".into(),
        (_, Err(e)) => format!("Not done: {e}"),
    }
}

/// The confirmation a notice asks for (studio's).
pub fn notice_prompt(n: usize) -> (String, String) {
    (
        format!(
            "Replace the blocked {} with notices?",
            if n == 1 {
                "quotes".to_string()
            } else {
                format!("quotes in {}", plural(n, "thread"))
            }
        ),
        "Each blocked quote becomes one line saying a quotation stood here and why, marked \
         as generated text, and the thread is republished. The quoted words are not kept."
            .into(),
    )
}

/// The confirmation a withdrawal asks for (studio's).
pub const WITHDRAW_TITLE: &str = "Withdraw this thread?";
pub const WITHDRAW_BODY: &str = "Withdrawal is permanent: its page will say it was withdrawn, \
     and its pinned versions stay.";
