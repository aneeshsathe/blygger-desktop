//! --- trash --- The unsubscribe trash, as held here (`crate::trash`;
//! schema v24). Stubbed: the tables exist, nothing moves into them yet.

use super::Store;
use crate::api::Prune;
use crate::backend::Result;
use crate::model::{ReadingItem, SubId, Subscription};
use crate::trash::TrashedSubscription;

impl Store {
    /// The trash as held here, newest first.
    pub fn trash(&self) -> Vec<TrashedSubscription> {
        vec![]
    }

    /// The reading rows the trash keeps for `sub`.
    pub fn trashed_rows(&self, sub: &SubId) -> Vec<ReadingItem> {
        let _ = sub;
        vec![]
    }

    /// The hopper picks the trash keeps for `sub`.
    pub fn trashed_picks(&self, sub: &SubId) -> Vec<(String, String)> {
        let _ = sub;
        vec![]
    }

    /// Unsubscribed here, into the trash.
    pub fn trash_subscription(&self, entry: &TrashedSubscription) -> Result<bool> {
        let _ = entry;
        Ok(false)
    }

    /// Unsubscribed here: as before the trash, the rows go now.
    pub fn unsubscribed(&self, sub_id: &SubId, keeps_trash: bool, now_ms: i64) -> Result<bool> {
        let _ = (keeps_trash, now_ms);
        let held = self.subscriptions().iter().any(|s| s.id == *sub_id);
        self.edit_subscription(sub_id, |_| false)?;
        Ok(self.drop_subscription_rows(sub_id)? | held)
    }

    /// Restored: the subscription joins the list.
    pub fn restore_trashed(&self, sub: &Subscription) -> Result<bool> {
        if self.subscriptions().iter().any(|s| s.id == sub.id) {
            return Ok(false);
        }
        self.add_subscription(sub)?;
        Ok(true)
    }

    /// Deleted now, here.
    pub fn purge_trashed(&self, id: &SubId) -> Result<bool> {
        let _ = id;
        Ok(false)
    }

    /// Listed again: restored elsewhere.
    pub(super) fn restore_listed(&self, subs: &[Subscription]) -> Result<bool> {
        let _ = subs;
        Ok(false)
    }

    /// Lay the blyg's whole trash list over what's held.
    pub fn hold_trash(&self, served: &[TrashedSubscription], prune: Prune) -> Result<bool> {
        let _ = (served, prune);
        Ok(false)
    }
}
