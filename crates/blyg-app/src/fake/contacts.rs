//! The sample address book (`contacts_seed`).

use super::*;

impl FakeBackend {
    // --- contacts --- a sample address book (a blyg the sample reading
    // holds; `contacts_seed`). The sample blyg keeps contacts as studio
    // 0.56 does, but rewrites `@handle` only when a test asks
    // (`set_rewrites_handles`), so picking a contact writes the plain link.
    pub(super) fn contacts(&self) -> Vec<blyg_core::contacts::Contact> {
        self.lock().book.contacts.clone()
    }

    /// The book is in memory: nothing to fetch again.
    pub(super) fn refresh_contacts(&self) -> Result<()> {
        Ok(())
    }

    pub(super) fn rewrites_handles(&self) -> bool {
        self.lock().book.rewrites
    }

    pub(super) fn keeps_contacts(&self) -> bool {
        true
    }

    pub(super) fn create_contact(
        &self,
        c: &blyg_core::contacts::ContactInput,
    ) -> Result<blyg_core::contacts::Contact> {
        simulate_latency(self.timing.network);
        self.lock().book.create(c)
    }

    pub(super) fn update_contact(
        &self,
        id: &str,
        c: &blyg_core::contacts::ContactInput,
    ) -> Result<blyg_core::contacts::Contact> {
        simulate_latency(self.timing.network);
        self.lock().book.update(id, c)
    }

    pub(super) fn delete_contact(&self, id: &str) -> Result<()> {
        simulate_latency(self.timing.network);
        self.lock().book.delete(id)
    }

    pub(super) fn resolve_contact(&self, id: &str) -> Result<blyg_core::contacts::Contact> {
        simulate_latency(self.timing.network);
        self.lock().book.resolve(id)
    }

    pub(super) fn contact_seed(
        &self,
        origin: &str,
        title: &str,
    ) -> Option<blyg_core::contacts::ContactSeed> {
        // The sample blygs' manifests name their author as the title.
        let seed = blyg_core::contacts::ContactSeed::from_author(None, title, origin);
        blyg_core::contacts::held(&self.contacts(), &seed.url, Some(origin))
            .is_none()
            .then_some(seed)
    }
}
