//! --- private items --- Notebook mode: the `private` source, the cards it
//! lists, and raising one of them to public (contract 7.0.0, studio 0.73).
//!
//! The studio's notebook is a **source**, not a placement: `src/ui/reading.tsx`
//! lists `<SmartSource sub="private" …>` beside `all` and `own`, and
//! `src/reading-data.ts`'s `PRIVATE_SQL` is "the `private` pseudo-source …
//! the reader view of a notebook". Nothing routes a private item to
//! Background: `ownBackgroundSql()` (`src/background.ts`) never reads a
//! status, and none of its eight rules is about privacy. So a private item is
//! an ordinary foreground row of yours — it shows in the Feed and under Your
//! blyg — and this source is the one that lists *only* those.
//!
//! What a private card may not offer: a public link (no public route serves a
//! private version, `src/ui/reading.tsx`'s `entryParts`), a stub, a quote or
//! a `[[…]]` link (the blyg refuses a publish that names a private item,
//! `CoreError::NamesPrivate`, and `pick_search` never offers one).
//!
//! Raising to public is a fresh publish at `visibility: "public"`, never an
//! edit of a status: the blyg answers 409 to a public→private change
//! (`CoreError::CannotMakePrivate`) and `publish_privately` is its mirror.
//! Burrow names `visibility` **only** in the action where the author chose
//! it; left out, the blyg's `defaultVisibility` decides, which is the setting
//! a notebook's owner set to protect themselves.

use std::collections::HashSet;

use blyg_core::api::wire::ItemHopper;
use blyg_core::{CoreError, Item, LocalId, PrivateState, ReadingItem, Status, Visibility};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::vm::{self, Key};
use super::{Load, RSheet};
use crate::app::MainView;

// ---------------------------------------------------------------- wording

/// The notebook's source name, and the id of the chip that raises a post to
/// public. Both are defined in the view-model modules blyg-web compiles
/// unchanged (`sources_vm::PRIVATE_LABEL`, `sources_vm::PRIVATE_EMPTY`,
/// `vm::RAISE_PUBLIC`, `vm::RAISE_PUBLIC_TIP`) and re-exported here, so
/// there is one spelling of each.
pub use super::sources_vm::PRIVATE_LABEL as SOURCE_LABEL;
pub use super::vm::RAISE_PUBLIC as RAISE;

/// The badge on a private card. The studio's is `private`, titled "only you
/// can see this".
pub const BADGE: &str = "private";

/// The badge's tooltip, and the note on a private post's hover card.
pub const CARD_NOTE: &str = "Only you can see this: no public page serves it.";

/// Why a private card offers no page, no quote and no reply.
pub const NO_PUBLIC_PAGE: &str =
    "This post is private: no public page serves it, and nothing published can quote it.";

/// The confirm sheet's question, as the studio asks it (`confirmRaise` in
/// `src/ui/authoring.tsx`). `hoppers` are the item's **public** collections
/// (`WireItem::public_hoppers`): a raise shows it on each of their pages and
/// feeds, which is the part an author can't see coming.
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

/// The publish surface's verb, from the blyg's `defaultVisibility` and the
/// post in hand — the studio's rule (`src/ui/authoring.tsx`: `defaultVisibility
/// === 'private' && item.version === 0 ? 'add version' : item.status ===
/// 'private' ? 'publish publicly' : 'publish'`).
///
/// It reads the **cached** setting: labelling the button is the whole reason
/// Burrow carries `Settings::default_visibility`, and a fetch would make the
/// button flicker or lie.
pub fn publish_verb(default: Visibility, status: Status, version: u32) -> &'static str {
    if default.is_private() && version == 0 {
        "add version"
    } else if status == Status::Private {
        "publish publicly"
    } else {
        "publish"
    }
}

/// [`publish_verb`], capitalized for a button: "Publish", "Add version",
/// "Publish publicly".
pub fn publish_button(default: Visibility, status: Status, version: u32) -> &'static str {
    match publish_verb(default, status, version) {
        "add version" => "Add version",
        "publish publicly" => "Publish publicly",
        _ => "Publish",
    }
}

