//! The reading list: read marks, signals, versions and quote targets.

use super::*;

impl FakeBackend {
    pub(super) fn reading(&self) -> Vec<ReadingItem> {
        let st = self.lock();
        if !st.read_ext {
            return Vec::new();
        }
        let mut v = st.rd.reading.clone();
        // The full editor's sample thread quotes this imported post.
        v.push(sample_reading());
        fake_hoppered(&st.rd.hopper_items, &mut v); // --- hoppers ---
        // Newest first by the post's own date, as the store sorts (#6).
        blyg_core::order::sort_reading(&mut v);
        v
    }

    pub(super) fn mark_read(&self, sub_id: &SubId, remote_id: &RemoteId) -> Result<()> {
        let changed = {
            let mut st = self.lock();
            st.reading_sends.push(format!("read:{sub_id}:{remote_id}"));
            let mut changed = Vec::new();
            for r in st.rd.reading.iter_mut() {
                if r.subscription_id == *sub_id
                    && r.remote_id == *remote_id
                    && r.read_version != Some(r.version)
                {
                    r.read_version = Some(r.version);
                    changed.push(blyg_core::ReadMarked {
                        sub: r.subscription_id.clone(),
                        remote_id: r.remote_id.clone(),
                        version: r.version,
                    });
                }
            }
            changed
        };
        // As the live backend: only these rows changed.
        if !changed.is_empty() {
            let sink = self.lock().sink.clone();
            Self::emit(&sink, CoreEvent::ReadMarked(changed));
        }
        Ok(())
    }

    // --- read/unread ---
    pub(super) fn set_read(&self, rows: &[(SubId, RemoteId)], read: bool) -> Result<usize> {
        let n = {
            let mut st = self.lock();
            for (s, id) in rows {
                st.reading_sends.push(format!("set_read:{s}:{id}"));
            }
            let mut n = 0;
            for r in st.rd.reading.iter_mut() {
                if !rows
                    .iter()
                    .any(|(s, id)| *s == r.subscription_id && *id == r.remote_id)
                {
                    continue;
                }
                let want = read.then_some(r.version);
                if r.read_version != want {
                    r.read_version = want;
                    n += 1;
                }
            }
            n
        };
        if n > 0 {
            self.reading_changed();
        }
        Ok(n)
    }

    pub(super) fn signal(
        &self,
        sub_id: &SubId,
        remote_id: &RemoteId,
        thumb: Option<i8>,
    ) -> Result<()> {
        self.remote_guard()?;
        {
            let mut st = self.lock();
            st.reading_sends
                .push(format!("signal:{sub_id}:{remote_id}"));
            for r in st
                .rd
                .reading
                .iter_mut()
                .filter(|r| r.subscription_id == *sub_id && r.remote_id == *remote_id)
            {
                r.thumb = thumb;
            }
        }
        self.reading_changed();
        Ok(())
    }

    pub(super) fn remote_versions(
        &self,
        sub_id: &SubId,
        remote_id: &RemoteId,
    ) -> Result<Vec<RemoteVersion>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let st = self.lock();
        if let Some(log) = st.rd.changelogs.get(&(sub_id.clone(), remote_id.clone())) {
            return Ok(log.clone());
        }
        let it = st
            .rd
            .reading
            .iter()
            .find(|r| r.subscription_id == *sub_id && r.remote_id == *remote_id)
            .ok_or(CoreError::NotFound)?;
        Ok(vec![RemoteVersion {
            version: it.version,
            at: it.updated.clone().unwrap_or_else(|| it.observed_at.clone()),
            note: None,
            pinned: false,
            current: true,
            media: vec![],
            lineage: Default::default(),
        }])
    }

    pub(super) fn remote_pinned(
        &self,
        sub_id: &SubId,
        remote_id: &RemoteId,
        version: u32,
    ) -> Result<PinnedVersion> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        self.lock()
            .rd
            .pins
            .get(&(sub_id.clone(), remote_id.clone(), version))
            .cloned()
            .ok_or(CoreError::Rejected {
                status: 404,
                message: "not pinned".into(),
                details: vec![],
            })
    }

    pub(super) fn pinned_diff_base(
        &self,
        sub_id: &SubId,
        remote_id: &RemoteId,
    ) -> Option<PinnedVersion> {
        let read = self
            .lock()
            .rd
            .reading
            .iter()
            .find(|r| r.subscription_id == *sub_id && r.remote_id == *remote_id)?
            .read_version?;
        self.remote_pinned(sub_id, remote_id, read).ok()
    }

    // --- reading ---
    pub(super) fn read_extensions_available(&self) -> bool {
        self.lock().read_ext
    }

    // --- about --- The sample server syncs read state whenever it has the
    // read extensions.
    pub(super) fn read_state_sync(&self) -> bool {
        self.lock().read_ext
    }

    pub(super) fn server_outdated(&self) -> bool {
        self.lock().outdated
    }

    // --- responses --- the sample reading list's references, newest first.
    pub(super) fn responses(&self, origin: &str, id: &str) -> Vec<blyg_core::Response> {
        let key = blyg_core::post_key(origin, id);
        self.reading()
            .into_iter()
            .filter(|r| r.state != "tombstone" || r.thumb.is_some() || !r.hoppers.is_empty())
            .flat_map(|r| {
                r.references()
                    .into_iter()
                    .filter(|f| (f.origin.clone(), f.id.clone()) == key)
                    .map(|f| blyg_core::Response {
                        item: r.clone(),
                        relation: f.relation,
                        version: f.version,
                        partial: f.partial,
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    // --- quote targets --- posts nobody here follows, "served" publicly.
    pub(super) fn public_item(&self, origin: &str, id: &str) -> Result<blyg_core::PublicItem> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let mut st = self.lock();
        st.public_fetches.push(format!("{origin}items/{id}.json"));
        st.rd
            .public
            .iter()
            .find(|p| {
                blyg_core::profile::same_origin(&p.item.origin, origin) && p.item.remote_id == id
            })
            .cloned()
            .ok_or(CoreError::NotFound)
    }

    pub(super) fn public_pinned(
        &self,
        origin: &str,
        id: &str,
        version: u32,
    ) -> Result<PinnedVersion> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        // --- own posts --- your own pin files.
        if let Some((pin, _)) = Self::own_pin(&self.lock(), origin, id, version) {
            return Ok(pin);
        }
        self.lock()
            .rd
            .public_pins
            .iter()
            .find(|p| {
                blyg_core::profile::same_origin(&p.origin, origin)
                    && p.id == id
                    && p.version == version
            })
            .cloned()
            .ok_or(CoreError::Rejected {
                status: 404,
                message: "not pinned".into(),
                details: vec![],
            })
    }
}
