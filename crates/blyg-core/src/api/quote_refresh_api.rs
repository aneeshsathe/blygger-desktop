//! --- quote refresh --- The owner-API calls of studio 0.79's quote
//! refresh and its editorial queue (contract 7.6.0; shapes in
//! `crate::quote_refresh` and `crate::editorial`). Each is asked only where
//! the capabilities list its operation; the studio lists one only to a
//! sign-in whose scopes grant it, so a read-only sign-in sees the runs and
//! runs nothing, and one without `owner:editorial` has no queue.

use serde_json::Value;

use super::{Api, enc};
use crate::backend::{CoreError, Result};
use crate::editorial::{
    ACTION_OPERATION, ActionResult, DISMISS_OPERATION, EditorialAction, EditorialEntry,
    LIST_OPERATION, parse_queue, parse_results,
};
use crate::model::ServerId;
use crate::quote_refresh::{
    MAX_THREADS, QuoteRefreshSettings, RUN_OPERATION, RUNS_OPERATION, RefreshRun, RunScope,
    parse_runs,
};

/// What a blyg without quote refresh is told.
pub const NOT_SERVED: &str = "your blyg doesn't refresh quotes on a schedule (update it)";
/// What a sign-in that may not run it is told.
pub const NOT_RUNNABLE: &str =
    "this sign-in can't publish, so it can't refresh quotes (sign in again and allow publishing)";
/// What a sign-in without the queue is told.
pub const NO_QUEUE: &str = "this sign-in can't work the editorial queue (sign in again and allow \
     editorial)";

fn unexpected(path: &str) -> CoreError {
    CoreError::Other(format!("unexpected response from {path}"))
}

impl Api {
    /// Whether the blyg runs quote refresh and lists its runs to this
    /// sign-in (`listRefreshRuns`, read scope).
    pub fn serves_quote_refresh(&self) -> Result<bool> {
        self.offers_all(&[RUNS_OPERATION])
    }

    /// Whether this sign-in may run it now (`runQuoteRefresh`, publish scope).
    pub fn runs_quote_refresh(&self) -> Result<bool> {
        self.offers_all(&[RUN_OPERATION])
    }

    /// Whether this sign-in may read the editorial queue (`listEditorialQueue`,
    /// `owner:editorial`).
    pub fn serves_editorial(&self) -> Result<bool> {
        self.offers_all(&[LIST_OPERATION])
    }

    /// `GET /api/quote-refresh/runs`: the last 30 runs, newest first.
    /// `Ok(None)`: not served.
    pub fn refresh_runs(&self) -> Result<Option<Vec<RefreshRun>>> {
        if !self.serves_quote_refresh()? {
            return Ok(None);
        }
        const PATH: &str = "/api/quote-refresh/runs";
        match Self::optional(self.call("GET", PATH, None))? {
            Some(v) => parse_runs(&v).map(Some).ok_or_else(|| unexpected(PATH)),
            None => Ok(None),
        }
    }

    /// `POST /api/quote-refresh/run`: one run now, as `scope` says. More
    /// than [`MAX_THREADS`] threads is refused here, before anything is sent.
    pub fn run_quote_refresh(&self, scope: &RunScope) -> Result<RefreshRun> {
        if let RunScope::Threads(t) = scope
            && (t.is_empty() || t.len() > MAX_THREADS)
        {
            return Err(CoreError::Other(format!(
                "a refresh names 1 to {MAX_THREADS} threads"
            )));
        }
        if !self.runs_quote_refresh()? {
            return Err(CoreError::Other(
                if self.serves_quote_refresh()? {
                    NOT_RUNNABLE
                } else {
                    NOT_SERVED
                }
                .into(),
            ));
        }
        const PATH: &str = "/api/quote-refresh/run";
        let v = self.call("POST", PATH, scope.body())?;
        serde_json::from_value(v).map_err(|_| unexpected(PATH))
    }

    /// The quote-refresh keys of `GET /api/settings`. `Ok(None)`: not served.
    pub fn quote_refresh_settings(&self) -> Result<Option<QuoteRefreshSettings>> {
        if !self.serves_quote_refresh()? {
            return Ok(None);
        }
        let v: Option<Value> = Self::optional(self.call("GET", "/api/settings", None))?;
        Ok(v.and_then(|v| QuoteRefreshSettings::from_settings(&v)))
    }

    /// `PATCH /api/settings` with the quote-refresh keys that are `Some`
    /// only; the stored values back.
    pub fn put_quote_refresh_settings(
        &self,
        s: &QuoteRefreshSettings,
    ) -> Result<QuoteRefreshSettings> {
        if !self.serves_quote_refresh()? {
            return Err(CoreError::Other(NOT_SERVED.into()));
        }
        let body = s.to_json();
        if body.as_object().is_none_or(|m| m.is_empty()) {
            return Err(CoreError::Other("nothing to change".into()));
        }
        let v = self.call("PATCH", "/api/settings", Some(body))?;
        // The settings changed: what the pull cached of them is read again.
        self.new_pull();
        QuoteRefreshSettings::from_settings(&v).ok_or_else(|| unexpected("/api/settings"))
    }

    /// `GET /api/editorial-queue`: the open entries, newest first.
    /// `Ok(None)`: not offered to this sign-in.
    pub fn editorial_queue(&self) -> Result<Option<Vec<EditorialEntry>>> {
        if !self.serves_editorial()? {
            return Ok(None);
        }
        const PATH: &str = "/api/editorial-queue";
        match Self::optional(self.call("GET", PATH, None))? {
            Some(v) => parse_queue(&v).map(Some).ok_or_else(|| unexpected(PATH)),
            None => Ok(None),
        }
    }

    /// `POST /api/editorial-queue/{id}/dismiss`. An entry that is no longer
    /// open is `CoreError::NotFound`.
    pub fn dismiss_editorial_entry(&self, id: &str) -> Result<()> {
        if !self.offers_all(&[DISMISS_OPERATION])? {
            return Err(CoreError::Other(NO_QUEUE.into()));
        }
        self.call(
            "POST",
            &format!("/api/editorial-queue/{}/dismiss", enc(id)),
            None,
        )
        .map(|_| ())
    }

    /// `POST /api/editorial-queue/actions`: one result per thread, in the
    /// order given. A withdrawal takes one thread; notices and marks 1 to
    /// `editorial::MAX_THREADS`.
    pub fn editorial_action(
        &self,
        action: EditorialAction,
        threads: &[ServerId],
    ) -> Result<Vec<ActionResult>> {
        if !action.takes(threads.len()) {
            return Err(CoreError::Other(match action {
                EditorialAction::Withdraw => "withdraw one thread at a time".into(),
                _ => format!(
                    "an action names 1 to {} threads",
                    crate::editorial::MAX_THREADS
                ),
            }));
        }
        if !self.offers_all(&[ACTION_OPERATION])? {
            return Err(CoreError::Other(NO_QUEUE.into()));
        }
        const PATH: &str = "/api/editorial-queue/actions";
        let v = self.call("POST", PATH, Some(action.body(threads)))?;
        parse_results(&v).ok_or_else(|| unexpected(PATH))
    }
}
