//! Provenance the sample blyg tracks for generated (TK) text.

use super::*;

impl FakeBackend {
    pub(super) fn tracked_tk_provenance(
        &self,
        id: &LocalId,
    ) -> Option<(String, Vec<Option<ScopeProvenance>>)> {
        self.lock().prov.get(id).cloned()
    }

    pub(super) fn provenance_available(&self) -> bool {
        !self.lock().prov_unavailable
    }
}
