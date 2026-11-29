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
}
