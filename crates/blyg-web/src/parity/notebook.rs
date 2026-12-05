//! --- private items --- Notebook mode in the web app (contract 7, studio
//! 0.73-0.75; the desktop's Burrow 0.30.0): the **Private** source and its
//! cards, **Make public**, the publish button and sheet worded from the
//! blyg's `defaultVisibility`, and the refusals.
//!
//! The decisions are blyg-core's, called here: the publish body
//! (`api::publish_body`, which names `visibility` only when the author chose
//! one), the refusals given before anything is sent
//! (`api::private_publish_refusal`, `CoreError::PrivateTaint`) and read from
//! an answer (`api::private_refusal`, `api::private_scope_refusal`), a
//! served item's taint (`WireItem::private_taint`) and its public hoppers
//! (`WireItem::public_hoppers`), and your post as a reading row
//! (`own::row`).
//!
//! The wording and the small rules around it are the desktop's
//! `crates/blyg-app/src/reading/private.rs`, which can't be compiled here
//! (it draws with GPUI), so they're copied, as `lib.rs` copies
//! `notes::link`: `raise_question`, `publish_verb`, `publish_button`,
//! `offers_publish_privately`, `SheetChoice`, `refusal` and `row`, with
//! their tests pinning the same strings (`notebook_tests.rs`). The source's
//! name, its empty line and the Make public chip are the shared
//! view-models' (`sources_vm::PRIVATE_LABEL`, `PRIVATE_EMPTY`,
//! `vm::RAISE_PUBLIC`), compiled unchanged.
//!
//! What it deliberately doesn't do: offer "publish publicly instead" after
//! any refusal. A publish the blyg made private is one the owner set the
//! blyg to make private.

use std::collections::HashSet;

use blyg_core::access_ai::PublishExtras;
use blyg_core::api::wire::ItemHopper;
use blyg_core::{CoreError, Item, LocalId, ReadingItem, Status, Visibility};
use serde::Serialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::read_api::key_of;
use crate::reading::sources_vm::Entry;
use crate::{Burrow, Outcome, api, json, keymap, rfc, vm};

pub use crate::reading::vm::{RAISE_PUBLIC as RAISE, RAISE_PUBLIC_TIP as RAISE_TIP};

// ---------------------------------------------------------------- wording

/// The badge on a private card (the studio's `private`).
pub const BADGE: &str = "private";

/// The badge's tooltip, and the note under a private post.
pub const CARD_NOTE: &str = "Only you can see this: no public page serves it.";

/// Why a private card offers no page, no quote and no reply.
pub const NO_PUBLIC_PAGE: &str =
    "This post is private: no public page serves it, and nothing published can quote it.";

/// The note under the publish sheet's heading in Notebook mode.
pub const ADD_VERSION_NOTE: &str = "This blyg publishes privately by default. \
                                    The version is kept in your notebook; no public page \
                                    serves it, and nothing is announced.";

/// The publish sheet's second choice on a public-by-default blyg.
pub const PUBLISH_PRIVATELY: &str = "Publish privately";

/// The confirm step's question (the studio's `confirmRaise`). `hoppers` are
/// the item's **public** collections: a raise shows it on each of their
/// pages and feeds, which is the part an author can't see coming.
pub fn raise_question(title: &str, hoppers: &[ItemHopper]) -> String {
    let names: Vec<&str> = hoppers.iter().map(|h| h.name.as_str()).collect();
    let joins = match names.len() {
        0 => String::new(),
        1 => format!(
            " It will also appear in the public hopper {}.",
            names.join(", ")
        ),
        _ => format!(
            " It will also appear in the public hoppers {}.",
            names.join(", ")
        ),
    };
    format!(
        "Make “{title}” public? Anyone can read it once published, and it can never be private \
         again.{joins}"
    )
}

/// The publish surface's verb (the studio's rule, `src/ui/authoring.tsx`).
pub fn publish_verb(default: Visibility, status: Status, version: u32) -> &'static str {
    if default.is_private() && version == 0 {
        "add version"
    } else if status == Status::Private {
        "publish publicly"
    } else {
        "publish"
    }
}

/// [`publish_verb`] for a button.
pub fn publish_button(default: Visibility, status: Status, version: u32) -> &'static str {
    match publish_verb(default, status, version) {
        "add version" => "Add version",
        "publish publicly" => "Publish publicly",
        _ => "Publish",
    }
}

/// Whether the sheet offers "Publish privately": a never-published post on
/// a blyg that publishes publicly by default.
pub fn offers_publish_privately(default: Visibility, status: Status, version: u32) -> bool {
    !default.is_private() && version == 0 && status != Status::Private
}

