//! --- web reading --- Responses, per post: each of your posts on the
//! Responses screen chooses what its public page shows (the studio's
//! "Responses on this item's public page: default / show / hide",
//! `catalog.tsx:638-683`; the desktop's "On the post's page:" control,
//! `crates/blyg-app/src/reading/mentions.rs`, whose words these are), and
//! lists its link notices apart, under "Linked from" (`catalog.tsx:788-791`):
//! a link is never one of the page's responses.
//!
//! A choice is one `PATCH /api/items/{id} {expectedRevision, responses}`,
//! as the desktop sends it (`blyg_core::api::Api::set_responses`); the
//! blyg's answer is the post as it holds it. A refusal changes nothing.

use blyg_core::{Item, LocalId, ResponsesMode};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use super::err_out;
use crate::api::{self, Request, item_path};
use crate::{Burrow, json};

/// The control's label (the desktop's).
pub const ON_PAGE: &str = "On the post's page:";
/// The heading over a post's link notices, and who sees them (the
/// desktop's plain words for the studio's "notices, never shown on the
/// page").
pub const LINKED_FROM: &str = "Linked from";
pub const NOTICES: &str = "only you see these";

/// The control's choices: Show, Hide and (where the blyg has one) Site
/// default, saying what the site setting does when it's chosen. As the
/// desktop's `Responses::options`.
pub fn options(show: bool, mode: Option<ResponsesMode>) -> Vec<Value> {
    let chose = |m: ResponsesMode| match mode {
        Some(own) => own == m,
        None => (m == ResponsesMode::Show) == show,
    };
    let mut out = vec![
        json!({ "label": "Show", "mode": "show", "on": chose(ResponsesMode::Show) }),
        json!({ "label": "Hide", "mode": "hide", "on": chose(ResponsesMode::Hide) }),
    ];
    if mode.is_some() {
        let on = chose(ResponsesMode::Default);
        let label = match (on, show) {
            (false, _) => "Site default",
            (true, true) => "Site default (shown)",
            (true, false) => "Site default (hidden)",
        };
        out.push(json!({ "label": label, "mode": "default", "on": on }));
    }
    out
}

impl Burrow {
    /// The control for your post `it`, when it has a public page to show
    /// responses on (published, on the blyg).
    pub(crate) fn rs_control(&self, it: &Item) -> Option<Value> {
        it.server_id.as_ref()?;
        let show = match it.responses_mode {
            Some(ResponsesMode::Default) | None => self
                .parity
                .show_responses_default
                .unwrap_or(it.show_responses),
            Some(m) => m == ResponsesMode::Show,
        };
        Some(json!({ "label": ON_PAGE, "options": options(show, it.responses_mode) }))
    }
}

#[wasm_bindgen]
impl Burrow {
    /// Your post `id` chooses `mode` (`show`, `hide`, `default`): `{req}`
    /// (live), `{toast}` (the demo, kept in this page) or `{error}`.
    pub fn rs_set_request(&mut self, id: &str, mode: &str) -> String {
        let Some(m) = ResponsesMode::parse(mode) else {
            return json(&json!({ "error": "No such choice" }));
        };
        let lid = LocalId(id.into());
        let Some(it) = self.store.item(&lid) else {
            return json(&json!({ "error": "That post isn't here any more" }));
        };
        if !self.is_live() {
            if let Some(x) = self.store.get_mut_pub(&lid) {
                x.responses_mode = Some(m);
                x.show_responses = match m {
                    ResponsesMode::Show => true,
                    ResponsesMode::Hide => false,
                    ResponsesMode::Default => self.parity.show_responses_default.unwrap_or(true),
                };
            }
            let show = self.store.item(&lid).is_some_and(|i| i.show_responses);
            return json(&said(m, show));
        }
        let Some(sid) = it.server_id.clone() else {
            return json(
                &json!({ "error": "Publish the post first: its page shows the responses" }),
            );
        };
        if self.offline {
            return json(
                &json!({ "error": "That needs the blyg. Try again when you're back online." }),
            );
        }
        let rev = self.store.live.rev.get(id).copied().unwrap_or(0);
        json(&json!({ "req": Request {
            method: "PATCH",
            path: item_path(&sid.0),
            body: Some(json!({ "expectedRevision": rev, "responses": m.as_str() })),
        } }))
    }

    /// The blyg's answer for post `id`: `{toast, sub}` or `{error, code}`.
    pub fn rs_set_answer(&mut self, id: &str, status: u16, body: &str) -> String {
        let w = match api::read(status, body, None).and_then(|v| api::parse_item(&v)) {
            Ok(w) => w,
            Err(e) => return err_out(&e),
        };
        let base = self.origin_str();
        let held = crate::live::item_of(&w, &base);
        let lid = LocalId(id.into());
        let mode = held.responses_mode.unwrap_or(ResponsesMode::Default);
        let show = match mode {
            ResponsesMode::Default => self
                .parity
                .show_responses_default
                .or_else(|| self.store.item(&lid).map(|i| i.show_responses))
                .unwrap_or(false),
            m => m == ResponsesMode::Show,
        };
        if let Some(x) = self.store.get_mut_pub(&lid) {
            x.responses_mode = held.responses_mode;
            x.show_responses = show;
        }
        self.store.live.rev.insert(id.to_string(), w.revision);
        json(&said(mode, show))
    }
}

/// The desktop's toast for a choice made.
fn said(mode: ResponsesMode, show: bool) -> Value {
    match mode {
        ResponsesMode::Default => json!({
            "toast": "Responses follow your site setting",
            "sub": if show { "Shown on the post's page" } else { "Hidden from the post's page" },
        }),
        _ => json!({
            "toast": if show { "Responses show on the post's page" } else { "Responses hidden from the post's page" },
        }),
    }
}
