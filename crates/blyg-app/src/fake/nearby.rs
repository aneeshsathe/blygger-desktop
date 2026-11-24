//! Nearby's vectors: the fake keeps none.

use super::*;

impl FakeBackend {
    /// Keeps no Nearby vectors: the app embeds again each run.
    pub(super) fn put_nearby_vectors(
        &self,
        _: &str,
        _: &[String],
        _: &[blyg_core::nearby::NearbyVector],
    ) -> Result<()> {
        Ok(())
    }

    pub(super) fn retain_nearby_vectors(
        &self,
        _: &str,
        _: &std::collections::HashSet<String>,
    ) -> Result<()> {
        Ok(())
    }
}
