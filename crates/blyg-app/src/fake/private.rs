//! --- private items --- The sample blyg's notebook (contract 7.0.0): the
//! answers the `Backend`'s private methods give on sample data.
//!
//! It starts empty, as a blyg with no private posts does, and fills when one
//! is published here — so `BLYGGER_FAKE=1` can publish privately and see the
//! post, its p-numbers and its history, end to end. A seeded private post
//! would instead add a row to the sample list and move every test that
//! counts or indexes it (25 of them, measured); the wave that builds the
//! Notebook screens seeds its own, with the tests that read it.
//!
//! A private post's `Item::status` is `Status::Private`, as the store reads
//! it from the blyg's own word; what the status cannot carry (the p-counter)
//! is `private_state`.

use super::*;
use blyg_core::api::wire::ItemHopper;
use blyg_core::{PrivateState, PrivateVersion, Visibility};

/// One private post's history, newest version last. The sample blyg's
/// notebook starts empty (see `FakeBackend::with_timing`): a private post
/// appears when one is published here.
pub(super) type Notebook = Vec<(LocalId, Vec<PrivateVersion>)>;

/// --- private items --- The one private post `BLYGGER_FAKE_NOTEBOOK=1`
/// seeds. Invented content, no brackets a renderer would read
/// (`fake/sample_html_tests.rs`).
pub(super) const SAMPLE_MD: &str = "Three things I only half believe\n\nKept here while they are still wrong:      that a reading list is a kind of weather report, that every archive is an      argument, and that the best note is the one you had to walk to.";

impl FakeBackend {
    pub(super) fn default_visibility(&self) -> Visibility {
        self.lock()
            .rd
            .settings
            .default_visibility
            .unwrap_or_default()
    }

    pub(super) fn private_state(&self, id: &LocalId) -> PrivateState {
        let st = self.lock();
        let held = st.private.iter().find(|(p, _)| p == id);
        PrivateState {
            // The item's own word, as the store reads it. The history
            // outlives it: a post raised to public still names its
            // p-numbers.
            private: st
                .items
                .iter()
                .any(|i| &i.local_id == id && i.status == Status::Private),
            version: held.and_then(|(_, vs)| vs.iter().map(|v| v.version).max()),
            tainted: false,
        }
    }

    pub(super) fn private_items(&self) -> Vec<Item> {
        let st = self.lock();
        let held: Vec<Item> = st
            .items
            .iter()
            .filter(|i| i.status == Status::Private)
            .cloned()
            .collect();
        Self::sorted(&held)
    }

    pub(super) fn private_history_served(&self) -> bool {
        true
    }

    /// Tests: the sample blyg's `defaultVisibility` (Notebook mode when it
    /// is private), as a blyg's settings carry it.
    #[cfg(test)]
    pub fn set_default_visibility(&self, v: Visibility) {
        self.lock().rd.settings.default_visibility = Some(v);
    }

    pub(super) fn private_versions(&self, id: &LocalId) -> Result<Vec<PrivateVersion>> {
        Ok(self
            .lock()
            .private
            .iter()
            .find(|(p, _)| p == id)
            .map(|(_, vs)| vs.clone())
            .unwrap_or_default())
    }

    /// The sample blyg's collections this post is in. Own posts are held in
    /// hoppers under the `~own` subscription, as the wire names them.
    pub(super) fn item_hoppers(&self, id: &LocalId) -> Result<Vec<ItemHopper>> {
        self.remote_guard()?;
        let Some(server) = self.item(id).and_then(|i| i.server_id) else {
            return Ok(vec![]);
        };
        let key = (
            SubId::from(blyg_core::model::OWN_SUBSCRIPTION),
            RemoteId::from(server.0.as_str()),
        );
        let members = self.hopper_members();
        let names: Vec<String> = members.get(&key).cloned().unwrap_or_default();
        Ok(self
            .hoppers()
            .into_iter()
            .filter(|h| names.contains(&h.id))
            .map(|h| ItemHopper {
                id: h.id,
                name: h.name,
                public: h.public,
            })
            .collect())
    }

    /// A private publish: the next p-number, no public version, and the post
    /// joins the notebook's list.
    pub(super) fn publish_privately(
        &self,
        id: &LocalId,
        note: Option<&str>,
    ) -> Result<PublishOutcome> {
        self.publish_as(id, note, Some(Visibility::Private))
    }

    /// [`FakeBackend::publish_privately`] without the pretend network: the
    /// one place the sample blyg's notebook changes, so the startup seed
    /// (`BLYGGER_FAKE_NOTEBOOK`) and a publish in the running app leave the
    /// same state.
    pub(super) fn private_publish_now(
        &self,
        id: &LocalId,
        note: Option<&str>,
    ) -> Result<PublishOutcome> {
        let it = self.item(id).ok_or(CoreError::NotFound)?;
        if it.version > 0 {
            // The studio answers 409 for this; Burrow refuses it locally.
            return Err(CoreError::CannotMakePrivate);
        }
        let md = it.content_md;
        let (version, sink) = {
            let mut st = self.lock();
            let at = Utc::now().to_rfc3339();
            let n = st.next_id;
            st.next_id += 1;
            // A private publish reaches the blyg, so the item gets its
            // server id there as a public publish does (`fake/posts.rs`).
            let server = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .map(|i| {
                    i.server_id
                        .get_or_insert_with(|| ServerId(format!("01J9P{n:021}")))
                        .0
                        .clone()
                })
                .unwrap_or_default();
            if !st.private.iter().any(|(p, _)| p == id) {
                st.private.push((id.clone(), Vec::new()));
            }
            let row = st
                .private
                .iter_mut()
                .find(|(p, _)| p == id)
                .expect("just added");
            let version = row.1.iter().map(|v| v.version).max().unwrap_or(0) + 1;
            row.1.push(PrivateVersion {
                item_id: server,
                version,
                note: note.map(str::to_string),
                published_at: at,
                content_md: md.clone(),
                content_html: blyg_render::render_markdown(&md),
            });
            if let Some(held) = st.items.iter_mut().find(|i| &i.local_id == id) {
                held.status = Status::Private;
                held.permalink = None;
                held.dirty = false;
                held.pending_sync = false;
                held.updated = Utc::now().to_rfc3339();
                held.server_updated = Some(held.updated.clone());
            }
            st.synced.insert(id.clone(), md);
            (version, st.sink.clone())
        };
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(PublishOutcome {
            version: 0,
            permalink: String::new(),
            warning: None,
            parts: Vec::new(),
            rewritten: None,
            private_version: Some(version),
        })
    }
}
