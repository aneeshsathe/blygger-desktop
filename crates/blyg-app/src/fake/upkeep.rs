//! Stale quotes, signals and the activity log (`upkeep_seed`).

use super::*;

impl FakeBackend {
    // --- upkeep --- the sample's stale quotes and signals (`fake/upkeep_seed.rs`).
    pub(super) fn cached_stale_quotes(&self) -> Vec<blyg_core::upkeep::ThreadFreshness> {
        upkeep_seed::cached(&self.lock())
    }

    pub(super) fn cached_stale_summary(&self) -> Option<blyg_core::upkeep::StaleSummary> {
        upkeep_seed::summary(&self.lock())
    }

    pub(super) fn stale_quotes(&self) -> Result<Vec<blyg_core::upkeep::ThreadFreshness>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(upkeep_seed::stale(&self.lock()))
    }

    pub(super) fn quote_freshness(
        &self,
        id: &LocalId,
    ) -> Result<blyg_core::upkeep::ThreadFreshness> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        upkeep_seed::one(&self.lock(), id)
    }

    pub(super) fn refresh_quotes(
        &self,
        id: &LocalId,
        note: Option<&str>,
    ) -> Result<blyg_core::upkeep::Refreshed> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let (r, sink) = {
            let mut st = self.lock();
            let r = upkeep_seed::refresh(&mut st, id, note)?;
            (r, st.sink.clone())
        };
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(r)
    }

    pub(super) fn version_text(&self, id: &LocalId, version: u32) -> Result<String> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        upkeep_seed::version_text(&self.lock(), id, version)
    }

    pub(super) fn thumbs_page(
        &self,
        thumb: i8,
        _cursor: Option<&str>,
    ) -> Result<blyg_core::upkeep::Page<blyg_core::upkeep::Thumb>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(upkeep_seed::thumbs(&self.lock(), thumb))
    }

    pub(super) fn interactions_page(
        &self,
        _cursor: Option<&str>,
    ) -> Result<blyg_core::upkeep::Page<blyg_core::upkeep::Interaction>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(upkeep_seed::interactions(&self.lock()))
    }
}

// --- upkeep --- scene and test hooks
impl FakeBackend {
    /// Give one of the sample's published posts quotes a republish would
    /// fail on (the `upkeep-needs-you` scene, tests).
    pub fn add_blocked_quote(&self, id: &LocalId) {
        let sink = {
            let mut st = self.lock();
            quoting_thread(&mut st, id);
            st.upkeep.add_blocked(id.clone());
            st.sink.clone()
        };
        // The post is a thread now: the list and the status bar hear it.
        Self::emit(&sink, CoreEvent::ItemsChanged);
    }
}

/// Only a thread's quotes are tracked (the studio's freshness reads
/// `kind = 'thread'`), so a sample post given quotes is made one.
fn quoting_thread(st: &mut State, id: &LocalId) {
    if let Some(i) = st.items.iter_mut().find(|i| &i.local_id == id) {
        i.kind = Kind::Thread;
        if let Some(sid) = &i.server_id {
            i.permalink = i
                .permalink
                .as_ref()
                .map(|_| permalink(Kind::Thread, &sid.0));
        }
    }
}

#[cfg(test)]
impl FakeBackend {
    /// Tests: make another of the sample's published posts stale.
    pub fn add_stale_quote(&self, id: &LocalId) {
        let sink = {
            let mut st = self.lock();
            quoting_thread(&mut st, id);
            st.upkeep.add(id.clone());
            st.sink.clone()
        };
        Self::emit(&sink, CoreEvent::ItemsChanged);
    }

    /// Tests: answer as a studio before 0.77, with no summary.
    pub fn answer_no_stale_summary(&self) {
        self.lock().upkeep.no_summary = true;
    }
}
