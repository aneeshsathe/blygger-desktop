//! --- web reading --- Signals in a browser: the studio's signals page
//! (`signals.tsx`, more › signals) and the desktop's Signals…
//! (`crates/blyg-app/src/upkeep/signals.rs`): a private record of what you
//! marked more or less like this, collected in hoppers and responded to.
//! Nothing here is ever published.
//!
//! Three tabs, the studio's, with its counts (`GET /api/signals/summary`):
//! More like this and Less like this (`GET /api/thumbs?thumb=1|-1`) and
//! Activity (`GET /api/interactions`), each newest first as the blyg
//! orders it, 50 to a page, "Load more" going on from the cursor. The
//! rules and words are `blyg_core::upkeep`'s (`Thumb`, `Interaction`,
//! `row_label`), the desktop's.
//!
//! A row's label is drawn as text: the studio's `labelHtml` is the
//! target's own markup, which the desktop doesn't draw either.

use std::collections::HashMap;

use blyg_core::upkeep::{Interaction, Thumb, host, row_label};
use serde::Serialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use super::{
    INTERACTIONS_OPERATION, SIGNAL_SUMMARY_OPERATION, THUMBS_OPERATION, err_out, err_text,
};
use crate::api::{self, Request, enc};
use crate::{Burrow, json};

/// A page, as the studio asks for it.
const PAGE: u32 = 50;

/// The studio's tabs: (key, label, the empty list's words). The studio
/// points to its trend arrows; the web marks a post with 👍 and 👎 in the
/// reader (`web-reading.js`, "More like this", "Less like this"), so the
/// words name those.
const VIEWS: [(&str, &str, &str); 3] = [
    (
        "liked",
        "More like this",
        "Nothing marked more like this yet. Use More like this (👍) on a post you’re reading.",
    ),
    (
        "disliked",
        "Less like this",
        "Nothing marked less like this yet. Use Less like this (👎) on a post you’re reading.",
    ),
    ("activity", "Activity", "No activity yet."),
];

/// The words of an empty list in the tab `view`.
pub fn empty_for(view: &str) -> &'static str {
    VIEWS
        .iter()
        .find(|(k, ..)| *k == view)
        .map_or("", |(.., e)| e)
}

/// The studio's note over the tabs.
pub const NOTE: &str = "A private record of what you marked more or less like this, collected in \
                        hoppers and responded to. It is never published. A future feed agent will \
                        read it, with the prompt you set in Settings, to organize your Agentic feed.";

/// One list as read so far.
#[derive(Debug, Clone, PartialEq)]
pub enum List<T> {
    Ready { items: Vec<T>, next: Option<String> },
    Failed(String),
}

/// What the Signals screen holds.
#[derive(Default)]
pub struct Signals {
    pub thumbs: HashMap<String, List<Thumb>>,
    pub activity: Option<List<Interaction>>,
    /// `liked`, `disliked`, `activity`.
    pub counts: Option<HashMap<String, u64>>,
}

#[derive(Serialize)]
struct Row {
    label: String,
    /// The subscription it came through, while you still follow it: the
    /// label opens that source.
    sub: Option<String>,
    host: String,
    when: String,
    /// Activity: what you did ("added to hopper “Garden”").
    what: Option<String>,
    /// Activity: your post it happened in, by id (it opens).
    own: Option<String>,
    /// Activity: "from earlier records".
    note: Option<String>,
}

fn day(iso: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso)
        .map(|d| d.format("%-d %b %Y").to_string())
        .unwrap_or_else(|_| iso.to_string())
}

/// A cursor page's items and the next cursor (`None`: the end).
fn page<T: serde::de::DeserializeOwned>(v: &Value) -> (Vec<T>, Option<String>) {
    let items = v
        .get("items")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| serde_json::from_value(x.clone()).ok())
                .collect()
        })
        .unwrap_or_default();
    let next = v
        .get("page")
        .and_then(|p| p.get("nextCursor"))
        .and_then(Value::as_str)
        .filter(|c| !c.is_empty())
        .map(str::to_string);
    (items, next)
}

fn grow<T>(slot: &mut Option<List<T>>, more: bool, items: Vec<T>, next: Option<String>) {
    match slot {
        Some(List::Ready {
            items: have,
            next: n,
        }) if more => {
            have.extend(items);
            *n = next;
        }
        _ => *slot = Some(List::Ready { items, next }),
    }
}

impl Burrow {
    fn sig_served(&self) -> bool {
        self.can(THUMBS_OPERATION) && self.can(INTERACTIONS_OPERATION)
    }

    fn sig_next(&self, view: &str) -> Option<String> {
        let s = &self.parity.signals;
        match view {
            "activity" => match &s.activity {
                Some(List::Ready { next, .. }) => next.clone(),
                _ => None,
            },
            _ => match s.thumbs.get(view) {
                Some(List::Ready { next, .. }) => next.clone(),
                _ => None,
            },
        }
    }
}

