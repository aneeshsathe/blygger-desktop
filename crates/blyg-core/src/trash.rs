//! --- trash --- The unsubscribe trash (blygger-studio 0.78, contract
//! 7.5.0, its ROADMAP row 182).
//!
//! What the studio does, read from its `src/importer/trash.ts` and
//! migration `0070_subscription_trash` (other repo: blygger-studio):
//!
//! - `DELETE /api/subscriptions/{id}` (`deleteSubscription`) no longer
//!   deletes: it copies the subscription and the owner's own marks on its
//!   items (hopper memberships, thumbs, read state) into shadow tables, then
//!   runs the old cascade. Its **imported items are deleted**: the source
//!   still has them. Nothing live refers to it, so every reading list leaves
//!   it out at once.
//! - `GET /api/subscription-trash` (`listSubscriptionTrash`, owner:read)
//!   lists the trash newest first: [`TrashedSubscription`], with
//!   `purgeAfter` (30 days after `trashedAt`) and how many marks it keeps.
//!   One read is the whole list: it isn't paged.
//! - `POST /api/subscription-trash/{id}/restore` (`restoreSubscription`,
//!   owner:manage) brings it back **under the same id** with its marks and
//!   polls it, which re-imports the items (they arrive later, carrying the
//!   restored marks). 404 when it isn't in the trash; 409 while a live
//!   subscription follows the same source.
//! - Subscribing to a source that is in the trash restores it the same way
//!   (`POST /api/subscriptions` answers the trashed id).
//! - `DELETE /api/subscription-trash/{id}` (`purgeSubscriptionTrash`,
//!   owner:manage) ends it early ("delete now"); 404 when it isn't there.
//!   The studio's daily tick does the same to what is older than 30 days.
//!
//! What Burrow does with it (`store/trash.rs`, `sync/trash.rs`,
//! `LiveBackend`): unsubscribing moves the subscription's held rows and
//! hopper picks into the store's own trash tables, so the read marks and
//! thumbs on them are kept, not deleted as if gone for good; restoring moves
//! them back at once (the studio's re-import then lands on top). A whole
//! read of the blyg's trash list is what removes an entry it no longer
//! holds (purged or expired elsewhere), under the prune decision
//! (`api::Prune`). A studio whose capabilities don't list
//! [`LIST_OPERATION`] has no trash: unsubscribing deletes as before.

use serde::{Deserialize, Serialize};

use crate::model::{SubId, Subscription, SubscriptionKind};
use crate::util::{iso_from_ms, parse_ts_ms};

/// The capabilities' operation that reads the trash (owner:read).
pub const LIST_OPERATION: &str = "listSubscriptionTrash";
/// Restoring from it (owner:manage).
pub const RESTORE_OPERATION: &str = "restoreSubscription";
/// "Delete now" (owner:manage).
pub const PURGE_OPERATION: &str = "purgeSubscriptionTrash";

/// `meta`: "1" while the blyg offers the trash ([`LIST_OPERATION`]), "0"
/// when it doesn't, absent until its capabilities were read.
pub const SERVED_META: &str = "trash_served";
/// `meta`: "1" while this sign-in may restore and delete from it.
pub const WRITES_META: &str = "trash_writes";

/// How long the studio keeps a trashed subscription (its `TRASH_DAYS`).
pub const TRASH_DAYS: i64 = 30;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// The owner's marks a restore brings back (`TrashedSubscription.kept`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub hopper_items: u32,
    pub signals: u32,
    pub read_marks: u32,
}

/// One trashed subscription, as `GET /api/subscription-trash` lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashedSubscription {
    /// The subscription's own id: a restore brings it back under it.
    pub id: SubId,
    pub kind: SubscriptionKind,
    pub origin: String,
    pub feed_url: String,
    #[serde(default)]
    pub hopper_feed_url: Option<String>,
    pub title: String,
    pub trashed_at: String,
    /// When the studio deletes it for good: 30 days after `trashed_at`.
    pub purge_after: String,
    #[serde(default)]
    pub kept: Kept,
}

