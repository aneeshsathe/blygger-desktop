//! --- web reading --- The Address book in a browser: the studio's
//! Settings › Address book (`contacts.tsx` `AddressBook`) and the desktop's
//! Address Book (`crates/blyg-app/src/contacts/`): list your contacts, add
//! one, and remove one, asked first.
//!
//! `GET /api/contacts` (`{contacts}`), `POST /api/contacts {handle, name,
//! url}`, then the studio's best-effort `POST /api/contacts/{id}/resolve`
//! (it reads the person's page for the addresses it lists), and `DELETE
//! /api/contacts/{id}`. A contact is checked by the studio's own rules
//! before it is sent (`blyg_core::contacts::ContactInput::check`). Shown
//! where the capabilities list `listContacts`. Whatever the book holds
//! after a read or a change is the `@` list's too (`writing.rs`).
//!
//! Handles are private to you: they never leave the blyg. A contact's
//! name and address are text here, and an address is a link only when
//! it's http(s).

use blyg_core::contacts::{
    CONTACTS_OPERATION, Contact, ContactInput, parse_contact, parse_contacts,
};
use serde::Serialize;
use serde_json::json;
use wasm_bindgen::prelude::*;

use super::{err_out, err_text};
use crate::api::{self, ApiError, Request, enc};
use crate::{Burrow, json};

/// The studio's words over the list.
pub const NOTE: &str = "Type @handle while writing. At publish it becomes a link to the person, \
                        and the handle stays here. A mention notifies nobody, and past versions \
                        keep the link they were published with.";

/// What the Address book screen knows.
#[derive(Debug, Default, Clone, PartialEq)]
pub enum Book {
    #[default]
    Unread,
    Ready(Vec<Contact>),
    /// 404: this blyg keeps no address book.
    Unsupported,
    Failed(String),
}

#[derive(Serialize)]
struct Row {
    id: String,
    handle: String,
    name: String,
    url: String,
    /// The URL, when it may be a link (http(s)).
    link: Option<String>,
    /// Identifiers the person's own page vouches for.
    checked: usize,
    /// The remove button, and its second press.
    ask: String,
    confirm: String,
}

