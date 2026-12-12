//! --- web 0.78 --- The unsubscribe trash in a browser (studio 0.78,
//! contract 7.5.0; `blyg_core::trash`, as the desktop's Subscriptions
//! screen shows it).
//!
//! Unsubscribing on a blyg that keeps a trash moves the source there for
//! 30 days. The Subscriptions screen ends with "Trash · N" ("deleted after
//! 30 days"): each source with what it keeps and the days left, *Restore*,
//! and *Delete now* asked twice. Hidden while empty, and where the blyg
//! keeps none (a studio before 0.78, where unsubscribing deletes at once,
//! as it always did, and says so in the old words). Restoring and deleting
//! need [`RESTORE_OPERATION`] and [`PURGE_OPERATION`]: without them the
//! rows have no buttons.
//!
//! Gated on the operations the blyg's capabilities list, never on its
//! version (`parity::offered`). In the demo, unsubscribing moves a sample
//! source to a trash kept in this page, and restoring brings its posts back.

use std::collections::HashMap;

use blyg_core::trash::{
    self, LIST_OPERATION, PURGE_OPERATION, RESTORE_OPERATION, TrashedSubscription,
};
use blyg_core::{ReadingItem, SubId, Subscription};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::api::{self, ApiError, Request, enc};
use crate::{Burrow, at, json};

/// The trash's state in this page.
#[derive(Default)]
pub struct WebTrash {
    /// The blyg's trash as last read, newest first (`None`: not read).
    pub entries: Option<Vec<TrashedSubscription>>,
    /// The demo: each trashed sample source and the posts it held, for a
    /// restore.
    pub demo_kept: HashMap<SubId, (Subscription, Vec<ReadingItem>)>,
}

/// One row of the group, as the page draws it.
#[derive(Debug, Serialize, PartialEq)]
pub struct TrashRow {
    pub id: String,
    pub name: String,
    /// "2 hopper picks · 1 thumb · 5 read · 29 days left".
    pub line: String,
}

/// What the Subscriptions screen's trash group is built from
/// (`www/trash.js` `trashState` draws it).
#[derive(Debug, Serialize, PartialEq)]
pub struct TrashView {
    /// The blyg keeps a trash (its capabilities list it; always in the demo).
    pub served: bool,
    /// This sign-in may restore and delete.
    pub writes: bool,
    /// The trash was read (or is the demo's).
    pub loaded: bool,
    pub entries: Vec<TrashRow>,
    /// The words the group uses, `blyg_core::trash`'s.
    pub note: &'static str,
    pub purge_confirm: &'static str,
}

fn trash_path(id: &str) -> String {
    format!("/api/subscription-trash/{}", enc(id))
}

impl Burrow {
    /// Whether the blyg keeps a trash: its capabilities list
    /// [`LIST_OPERATION`] (always in the demo).
    pub(crate) fn trash_served(&self) -> bool {
        !self.is_live() || self.can(LIST_OPERATION)
    }

    /// Whether this sign-in may restore from it and delete from it.
    pub(crate) fn trash_writes(&self) -> bool {
        !self.is_live() || (self.can(RESTORE_OPERATION) && self.can(PURGE_OPERATION))
    }

    fn trash_entries(&mut self) -> &mut Vec<TrashedSubscription> {
        self.wr.trash.entries.get_or_insert_with(Vec::new)
    }

    fn trash_drop(&mut self, id: &str) -> Option<TrashedSubscription> {
        let list = self.wr.trash.entries.as_mut()?;
        let i = list.iter().position(|e| e.id == id)?;
        Some(list.remove(i))
    }