/// What the publish sheet says and does, as the blyg's cached default and
/// the post in hand decide it. Read **when the sheet opens**: a default that
/// changed while the author was typing a note must not change the answer
/// under them, and `⏎` sends no `visibility` at all, so the heading and the
/// blyg's decision are read from the same moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetChoice {
    /// The sheet's heading.
    pub heading: String,
    /// `⏎`'s verb in the keys row.
    pub verb: &'static str,
    /// The line under the heading, when this publish needs one.
    pub note: Option<&'static str>,
    /// Offer "Publish privately" beside `⏎`.
    pub offers_private: bool,
}

impl SheetChoice {
    /// A private version is numbered p1, p2, … and never vN: "v2" would name
    /// a version nobody can read.
    pub fn new(
        title: &str,
        default: Visibility,
        state: &PrivateState,
        status: Status,
        version: u32,
        next_version: u32,
    ) -> Self {
        let private_now = default.is_private() && version == 0;
        let heading = if private_now {
            let next = state.version.unwrap_or(0) + 1;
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

/// The note under the publish sheet's heading in Notebook mode: what "add
/// version" does, since nothing goes public.
pub const ADD_VERSION_NOTE: &str = "This blyg publishes privately by default. \
                                    The version is kept in your notebook; no public page \
                                    serves it, and nothing is announced.";

/// The second button on a public-by-default blyg's publish sheet: publish
/// this never-published post privately instead. The studio offers the same
/// choice on an item with `version === 0` when `defaultVisibility` isn't
/// private.
pub const PUBLISH_PRIVATELY: &str = "Publish privately";

/// `true` when that button belongs on the sheet.
pub fn offers_publish_privately(default: Visibility, status: Status, version: u32) -> bool {
    !default.is_private() && version == 0 && status != Status::Private
}

// ---------------------------------------------------------------- refusals

/// A refusal worded for the author: a headline and, when there is more to
/// say, a second line. `None` for an error the notebook has nothing to add
/// to (the caller then says what it always said).
///
/// None of these offers "publish publicly instead". A publish the blyg made
/// private is a publish the author's blyg was configured to make private; a
/// client that answered it by going public would defeat the one setting a
/// notebook's owner set to protect themselves.
pub fn refusal(e: &CoreError) -> Option<(String, Option<String>)> {
    match e {
        // 403: the publish was private and this sign-in may not write a
        // private item. `by_default` is the case the author has nothing to
        // act on without being told whose choice it was.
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
        // 400 `invalid-input`: the text quotes or links a private item.
        // Each refusal is carried whole, so the author is pointed at the
        // directive they wrote rather than at one message for all of them.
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
                many => format!(
                    "{} name posts that are private.",
                    many.join(", ")
                ),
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
        // 409: a published post can never be made private.
        CoreError::CannotMakePrivate => Some((
            "This post is already public, so it can't be made private.".into(),
            Some("Withdraw it instead; a withdrawal is public and permanent.".into()),
        )),
        // `GenerationProvenance.private`: generated text drew on a private
        // item, and the blyg refuses a public publish of it from a column of
        // its own, whatever became of the source.
        CoreError::PrivateTaint => Some((
            "This post holds text drawn from a private post.".into(),
            Some("Publish it privately, or discard those changes.".into()),
        )),
        _ => None,
    }
}

// ---------------------------------------------------------------- the rows

/// One private post of yours as a reading row; `None` for anything the blyg
/// doesn't call private.
///
/// A reading row is built from an item in one place
/// ([`blyg_core::own::row`]); the notebook's differences are named here. A
/// private post has **no public version** (so it is never unread and never
/// "edited since you read it") and **no public page** — `page` and
/// `source_url` are cleared so nothing can offer a link the blyg wouldn't
/// serve.
pub fn row(item: &Item, origin: &str) -> Option<ReadingItem> {
    if item.status != Status::Private {
        return None;
    }
    let numbered = Item {
        status: Status::Public,
        version: 1,
        permalink: None,
        ..item.clone()
    };
    let mut r = blyg_core::own::row(&numbered, origin)?;
    r.version = 0;
    r.read_version = Some(0);
    r.page = None;
    r.source_url = None;
    Some(r)
}

/// Every private post of yours as a row, in `items`' order.
pub fn rows(items: &[Item], origin: &str) -> Vec<ReadingItem> {
    items.iter().filter_map(|i| row(i, origin)).collect()
}

/// The keys of the private rows among `items`: what the screen asks when it
/// has a row in hand and needs to know whether it is private.
pub fn keys(items: &[Item]) -> HashSet<Key> {
    items
        .iter()
        .filter(|i| i.status == Status::Private)
        .filter_map(|i| {
            i.server_id
                .as_ref()
                .map(|s| (super::own::OWN.into(), s.0.as_str().into()))
        })
        .collect()
}

/// The private source's count: the rows Burrow holds, not a number the blyg
/// was asked for. `GET /reading/summary`'s `counts.private` is the studio's
/// own answer and Burrow never calls that route (contract coverage marks it
/// exempt), so the count is read off the list that is on the screen.
pub fn count(rows: &[ReadingItem], private: &HashSet<Key>) -> usize {
    rows.iter().filter(|r| private.contains(&vm::key(r))).count()
}

/// The actions a private card offers: the own-post set without the ones that
/// would need a public route (Open on web) or write a directive naming it
/// (Quote, Reply, Link post — a publish naming a private post is refused),
/// with [`RAISE`] in their place.
pub fn action_ids(ids: Vec<&'static str>) -> Vec<&'static str> {
    let mut out = vec![RAISE];
    out.extend(ids.into_iter().filter(|id| {
        !matches!(
            *id,
            "Quote" | "Reply" | "Link post" | "Open on web" | "AI reply" | "Fork" | "Fork this pin"
        )
    }));
    out
}

// ---------------------------------------------------------------- the screen

impl super::State {
    /// The rows the `private` source lists: the private ones, in the one
    /// list order the rest of the list follows (`searched` is already in
    /// it). Never filtered by read state — your own posts have none.
    pub(crate) fn private_shown(&self, searched: &[usize]) -> Vec<usize> {
        let held = &self.private_keys;
        searched
            .iter()
            .copied()
            .filter(|&i| self.rows.get(i).is_some_and(|r| held.contains(&vm::key(r))))
            .collect()
    }
}

impl MainView {
    /// Your private posts as reading rows, at your blyg's origin.
    pub(super) fn private_rows(&self) -> Vec<ReadingItem> {
        match self.backend.base_url() {
            Some(origin) => rows(&self.backend.private_items(), &origin),
            None => vec![],
        }
    }

    /// Whether the row under `key` is one of your private posts.
    pub(crate) fn is_private_row(&self, key: &Key) -> bool {
        self.reading.private_keys.contains(key)
    }

    /// The private source's count, as the sources pane shows it.
    pub(crate) fn private_count(&self) -> usize {
        count(&self.reading.rows, &self.reading.private_keys)
    }

    /// Whether the sources pane lists the private source at all.
    ///
    /// The studio lists it in Notebook mode only
    /// (`defaultVisibility === 'private'`, `src/ui/reading.tsx`). Burrow also
    /// lists it whenever it holds a private post, because a blyg that
    /// publishes publicly by default can still have one (the author chose it
    /// in that action), and a source that hid the author's own posts would be
    /// worse than one row too many — the same rule "Your blyg" follows
    /// (listed once it has posts).
    pub(crate) fn lists_private_source(&self) -> bool {
        self.backend.default_visibility().is_private() || self.private_count() > 0
    }

    // ------------------------------------------------------ raise to public

    /// [`RAISE`] on a private post: read its collections, then ask. The
    /// memberships are read *when the question is asked*, so one changed a
    /// moment ago is named.
    pub(crate) fn raise_private(
        &mut self,
        id: LocalId,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.open_reading_sheet(
            RSheet::RaisePublic {
                id: id.clone(),
                title,
                hoppers: Load::Loading,
                error: None,
                busy: false,
                focus,
            },
            cx,
        );
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.item_hoppers(&id) });
        cx.spawn_in(window, async move |this, cx| {
            let r = task.await;
            let _ = this.update_in(cx, |v, _, cx| {
                if let Some(RSheet::RaisePublic { hoppers, .. }) = v.reading.sheet.as_mut() {
                    // A blyg that doesn't serve the member says nothing about
                    // collections; the question is still worth asking.
                    *hoppers = match r {
                        Ok(h) => Load::Ready(h.iter().filter(|h| h.public).cloned().collect()),
                        Err(_) => Load::Ready(Vec::new()),
                    };
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// ⏎ in the raise sheet: a fresh publish naming `visibility: "public"`.
    /// Named in this action, so a default changed while the sheet was open
    /// cannot turn the answer into another private version.
    pub(crate) fn confirm_raise_private(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(RSheet::RaisePublic { id, busy, .. }) = self.reading.sheet.as_mut() else {
            return;
        };
        if *busy {
            return;
        }
        *busy = true;
        let id = id.clone();
        self.close_reading_sheet(window, cx);
        self.start_publish_with(
            id,
            None,
            blyg_core::access_ai::PublishExtras {
                visibility: Some(Visibility::Public),
                ..Default::default()
            },
            window,
            cx,
        );
    }

    /// The publish sheet's second button: publish a never-published post
    /// privately, on a blyg that publishes publicly by default.
    pub(crate) fn publish_privately(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.current.as_ref().map(|i| i.local_id.clone()) else {
            return;
        };
        let note = self
            .sheet
            .get::<crate::app::sheet::publish::PublishSheet>()
            .map(|s| s.note.read(cx).value().to_string());
        self.sheet
            .take::<crate::app::sheet::publish::PublishSheet>();
        self.focus_after_sheet(window, cx);
        let note = note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        self.start_publish_with(
            id,
            note,
            blyg_core::access_ai::PublishExtras {
                visibility: Some(Visibility::Private),
                ..Default::default()
            },
            window,
            cx,
        );
    }

    /// The `private` badge on a row or card: the one place the screen says
    /// it, with the one sentence that explains it. `None` for any row that
    /// isn't one of your private posts.
    pub(crate) fn render_private_badge(&self, key: &Key) -> Option<AnyElement> {
        if !self.is_private_row(key) {
            return None;
        }
        let (fg, bg) = self.palette.on_page().quiet_badge();
        Some(
            div()
                .id("private-badge")
                .debug_selector(|| "private-badge".into())
                .flex_none()
                .whitespace_nowrap()
                .px(px(6.))
                .rounded_full()
                .text_size(px(10.5))
                .text_color(fg)
                .bg(bg)
                .tooltip(|_, cx| cx.new(|_| super::Tip(CARD_NOTE.into())).into())
                .child(BADGE)
                .into_any_element(),
        )
    }

    pub(super) fn render_raise_private(
        &self,
        sheet: &RSheet,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let RSheet::RaisePublic {
            title,
            hoppers,
            error,
            busy,
            focus,
            ..
        } = sheet
        else {
            return div().into_any_element();
        };
        let question = match hoppers {
            Load::Ready(h) => raise_question(title, h),
            // Until the collections are known, ask without them rather than
            // naming none: "no public hopper" would be a claim.
            _ => format!(
                "Make “{title}” public? Anyone can read it once published, and it can never be \
                 private again."
            ),
        };
        div()
            .track_focus(focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                match ev.keystroke.key.as_str() {
                    "enter" => this.confirm_raise_private(window, cx),
                    "escape" => this.close_reading_sheet(window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(self.sheet_heading(RAISE.to_string()))
            .child(
                div()
                    .debug_selector(|| "raise-private-question".into())
                    .line_height(relative(1.45))
                    .text_color(p.muted)
                    .child(question),
            )
            .when(matches!(hoppers, Load::Loading), |d| {
                d.child(
                    div()
                        .mt(px(8.))
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .child("Reading its collections…"),
                )
            })
            .when_some(error.clone(), |d, e| {
                d.child(div().mt(px(8.)).text_color(p.over).child(e))
            })
            .when(*busy, |d| {
                d.child(
                    div()
                        .mt(px(8.))
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .child("Publishing…"),
                )
            })
            .child(self.keys_row(vec![
                self.key_hint("⏎", "make public"),
                self.key_hint("esc", "cancel"),
            ]))
            .into_any_element()
    }
}
