//! --- shelf sync --- The shelf on the reading side (studio 0.61's
//! parity): "+ Add to shelf" on every post, yours and others', and the
//! Shelf lens in the sources pane, which lists what's on the shelf in your
//! order. Your own shelved posts also stay at the top of the Write list
//! (`crate::app::shelf`). With a blyg that keeps a shelf, every change
//! syncs (`blyg_core::shelf`); otherwise the shelf is this computer's.

use blyg_core::shelf::{Entry, SyncState};
use gpui_kit::*;

use super::vm::{self, Key};
use crate::app::MainView;

/// The shelf's posts as reading rows' keys, in order.
pub fn keys(backend: &dyn blyg_core::Backend) -> Vec<Key> {
    backend
        .shelf_entries()
        .into_iter()
        .map(|e| (e.sub, e.remote_id))
        .collect()
}

/// The toast after "+ Save" / "✓ Saved" (Saved: the studio's name since 0.68,
/// when the Shelf became Saved).
pub fn toggled_toast(on: bool) -> &'static str {
    if on {
        "Added to Saved"
    } else {
        "Removed from Saved"
    }
}

/// --- shelf sync --- The line under the Reader's source header: Saved's
/// own sync state, and nothing for any other source (one there would read
/// as that list's state, which it isn't).
///
/// [`state_note`]'s four lines used to render in exactly one place, the ⌃⌘B
/// sheet, which lists your own saved posts. Reading › Saved — where the
/// posts you save from other blygs are, and where someone goes to look at
/// Saved — said nothing at all, so 0.29.2's own fix ("Saved never says it
/// synced something it kept here") was invisible to the person who would
/// care (user testing, 0.29.2). One decision, read by both.
///
/// `state` is a closure, and the signature is the point: the header is
/// rebuilt on every reading render — every keystroke in the search field,
/// every selection — for every source, while `Backend::shelf_state` is
/// answered out of the store. Counted off `sync::shelf` rather than
/// measured, on a blyg that keeps Saved one call is four `store.meta`
/// reads, `lists_held`, `shelf_waiting`, the shelf table read whole
/// (`shelf_wire`), two `serde_json` parses of lists up to
/// `shelf::SHELF_MAX` — 1,000 entries since contract 7, where it was 50 —
/// and a comparison of two of them. (On a blyg that doesn't keep Saved,
/// `shelf_served` is false and it is one `meta` read.) Taking a
/// `SyncState` by value put that on the keystroke path of Feed, folders,
/// hoppers and Mentions, none of which has a line to show. Nothing reads
/// the store for a source that carries no line.
pub fn source_note(
    source: &super::sources_vm::Source,
    state: impl FnOnce() -> SyncState,
) -> Option<&'static str> {
    use super::sources_vm::{Smart, Source};
    matches!(source, Source::Smart(Smart::Shelf)).then(|| state_note(state()))
}

/// What the Shelf lens says about where the shelf lives.
pub fn state_note(s: SyncState) -> &'static str {
    match s {
        SyncState::Local => "On this computer only: your blyg doesn't keep Saved.",
        SyncState::Synced => "Synced with your blyg.",
        SyncState::Waiting => "Changed here · syncing with your blyg…",
        SyncState::HeldNewer => "Changed here · kept on this computer until Burrow is updated.",
        SyncState::HeldReadOnly => {
            "Changed here · kept on this computer: this sign-in can't change Saved on your blyg."
        }
    }
}

impl MainView {
    /// "+ Add to shelf" on a reading post, or "− Remove from shelf".
    pub(crate) fn toggle_reading_shelf(&mut self, key: Key, cx: &mut Context<Self>) {
        let on = !self.reading.shelved.contains(&key);
        if self.set_reading_saved(&key, on, cx) {
            self.undo_reading_saved(key, on, cx); // --- undo ---
        }
    }

    /// Put a reading post on Saved or take it off, and say so. True when it
    /// changed (an undo and a redo run this too).
    pub(crate) fn set_reading_saved(
        &mut self,
        key: &Key,
        on: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let entry = Entry::new(key.0.clone(), key.1.clone());
        let done = match self.backend.set_entry_on_shelf(&entry, on) {
            Ok(()) => {
                self.reload_reading_shelf();
                self.reload_shelf(); // the Write list's order
                self.reading.refilter();
                self.show_toast(toggled_toast(on), None, cx);
                true
            }
            Err(e) => {
                self.show_toast(format!("{e}"), None, cx);
                false
            }
        };
        cx.notify();
        done
    }

    /// The reading post ⌥⌘B saves: the open one, else the selected one.
    pub(crate) fn reading_post_in_front(&self) -> Option<Key> {
        if let Some(o) = &self.reading.opened {
            return Some(vm::key(&o.item));
        }
        self.reading.sel.clone()
    }

    /// Hook: read the shelf's keys again (after a sync, or a change here).
    pub(crate) fn reload_reading_shelf(&mut self) {
        self.reading.shelved = keys(self.backend.as_ref());
    }

    /// Whether `item` is on the shelf.
    pub(crate) fn on_reading_shelf(&self, item: &blyg_core::ReadingItem) -> bool {
        self.reading.shelved.contains(&vm::key(item))
    }
}

#[cfg(test)]
#[path = "shelf_lens_tests.rs"]
mod sync_note_tests;

#[cfg(test)]
mod tests {
    // Not `super::*`: it brings in GPUI's own `test`.
    use super::{SyncState, state_note, toggled_toast};

    #[test]
    fn the_toasts_and_notes_say_where_the_shelf_is() {
        assert_eq!(toggled_toast(true), "Added to Saved");
        assert_eq!(toggled_toast(false), "Removed from Saved");
        assert!(state_note(SyncState::Local).contains("this computer"));
        assert!(state_note(SyncState::Synced).contains("Synced"));
    }

    /// A held change never claims to be syncing: it's kept here, and the
    /// note says until when, or why.
    #[test]
    fn a_held_change_says_it_is_kept_here() {
        let newer = state_note(SyncState::HeldNewer);
        assert!(newer.contains("kept on this computer until Burrow is updated"));
        let read_only = state_note(SyncState::HeldReadOnly);
        assert!(read_only.contains("kept on this computer"));
        assert!(read_only.contains("can't change Saved"));
        for n in [newer, read_only] {
            assert!(!n.contains("syncing"), "{n}");
        }
    }
}