/// What the publish sheet says and does, read when it opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SheetChoice {
    pub heading: String,
    /// `⏎`'s verb.
    pub verb: &'static str,
    /// The line under the heading, when this publish needs one.
    pub note: Option<&'static str>,
    pub offers_private: bool,
}

impl SheetChoice {
    /// A private version is numbered p1, p2, …, never vN. `private_version`
    /// is the newest one known (`None`: none known).
    pub fn new(
        title: &str,
        default: Visibility,
        private_version: Option<u32>,
        status: Status,
        version: u32,
        next_version: u32,
    ) -> Self {
        let private_now = default.is_private() && version == 0;
        let heading = if private_now {
            let next = private_version.unwrap_or(0) + 1;
            format!("Add a private version of “{title}” (p{next})")
        } else if status == Status::Private {
            format!("Publish “{title}” publicly as v1")
        } else {
            format!("Publish “{title}” as v{next_version}")
        };
        Self {
            heading,
            verb: publish_verb(default, status, version),
            note: private_now.then_some(ADD_VERSION_NOTE),
            offers_private: offers_publish_privately(default, status, version),
        }
    }
}

/// What a publish will do: what the author chose in this action, else —
/// while the item was never public — the blyg's `defaultVisibility`, else
/// public (blyg-core's `LiveBackend::effective_visibility`, the studio's
/// `publishItemOperation`).
pub fn effective_visibility(
    chosen: Option<Visibility>,
    default: Visibility,
    version: u32,
) -> Visibility {
    chosen.unwrap_or(if version == 0 {
        default
    } else {
        Visibility::Public
    })
}

/// A refusal worded for the author: a headline and, when there is more to
/// say, a second line. `None` for an error the notebook adds nothing to.
/// None of these offers "publish publicly instead".
pub fn refusal(e: &CoreError) -> Option<(String, Option<String>)> {
    match e {
        CoreError::PrivateWriteRefused { by_default } => Some((
            if *by_default {
                "This blyg publishes privately by default, and this sign-in can't write private \
                 posts."
                    .into()
            } else {
                "That publish was private, and this sign-in can't write private posts.".into()
            },
            Some(format!(
                "Sign in again and allow “{}”. Nothing was published.",
                blyg_core::private_permission!()
            )),
        )),
        CoreError::NamesPrivate { refusals } => {
            let mut named: Vec<String> = refusals
                .iter()
                .map(|r| r.directive.trim().to_string())
                .filter(|d| !d.is_empty())
                .collect();
            named.dedup();
            let head = match named.as_slice() {
                [] => "That text quotes or links a post that is private.".to_string(),
                [one] => format!("{one} names a post that is private."),
                many => format!("{} name posts that are private.", many.join(", ")),
            };
            Some((
                head,
                Some(
                    "A private version is served by no public route, so a published post can't \
                     quote it. Take the directive out, or make that post public first."
                        .into(),
                ),
            ))
        }
        CoreError::CannotMakePrivate => Some((
            "This post is already public, so it can't be made private.".into(),
            Some("Withdraw it instead; a withdrawal is public and permanent.".into()),
        )),
        CoreError::PrivateTaint => Some((
            "This post holds text drawn from a private post.".into(),
            Some("Publish it privately, or discard those changes.".into()),
        )),
        _ => None,
    }
}

/// One private post of yours as a reading row; `None` for anything the
/// blyg doesn't call private. It has no public version (never unread) and
/// no public page, so nothing can offer a link the blyg wouldn't serve.
pub fn row(item: &Item, origin: &str) -> Option<ReadingItem> {
    if item.status != Status::Private {
        return None;
    }
    let numbered = Item {
        status: Status::Public,
        version: 1,
        ..item.clone()
    };
    let mut r = blyg_core::own::row(&numbered, origin)?;
    r.version = 0;
    r.read_version = Some(0);
    r.page = None;
    r.source_url = None;
    Some(r)
}

/// Every private post of yours as a row.
pub fn rows(items: &[Item], origin: &str) -> Vec<ReadingItem> {
    items.iter().filter_map(|i| row(i, origin)).collect()
}

/// A publish on its way to the blyg: whether it will be private, and
/// whether the author chose that (else the blyg's default did).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub id: String,
    pub private: bool,
    pub chosen: bool,
}

