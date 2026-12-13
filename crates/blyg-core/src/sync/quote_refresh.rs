//! --- quote refresh --- What this computer notes of studio 0.79's quote
//! refresh and editorial queue, once a session with the rest of the
//! capabilities (`check_server`): whether the runs are listed to this
//! sign-in, whether it may run one, whether it may read the queue, and so
//! whether TK records follow their scopes (`crate::tk_order`). Kept in
//! `meta`, so the answers are local and cheap, and last across a restart
//! until the next check. A failed read leaves what was noted.

use super::Engine;

/// `listRefreshRuns` is listed (`quote_refresh::RUNS_OPERATION`).
pub(crate) const SERVED_META: &str = "quote_refresh_served";
/// `runQuoteRefresh` is listed (`quote_refresh::RUN_OPERATION`).
pub(crate) const RUNS_META: &str = "quote_refresh_runs";
/// `listEditorialQueue` is listed (`editorial::LIST_OPERATION`).
pub(crate) const EDITORIAL_META: &str = "editorial_served";
/// `tk_order::RECORDS_FOLLOW_CONTENT_OPERATION` is listed.
pub(crate) const TK_RECORDS_META: &str = "tk_records_follow_content";

impl Engine {
    /// Note what the blyg lists of quote refresh, the queue and the TK
    /// records' gate.
    pub(super) fn note_quote_refresh_served(&self) {
        let note = |key: &str, on: crate::backend::Result<bool>| {
            if let Ok(on) = on {
                let _ = self.store.set_meta(key, if on { "1" } else { "0" });
            }
        };
        note(SERVED_META, self.api.serves_quote_refresh());
        note(RUNS_META, self.api.runs_quote_refresh());
        note(EDITORIAL_META, self.api.serves_editorial());
        note(
            TK_RECORDS_META,
            self.api
                .offers_all(&[crate::tk_order::RECORDS_FOLLOW_CONTENT_OPERATION]),
        );
    }

    /// One noted answer (false until noted).
    pub fn noted(&self, key: &str) -> bool {
        self.store.meta(key).as_deref() == Some("1")
    }
}