impl Burrow {
    /// The `@` list reads the same book.
    fn ab_share(&mut self) {
        if let Book::Ready(list) = &self.parity.contacts {
            let body = json!({ "contacts": list.iter().map(|c| json!({
                "handle": c.handle, "name": c.display_name(), "url": c.origin,
                "ids": c.ids.iter().map(|i| json!({ "id": i.id, "provenance": i.provenance })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>() });
            self.w_set_contacts(200, &body.to_string());
        }
    }

    fn ab_name(&self, id: &str) -> Option<String> {
        match &self.parity.contacts {
            Book::Ready(l) => l.iter().find(|c| c.id == id).map(|c| c.handle.clone()),
            _ => None,
        }
    }
}

#[wasm_bindgen]
impl Burrow {
    /// `GET /api/contacts`'s answer: `{n}` or `{error, code}`.
    pub fn ab_loaded(&mut self, status: u16, body: &str) -> String {
        match api::read(status, body, None) {
            Ok(v) => {
                let list = parse_contacts(&v);
                let n = list.len();
                self.parity.contacts = Book::Ready(list);
                self.ab_share();
                json(&json!({ "n": n }))
            }
            Err(ApiError::NotFound) => {
                self.parity.contacts = Book::Unsupported;
                json(&json!({ "n": 0 }))
            }
            Err(e) => {
                self.parity.contacts = Book::Failed(err_text(&e));
                err_out(&e)
            }
        }
    }

    /// Read the book again when it's next shown.
    pub fn ab_forget(&mut self) {
        self.parity.contacts = Book::Unread;
    }

    /// The screen: `{state: demo|unsupported|loading|ready|error, note,
    /// error, rows}`.
    pub fn ab_view(&self) -> String {
        let out = |state: &str, rows: Vec<Row>, error: Option<String>| {
            json(&json!({ "state": state, "note": NOTE, "rows": rows, "error": error }))
        };
        if !self.is_live() {
            return out("demo", vec![], None);
        }
        if self.wr_ops_known() && !self.can(CONTACTS_OPERATION) {
            return out("unsupported", vec![], None);
        }
        match &self.parity.contacts {
            Book::Unread => out("loading", vec![], None),
            Book::Unsupported => out("unsupported", vec![], None),
            Book::Failed(e) => out("error", vec![], Some(e.clone())),
            Book::Ready(l) => out(
                "ready",
                l.iter()
                    .map(|c| Row {
                        id: c.id.clone(),
                        handle: c.handle.clone(),
                        name: c.display_name().to_string(),
                        url: c.origin.clone(),
                        link: (c.origin.starts_with("https://") || c.origin.starts_with("http://"))
                            .then(|| c.origin.clone()),
                        checked: c.checked_ids().len(),
                        ask: format!("Remove @{}", c.handle),
                        confirm: format!("Remove @{}? Press again to remove", c.handle),
                    })
                    .collect(),
                None,
            ),
        }
    }

    /// The request to add a contact: `{req}`, or `{error}` naming what the
    /// studio would refuse.
    pub fn ab_add_request(&self, handle: &str, name: &str, url: &str) -> String {
        let input = ContactInput {
            handle: handle.into(),
            name: name.into(),
            url: url.into(),
        };
        if let Err(e) = input.check() {
            return json(&json!({ "error": e }));
        }
        if self.offline {
            return json(
                &json!({ "error": "That needs the blyg. Try again when you're back online." }),
            );
        }
        let t = input.tidy();
        json(&json!({ "req": Request {
            method: "POST",
            path: "/api/contacts".into(),
            body: Some(json!({ "handle": t.handle, "name": t.name, "url": t.url })),
        } }))
    }

    /// The answer to an add: `{toast, sub, resolve}` (the request that
    /// reads the person's page, best effort) or `{error, code}`.
    pub fn ab_added(&mut self, status: u16, body: &str) -> String {
        let c = match api::read(status, body, None) {
            Ok(v) => match parse_contact(&v) {
                Some(c) => c,
                None => return json(&json!({ "error": "The blyg's answer held no contact" })),
            },
            Err(e) => return err_out(&e),
        };
        let resolve = (!c.id.is_empty()).then(|| Request {
            method: "POST",
            path: format!("/api/contacts/{}/resolve", enc(&c.id)),
            body: None,
        });
        let toast = format!("Added @{} to your address book", c.handle);
        self.ab_put(c);
        json(&json!({
            "toast": toast,
            "sub": "Type @ while writing to mention them",
            "resolve": resolve,
        }))
    }

    /// The answer to the page read (`…/resolve`): the contact as it is now.
    /// A refusal changes nothing (the contact works without it).
    pub fn ab_resolved(&mut self, status: u16, body: &str) {
        if let Ok(v) = api::read(status, body, None)
            && let Some(c) = parse_contact(&v)
        {
            self.ab_put(c);
        }
    }

    /// The request to remove contact `id`.
    pub fn ab_remove_request(&self, id: &str) -> String {
        json(&json!({ "req": Request {
            method: "DELETE",
            path: format!("/api/contacts/{}", enc(id)),
            body: None,
        } }))
    }

    /// The answer to a remove: `{toast, sub}` or `{error, code}`. One
    /// already gone is gone.
    pub fn ab_removed(&mut self, id: &str, status: u16, body: &str) -> String {
        match api::read(status, body, None) {
            Ok(_) | Err(ApiError::NotFound) => {
                let handle = self.ab_name(id).unwrap_or_default();
                if let Book::Ready(l) = &mut self.parity.contacts {
                    l.retain(|c| c.id != id);
                }
                self.ab_share();
                json(&json!({
                    "toast": format!("Removed @{handle}"),
                    "sub": "Posts already published keep the link",
                }))
            }
            Err(e) => err_out(&e),
        }
    }
}

impl Burrow {
    /// Keep `c` in the book (in its place when it's there, else at the end).
    fn ab_put(&mut self, c: Contact) {
        if let Book::Ready(l) = &mut self.parity.contacts {
            match l.iter_mut().find(|x| x.id == c.id) {
                Some(x) => *x = c,
                None => l.push(c),
            }
        } else {
            self.parity.contacts = Book::Ready(vec![c]);
        }
        self.ab_share();
    }
}
