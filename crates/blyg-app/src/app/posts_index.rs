//! --- precise changes --- The one place that decides what a core event
//! costs the Posts list: patch the rows the event carries into the list
//! it already holds, or read the list again.
//!
//! `CoreEvent::ItemsChanged` means "read the list again" and is here for
//! good — most emitters merged rows they didn't diff and cannot honestly
//! say which moved. `CoreEvent::ItemRows` is that event with the rows in
//! it, each with what it was (`blyg_core::row_change`), which is what a
//! `blyg_ivm` ordered index needs to file a row without looking at the
//! others. So the two paths both exist, and this is the only function
//! that chooses between them, for the reason `reading_for_new_backend`
//! exists: a decision spread across a view is a decision each site can
//! get differently wrong.
//!
//! What the stepped path **doesn't** do, and why, is as much of the
//! design as what it does. Of the things `requery_with` does after a
//! whole read:
//!
//! - the shelf (`reload_shelf`) and the stale-quote list
//!   (`upkeep_reload_stale`) are left alone. No precise emitter moves
//!   either: a shelf change says `ItemsChanged` (`LiveBackend`'s
//!   `shelf_moved`) and freshness arrives from a pull. Reading them here
//!   would put a store read back on the path, and `reload_shelf` also
//!   re-arranges every listed row.
//! - the open item's fresh copy came **in the event**, so it is adopted
//!   from there (`adopt_current`) rather than read back.
//! - the loose-ends summary (`loose_ends_refresh`) still reads every
//!   post, on a background thread, and that is a **named limit**: whether
//!   nothing points at a post depends on every other post's links, which
//!   is a join. `blyg_ivm` **does** have `Join` and `LeftJoin`, so this is
//!   a candidate for the same treatment rather than a dead end -- it was
//!   left alone here for scope, not for want of an operator. A precise
//!   change is cheaper for the list; it is not yet cheaper for the line
//!   above it.
//!
//! --- optimistic overlay --- The other direction is `posts_delete_now`:
//! a write the *user* asked for, shown before the store has agreed. It is
//! here and not in `discard.rs` for the same reason the paragraph above
//! gives -- the list has one place that decides what it shows, and a
//! proposal and a confirmation are two halves of one decision. The layer
//! itself is `blyg_ivm::overlay`, kept by `vm::ListModel`.
//!
//! **Only the delete is optimistic.** Of the eight precise emitters in
//! `crates/blyg-core/src/live.rs`, a deletion is the one whose result the
//! app can predict exactly: the row is gone, so the authoritative event
//! agrees with what the view is showing and the confirmation costs
//! nothing. `promote` and `create_scratch` stamp `updated` from the
//! clock, and `create_scratch` mints the id, so what the app could show
//! optimistically would differ from the authoritative row in a field the
//! list sorts by: every confirmation would be a supersession, and the row
//! would jump when the write landed. That is worse than waiting, so those
//! paths still wait.
//!
//! **And only one row at a time, because no action here asks for more.**
//! The overlay takes several changes as one transaction, confirmed or
//! undone as a unit (`ListModel::propose_deletes`, which
//! `ListModel::propose_delete` is one ask of), and nothing in the window
//! passes it more than one id: the Posts list has a single selection. The
//! one multi-row action the app does offer is in the *reading* list —
//! ⌘-click / ⇧-click / ⌘A pick posts, `r` and `u` mark them read or
//! unread (`crates/blyg-app/src/reading/marks.rs`) — and it is not a
//! candidate for two reasons rather than for want of a transaction:
//! `Backend::set_read` is one synchronous local write whose answer is
//! known before the next frame, so there is no interval for an
//! optimistic row to fill, and it emits the coarse
//! `CoreEvent::ReadingChanged` rather than a per-row change, so there
//! would be no authoritative answer to reconcile each row against. The
//! transaction is therefore proved in `blyg-ivm` and driven through the
//! view-model door by a test (`optimistic_tests.rs`), and no UI action
//! was invented for it.

use super::*;

/// What a core event cost the Posts list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListPath {
    /// The listed rows were patched from the rows the event carried, and
    /// nothing was read.
    Stepped,
    /// The list has to be read again (`requery_later`).
    Repull,
}

