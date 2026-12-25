//! --- web reading --- Catch up in a browser: the conversation a post
//! carries, oldest first, each card only that post's own words (the
//! studio's "catch up" on an entry, `catch-up.tsx`; the desktop's Catch
//! Up…, `crates/blyg-app/src/reading/catchup.rs`).
//!
//! Laid out by the desktop's own model, `blyg_core::catchup::build`, from
//! what this browser holds: quotes, replies and forks up the lineage, a
//! post not held shown as what the quoting post cited of it, and "whole
//! conversation" adding the side branches. So it works offline and in the
//! demo, and Burrow still doesn't ask for the studio's `catchUp` cards
//! (contract-coverage.toml says why).
//!
//! **Summarize** is the blyg's (`POST /api/helpers/catch-up-summary`,
//! gated on `summarizeCatchUp`): a few sentences by its text helpers
//! model, kept there per set of versions. The web app has no AI of its own,
//! so a blyg that doesn't offer it shows no button.
//!
//! Someone else's words become `innerHTML`: each card's Markdown is
//! rendered and cleaned by the reader's own sanitiser, against its origin.
//! A cited excerpt and the summary are text.

use std::collections::HashMap;

use blyg_core::catchup::{self, Words};
use blyg_core::helpers::{self, CatchUpSummary, SUMMARIZE_OPERATION};
use blyg_core::lineage::Local;
use blyg_core::{ReadingItem, post_key};
use serde::Serialize;
use serde_json::json;
use wasm_bindgen::prelude::*;

use super::err_text;
use crate::api::{self, Request};
use crate::read_api::key_of;
use crate::{Burrow, json};

/// What the page keeps of each post's summary, by reading key.
#[derive(Default)]
pub struct CatchUp {
    pub summaries: HashMap<String, Result<CatchUpSummary, String>>,
}

#[derive(Serialize)]
struct Card {
    who: String,
    /// How it joins: "quoted by Ada", "you're here".
    link: String,
    /// `2026-10-04`, when held.
    day: Option<String>,
    /// `own` (its words, as `html`), `cited` (what the quoting post cited,
    /// as `text`), `notheld`, `page` (a web page, `url`) or `none`.
    kind: &'static str,
    html: Option<String>,
    text: Option<String>,
    url: Option<String>,
    /// The reading key that opens it in the reader, when held.
    key: Option<String>,
    start: bool,
    side: bool,
    depth: usize,
    /// How far in it's drawn: the oldest ancestors flush left, the
    /// starting post furthest in (as the desktop indents).
    indent: usize,
}

/// The desktop's foot under the blyg's summary.
fn summary_foot(s: &CatchUpSummary) -> String {
    format!(
        "{} · from the posts above only; check it against them{}",
        s.model,
        if s.cached { " · kept from before" } else { "" }
    )
}

impl Burrow {
    /// The lineage of what this browser holds: the reading rows (your own
    /// published posts among them) and the mentions of yours.
    fn cu_local(&self) -> Local {
        let rows: Vec<&ReadingItem> = self.rd.rows.iter().collect();
        let origin = self.origin_str();
        let mentions = self.wr.mentions.clone().unwrap_or_default();
        Local::build_borrowed(&rows, &[], Some(&origin), &mentions)
    }

    fn cu_held(&self, origin: &str, id: &str) -> Option<ReadingItem> {
        let k = post_key(origin, id);
        self.rd
            .rows
            .iter()
            .find(|r| post_key(&r.origin, &r.remote_id) == k)
            .cloned()
    }

    fn cu_summary_offered(&self, whole: bool) -> bool {
        !whole && self.is_live() && self.can(SUMMARIZE_OPERATION)
    }
}

#[wasm_bindgen]
impl Burrow {
    /// Whether the post at reading key `key` draws on anything known here:
    /// only then is there a conversation to catch up on.
    pub fn cu_offered(&self, key: &str) -> bool {
        self.row(key)
            .is_some_and(|r| !self.cu_local().up(&r.origin, &r.remote_id).is_empty())
    }