    /// The Unsubscribe button's second-click label (the desktop's words).
    pub(crate) fn unsubscribe_confirm(&self) -> &'static str {
        if self.trash_served() {
            trash::UNSUBSCRIBE_CONFIRM
        } else {
            "Yes, unsubscribe"
        }
    }

    /// `sub` was unsubscribed at `now`: where the blyg keeps a trash, it
    /// is there now (until the blyg's own list says when and what it
    /// kept), and this is what to say; else the old words.
    pub(crate) fn trash_unsubscribed(
        &mut self,
        sub: Option<Subscription>,
        rows: Vec<ReadingItem>,
        name: &str,
        now: DateTime<Utc>,
    ) -> Value {
        if !self.trash_served() {
            return json!({ "toast": format!("Unsubscribed from {name}") });
        }
        if let Some(s) = sub {
            let entry = TrashedSubscription::here(&s, now.timestamp_millis());
            let list = self.trash_entries();
            list.retain(|e| e.id != entry.id);
            list.push(entry);
            trash::sort(list);
            if !self.is_live() {
                self.wr.trash.demo_kept.insert(s.id.clone(), (s, rows));
            }
        }
        if self.is_live() {
            json!({ "toast": trash::UNSUBSCRIBED_TO_TRASH, "reload": ["trash"] })
        } else {
            json!({ "toast": trash::UNSUBSCRIBED_TO_TRASH })
        }
    }

    /// `trash_restore` / `trash_purge` (`wr_do`): `Some` answer for those
    /// two actions, `None` for any other.
    pub(crate) fn trash_do(&mut self, action: &str, id: &str) -> Option<String> {
        if !matches!(action, "trash_restore" | "trash_purge") {
            return None;
        }
        if !self.trash_served() || !self.trash_writes() {
            return Some(json(
                &json!({ "error": "This sign-in can't change your blyg's trash" }),
            ));
        }
        if !self.is_live() {
            return Some(json(&self.trash_demo(action, id)));
        }
        if self.offline {
            return Some(json(
                &json!({ "error": "That needs the blyg. Try again when you're back online." }),
            ));
        }
        let r = match action {
            "trash_restore" => Request {
                method: "POST",
                path: format!("{}/restore", trash_path(id)),
                body: None,
            },
            _ => Request {
                method: "DELETE",
                path: trash_path(id),
                body: None,
            },
        };
        Some(json(&json!({ "req": r })))
    }

    /// The demo's restore and delete.
    fn trash_demo(&mut self, action: &str, id: &str) -> Value {
        let Some(gone) = self.trash_drop(id) else {
            return json!({ "toast": trash::ALREADY_GONE });
        };
        let kept = self.wr.trash.demo_kept.remove(id);
        if action == "trash_purge" {
            return json!({ "toast": trash::PURGED });
        }
        let (s, rows) = kept.unwrap_or_else(|| (subscription_of(&gone), Vec::new()));
        let name = gone.name().to_string();
        self.rows_changed();
        self.rd.rows.extend(rows);
        self.reading_dirty = true;
        self.rd.subs.push(s);
        json!({ "toast": trash::restored_toast(&name) })
    }

    /// The blyg's answer to `trash_restore` / `trash_purge`: `Some` for
    /// those two actions.
    pub(crate) fn trash_done(
        &mut self,
        action: &str,
        id: &str,
        status: u16,
        body: &str,
    ) -> Option<String> {
        if !matches!(action, "trash_restore" | "trash_purge") {
            return None;
        }
        let out = match api::read(status, body, None) {
            Err(ApiError::NotFound) => {
                self.trash_drop(id);
                json!({ "toast": trash::ALREADY_GONE, "reload": ["trash"] })
            }
            Err(e) => {
                json!({ "error": format!("Couldn't change the trash: {}", e.message()), "code": e.to_json()["code"] })
            }
            Ok(v) if action == "trash_restore" => {
                let gone = self.trash_drop(id);
                let name = match crate::web_reading::sub_of(&v) {
                    Some((s, d)) => {
                        let name = crate::reading::sources_vm::sub_name(&s);
                        self.wr_put_sub(s, d);
                        name
                    }
                    None => gone.map(|g| g.name().to_string()).unwrap_or_default(),
                };
                // The blyg reads its posts again as it restores it: they
                // arrive with its next poll.
                json!({ "toast": trash::restored_toast(&name), "reload": ["subs", "reading-later"] })
            }
            Ok(_) => {
                self.trash_drop(id);
                json!({ "toast": trash::PURGED })
            }
        };
        Some(json(&out))
    }

    /// The trash as read (`GET /api/subscription-trash`, one whole read).
    pub(crate) fn trash_loaded(&mut self, v: &Value) -> usize {
        let mut list: Vec<TrashedSubscription> = v
            .get("items")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|e| serde_json::from_value(e.clone()).ok())
                    .collect()
            })
            .unwrap_or_default();
        trash::sort(&mut list);
        let n = list.len();
        self.wr.trash.entries = Some(list);
        n
    }

    /// Where the trash is read from, where the blyg keeps one.
    pub(crate) fn trash_list(&self) -> Option<Value> {
        (self.is_live() && self.can(LIST_OPERATION)).then(
            || json!({ "path": "/api/subscription-trash", "query": "", "limit": 0, "one": true }),
        )
    }

    /// Whether the trash is here: read, the demo's, or not kept at all.
    pub(crate) fn trash_has(&self) -> bool {
        !self.is_live() || !self.can(LIST_OPERATION) || self.wr.trash.entries.is_some()
    }

    /// The view, at `now`.
    pub fn trash_view_at(&self, now: DateTime<Utc>) -> TrashView {
        let served = self.trash_served();
        let ms = now.timestamp_millis();
        let entries = if served {
            self.wr
                .trash
                .entries
                .iter()
                .flatten()
                .map(|e| TrashRow {
                    id: e.id.to_string(),
                    name: e.name().to_string(),
                    line: e.line(ms),
                })
                .collect()
        } else {
            Vec::new()
        };
        TrashView {
            served,
            writes: served && self.trash_writes(),
            loaded: self.trash_has(),
            entries,
            note: trash::TRASH_NOTE,
            purge_confirm: trash::PURGE_CONFIRM,
        }
    }
}

/// A trashed source as a subscription again (the demo, when its sample
/// row wasn't kept).
fn subscription_of(t: &TrashedSubscription) -> Subscription {
    Subscription {
        id: t.id.clone(),
        kind: t.kind,
        origin: t.origin.clone(),
        feed_url: t.feed_url.clone(),
        title: t.title.clone(),
        status: "active".into(),
        in_blogroll: false,
        title_follows_source: true,
        poll: Default::default(),
    }
}

#[wasm_bindgen]
impl Burrow {
    /// The Subscriptions screen's trash group: `TrashView` as JSON.
    pub fn wr_trash_view(&self, now_ms: f64) -> String {
        json(&self.trash_view_at(at(now_ms)))
    }
}
