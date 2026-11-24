//! Mentions of your posts, and the ones you sent.

use super::*;

impl FakeBackend {
    pub(super) fn reading_mentions(&self) -> Option<Vec<(SubId, RemoteId)>> {
        self.lock().book.lens.clone()
    }

    pub(super) fn reading_mentions_cached(&self) -> Option<Vec<(SubId, RemoteId)>> {
        self.reading_mentions()
    }

    pub(super) fn outbound_mentions(
        &self,
    ) -> Result<Option<Vec<blyg_core::outbound::OutboundMention>>> {
        simulate_latency(self.timing.network);
        self.read_guard()?;
        Ok(Some(self.lock().book.outbound.clone()))
    }

    pub(super) fn mention_summary(&self) -> Result<Option<blyg_core::outbound::MentionSummary>> {
        self.read_guard()?;
        let st = self.lock();
        let mut groups: Vec<&str> = st
            .rd
            .mentions
            .iter()
            .map(|m| m.target_item_id.as_str())
            .collect();
        groups.sort();
        groups.dedup();
        Ok(Some(blyg_core::outbound::MentionSummary {
            inbound: st.rd.mentions.len() as u64,
            outbound: st.book.outbound.len() as u64,
            groups: groups.len() as u64,
        }))
    }

    pub(super) fn mention_groups(&self) -> Result<Option<Vec<blyg_core::outbound::MentionGroup>>> {
        self.read_guard()?;
        let st = self.lock();
        let mut ms: Vec<&Mention> = st.rd.mentions.iter().collect();
        ms.sort_by(|a, b| b.verified_at.cmp(&a.verified_at));
        let mut out: Vec<blyg_core::outbound::MentionGroup> = Vec::new();
        for m in ms {
            if !out.iter().any(|g| g.target_item_id == m.target_item_id) {
                out.push(blyg_core::outbound::MentionGroup {
                    target_item_id: m.target_item_id.clone(),
                    verified_at: m.verified_at.clone().unwrap_or_default(),
                    ..Default::default()
                });
            }
        }
        Ok(Some(out))
    }

    pub(super) fn mention_source(
        &self,
        id: &str,
    ) -> Result<Option<blyg_core::outbound::MentionSource>> {
        self.read_guard()?;
        let st = self.lock();
        let m = st
            .rd
            .mentions
            .iter()
            .find(|m| m.id == id)
            .ok_or(CoreError::NotFound)?;
        let holder = m.source_id.as_ref().and_then(|sid| {
            st.rd
                .reading
                .iter()
                .find(|r| &r.remote_id == sid)
                .map(|r| r.subscription_id.clone())
        });
        let subscription = m.source_origin.as_ref().and_then(|o| {
            st.rd
                .subs
                .iter()
                .find(|s| blyg_core::profile::same_origin(&s.origin, o))
                .map(|s| (s.id.clone(), s.title.clone()))
        });
        Ok(Some(blyg_core::outbound::MentionSource {
            holder,
            subscription,
        }))
    }

    pub(super) fn mentions(&self) -> Result<Vec<Mention>> {
        simulate_latency(self.timing.network);
        self.read_guard()?;
        Ok(self.lock().rd.mentions.clone())
    }

    pub(super) fn set_mention_hidden(&self, mention_id: &str, hidden: bool) -> Result<()> {
        self.read_guard()?;
        let mut st = self.lock();
        let m = st
            .rd
            .mentions
            .iter_mut()
            .find(|m| m.id == mention_id)
            .ok_or(CoreError::NotFound)?;
        m.hidden = hidden;
        Ok(())
    }
}
