//! --- web-parity --- What the studio does that the web lacked (the
//! studio-parity audit, 2026-11-15), as the studio does it:
//!
//! - **Mark all read** for the chosen Reading source and lens
//!   (`mark_all.rs`).
//! - **Status filters** over Posts (`filters.rs`).
//! - **Stale Refs** (was Updates): threads whose quotes have newer
//!   versions, and Refresh (`updates.rs`); quote refresh and the editorial
//!   queue (`stale_refs.rs`, studio 0.79).
//! - **Access tokens**: list, make (shown once) and revoke (`access.rs`).
//! - **Notebook mode** (contract 7): the Private source, Make public, and
//!   the publish sheet worded from `defaultVisibility` (`notebook.rs`).
//!
//! - --- web reading --- the studio's reading screens (studio 0.83,
//!   WP7): Catch up (`catch_up.rs`), Signals (`signals.rs`), the Address
//!   book (`contacts.rs`), Count an entry as read (`count_read.rs`), and a
//!   post's own choice of responses beside its "Linked from" notices
//!   (`responses.rs`).
//!
//! Every server feature is gated on the operation names the blyg
//! advertises in `GET /api/capabilities` (`wr_can`), never on its
//! `contractVersion`: the studio may reuse a contract number without the
//! feature.

use std::collections::{HashMap, HashSet};

use blyg_core::api::offers;
use blyg_core::upkeep::ThreadFreshness;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::api::ApiError;
use crate::{Burrow, json};

pub mod access;
pub mod catch_up; // --- web reading ---
pub mod contacts; // --- web reading ---
pub mod count_read; // --- web reading ---
pub mod filters;
pub mod mark_all;
pub mod notebook; // --- private items --- Notebook mode (contract 7)
pub mod responses; // --- web reading ---
pub mod signals; // --- web reading ---
pub mod stale_refs; // --- web 0.80 --- quote refresh and the editorial queue
pub mod updates;

/// Mark all read in one request (`mark_all.rs`).
pub const MARK_BATCH_OPERATION: &str = "markReadBatch";
/// The Updates screen's list of threads with stale quotes (`updates.rs`).
pub const STALE_OPERATION: &str = "listStaleThreads";
/// Refresh a thread's quotes (`updates.rs`).
pub const REFRESH_OPERATION: &str = "refreshItem";
/// Probe one thread's quotes at their blygs (`updates.rs`).
pub const FRESHNESS_OPERATION: &str = "getItemFreshness";
/// `GET /api/changes`, the change counters (contracts before 6): asked only
/// where the capabilities list it (`live.rs` `changes_due`).
pub const CHANGES_OPERATION: &str = "getChanges";

/// --- web reading --- Signals' three lists (`signals.rs`): your thumbs,
/// your activity, and their counts.
pub const THUMBS_OPERATION: &str = "listThumbs";
pub const INTERACTIONS_OPERATION: &str = "listInteractions";
pub const SIGNAL_SUMMARY_OPERATION: &str = "getSignalSummary";