impl MainView {
    /// Step the Posts list from this event, or say it must be read again.
    ///
    /// The one place that chooses. It refuses — `Repull` — whenever the
    /// list it would patch isn't the list the index is of:
    ///
    /// - a coarse event, which doesn't say what moved;
    /// - a typed query, whose results are the backend's answer to a
    ///   question the index doesn't hold (`ListModel::step` refuses it
    ///   too, so neither side relies on the other remembering);
    /// - a search on its way, whose results would land over the patch;
    /// - an index that turns out not to describe the rows listed
    ///   (`ListModel::step` says so).
    ///
    /// A batch whose first changes land and whose third doesn't still
    /// reads the list again, which puts back exactly what a whole read
    /// would have.
    pub(crate) fn posts_for_core_event(
        &mut self,
        ev: &CoreEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ListPath {
        let CoreEvent::ItemRows(rows) = ev else {
            return ListPath::Repull;
        };
        if rows.is_empty() || self.search.pending.is_some() || self.search.task.is_some() {
            return ListPath::Repull;
        }
        for change in rows {
            if !self.list.step(change) {
                return ListPath::Repull;
            }
        }
        // The open item's metadata moved too if the event named it; its
        // fresh copy is the event's own row, so nothing is read for it.
        if let Some(cur) = self.current.as_ref().map(|c| c.local_id.clone())
            && let Some(change) = rows.iter().find(|c| c.key == cur)
        {
            self.adopt_current(change.new.clone(), window, cx);
        }
        self.new_post_sync_selection(); // --- new post ---
        self.loose_ends_refresh(cx); // --- loose ends --- still a whole read
        cx.notify();
        ListPath::Stepped
    }

    /// --- optimistic overlay --- Delete a post without waiting for the
    /// write: the row leaves the list in this call, and the write's
    /// outcome either confirms that or undoes it exactly.
    ///
    /// The one place the Posts list proposes a write, as
    /// [`Self::posts_for_core_event`] is the one place it answers one.
    /// What it is doing, in order:
    ///
    /// 1. `ListModel::propose_delete` takes the row out of the rows
    ///    listed through the overlay, which keeps the confirmed row
    ///    underneath so the undo is exact. It reads nothing.
    /// 2. The screen follows the row that went: the list scrolls to the
    ///    row the selection moved on to (`propose_delete` picks it, by
    ///    `ListModel::remove`'s rule) and the window is told to redraw,
    ///    so what you see is right before anything has been written. It
    ///    reads nothing.
    /// 3. The write goes off the UI thread (a draft the blyg has is
    ///    deleted there too). **Only the rows listed are optimistic**:
    ///    the open post, the omnibar's focus and the cross-post queue
    ///    still move when the write lands (`posts_deleted`), so a
    ///    refusal has nothing to undo but the one thing the overlay can
    ///    undo exactly.
    /// 4. The outcome is reconciled: a failure is `rolled_back`, and a
    ///    success is `settled` **only if nothing has retired the change
    ///    already** — `blyg_core::live`'s `delete_draft` emits the
    ///    authoritative departure itself, so when that event gets here
    ///    first ([`Self::posts_for_core_event`]) this finds a stale
    ///    ticket and does nothing. `settled` is for the write that
    ///    announces nothing, which would otherwise leave its change
    ///    pending for ever; it reads one row, never the list.
    ///
    /// Known limit: when the write's own answer wins that race, the
    /// authoritative event arrives for a row the index has already let
    /// go, so the next event reads the list again. The path it replaced
    /// read the list every time.
    ///
    /// Without a ticket (a typed query, a shelved row, a row not listed)
    /// it falls back to the waiting kind of delete: the row goes when the
    /// write says so, and the list is read again.
    pub(crate) fn posts_delete_now(
        &mut self,
        id: LocalId,
        noun: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.list.is_pending(&id) {
            return; // its delete is already out; a second write would 404
        }
        let ticket = self.list.propose_delete(&id);
        if let Some(ix) = self.list.selected_index() {
            self.list_scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
        cx.notify();

        let backend = self.backend.clone();
        let task = cx.background_spawn({
            let id = id.clone();
            async move { backend.delete_draft(&id) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |v, window, cx| {
                match result {
                    Ok(()) => {
                        match &ticket {
                            Some(ticket) => {
                                let now = v.backend.item(&id);
                                if !v.list.settled(ticket, now) {
                                    v.requery_later(window, cx);
                                }
                            }
                            // The waiting kind: the row goes now.
                            None => {
                                v.list.remove(&id);
                                v.requery(window, cx);
                            }
                        }
                        v.posts_deleted(&id, &noun, window, cx);
                    }
                    Err(why) => {
                        // The row comes back where it was, and then the
                        // toast says why it did.
                        if ticket.is_some_and(|t| !v.list.rolled_back(&t)) {
                            v.requery_later(window, cx);
                        }
                        // The *rows* are an exact undo; the selection is
                        // a choice, and it lands on the row that came
                        // back, so the toast below is about the post the
                        // list is pointing at.
                        v.list.select(&id);
                        match why {
                            CoreError::Offline => v.show_toast(
                                format!(
                                    "Offline. Discard the {noun} again when you're back online."
                                ),
                                None,
                                cx,
                            ),
                            why => v.show_toast(
                                format!("Couldn't discard the {noun}: {why}"),
                                None,
                                cx,
                            ),
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// --- optimistic overlay --- What a landed delete changes besides
    /// the rows listed. Not optimistic, and deliberately: each of these
    /// would have to be undone by hand if the write were refused, and a
    /// hand-written undo is what this feature exists to avoid.
    fn posts_deleted(
        &mut self,
        id: &LocalId,
        noun: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.auto_crosspost_forget(id, cx); // --- auto cross-post ---
        if self.current.as_ref().is_some_and(|c| &c.local_id == id) {
            self.mode = Mode::Search;
            self.omni.update(cx, |s, cx| s.focus(window, cx));
            // The open post is gone, so the selection is previewed
            // instead: `adopt_current`'s `None`, which is what the whole
            // read this path replaced ended up doing (`requery_with`).
            self.adopt_current(None, window, cx);
        }
        let mut head = noun.to_string();
        head[..1].make_ascii_uppercase();
        self.show_toast(format!("{head} discarded"), None, cx);
    }
}
