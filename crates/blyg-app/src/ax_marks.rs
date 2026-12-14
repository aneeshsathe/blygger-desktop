//! --- a11y images --- (HIG plan 01:A8, A16) What the marks and small
//! pictures say, in words a screen reader can read: a row's unread bar or
//! dot, a Posts row's saved, edited and published marks, the status bar's
//! activity sparkline, focus mode's sync dot (with a shape of its own, so
//! it isn't colour alone).
//!
//! Words say the state, not the look ("Unread", not "accent bar"). The
//! Posts and Reading lists draw thousands of rows, so a row's words are a
//! `&'static str`, or a string the row already built: nothing is formatted
//! for a row with no marks. Where they go: a row's description
//! (`aria_description`), or [`crate::a11y::image`] for a picture that
//! stands alone. Ornaments, which mean nothing, stay out of the tree
//! (`ornament.rs`: no id and role, [`crate::a11y::decorative`]).

use blyg_core::Status;
use gpui_kit::SharedString;

use crate::vm::SyncDot;

/// A reading row never read (the Reader's accent bar, the Stream's dot).
pub const UNREAD: &str = "Unread";
/// A reading row edited since you read it (the same marks).
pub const EDITED: &str = "Edited since you read it";
/// A post its author withdrew.
pub const WITHDRAWN: &str = "Withdrawn";

/// A reading row's read state, as its marks draw it: withdrawn, else
/// edited since you read it, else unread (the row badge's order). `None`
/// for a read row. The caller passes what it drew.
pub fn read_state(unread: bool, edited: bool, withdrawn: bool) -> Option<&'static str> {
    if withdrawn {
        Some(WITHDRAWN)
    } else if edited {
        Some(EDITED)
    } else if unread {
        Some(UNREAD)
    } else {
        None
    }
}

/// A post's status, as a Posts row's pill shows it (a published post says
/// its version through [`crate::vm::published_tip`]).
pub fn status_words(status: Status) -> &'static str {
    match status {
        Status::Draft => "Draft",
        Status::Scratch => "Scratch",
        Status::Public => "Published",
        Status::Withdrawn => "Withdrawn",
        Status::Private => "Private",
    }
}

/// A Posts row's description: its status (`published`, the row's own
/// published tip, when it has one), then its marks. A row with no marks
/// reuses the tip or a static word: nothing is formatted.
pub fn post_row(
    status: Status,
    published: Option<&SharedString>,
    saved: bool,
    edits: bool,
    stale: bool,
) -> SharedString {
    let head: SharedString = match published {
        Some(tip) => tip.clone(),
        None => status_words(status).into(),
    };
    if !(saved || edits || stale) {
        return head;
    }
    let mut s = String::with_capacity(head.len() + 48);
    s.push_str(&head);
    for (on, word) in [
        (saved, "Saved"),
        (edits, "Unpublished edits"),
        (stale, "Has a stale quote"),
    ] {
        if on {
            s.push_str(" · ");
            s.push_str(word);
        }
    }
    s.into()
}

/// Focus mode's sync dot as a shape (HIG 01:A16), one per state, so two
/// states that differ only in colour can still be told apart: synced is
/// filled, saved on this Mac half filled, syncing dotted, offline or
/// unavailable hollow, an error a cross.
pub fn sync_shape(dot: SyncDot) -> &'static str {
    match dot {
        SyncDot::Green => "●",
        SyncDot::Amber => "◐",
        SyncDot::Busy => "◌",
        SyncDot::Grey => "○",
        SyncDot::Red => "✕",
    }
}

/// The activity sparkline (posts per day, oldest first, today last) in
/// words: "3 posts in the last 14 days, 1 today".
pub fn activity(days: &[u32]) -> String {
    let total: u32 = days.iter().sum();
    let span = match days.len() {
        1 => "the last day".to_string(),
        n => format!("the last {n} days"),
    };
    if total == 0 {
        return format!("No posts in {span}");
    }
    let today = days.last().copied().unwrap_or(0);
    format!(
        "{total} post{} in {span}, {today} today",
        if total == 1 { "" } else { "s" }
    )
}