/// The operations the web gates a feature on that `answer` (`GET
/// /api/capabilities`) lists: each asked of it by name with `offers`, so
/// every gate is a constant the capability checks can see
/// (`blyg-core/tests/it/capability_gates.rs`).
pub(crate) fn offered(answer: &Value) -> HashSet<&'static str> {
    let mut on = HashSet::new();
    let mut ask = |op: &'static str, listed: bool| {
        if listed {
            on.insert(op);
        }
    };
    ask(MARK_BATCH_OPERATION, offers(answer, MARK_BATCH_OPERATION));
    ask(STALE_OPERATION, offers(answer, STALE_OPERATION));
    ask(REFRESH_OPERATION, offers(answer, REFRESH_OPERATION));
    ask(FRESHNESS_OPERATION, offers(answer, FRESHNESS_OPERATION));
    ask(CHANGES_OPERATION, offers(answer, CHANGES_OPERATION));
    ask(
        blyg_core::shelf::GET_OPERATION,
        offers(answer, blyg_core::shelf::GET_OPERATION),
    );
    ask(
        blyg_core::shelf::PUT_OPERATION,
        offers(answer, blyg_core::shelf::PUT_OPERATION),
    );
    ask(
        blyg_core::background::OPERATION,
        offers(answer, blyg_core::background::OPERATION),
    );
    ask(
        blyg_core::changelog::CHANGELOG_OPERATION,
        offers(answer, blyg_core::changelog::CHANGELOG_OPERATION),
    );
    // --- tk records --- a blyg that keeps TK records with their scopes
    // (studio 0.79.1+) gets no position warning (`web_editor.rs`).
    ask(
        blyg_core::tk_order::RECORDS_FOLLOW_CONTENT_OPERATION,
        offers(
            answer,
            blyg_core::tk_order::RECORDS_FOLLOW_CONTENT_OPERATION,
        ),
    );
    // --- web 0.80 --- quote refresh and the editorial queue
    // (`stale_refs.rs`), each part on its own operation.
    ask(
        blyg_core::quote_refresh::RUNS_OPERATION,
        offers(answer, blyg_core::quote_refresh::RUNS_OPERATION),
    );
    ask(
        blyg_core::quote_refresh::RUN_OPERATION,
        offers(answer, blyg_core::quote_refresh::RUN_OPERATION),
    );
    ask(
        blyg_core::editorial::LIST_OPERATION,
        offers(answer, blyg_core::editorial::LIST_OPERATION),
    );
    ask(
        blyg_core::editorial::DISMISS_OPERATION,
        offers(answer, blyg_core::editorial::DISMISS_OPERATION),
    );
    ask(
        blyg_core::editorial::ACTION_OPERATION,
        offers(answer, blyg_core::editorial::ACTION_OPERATION),
    );
    // --- web settings --- the dictionary card (`web_settings.rs`): read,
    // and changed.
    ask(
        blyg_core::dictionary::GET_OPERATION,
        offers(answer, blyg_core::dictionary::GET_OPERATION),
    );
    ask(
        blyg_core::dictionary::PUT_OPERATION,
        offers(answer, blyg_core::dictionary::PUT_OPERATION),
    );
    // --- web reading --- Signals, the Address book and Catch up's
    // summary (`signals.rs`, `contacts.rs`, `catch_up.rs`).
    ask(THUMBS_OPERATION, offers(answer, THUMBS_OPERATION));
    ask(
        INTERACTIONS_OPERATION,
        offers(answer, INTERACTIONS_OPERATION),
    );
    ask(
        SIGNAL_SUMMARY_OPERATION,
        offers(answer, SIGNAL_SUMMARY_OPERATION),
    );
    ask(
        blyg_core::contacts::CONTACTS_OPERATION,
        offers(answer, blyg_core::contacts::CONTACTS_OPERATION),
    );
    ask(
        blyg_core::helpers::SUMMARIZE_OPERATION,
        offers(answer, blyg_core::helpers::SUMMARIZE_OPERATION),
    );
    // --- web 0.78 --- the unsubscribe trash (`web_trash.rs`).
    ask(
        blyg_core::trash::LIST_OPERATION,
        offers(answer, blyg_core::trash::LIST_OPERATION),
    );
    ask(
        blyg_core::trash::RESTORE_OPERATION,
        offers(answer, blyg_core::trash::RESTORE_OPERATION),
    );
    ask(
        blyg_core::trash::PURGE_OPERATION,
        offers(answer, blyg_core::trash::PURGE_OPERATION),
    );
    on
}

/// The web's state for these screens. Nothing here is persisted.
#[derive(Default)]
pub struct Parity {
    /// The Posts list's filter.
    pub filter: filters::PostFilter,
    /// `GET /api/freshness`, stalest first, once read (or why not).
    pub stale: Option<Result<Vec<ThreadFreshness>, String>>,
    /// The counts that came with it (studio 0.77 on).
    pub stale_summary: Option<blyg_core::upkeep::StaleSummary>,
    /// Each thread's quotes as their blygs answer now, by server id.
    pub probed: HashMap<String, Result<ThreadFreshness, String>>,
    /// Why a thread's last refresh failed, by server id.
    pub failed: HashMap<String, String>,
    /// The grants that can act as you (never a token).
    pub access: access::Access,
    /// --- web 0.80 --- quote refresh's runs, the editorial queue, and
    /// what each refresh said.
    pub refs: stale_refs::StaleRefs,
    /// --- web reading --- Catch up's summaries, by reading key.
    pub catch_up: catch_up::CatchUp,
    /// --- web reading --- Signals' lists and counts.
    pub signals: signals::Signals,
    /// --- web reading --- the Address book.
    pub contacts: contacts::Book,
    /// --- web reading --- the blyg's "Count an entry as read".
    pub count_read: count_read::CountRead,
    /// --- web reading --- the blyg's `showResponsesDefault`, as last read.
    pub show_responses_default: Option<bool>,
}

/// An error's words, as the page shows them.
pub(crate) fn err_text(e: &ApiError) -> String {
    e.to_json()
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or("The blyg refused it")
        .to_string()
}

/// `{error, code}` for the page (`code` `unauthorized` asks to sign in).
pub(crate) fn err_out(e: &ApiError) -> String {
    json(&json!({ "error": err_text(e), "code": e.to_json().get("code").cloned() }))
}

impl Burrow {
    /// --- web reading --- `GET /api/settings` (or a save's answer) was
    /// read: what these screens take from it.
    pub(crate) fn parity_settings(&mut self, settings: &Value) {
        self.cr_settings(settings);
        if let Some(b) = settings
            .get("showResponsesDefault")
            .and_then(Value::as_bool)
        {
            self.parity.show_responses_default = Some(b);
        }
    }

    pub(crate) fn can(&self, op: &str) -> bool {
        self.wr.ops.as_ref().is_some_and(|o| o.contains(op))
    }
}

#[wasm_bindgen]
impl Burrow {
    /// Whether the blyg advertises operation `op` (`/api/capabilities`):
    /// `false` until capabilities are read, and in the demo (no server).
    pub fn wr_can(&self, op: &str) -> bool {
        self.is_live() && self.can(op)
    }

    /// Whether capabilities have been read, so `wr_can` is final.
    pub fn wr_ops_known(&self) -> bool {
        self.wr.ops.is_some()
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod notebook_tests;

#[cfg(test)]
mod stale_refs_tests;

#[cfg(test)]
mod reading_tests;
