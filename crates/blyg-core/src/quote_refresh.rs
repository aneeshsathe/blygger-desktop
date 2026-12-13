//! --- quote refresh --- Studio 0.79's housekeeping daemon (contract
//! 7.6.0; quote-refresh-plan §3, §9 (other repo: blygger-spec)): each run
//! takes the public threads with stale quotes, oldest live version first,
//! and republishes up to the per-run limit, each as an ordinary refresh
//! with the generated note "Quotes refreshed: k". It never republishes a
//! thread with unpublished edits or a blocked quote (those it skips, and a
//! blocked one goes on the editorial queue, `crate::editorial`), and holds
//! back a thread that would send one origin more than 20 mentions in a run.
//!
//! - `GET /quote-refresh/runs` (`listRefreshRuns`, read scope): the last 30
//!   runs, newest first.
//! - `POST /quote-refresh/run` (`runQuoteRefresh`, publish scope): one run
//!   now, as the schedule would ([`RunScope::Scheduled`]), every eligible
//!   thread ([`RunScope::All`], Studio's Refresh All) or the threads named
//!   ([`RunScope::Threads`], a Stale Refs row's refresh).
//! - Settings `quoteRefresh` (how often) and `quoteRefreshLimit` (threads
//!   per run), written partially ([`QuoteRefreshSettings::to_json`]).
//!
//! Gated on the operations the capabilities list, never on a version.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::model::ServerId;
use crate::upkeep::BlockedQuote;

/// The runs list: read and shown wherever a read-only sign-in is listed it.
pub const RUNS_OPERATION: &str = "listRefreshRuns";
/// Run now: a republish, so the publish scope.
pub const RUN_OPERATION: &str = "runQuoteRefresh";

/// How often the daemon runs (`Settings.quoteRefresh`), in the owner's
/// timezone. New installs start `Daily`; an upgraded blyg `Manual`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Schedule {
    /// Run now only.
    Manual,
    Hourly,
    /// 01, 07, 13 and 19 o'clock.
    #[serde(rename = "every-6-hours")]
    Every6Hours,
    /// Daily at 07:00.
    Daily,
    /// Mondays at 07:00.
    Weekly,
    /// A choice this Burrow doesn't know (a newer studio): shown, never sent.
    #[serde(other)]
    Other,
}

impl Schedule {
    /// The choices, in Studio's order.
    pub const ALL: [Schedule; 5] = [
        Schedule::Manual,
        Schedule::Hourly,
        Schedule::Every6Hours,
        Schedule::Daily,
        Schedule::Weekly,
    ];

    /// The wire word.
    pub fn as_str(self) -> &'static str {
        match self {
            Schedule::Manual => "manual",
            Schedule::Hourly => "hourly",
            Schedule::Every6Hours => "every-6-hours",
            Schedule::Daily => "daily",
            Schedule::Weekly => "weekly",
            Schedule::Other => "other",
        }
    }

    /// Studio's words (Settings → Housekeeping, *How often*).
    pub fn label(self) -> &'static str {
        match self {
            Schedule::Manual => "Run now only",
            Schedule::Hourly => "Every hour",
            Schedule::Every6Hours => "Every 6 hours",
            Schedule::Daily => "Daily at 07:00",
            Schedule::Weekly => "Mondays at 07:00",
            Schedule::Other => "As set on the blyg",
        }
    }
}

/// The per-run limits the studio takes (`Settings.quoteRefreshLimit`).
pub const LIMITS: [u32; 5] = [10, 25, 50, 100, 250];
/// The studio's default limit.
pub const DEFAULT_LIMIT: u32 = 25;

/// The two quote-refresh settings. A `None` is "not served" when read, and
/// "leave it" when written: only the keys that are `Some` are sent, so the
/// fields this Burrow doesn't know stay as they are (skill
/// `capability-gating`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QuoteRefreshSettings {
    pub schedule: Option<Schedule>,
    pub limit: Option<u32>,
}

impl QuoteRefreshSettings {
    /// The keys of `GET /api/settings` (or a `PATCH`'s answer). `None`
    /// when it carries neither: a studio before 0.79.
    pub fn from_settings(v: &Value) -> Option<Self> {
        let schedule = v
            .get("quoteRefresh")
            .and_then(|s| serde_json::from_value::<Schedule>(s.clone()).ok());
        let limit = v
            .get("quoteRefreshLimit")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok());
        (schedule.is_some() || limit.is_some()).then_some(Self { schedule, limit })
    }

    /// The `PATCH /api/settings` body: the keys that are `Some` and that
    /// the studio takes. An unknown schedule or a limit off its list is
    /// left out rather than refused by the studio's whole-body check.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        if let Some(s) = self.schedule.filter(|s| *s != Schedule::Other) {
            m.insert("quoteRefresh".into(), json!(s.as_str()));
        }
        if let Some(n) = self.limit.filter(|n| LIMITS.contains(n)) {
            m.insert("quoteRefreshLimit".into(), json!(n));
        }
        Value::Object(m)
    }
}