/// `{action: toast, message, sub}`: a refusal as the page shows it.
fn refused(e: &CoreError) -> String {
    match refusal(e) {
        Some((head, sub)) => json(&json!({ "action": "toast", "message": head, "sub": sub })),
        None => json(&Outcome::Toast {
            message: e.to_string(),
        }),
    }
}

/// A refusal's two lines as one, for the places that show one string.
fn one_line(e: &CoreError) -> String {
    match refusal(e) {
        Some((head, Some(sub))) => format!("{head} {sub}"),
        Some((head, None)) => head,
        None => e.to_string(),
    }
}

// ---------------------------------------------------------------- Burrow

impl Burrow {
    /// The blyg's `defaultVisibility`, as last read (the demo's own):
    /// what a publish naming no visibility does. Read from the cached
    /// settings, so the button is labelled before it's pressed.
    pub(crate) fn default_visibility(&self) -> Visibility {
        self.w_settings()
            .get("defaultVisibility")
            .and_then(Value::as_str)
            .and_then(Visibility::parse)
            .unwrap_or_default()
    }

    /// The reading keys of your private posts.
    pub(crate) fn private_keys(&self) -> HashSet<String> {
        self.store
            .raw()
            .iter()
            .filter(|i| i.status == Status::Private)
            .filter_map(|i| {
                i.server_id
                    .as_ref()
                    .map(|s| format!("{}|{}", blyg_core::OWN_SUBSCRIPTION, s.0))
            })
            .collect()
    }

    /// The private source's count: the private rows held.
    fn private_count(&self) -> usize {
        let keys = self.private_keys();
        self.rd
            .rows
            .iter()
            .filter(|r| keys.contains(&key_of(r)))
            .count()
    }

    /// The sources pane's entries with **Private** among them: under Your
    /// blyg (else the last smart feed), on a notebook blyg or whenever you
    /// have a private post (the desktop's `lists_private_source`).
    pub(crate) fn with_private_entry(&self, mut e: Vec<Entry>) -> Vec<Entry> {
        let count = self.private_count();
        if !(self.default_visibility().is_private() || count > 0) {
            return e;
        }
        let at = e
            .iter()
            .rposition(|x| matches!(x, Entry::Own | Entry::Smart { .. }))
            .map_or(e.len(), |i| i + 1);
        e.insert(at, Entry::Private { count });
        e
    }

    /// The demo's private rows, put back among the reading rows (live
    /// mode builds them with your other posts in `place_reading_rows`).
    pub(crate) fn place_private_rows(&mut self) {
        self.rows_changed();
        let keys = self.private_keys();
        self.excerpts.borrow_mut().retain(|k, _| !keys.contains(k));
        let origin = self.origin_str();
        let theirs: Vec<ReadingItem> = std::mem::take(&mut self.rd.rows)
            .into_iter()
            .filter(|r| !(blyg_core::own::is_own_row(r) && r.version == 0))
            .collect();
        self.rd.rows = blyg_core::own::merge(theirs, rows(&self.store.items(), &origin));
    }

    /// Your private post behind reading row `key`, if it is one.
    fn private_item(&self, key: &str) -> Option<Item> {
        let r = self.row(key)?;
        if !blyg_core::own::is_own_row(r) {
            return None;
        }
        let id = self.store.by_server(&r.remote_id)?;
        self.store.item(&id).filter(|i| i.status == Status::Private)
    }

    /// Whether reading row `key` is one of your private posts.
    pub(crate) fn is_private_key(&self, key: &str) -> bool {
        self.private_keys().contains(key)
    }

    /// The two refusals given before anything is sent, both of which the
    /// studio gives too: a published post made private, and words drawn
    /// from a private post going public.
    fn refused_before(&self, it: &Item, chosen: Option<Visibility>) -> Option<CoreError> {
        let effective = effective_visibility(chosen, self.default_visibility(), it.version);
        if effective.is_private() {
            return blyg_core::api::private_publish_refusal(it.version);
        }
        let tainted = it
            .server_id
            .as_ref()
            .is_some_and(|s| self.store.live.tainted.contains(&s.0));
        tainted.then_some(CoreError::PrivateTaint)
    }

