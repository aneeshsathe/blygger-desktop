//! --- shelf sync --- Where Saved says whether it reached the blyg.
//!
//! The four sync lines rendered in exactly one place, the ⌃⌘B sheet, which
//! lists your own saved posts. Reading › Saved — where the posts you save
//! from other blygs are, and where the 0.29.2 user-testing pass went
//! looking — showed no sync state at all, so this release's own headline
//! fix ("Saved never says it synced something it kept here") was invisible
//! to the person who would care. `source_note` is the one decision, read
//! by both.

use std::cell::Cell;

use blyg_core::shelf::SyncState;

use super::{source_note, state_note};
use crate::app::reading::sources_vm::{Smart, Source};

const STATES: [SyncState; 5] = [
    SyncState::Local,
    SyncState::Synced,
    SyncState::Waiting,
    SyncState::HeldNewer,
    SyncState::HeldReadOnly,
];

/// Saved's header carries the same line the sheet does — one text, two
/// places, so neither can drift from the other.
#[test]
fn the_reader_shows_saved_the_same_sync_line_the_sheet_does() {
    for s in STATES {
        assert_eq!(
            source_note(&Source::Smart(Smart::Shelf), || s),
            Some(state_note(s)),
            "{s:?}"
        );
    }
}

/// And no other source claims one: a sync line under Feed or a folder
/// would read as that list's state, which it isn't.
#[test]
fn no_other_source_carries_saved_s_sync_line() {
    for smart in Smart::ALL.into_iter().filter(|s| *s != Smart::Shelf) {
        assert_eq!(
            source_note(&Source::Smart(smart), || SyncState::Synced),
            None
        );
    }
    for src in [
        Source::Own,
        Source::Mentions,
        Source::Folder("f1".into()),
        Source::Hopper("h1".into()),
        Source::Trail("t1".into()),
    ] {
        assert_eq!(source_note(&src, || SyncState::Synced), None, "{src:?}");
    }
}

/// A source with no line never asks for the state. The caller is the
/// Reader's list header, rebuilt on every render — every keystroke in the
/// search field, every selection — and the state comes out of the store
/// (`Engine::shelf_state`; `shelf_lens::source_note` counts what one call
/// costs). Taking it by value read all of that for Feed, folders, hoppers
/// and Mentions, which show no line at all.
///
/// The count is kept in the closure, which is the thing being called: a
/// caller that reports its own reads can say it didn't read while reading
/// by another route. `sources_tests::the_list_header_asks_for_saveds_state_only_on_saved`
/// holds the same law one level up, on the backend's own count.
#[test]
fn the_state_is_read_only_for_the_source_that_shows_it() {
    let asked = Cell::new(0u32);
    let state = || {
        asked.set(asked.get() + 1);
        SyncState::Synced
    };
    assert_eq!(source_note(&Source::Smart(Smart::All), state), None);
    assert_eq!(asked.get(), 0, "Feed asked for Saved's state");

    let state = || {
        asked.set(asked.get() + 1);
        SyncState::Synced
    };
    assert!(source_note(&Source::Smart(Smart::Shelf), state).is_some());
    assert_eq!(asked.get(), 1, "Saved asks once, and once only");
}
