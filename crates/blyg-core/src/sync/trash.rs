//! --- trash --- The unsubscribe trash in native sync (studio 0.78,
//! `crate::trash`): whether the blyg keeps one, and its list read after the
//! subscription list on each pull that reads that list, before the reading
//! list is walked, so a source unsubscribed elsewhere moves its rows into
//! the trash here before a walk could take them for good.

use super::Engine;
use crate::backend::Result;
use crate::trash::{SERVED_META, Trash, WRITES_META};

impl Engine {
    /// Note whether the blyg keeps a trash this sign-in may read, and may
    /// write. A failed read leaves what was noted.
    pub(super) fn note_trash_served(&self) {
        if let Ok(on) = self.api.serves_trash() {
            let _ = self.store.set_meta(SERVED_META, if on { "1" } else { "0" });
        }
        if let Ok(on) = self.api.takes_trash() {
            let _ = self.store.set_meta(WRITES_META, if on { "1" } else { "0" });
        }
    }

    /// Whether the blyg keeps a trash, as of the last check.
    pub fn trash_served(&self) -> bool {
        self.store.meta(SERVED_META).as_deref() == Some("1")
    }

    /// The trash as held here, for the UI; `None` where the blyg keeps none.
    pub fn trash(&self) -> Option<Trash> {
        self.trash_served().then(|| Trash {
            entries: self.store.trash(),
            writes: self.store.meta(WRITES_META).as_deref() == Some("1"),
        })
    }

    /// Read the blyg's trash list (one whole, unpaged read) and lay it over
    /// what's held (`Store::hold_trash`), removing what it no longer holds
    /// only where the lists may remove. True when anything here changed.
    /// Nothing is read where the blyg keeps no trash.
    pub(crate) fn fetch_trash(&self) -> Result<bool> {
        if !self.trash_served() {
            return Ok(false);
        }
        let served = self.api.list_subscription_trash()?;
        let prune = self.lists_prune_fresh();
        self.store.hold_trash(&served, prune)
    }
}