    /// `POST …/publish` for post `id`, naming `chosen` only if the author
    /// chose a visibility in this action. `{req}` or `{error}`.
    pub(crate) fn publish_request_with(
        &self,
        id: &str,
        note: &str,
        chosen: Option<Visibility>,
    ) -> Value {
        let lid = LocalId(id.into());
        let Some(it) = self.store.item(&lid) else {
            return json!({ "error": "That post isn't here any more" });
        };
        if it.conflict {
            return json!({ "error": "Choose which copy to keep before publishing" });
        }
        let (Some(sid), false) = (&it.server_id, it.pending_sync) else {
            return json!({ "error": "Your last edits haven't reached the blyg yet. Try again when it's back." });
        };
        if let Some(e) = self.refused_before(&it, chosen) {
            return json!({ "error": one_line(&e) });
        }
        let effective = effective_visibility(chosen, self.default_visibility(), it.version);
        *self.writing.sent.borrow_mut() = Some(Sent {
            id: id.to_string(),
            private: effective.is_private(),
            chosen: chosen.is_some(),
        });
        let note = Some(note).filter(|n| !n.trim().is_empty());
        let extras = PublishExtras {
            visibility: chosen,
            ..Default::default()
        };
        json!({ "req": api::publish_with(&sid.0, self.w_rev(id), note, &extras) })
    }

    /// The blyg's answer to a publish of `id`, when it is one of the
    /// notebook's refusals: `{code, text, head, sub}`. A 403 on a publish
    /// that was private is this sign-in lacking the permission, and says
    /// whose choice made it private; it is never answered by publishing
    /// publicly instead.
    pub(crate) fn publish_refusal(&self, id: &str, status: u16, body: &str) -> Option<Value> {
        let sent = {
            let mut s = self.writing.sent.borrow_mut();
            if s.as_ref().is_some_and(|x| x.id == id) {
                s.take()
            } else {
                None
            }
        };
        if (200..300).contains(&status) {
            return None;
        }
        let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        let e = blyg_core::api::private_refusal(status, &v).or(match sent {
            Some(s) if status == 403 && s.private => {
                Some(blyg_core::api::private_scope_refusal(!s.chosen))
            }
            _ => None,
        })?;
        let (head, sub) = refusal(&e)?;
        Some(json!({ "code": "refused", "text": one_line(&e), "head": head, "sub": sub }))
    }

    /// A private publish landed: `published`, with its p-number and no page.
    pub(crate) fn private_published(&self, id: &LocalId, note: &str) -> String {
        json(&json!({
            "action": "published",
            "version": 0,
            "permalink": "",
            "note": Some(note.trim()).filter(|n| !n.is_empty()),
            "private_label": self.store.private_version(id).map(|p| format!("p{p}")),
        }))
    }

    /// The publish sheet's ⏎ (`lib.rs` `publish`): with the visibility the
    /// sheet chose, if any. Refused here when the blyg would refuse it.
    pub(crate) fn publish_as(&mut self, note: &str, now_ms: f64) -> String {
        let chosen = self.writing.chosen.take();
        let Some(id) = self.current_id() else {
            return json(&Outcome::Nothing);
        };
        let Some(it) = self.store.item(&id) else {
            return json(&Outcome::Nothing);
        };
        if let Some(e) = self.refused_before(&it, chosen) {
            return refused(&e);
        }
        let note = Some(note.trim().to_string()).filter(|n| !n.is_empty());
        if self.is_live() {
            // A scratch note becomes a draft first, so the outbox sends it.
            if it.status == Status::Scratch {
                self.store.promote(&id, &rfc(now_ms));
                self.keep_open(&id);
            }
            return json(&json!({
                "action": "remote_publish",
                "id": id.0,
                "note": note,
                "ex": chosen.map(|v| json!({ "visibility": v.as_str() })),
            }));
        }
        let effective = effective_visibility(chosen, self.default_visibility(), it.version);
        if effective.is_private() {
            if self.store.publish_private(&id, &rfc(now_ms)).is_none() {
                return json(&Outcome::Nothing);
            }
            self.place_private_rows();
            self.keep_open(&id);
            return self.private_published(&id, note.as_deref().unwrap_or_default());
        }
        let Some(it) = self.store.publish(&id, note.clone(), &rfc(now_ms)) else {
            return json(&Outcome::Nothing);
        };
        // A private post published publicly leaves the Private source.
        self.place_private_rows();
        self.keep_open(&id);
        json(&Outcome::Published {
            version: it.version,
            permalink: it.permalink.unwrap_or_default(),
            note,
        })
    }

    /// The public hoppers the demo holds row `key` in.
    fn demo_public_hoppers(&self, key: &str) -> Vec<ItemHopper> {
        let held = self.row(key).map(|r| r.hoppers.clone()).unwrap_or_default();
        self.rd
            .hoppers
            .iter()
            .filter(|h| h.public && held.contains(&h.id))
            .map(|h| ItemHopper {
                id: h.id.clone(),
                name: h.name.clone(),
                public: true,
            })
            .collect()
    }
}

