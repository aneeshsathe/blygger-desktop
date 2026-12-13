//! --- editorial queue --- What quote refresh leaves for a person (studio
//! 0.79, contract 7.6.0; quote-refresh-plan §9.4 (other repo:
//! blygger-spec)). Two kinds of entry:
//!
//! - a **flag**: a quote a run re-baked, with its text as baked before and
//!   after (each a plain-text reading of the published versions), for the
//!   owner to judge; [`FlagQuote::label`] is `not-judged` until a decision
//!   model exists;
//! - a **blocked** thread: one a republish would fail on until it is
//!   edited, with the quotes in the way, each with its
//!   [`BlockerClass`](crate::upkeep::BlockerClass). It comes off by itself
//!   when the thread publishes or is withdrawn.
//!
//! Three standard actions on blocked threads ([`EditorialAction`]): replace
//! each blocked quote with a notice and republish, mark for editing, and
//! withdraw (one thread at a time). Notices and marks take many threads and
//! answer one result per thread, in the order given
//! ([`parse_results`]).
//!
//! All three operations sit on the scope `owner:editorial`
//! (`crate::api::EDITORIAL_SCOPE`), which `owner:read` doesn't imply: a
//! sign-in made before Burrow asked for it simply isn't listed them, so the
//! queue is absent rather than refused. A notice also needs the draft and
//! publish scopes, a withdrawal the publish scope; the studio refuses the
//! action otherwise.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::model::ServerId;
use crate::upkeep::BlockedQuote;

/// The queue: read and shown where the capabilities list it (behind
/// `owner:editorial`).
pub const LIST_OPERATION: &str = "listEditorialQueue";
/// Dismissing an entry.
pub const DISMISS_OPERATION: &str = "dismissEditorialEntry";
/// The standard actions on blocked threads.
pub const ACTION_OPERATION: &str = "editorialAction";

/// The two kinds of entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Flag,
    Blocked,
    #[serde(other)]
    Other,
}

/// A flag's quote, as baked before the refresh and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlagQuote {
    /// The quoted post's id.
    pub id: String,
    /// Its blyg; absent for your own posts.
    #[serde(default)]
    pub origin: Option<String>,
    pub old_text: String,
    pub new_text: String,
    /// `not-judged`, `same-meaning`, `meaning-changed`, `reversed` or `error`.
    pub label: String,
}

impl FlagQuote {
    /// The change has been judged (by a decision model, later).
    pub fn judged(&self) -> bool {
        self.label != "not-judged"
    }
}

/// One open entry (`EditorialQueueEntry`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorialEntry {
    pub id: String,
    pub kind: EntryKind,
    /// The thread, by server id (`Backend::own_item` finds it here).
    pub thread: ServerId,
    /// The thread as a link to it would be named.
    #[serde(default)]
    pub title: String,
    /// The run that left it (`None`: marked by hand).
    #[serde(default)]
    pub run_id: Option<String>,
    pub created: String,
    /// A flag's quote.
    #[serde(default)]
    pub quote: Option<FlagQuote>,
    /// A blocked thread's quotes in the way, when it was put on the queue.
    #[serde(default)]
    pub blockers: Vec<BlockedQuote>,
}

/// `GET /editorial-queue`'s `entries`, newest first. Entries this build
/// can't read are left out rather than losing the queue.
pub fn parse_queue(v: &Value) -> Option<Vec<EditorialEntry>> {
    let entries = v.get("entries")?.as_array()?;
    Some(
        entries
            .iter()
            .filter_map(|e| serde_json::from_value(e.clone()).ok())
            .collect(),
    )
}

/// The most threads one action may name (`maxItems`).
pub const MAX_THREADS: usize = 250;

/// The standard actions on blocked threads (quote-refresh-plan §9.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EditorialAction {
    /// Replace each blocked quote with a one-line notice saying a quotation
    /// stood there and why, and republish. The quoted words are dropped.
    Notice,
    /// Put the thread on the editing backlog.
    Mark,
    /// Withdraw the thread: one at a time, permanent.
    Withdraw,
}

impl EditorialAction {
    /// The wire word.
    pub fn as_str(self) -> &'static str {
        match self {
            EditorialAction::Notice => "notice",
            EditorialAction::Mark => "mark",
            EditorialAction::Withdraw => "withdraw",
        }
    }

    /// Studio's words for the action.
    pub fn label(self) -> &'static str {
        match self {
            EditorialAction::Notice => "replace with a notice",
            EditorialAction::Mark => "mark for editing",
            EditorialAction::Withdraw => "withdraw",
        }
    }

    /// Whether `n` threads may be sent at once: one for a withdrawal, 1 to
    /// [`MAX_THREADS`] otherwise.
    pub fn takes(self, n: usize) -> bool {
        match self {
            EditorialAction::Withdraw => n == 1,
            _ => (1..=MAX_THREADS).contains(&n),
        }
    }

    /// The `POST /editorial-queue/actions` body.
    pub fn body(self, threads: &[ServerId]) -> Value {
        json!({ "action": self.as_str(), "threads": threads })
    }
}

/// What one thread got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionResult {
    pub thread: ServerId,
    /// `Ok(version)`: done, with the new published version when it
    /// republished or withdrew; `Err(words)`: refused, the studio's words.
    pub outcome: Result<Option<u32>, String>,
}

/// The `results` of an action: one per thread, in the order sent. A result
/// this build can't read is a refusal naming that, never dropped: the
/// order is what pairs each result with its thread.
pub fn parse_results(v: &Value) -> Option<Vec<ActionResult>> {
    let rows = v.get("results")?.as_array()?;
    Some(
        rows.iter()
            .map(|r| {
                let thread = ServerId(
                    r.get("thread")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                );
                let outcome = if r.get("ok").and_then(Value::as_bool) == Some(true) {
                    Ok(r.get("version")
                        .and_then(Value::as_u64)
                        .and_then(|n| u32::try_from(n).ok()))
                } else {
                    Err(r
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("the blyg refused it")
                        .to_string())
                };
                ActionResult { thread, outcome }
            })
            .collect(),
    )
}
