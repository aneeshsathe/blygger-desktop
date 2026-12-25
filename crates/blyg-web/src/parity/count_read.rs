//! --- web reading --- Count an entry as read: the blyg's
//! `readerMarkRead` (studio 0.70; Settings › Feed › reader order in the
//! studio, `settings.tsx:603-613`; the desktop's Settings › READ MARKS,
//! `crates/blyg-app/src/reading/count_read.rs`), chosen here and followed
//! by this browser's reader.
//!
//! It's a setting, not an operation: its presence in `GET /api/settings`
//! is the gate (`blyg_core::mark_read`). A blyg without it is never sent
//! it. A choice is saved alone, `PATCH /api/settings {readerMarkRead}`,
//! and the blyg's answer is its word.
//!
//! The web's reader marks a post when you open it: under "When I see it"
//! and "When I open it" alike (it doesn't watch a post scroll past), and
//! never under "Only when I mark it", where only Mark read, ✓ Mark all
//! read… and the swipe do.

use blyg_core::mark_read::MarkRead;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use super::err_out;
use crate::api;
use crate::{Burrow, json};

/// The studio's words for each choice (`READER_MARK_READ_OPTIONS`).
const OPTIONS: [(MarkRead, &str, &str); 3] = [
    (
        MarkRead::Seen,
        "When I see it",
        "once it has been on screen for about a second as you scroll, short entries included",
    ),
    (
        MarkRead::Opened,
        "When I open it",
        "its full view: “more”, its date, or its title",
    ),
    (
        MarkRead::Never,
        "Only when I mark it",
        "select mode and “mark all read” in the feed’s menu",
    ),
];

pub const TITLE: &str = "Count an entry as read";

/// What this page knows of the setting.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct CountRead {
    /// The settings were read.
    pub known: bool,
    /// The blyg's value (`None`: the blyg doesn't have the setting).
    pub value: Option<MarkRead>,
}

impl Burrow {
    /// `GET /api/settings` (or a save's answer) was read.
    pub(crate) fn cr_settings(&mut self, settings: &Value) {
        self.parity.count_read = CountRead {
            known: true,
            value: MarkRead::from_settings(settings),
        };
    }

    /// The rule this browser's reader follows now: the blyg's, else the
    /// demo's own choice; opening a post counts until either is known.
    pub(crate) fn cr_rule(&self) -> MarkRead {
        self.parity.count_read.value.unwrap_or(MarkRead::Opened)
    }

    /// Whether opening a post marks it read.
    pub(crate) fn cr_opening_counts(&self) -> bool {
        self.cr_rule() != MarkRead::Never
    }
}

#[wasm_bindgen]
impl Burrow {
    /// The screen: `{title, known, served, value, options: [{value, label,
    /// hint, on}], note, live}`.
    pub fn cr_view(&self) -> String {
        let c = self.parity.count_read;
        // The demo keeps its own choice, in this page.
        let (known, served) = if self.is_live() {
            (c.known, c.value.is_some())
        } else {
            (true, true)
        };
        let value = c.value.unwrap_or_default();
        let options: Vec<Value> = OPTIONS
            .iter()
            .map(|(m, label, hint)| {
                json!({ "value": m.as_str(), "label": label, "hint": hint, "on": served && *m == value })
            })
            .collect();
        json(&json!({
            "title": TITLE,
            "known": known,
            "served": served,
            "value": served.then(|| value.as_str()),
            "options": options,
            "live": self.is_live(),
            "note": "Burrow on the web marks a post read when you open it, under either of the first two: it doesn't watch a post scroll past.",
        }))
    }

    /// Choose `value`: `{req}` (live: the `PATCH` to send), `{saved}`
    /// (the demo) or `{error}`.
    pub fn cr_choose(&mut self, value: &str) -> String {
        let Some(m) = MarkRead::parse(value) else {
            return json(&json!({ "error": "No such choice" }));
        };
        if !self.is_live() {
            self.parity.count_read = CountRead {
                known: true,
                value: Some(m),
            };
            return json(&json!({ "saved": "Saved (the demo keeps it in this page only)" }));
        }
        let c = self.parity.count_read;
        if !c.known {
            return json(&json!({ "error": "The blyg's settings haven't been read yet" }));
        }
        if c.value.is_none() {
            return json(
                &json!({ "error": "Your blyg doesn't have this setting (blygger-studio 0.70 or later does)" }),
            );
        }
        if self.offline {
            return json(&json!({ "error": "Saving settings needs a connection" }));
        }
        json(&json!({ "req": { "method": "PATCH", "path": "/api/settings", "body": m.patch() } }))
    }

    /// The blyg's answer to the `PATCH`: `{saved}` or `{error, code}`.
    pub fn cr_answer(&mut self, status: u16, body: &str) -> String {
        match api::read(status, body, None) {
            Ok(v) if v.is_object() => {
                if let Some(m) = MarkRead::from_settings(&v) {
                    self.parity.count_read.value = Some(m);
                }
                self.w_settings_follow(&v); // --- ut 0.38 --- the sheet's copy follows
                json(&json!({ "saved": "Saved" }))
            }
            Ok(_) => json(&json!({ "error": "The blyg answered without its settings" })),
            Err(e) => err_out(&e),
        }
    }
}
