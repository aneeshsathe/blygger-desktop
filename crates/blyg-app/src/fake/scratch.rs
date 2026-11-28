//! Scratch notes and their media.

use super::*;

impl FakeBackend {
    // --- scratch notes ---
    pub(super) fn create_scratch(&self, kind: Kind, content_md: &str) -> Result<LocalId> {
        let id = self.insert(kind, content_md, Status::Scratch);
        let sink = self.lock().sink.clone();
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(id)
    }

    pub(super) fn promote(&self, id: &LocalId, to: Promote) -> Result<Promoted> {
        // --- follow-ups --- local images go up first.
        if let Some(it) = self.item(id).filter(|i| i.status == Status::Scratch) {
            self.upload_scratch_media(id, &it.content_md)?;
        }
        let (kind, promoted) = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.status == Status::Scratch {
                it.kind = promotion_kind(it.kind, &it.content_md);
                it.status = Status::Draft;
                it.pending_sync = true;
                it.updated = Utc::now().to_rfc3339();
                (it.kind, true)
            } else {
                (it.kind, false)
            }
        };
        if promoted {
            self.touched();
            let sink = self.lock().sink.clone();
            Self::emit(&sink, CoreEvent::ItemsChanged);
        }
        let published = match to {
            Promote::Draft => None,
            Promote::Publish { note } => Some(self.publish(id, note.as_deref())?),
        };
        Ok(Promoted { kind, published })
    }

    // --- scratch media ---
    pub(super) fn save_scratch_media(&self, bytes: &[u8], mime: &str) -> Result<String> {
        blyg_core::scratch_media::store(&self.scratch_dir, bytes, mime)
    }

    pub(super) fn scratch_media_file(&self, url: &str) -> Option<std::path::PathBuf> {
        blyg_core::scratch_media::file(&self.scratch_dir, url)
    }
}