#[wasm_bindgen]
impl Burrow {
    /// The publish sheet for the open post, as the blyg's default and the
    /// post decide it: `{heading, verb, button, note, offers_private,
    /// private_label, private_key}`, or `null` when there's no sheet.
    /// Opening it forgets any earlier choice of visibility.
    pub fn w_publish_choice(&self) -> String {
        self.writing.chosen.set(None);
        let Some(it) = self.current_item() else {
            return "null".into();
        };
        let vm::PublishDecision::Sheet {
            title,
            next_version,
        } = vm::publish_decision(&it)
        else {
            return "null".into();
        };
        let default = self.default_visibility();
        let c = SheetChoice::new(
            &title,
            default,
            self.store.private_version(&it.local_id),
            it.status,
            it.version,
            next_version,
        );
        json(&json!({
            "heading": c.heading,
            "verb": c.verb,
            "button": publish_button(default, it.status, it.version),
            "note": c.note,
            "offers_private": c.offers_private,
            "private_label": PUBLISH_PRIVATELY,
            "private_key": keymap::hint("⇧⏎"),
        }))
    }

    /// The sheet's "Publish privately" (`private`), for the publish it
    /// starts next; anything else chooses nothing.
    pub fn w_publish_choose(&self, visibility: &str) {
        self.writing.chosen.set(Visibility::parse(visibility));
    }

    /// What a card or an open post may offer, as `{private, badge, note,
    /// raise, raise_tip, no_page}`.
    pub fn wr_private(&self, key: &str) -> String {
        json(&json!({
            "private": self.private_item(key).is_some(),
            "badge": BADGE,
            "note": CARD_NOTE,
            "raise": RAISE,
            "raise_tip": RAISE_TIP,
            "no_page": NO_PUBLIC_PAGE,
        }))
    }

    /// Make public, step one: live, `{req}` reads the item's collections
    /// (asked when the question is, so one changed a moment ago is named);
    /// the demo answers `{question, confirm}` at once.
    pub fn wr_raise_begin(&self, key: &str) -> String {
        let Some(it) = self.private_item(key) else {
            return json(&json!({ "error": "Only a private post is made public" }));
        };
        if self.is_live() {
            let Some(sid) = it.server_id else {
                return json(&json!({ "error": "That post isn't on the blyg" }));
            };
            return json(&json!({ "req": api::Request {
                method: "GET",
                path: api::item_path(&sid.0),
                body: None,
            } }));
        }
        let title = vm::truncate_chars(&vm::item_title(&it), 48);
        json(&json!({
            "question": raise_question(&title, &self.demo_public_hoppers(key)),
            "confirm": RAISE,
        }))
    }

    /// Make public, step two: the question, naming the public hoppers the
    /// item read says it's in. A failed read still asks, naming none.
    pub fn wr_raise_question(&self, key: &str, status: u16, body: &str) -> String {
        let title = self
            .private_item(key)
            .map(|it| vm::truncate_chars(&vm::item_title(&it), 48))
            .unwrap_or_default();
        let hoppers: Vec<ItemHopper> = api::read(status, body, None)
            .ok()
            .and_then(|v| api::parse_item(&v).ok())
            .map(|w| w.public_hoppers().cloned().collect())
            .unwrap_or_default();
        json(&json!({ "question": raise_question(&title, &hoppers), "confirm": RAISE }))
    }

    /// Make public, confirmed: a fresh publish at `visibility: "public"`,
    /// named in this action, so a default changed meanwhile can't turn it
    /// into another private version. Live, `remote_publish`; the demo
    /// publishes v1 at once.
    pub fn wr_raise(&mut self, key: &str, now_ms: f64) -> String {
        let Some(it) = self.private_item(key) else {
            return json(&json!({ "error": "Only a private post is made public" }));
        };
        if let Some(e) = self.refused_before(&it, Some(Visibility::Public)) {
            return refused(&e);
        }
        if self.is_live() {
            return json(&json!({
                "action": "remote_publish",
                "id": it.local_id.0,
                "note": Value::Null,
                "ex": { "visibility": Visibility::Public.as_str() },
            }));
        }
        let Some(done) = self.store.publish(&it.local_id, None, &rfc(now_ms)) else {
            return json(&Outcome::Nothing);
        };
        self.place_private_rows();
        json(&Outcome::Published {
            version: done.version,
            permalink: done.permalink.unwrap_or_default(),
            note: None,
        })
    }
}
