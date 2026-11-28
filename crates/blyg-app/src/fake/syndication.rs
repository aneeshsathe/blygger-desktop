//! Copies of your posts elsewhere, kept in memory.

use super::*;

impl FakeBackend {
    // --- syndication --- for looking (BLYGGER_FAKE=1): kept in memory, and
    // one sample post you read lists a copy elsewhere.
    pub(super) fn syndication(
        &self,
        id: &LocalId,
    ) -> Vec<blyg_core::syndication::SyndicationEntry> {
        self.lock().syndication.get(id).cloned().unwrap_or_default()
    }

    pub(super) fn set_syndication(
        &self,
        id: &LocalId,
        entries: &[blyg_core::syndication::SyndicationEntry],
    ) -> Result<Vec<blyg_core::syndication::SyndicationEntry>> {
        if self.item(id).is_none_or(|i| i.status != Status::Public) {
            return Err(CoreError::Other("Publish the post first".into()));
        }
        let kept = blyg_core::syndication::normalize(entries);
        self.lock().syndication.insert(id.clone(), kept.clone());
        Ok(kept)
    }

    pub(super) fn syndication_served(&self) -> bool {
        true
    }

    pub(super) fn reading_syndication(
        &self,
        _sub_id: &SubId,
        remote_id: &RemoteId,
    ) -> Vec<blyg_core::syndication::SyndicationEntry> {
        if remote_id == reading_seed::KIT_TIDES {
            vec![blyg_core::syndication::SyndicationEntry::new(
                "https://social.example.net/@kit/113",
                1,
            )]
        } else {
            vec![]
        }
    }
}
