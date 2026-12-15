//! --- a11y images --- (HIG plan 01:A8, A16) What the marks and small
//! pictures say, in words a screen reader can read: a row's unread bar or
//! dot, a Posts row's saved, edited and published marks, the status bar's
//! activity sparkline, focus mode's sync dot (with a shape of its own, so
//! it isn't colour alone).
//!
//! Words say the state, not the look ("Unread", not "accent bar"). The
//! Posts and Reading lists draw thousands of rows, so a row's words are a
//! `&'static str`: nothing is formatted for a row with no marks. Where they
//! go: a row's state starts its name (`a11y::row_with_state`: a
//! description is a delayed hint on macOS and unread by default on
//! Windows); a Posts row's status, which is long, is its description; a
//! picture that stands alone is a [`crate::a11y::image`]. Ornaments, which mean nothing, stay out of the tree
//! (`ornament.rs`: no id and role, [`crate::a11y::decorative`]).

use blyg_core::Status;
use blyg_core::config::theme::Slot;
use gpui_kit::SharedString;

use crate::theme::{Palette, Theme};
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

/// A Posts row's marks beside its title, as the state its name starts
/// with (`a11y::row_with_state`): saved, unpublished edits, a stale quote.
/// `None` with none. Every combination is a static string.
pub fn post_state(saved: bool, edits: bool, stale: bool) -> Option<&'static str> {
    Some(match (saved, edits, stale) {
        (false, false, false) => return None,
        (true, false, false) => "Saved",
        (false, true, false) => "Unpublished edits",
        (false, false, true) => "Has a stale quote",
        (true, true, false) => "Saved, unpublished edits",
        (true, false, true) => "Saved, has a stale quote",
        (false, true, true) => "Unpublished edits, has a stale quote",
        (true, true, true) => "Saved, unpublished edits, has a stale quote",
    })
}

/// A Posts row's description: its status, as `published` (the row's own
/// published tip) or a static word. Nothing is formatted.
pub fn post_description(status: Status, published: Option<&SharedString>) -> SharedString {
    match published {
        Some(tip) => tip.clone(),
        None => status_words(status).into(),
    }
}

/// The shape focus mode's sync dot is drawn as (HIG 01:A16): one per
/// state, so two states that differ only in colour can still be told
/// apart. Drawn from boxes and borders (`focus.rs`), needing no font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DotShape {
    /// Synced: a filled circle.
    Filled,
    /// Saved on this Mac, not yet synced: a ring with a dot in it.
    Centre,
    /// Syncing or publishing: a dashed ring.
    Dashed,
    /// Offline or unavailable: a hollow ring.
    Ring,
    /// A sync error: a filled square.
    Square,
}

impl DotShape {
    /// Its debug selector (tests find the drawn shape by it).
    pub fn selector(self) -> &'static str {
        match self {
            DotShape::Filled => "focus-dot-filled",
            DotShape::Centre => "focus-dot-centre",
            DotShape::Dashed => "focus-dot-dashed",
            DotShape::Ring => "focus-dot-ring",
            DotShape::Square => "focus-dot-square",
        }
    }
}

/// The shape for a sync state.
pub fn sync_shape(dot: SyncDot) -> DotShape {
    match dot {
        SyncDot::Green => DotShape::Filled,
        SyncDot::Amber => DotShape::Centre,
        SyncDot::Busy => DotShape::Dashed,
        SyncDot::Grey => DotShape::Ring,
        SyncDot::Red => DotShape::Square,
    }
}

/// An unread reading row's mark under Differentiate Without Colour (HIG
/// 03:M-D, `color.md § Inclusive color`): a filled dot for unread, a ring
/// with a dot for edited since you read it, so the two are told apart by
/// shape. They take the shapes too where the palette `p` the mark is drawn
/// in has an accent that would draw unread like edited
/// (`Palette::marks_alike`, 03:M-H), unless the theme `t` draws the two
/// with marks of its own (Fortress's `*` and `Δ`), told apart already.
/// Otherwise `None`: the theme's own marker.
pub fn unread_shape(edited: bool, t: &Theme, p: &Palette) -> Option<DotShape> {
    let (new, edits) = (t.slot(Slot::MarkerNew), t.slot(Slot::MarkerEdited));
    let own =
        !new.is_none() && !edits.is_none() && (new.kind, &new.text) != (edits.kind, &edits.text);
    let alike = p.marks_alike() && !own;
    if !crate::a11y_display::differentiate_without_color() && !alike {
        return None;
    }
    Some(if edited {
        DotShape::Centre
    } else {
        DotShape::Filled
    })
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