/// The most threads one [`RunScope::Threads`] may name (`maxItems`).
pub const MAX_THREADS: usize = 50;

/// What one run now covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunScope {
    /// As the schedule would: up to the per-run limit.
    Scheduled,
    /// Refresh All: no per-run limit; the per-origin mention cap still
    /// holds the excess back for the next run.
    All,
    /// Only these threads, no per-run limit (at most [`MAX_THREADS`]).
    Threads(Vec<ServerId>),
}

impl RunScope {
    /// The request body (`None`: none, the scheduled run).
    pub fn body(&self) -> Option<Value> {
        match self {
            RunScope::Scheduled => None,
            RunScope::All => Some(json!({ "all": true })),
            RunScope::Threads(t) => Some(json!({ "threads": t })),
        }
    }
}

/// What started a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Trigger {
    Schedule,
    Manual,
    #[serde(other)]
    Other,
}

/// Why a run left a thread alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkipReason {
    /// The working copy holds something other than the published words.
    #[serde(rename = "unpublished edits")]
    UnpublishedEdits,
    /// A quote blocks a republish: the thread is on the editorial queue.
    #[serde(rename = "blocked")]
    Blocked,
    #[serde(other)]
    Other,
}

/// One thread a run wouldn't republish.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skipped {
    pub thread: ServerId,
    pub reason: SkipReason,
    /// A blocked thread's quotes in the way.
    #[serde(default)]
    pub quotes: Vec<BlockedQuote>,
}

/// A thread whose republish failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunError {
    pub thread: ServerId,
    pub error: String,
}

/// One run (`RefreshRunRecord`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshRun {
    pub id: String,
    pub trigger: Trigger,
    pub started: String,
    pub finished: String,
    /// Threads republished.
    pub threads: u32,
    /// Quotes they re-baked.
    pub quotes: u32,
    /// Flags left on the editorial queue (one per quote re-baked).
    pub flags: u32,
    #[serde(default)]
    pub skipped: Vec<Skipped>,
    /// Held back by the per-origin mention cap, for the next run.
    #[serde(default)]
    pub deferred: Vec<ServerId>,
    #[serde(default)]
    pub errors: Vec<RunError>,
    /// The largest gap between two consecutive publishes, in
    /// milliseconds; `None` with fewer than two. A guided target (about a
    /// second; readers take up to 15 s as one batch), never enforced.
    #[serde(default)]
    pub largest_gap_ms: Option<u64>,
}

impl RefreshRun {
    /// The threads that need the owner: skipped because a quote blocks them.
    pub fn needs_you(&self) -> impl Iterator<Item = &Skipped> {
        self.skipped
            .iter()
            .filter(|s| s.reason == SkipReason::Blocked)
    }

    /// The run in a line, leaving out zeros: "2 threads republished · 3
    /// quotes re-baked · 1 needs you · 1 left with unpublished edits · 1
    /// held for the next run · 1 failed"; "nothing to refresh" when it did
    /// nothing at all.
    pub fn line(&self) -> String {
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut parts = Vec::new();
        if self.threads > 0 {
            parts.push(format!(
                "{} republished",
                plural(self.threads as usize, "thread", "threads")
            ));
        }
        if self.quotes > 0 {
            parts.push(format!(
                "{} re-baked",
                plural(self.quotes as usize, "quote", "quotes")
            ));
        }
        let blocked = self.needs_you().count();
        if blocked > 0 {
            parts.push(format!(
                "{blocked} need{} you",
                if blocked == 1 { "s" } else { "" }
            ));
        }
        let dirty = self
            .skipped
            .iter()
            .filter(|s| s.reason == SkipReason::UnpublishedEdits)
            .count();
        if dirty > 0 {
            parts.push(format!("{dirty} left with unpublished edits"));
        }
        if !self.deferred.is_empty() {
            parts.push(format!("{} held for the next run", self.deferred.len()));
        }
        if !self.errors.is_empty() {
            parts.push(format!("{} failed", self.errors.len()));
        }
        if parts.is_empty() {
            "nothing to refresh".into()
        } else {
            parts.join(" · ")
        }
    }
}

/// `GET /quote-refresh/runs`'s `runs`, newest first. Rows this build
/// can't read are left out rather than losing the list.
pub fn parse_runs(v: &Value) -> Option<Vec<RefreshRun>> {
    let runs = v.get("runs")?.as_array()?;
    Some(
        runs.iter()
            .filter_map(|r| serde_json::from_value(r.clone()).ok())
            .collect(),
    )
}