impl TrashedSubscription {
    /// The entry for a subscription unsubscribed here at `now_ms` (unix
    /// ms), until the blyg's own list says when it trashed it (the next
    /// read replaces it).
    pub fn here(sub: &Subscription, now_ms: i64) -> TrashedSubscription {
        TrashedSubscription {
            id: sub.id.clone(),
            kind: sub.kind,
            origin: sub.origin.clone(),
            feed_url: sub.feed_url.clone(),
            hopper_feed_url: None,
            title: sub.title.clone(),
            trashed_at: iso_from_ms(now_ms),
            purge_after: iso_from_ms(now_ms + TRASH_DAYS * DAY_MS),
            kept: Kept::default(),
        }
    }

    /// The name to show: its title, else its address.
    pub fn name(&self) -> &str {
        if self.title.trim().is_empty() {
            &self.origin
        } else {
            &self.title
        }
    }

    /// Whole days left before the blyg deletes it at `now_ms` (never below
    /// zero), as the studio counts them (rounded up).
    pub fn days_left(&self, now_ms: i64) -> i64 {
        match parse_ts_ms(&self.purge_after) {
            Some(until) => ((until - now_ms).max(0) + DAY_MS - 1) / DAY_MS,
            None => TRASH_DAYS,
        }
    }

    /// The row's line, the studio's: "2 hopper picks · 1 thumb · 5 read ·
    /// 29 days left" ("no marks" when it keeps none).
    pub fn line(&self, now_ms: i64) -> String {
        let plural =
            |n: u32, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut parts = Vec::new();
        if self.kept.hopper_items > 0 {
            parts.push(plural(
                self.kept.hopper_items,
                "hopper pick",
                "hopper picks",
            ));
        }
        if self.kept.signals > 0 {
            parts.push(plural(self.kept.signals, "thumb", "thumbs"));
        }
        if self.kept.read_marks > 0 {
            parts.push(format!("{} read", self.kept.read_marks));
        }
        let kept = if parts.is_empty() {
            "no marks".to_string()
        } else {
            parts.join(" · ")
        };
        let days = self.days_left(now_ms);
        format!(
            "{kept} · {days} {} left",
            if days == 1 { "day" } else { "days" }
        )
    }
}

/// The trash as this blyg offers it, for the UI.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trash {
    /// Newest first.
    pub entries: Vec<TrashedSubscription>,
    /// This sign-in may restore and delete ([`RESTORE_OPERATION`] and
    /// [`PURGE_OPERATION`] are listed).
    pub writes: bool,
}

/// What unsubscribing says, where the blyg keeps a trash.
pub const UNSUBSCRIBED_TO_TRASH: &str = "Moved to the trash for 30 days";
/// The confirmation the Unsubscribe button asks for, where it does.
pub const UNSUBSCRIBE_CONFIRM: &str = "Unsubscribe? To the trash for 30 days";

/// What restoring says once done.
pub fn restored_toast(title: &str) -> String {
    format!("Restored {title}; its posts are coming back")
}
/// What *delete now* says once done.
pub const PURGED: &str = "Deleted for good";
/// What restoring or deleting says when the blyg's trash no longer holds
/// it (purged or expired elsewhere: a 404).
pub const ALREADY_GONE: &str = "It had already left your blyg's trash";
/// *Delete now*'s second click, asked before anything goes.
pub const PURGE_CONFIRM: &str = "Delete it and its marks for good?";
/// The group's note beside "Trash · N".
pub const TRASH_NOTE: &str = "deleted after 30 days";

/// The flag type studio 0.78's daily check sets on both of a pair of
/// subscriptions that are one blyg under two addresses.
pub const SAME_BLYG: &str = "same-blyg";

/// A source flagged [`SAME_BLYG`], said in full beneath its row: which
/// blyg it repeats, in the studio's words, and that which address to keep
/// is the owner's choice.
pub fn same_blyg(s: &Subscription) -> Option<String> {
    let f = s.poll.flags.iter().find(|f| f.kind == SAME_BLYG)?;
    let said = f
        .detail
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .unwrap_or("another subscription holds the same posts");
    Some(format!(
        "Same blyg: {said}. Which address to keep is yours."
    ))
}

/// The newest first, as the studio lists them (`trashed_at` descending,
/// then id).
pub fn sort(entries: &mut [TrashedSubscription]) {
    entries.sort_by(|a, b| {
        b.trashed_at
            .cmp(&a.trashed_at)
            .then_with(|| a.id.as_str().cmp(b.id.as_str()))
    });
}
