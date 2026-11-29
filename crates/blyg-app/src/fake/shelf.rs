//! The shelf (Saved), with the store's rules.

use super::*;

/// --- shelf sync --- The sample blyg's refusal when Saved is full, which
/// quotes the real ceiling rather than a number of its own: it still said
/// 50 long after contract 7 raised it to `SHELF_MAX` (user testing
/// follow-up, 0.29.2). Unreachable with the sample data, which is exactly
/// why nothing caught it.
pub(super) fn over_capacity() -> String {
    format!(
        "Saved holds at most {} posts. Remove one first.",
        blyg_core::shelf::SHELF_MAX
    )
}

impl FakeBackend {
    // --- shelf --- the same rules as the store (pinned.rs).
    pub(super) fn shelf(&self) -> Vec<LocalId> {
        let st = self.lock();
        st.shelf
            .iter()
            .filter(|id| {
                st.items
                    .iter()
                    .any(|i| &i.local_id == *id && i.status != Status::Withdrawn)
            })
            .cloned()
            .collect()
    }

    pub(super) fn set_on_shelf(&self, id: &LocalId, on: bool) -> Result<()> {
        let mut st = self.lock();
        if !st.items.iter().any(|i| &i.local_id == id) {
            st.shelf.retain(|p| p != id);
            return if on { Err(CoreError::NotFound) } else { Ok(()) };
        }
        let at = st.shelf.iter().position(|p| p == id);
        match (on, at) {
            (true, None) if st.shelf.len() >= blyg_core::shelf::SHELF_MAX => {
                return Err(CoreError::Rejected {
                    status: 400,
                    message: over_capacity(),
                    details: vec![],
                });
            }
            (true, None) => st.shelf.push(id.clone()),
            (false, Some(ix)) => {
                st.shelf.remove(ix);
            }
            _ => {}
        }
        Ok(())
    }

    /// The fake shelf lives on this computer only. It records being asked:
    /// a real backend answers this out of the store (`sync::shelf`, up to
    /// four `meta` reads, two queries, the shelf table read whole and two
    /// parses of lists as long as `SHELF_MAX`), so what a caller costs is
    /// how often it asks.
    pub(super) fn shelf_state(&self) -> blyg_core::shelf::SyncState {
        self.shelf_state_calls.fetch_add(1, Ordering::SeqCst);
        blyg_core::shelf::SyncState::Local
    }

    /// --- shelf sync --- How many times anything has asked this backend
    /// for `shelf_state`, counted where it is answered rather than where
    /// it is called: a caller that reports its own reads can say it didn't
    /// while reading by another route.
    #[cfg(test)]
    pub(crate) fn shelf_state_calls(&self) -> u64 {
        self.shelf_state_calls.load(Ordering::SeqCst)
    }

    // --- shelf sync --- yours (by server id), then others'.
    pub(super) fn shelf_entries(&self) -> Vec<blyg_core::shelf::Entry> {
        let own: Vec<blyg_core::shelf::Entry> = self
            .shelf()
            .iter()
            .filter_map(|id| self.item(id)?.server_id)
            .map(|s| blyg_core::shelf::Entry::own(s.0))
            .collect();
        let st = self.lock();
        own.into_iter()
            .chain(st.shelf_reading.iter().cloned())
            .collect()
    }

    pub(super) fn set_entry_on_shelf(
        &self,
        entry: &blyg_core::shelf::Entry,
        on: bool,
    ) -> Result<()> {
        if entry.is_own() {
            let local = self
                .lock()
                .items
                .iter()
                .find(|i| i.server_id.as_ref().is_some_and(|s| s.0 == entry.remote_id))
                .map(|i| i.local_id.clone());
            return match local {
                Some(id) => self.set_on_shelf(&id, on),
                None => Err(CoreError::NotFound),
            };
        }
        let mut st = self.lock();
        let at = st.shelf_reading.iter().position(|e| e == entry);
        match (on, at) {
            (true, None) => st.shelf_reading.push(entry.clone()),
            (false, Some(ix)) => {
                st.shelf_reading.remove(ix);
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn move_on_shelf(&self, id: &LocalId, index: usize) -> Result<()> {
        let visible = self.shelf();
        let mut st = self.lock();
        let Some(from) = st.shelf.iter().position(|p| p == id) else {
            return Err(CoreError::NotFound);
        };
        let anchor = visible.into_iter().filter(|v| v != id).nth(index);
        let f = st.shelf.remove(from);
        let to = anchor
            .and_then(|a| st.shelf.iter().position(|p| *p == a))
            .unwrap_or(st.shelf.len());
        st.shelf.insert(to, f);
        Ok(())
    }
}