    /// The conversation leading to the post at `key`: `{found, span, n,
    /// truncated, entries, summary: {offered, state, text, foot}}`.
    /// `whole` adds the side branches.
    pub fn cu_view(&self, key: &str, whole: bool) -> String {
        let Some(r) = self.row(key).cloned() else {
            return json(&json!({ "found": false }));
        };
        let local = self.cu_local();
        let held = |o: &str, i: &str| self.cu_held(o, i);
        let c = catchup::build(&r.origin, &r.remote_id, &local, &held, whole);
        let max = c.max_depth();
        let cards: Vec<Card> = c
            .entries
            .iter()
            .map(|e| {
                let origin = e.post().map(|(o, _)| o.to_string()).unwrap_or_default();
                let (kind, html, text) = match &e.words {
                    Words::Own(md) => {
                        let html = if md.trim().is_empty() {
                            String::new()
                        } else {
                            crate::studio::sanitize::sanitize_at_playing(
                                &blyg_render::render_markdown(md),
                                &origin,
                            )
                        };
                        ("own", Some(html), None)
                    }
                    Words::Cited(x) => ("cited", None, Some(x.trim().to_string())),
                    Words::NotHeld => ("notheld", None, None),
                    Words::None if e.url().is_some() => ("page", None, None),
                    Words::None => ("none", None, None),
                };
                Card {
                    who: e.who.clone(),
                    link: e.link_words(),
                    day: e.day(),
                    kind,
                    html,
                    text,
                    // http(s) only: it becomes a link.
                    url: e
                        .url()
                        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
                        .map(str::to_string),
                    key: e.held.as_ref().map(key_of),
                    start: e.start,
                    side: e.side,
                    depth: e.depth,
                    indent: max.saturating_sub(e.depth),
                }
            })
            .collect();
        let offered = self.cu_summary_offered(whole);
        let (state, text, foot) = match self.parity.catch_up.summaries.get(key) {
            _ if !offered => ("off", None, None),
            None => ("off", None, None),
            Some(Ok(s)) => (
                "done",
                Some(s.summary.trim().to_string()),
                Some(summary_foot(s)),
            ),
            Some(Err(e)) => ("failed", Some(e.clone()), None),
        };
        json(&json!({
            "found": true,
            "span": catchup::span_words(&c),
            "n": cards.len(),
            "truncated": c.truncated,
            "hint": if c.truncated {
                "Oldest first · cut short at 8 hops / 60 posts. Each shows only its own words."
            } else {
                "Oldest first. Each shows only its own words."
            },
            "empty": (cards.len() < 2).then_some(
                "This post draws on nothing known here: there's no conversation before it."
            ),
            "entries": cards,
            "summary": { "offered": offered, "state": state, "text": text, "foot": foot },
        }))
    }

    /// The request for the blyg's summary of the post at `key`: `{req}` or
    /// `{error}`.
    pub fn cu_summary_request(&self, key: &str) -> String {
        if !self.cu_summary_offered(false) {
            return json(
                &json!({ "error": "Your blyg doesn't offer a summary of a conversation" }),
            );
        }
        if self.offline {
            return json(
                &json!({ "error": "A summary needs the blyg. Try again when you're back online." }),
            );
        }
        let Some(r) = self.row(key) else {
            return json(&json!({ "error": "That post isn't here any more" }));
        };
        let entry = blyg_core::shelf::Entry::new(r.subscription_id.clone(), r.remote_id.clone());
        json(&json!({ "req": Request {
            method: "POST",
            path: "/api/helpers/catch-up-summary".into(),
            body: Some(helpers::summary_body(&entry)),
        } }))
    }

    /// The blyg's summary for `key`: `{}` (kept, shown by `cu_view`) or
    /// `{error, code}`.
    pub fn cu_summary_answer(&mut self, key: &str, status: u16, body: &str) -> String {
        let got = api::read(status, body, None);
        let out = match &got {
            Ok(v) => match helpers::parse_summary(v) {
                Some(s) => Ok(s),
                None => Err("The blyg's answer held no summary".to_string()),
            },
            Err(e) => Err(err_text(e)),
        };
        let reply = match (&out, &got) {
            (Ok(_), _) => json!({}),
            (Err(e), Err(a)) => json!({ "error": e, "code": a.to_json().get("code").cloned() }),
            (Err(e), Ok(_)) => json!({ "error": e }),
        };
        self.parity.catch_up.summaries.insert(key.to_string(), out);
        json(&reply)
    }
}
