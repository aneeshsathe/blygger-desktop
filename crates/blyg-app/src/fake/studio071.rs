//! Studio 0.71: generate on the blyg, and readerMarkRead.

use super::*;

impl FakeBackend {
    // --- studio 0.71 --- generate on the fake blyg (`studio071_seed::generate`).
    pub(super) fn generate_on_blyg(
        &self,
        id: &LocalId,
        scope: u32,
        proceed: bool,
    ) -> Result<blyg_core::generate::GenerateOutcome> {
        self.remote_guard()?;
        let sink = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.server_id.is_none() || it.pending_sync {
                return Err(CoreError::NotSynced);
            }
            let now = Utc::now().to_rfc3339();
            let old = it.content_md.clone();
            let filled = studio071_seed::generate(&old, scope as usize, proceed, 0, &now)?;
            let Some((md, p)) = filled.spliced else {
                return Ok(filled.outcome);
            };
            it.content_md = md.clone();
            it.updated = now;
            if it.status == Status::Public {
                it.dirty = true;
            }
            let n = blyg_core::tk::scope_count(&md).unwrap_or(0);
            let mut scopes = st
                .prov
                .get(id)
                .and_then(|(k, v)| blyg_core::tk::remap(k, v, &md))
                .unwrap_or_else(|| vec![None; n]);
            if let Some(slot) = scopes.get_mut(scope as usize) {
                *slot = Some(p);
            }
            st.prov.insert(id.clone(), (md.clone(), scopes));
            st.synced.insert(id.clone(), md);
            (st.sink.clone(), filled.outcome)
        };
        Self::emit(&sink.0, CoreEvent::ItemsChanged);
        Ok(sink.1)
    }

    /// Like blyg-core: the blyg's text becomes what was synced, and the
    /// merged text the edit that waits to go.
    pub(super) fn keep_generated(
        &self,
        id: &LocalId,
        generated: &str,
        _revision: u64,
        merged: &str,
    ) -> Result<bool> {
        let push = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.conflict {
                return Ok(false);
            }
            it.content_md = merged.to_string();
            it.pending_sync = merged != generated;
            let push = it.pending_sync;
            st.synced.insert(id.clone(), generated.to_string());
            if let Some((old_md, old)) = st.prov.get(id).cloned()
                && let Some(new) = blyg_core::tk::remap(&old_md, &old, merged)
            {
                st.prov.insert(id.clone(), (merged.to_string(), new));
            }
            push
        };
        if push {
            self.touched();
        }
        Ok(true)
    }

    // --- studio 0.71 --- readerMarkRead, gated as LiveBackend's: offered
    // once read from the blyg.
    pub(super) fn reader_mark_read(&self) -> Option<blyg_core::mark_read::MarkRead> {
        let s = self.lock();
        s.mark_read_served.then_some(s.mark_read)
    }

    pub(super) fn load_reader_mark_read(&self) -> Result<Option<blyg_core::mark_read::MarkRead>> {
        self.remote_guard()?;
        let mut s = self.lock();
        if !s.mark_read_offered {
            return Ok(None);
        }
        s.mark_read_served = true;
        Ok(Some(s.mark_read))
    }

    pub(super) fn save_reader_mark_read(
        &self,
        m: blyg_core::mark_read::MarkRead,
    ) -> Result<blyg_core::mark_read::MarkRead> {
        if !self.lock().mark_read_served {
            return Err(CoreError::Other(
                "your blyg doesn't have this setting".into(),
            ));
        }
        self.remote_guard()?;
        self.lock().mark_read = m;
        Ok(m)
    }
}