#[wasm_bindgen]
impl Burrow {
    /// The request for `view` (`liked`, `disliked`, `activity` or
    /// `summary`): its first page, or with `more` the page after the last
    /// one read. `{req}` or `{error}`.
    pub fn sig_request(&self, view: &str, more: bool) -> String {
        let mut path = match view {
            "liked" => format!("/api/thumbs?thumb=1&limit={PAGE}"),
            "disliked" => format!("/api/thumbs?thumb=-1&limit={PAGE}"),
            "activity" => format!("/api/interactions?limit={PAGE}"),
            "summary" if self.can(SIGNAL_SUMMARY_OPERATION) => "/api/signals/summary".into(),
            "summary" => return json(&json!({ "error": "Your blyg doesn't count signals" })),
            _ => return json(&json!({ "error": "No such list" })),
        };
        if more {
            match self.sig_next(view) {
                Some(c) => path.push_str(&format!("&cursor={}", enc(&c))),
                None => return json(&json!({ "error": "That's the whole list" })),
            }
        }
        json(&json!({ "req": Request::get(path) }))
    }

    /// The answer to `sig_request(view, more)`: `{n}` (what's held now)
    /// or `{error, code}`.
    pub fn sig_loaded(&mut self, view: &str, more: bool, status: u16, body: &str) -> String {
        let v = match api::read(status, body, None) {
            Ok(v) => v,
            Err(e) => {
                let failed = err_text(&e);
                let s = &mut self.parity.signals;
                match view {
                    "activity" => s.activity = Some(List::Failed(failed)),
                    "liked" | "disliked" => {
                        s.thumbs.insert(view.into(), List::Failed(failed));
                    }
                    _ => {}
                }
                return err_out(&e);
            }
        };
        let s = &mut self.parity.signals;
        let n = match view {
            "summary" => {
                let counts: HashMap<String, u64> = ["liked", "disliked", "activity"]
                    .iter()
                    .filter_map(|k| Some((k.to_string(), v.get(*k)?.as_u64()?)))
                    .collect();
                let n = counts.len();
                s.counts = Some(counts);
                n
            }
            "activity" => {
                let (items, next) = page::<Interaction>(&v);
                grow(&mut s.activity, more, items, next);
                match &s.activity {
                    Some(List::Ready { items, .. }) => items.len(),
                    _ => 0,
                }
            }
            "liked" | "disliked" => {
                let (items, next) = page::<Thumb>(&v);
                let mut slot = s.thumbs.remove(view);
                grow(&mut slot, more, items, next);
                let n = match &slot {
                    Some(List::Ready { items, .. }) => items.len(),
                    _ => 0,
                };
                if let Some(l) = slot {
                    s.thumbs.insert(view.into(), l);
                }
                n
            }
            _ => 0,
        };
        json(&json!({ "n": n }))
    }

    /// Read every list again when it's next shown.
    pub fn sig_forget(&mut self) {
        self.parity.signals = Signals::default();
    }

    /// The screen on tab `view`: `{state: demo|unsupported|loading|ready|
    /// error, note, tabs: [{key, label, n, on}], rows, more, empty, error,
    /// counted}`.
    pub fn sig_view(&self, view: &str) -> String {
        let s = &self.parity.signals;
        let tabs: Vec<Value> = VIEWS
            .iter()
            .map(|(k, label, _)| {
                json!({
                    "key": k, "label": label, "on": *k == view,
                    "n": s.counts.as_ref().and_then(|c| c.get(*k)).copied(),
                })
            })
            .collect();
        let base = |state: &str| json!({ "state": state, "note": NOTE, "tabs": tabs, "rows": [], "more": false });
        if !self.is_live() {
            return json(&base("demo"));
        }
        if !self.wr_ops_known() {
            return json(&base("loading"));
        }
        if !self.sig_served() {
            return json(&base("unsupported"));
        }
        let empty = empty_for(view);
        let (rows, next, failed): (Vec<Row>, bool, Option<String>) = if view == "activity" {
            match &s.activity {
                None => return json(&base("loading")),
                Some(List::Failed(e)) => (vec![], false, Some(e.clone())),
                Some(List::Ready { items, next }) => (
                    items
                        .iter()
                        .map(|i| Row {
                            label: row_label(i.label.as_deref(), &i.origin, i.remote_id.as_str()),
                            sub: i.subscription_id.as_ref().map(|s| s.to_string()),
                            host: host(&i.origin),
                            when: day(&i.at),
                            what: Some(i.what()),
                            own: i.own_item_id.clone(),
                            note: i.backfilled.then(|| "from earlier records".into()),
                        })
                        .collect(),
                    next.is_some(),
                    None,
                ),
            }
        } else {
            match s.thumbs.get(view) {
                None => return json(&base("loading")),
                Some(List::Failed(e)) => (vec![], false, Some(e.clone())),
                Some(List::Ready { items, next }) => (
                    items
                        .iter()
                        .map(|t| Row {
                            label: row_label(t.label.as_deref(), &t.origin, t.remote_id.as_str()),
                            sub: t.subscription_id.as_ref().map(|s| s.to_string()),
                            host: host(&t.origin),
                            when: day(&t.at),
                            what: None,
                            own: None,
                            note: None,
                        })
                        .collect(),
                    next.is_some(),
                    None,
                ),
            }
        };
        let mut out = base(if failed.is_some() { "error" } else { "ready" });
        out["error"] = json!(failed);
        out["more"] = json!(next);
        out["empty"] = json!(empty);
        out["rows"] = json!(rows);
        json(&out)
    }
}
