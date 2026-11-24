//! Discover: the sample directory (`discover_seed`).

use super::*;

impl FakeBackend {
    // --- discover --- the sample directory; the fake never reaches the
    // network.
    pub(super) fn discover_directory(&self) -> Result<Vec<blyg_core::discover::DirectoryBlyg>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(discover_seed::directory())
    }

    pub(super) fn discover_seen_at(&self) -> Result<Option<String>> {
        self.remote_guard()?;
        Ok(Some(self.lock().discover_seen.clone()))
    }

    pub(super) fn set_discover_seen_at(&self, at: &str) -> Result<()> {
        self.remote_guard()?;
        self.lock().discover_seen = at.to_string();
        Ok(())
    }
}
