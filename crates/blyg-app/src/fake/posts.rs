//! The sample blyg's own posts: drafts, saves, publishing and versions.

use blyg_core::Visibility;

use super::*;

impl FakeBackend {
    pub(super) fn items(&self) -> Vec<Item> {
        Self::sorted(&self.lock().items)
    }

    pub(super) fn search(&self, query: &str) -> Vec<Item> {
        // --- loose ends --- operators filter what the words find.
        blyg_core::loose::search(
            query,
            |query| {
                let q = query.trim().to_lowercase();
                let st = self.lock();
                if q.is_empty() {
                    return Self::sorted(&st.items);
                }
                let hits: Vec<Item> = st
                    .items
                    .iter()
                    .filter(|i| i.content_md.to_lowercase().contains(&q))
                    .cloned()
                    .collect();
                Self::sorted(&hits)
            },
            || self.items(),
            || self.loose_facts(),
        )
    }

    // --- capture --- a page on the sample blog has a title; others none.
    pub(super) fn page_title(&self, url: &str) -> Option<String> {
        crate::vm::url_host(url)
            .is_some_and(|h| h == "lin.example.org")
            .then(|| "Rock pool economics".to_string())
    }

    // --- loose ends --- held posts' references, and verified mentions.
    pub(super) fn loose_facts(&self) -> blyg_core::loose::Facts {
        let mut f =
            blyg_core::loose::Facts::from_reading(self.base_url().as_deref(), &self.reading());
        let st = self.lock();
        f.inbound.extend(
            st.rd
                .mentions
                .iter()
                .filter(|m| m.status == "verified")
                .map(|m| m.target_item_id.to_ascii_lowercase()),
        );
        // --- upkeep ---
        f.stale_quotes = upkeep_seed::cached(&st)
            .into_iter()
            .map(|t| t.id.to_ascii_lowercase())
            .collect();
        f
    }

    pub(super) fn item(&self, id: &LocalId) -> Option<Item> {
        self.lock()
            .items
            .iter()
            .find(|i| &i.local_id == id)
            .cloned()
    }

    pub(super) fn create_draft(&self, kind: Kind, content_md: &str) -> Result<LocalId> {
        let id = self.insert(kind, content_md, Status::Draft);
        self.touched();
        Ok(id)
    }

    pub(super) fn save(&self, id: &LocalId, content_md: &str) -> Result<()> {
        let scratch = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.content_md == content_md {
                return Ok(());
            }
            // The first edit of a clean published post: what it replaces is
            // that version's text (so a restore of it, Discard changes,
            // brings it back).
            let published = (it.status == Status::Public && !it.dirty)
                .then(|| (it.version, it.content_md.clone()));
            it.content_md = content_md.to_string();
            it.updated = Utc::now().to_rfc3339();
            let scratch = it.status == Status::Scratch;
            it.pending_sync = !scratch;
            if it.status == Status::Public {
                it.dirty = true;
            }
            // Like blyg-core: tracked provenance follows its scopes.
            if let Some((old_md, old)) = st.prov.get(id).cloned()
                && let Some(new) = blyg_core::tk::remap(&old_md, &old, content_md)
            {
                st.prov.insert(id.clone(), (content_md.to_string(), new));
            }
            if let Some((v, md)) = published {
                st.rd.own_texts.entry((id.clone(), v)).or_insert(md);
            }
            scratch
        };
        if !scratch {
            self.touched();
        }
        Ok(())
    }

    pub(super) fn save_with_provenance(
        &self,
        id: &LocalId,
        content_md: &str,
        scopes: &[Option<ScopeProvenance>],
    ) -> Result<()> {
        blyg_core::tk::validate(content_md, scopes).map_err(|message| CoreError::Rejected {
            status: 400,
            message,
            details: vec![],
        })?;
        let scratch = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            it.content_md = content_md.to_string();
            it.updated = Utc::now().to_rfc3339();
            let scratch = it.status == Status::Scratch;
            it.pending_sync = !scratch;
            if it.status == Status::Public {
                it.dirty = true;
            }
            st.prov
                .insert(id.clone(), (content_md.to_string(), scopes.to_vec()));
            st.prov_saves.push((id.clone(), scopes.len()));
            scratch
        };
        if !scratch {
            self.touched();
        }
        Ok(())
    }

    pub(super) fn set_kind(&self, id: &LocalId, kind: Kind) -> Result<()> {
        let scratch = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.kind == kind {
                return Ok(());
            }
            it.kind = kind;
            it.updated = Utc::now().to_rfc3339();
            let scratch = it.status == Status::Scratch;
            it.pending_sync = !scratch;
            if it.status == Status::Public {
                it.dirty = true;
                if let Some(sid) = &it.server_id {
                    it.permalink = Some(permalink(kind, &sid.0));
                }
            }
            scratch
        };
        if !scratch {
            self.touched();
        }
        Ok(())
    }

    pub(super) fn sync_status(&self) -> SyncStatus {
        self.lock().status
    }

    pub(super) fn base_url(&self) -> Option<String> {
        Some(ORIGIN.to_string())
    }

    pub(super) fn set_event_sink(&self, sink: Box<dyn Fn(CoreEvent) + Send + Sync>) {
        self.lock().sink = Some(Arc::from(sink));
    }

    pub(super) fn resolve_conflict(&self, id: &LocalId, how: Resolution) -> Result<()> {
        let extra = {
            let mut st = self.lock();
            let theirs = st.theirs.remove(id).unwrap_or_default();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            it.conflict = false;
            match how {
                Resolution::KeepMine => None,
                Resolution::TakeServer => {
                    it.content_md = theirs;
                    None
                }
                Resolution::KeepBoth => {
                    let mine = std::mem::replace(&mut it.content_md, theirs);
                    Some((it.kind, mine))
                }
            }
        };
        if let Some((kind, mine)) = extra {
            self.create_draft(kind, &mine)?;
        }
        let sink = self.lock().sink.clone();
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(())
    }

    pub(super) fn publish(&self, id: &LocalId, note: Option<&str>) -> Result<PublishOutcome> {
        // --- private items --- a publish that names no visibility is the
        // blyg's decision, as `LiveBackend::publish` leaves it to the studio:
        // one path, with or without the author's choice.
        self.publish_as(id, note, None)
    }

    /// A publish, with the visibility the author named in this action
    /// (`None`: they named none, so the blyg's `defaultVisibility` decides
    /// while the item has never been public — `LiveBackend::publish_with`'s
    /// `effective_visibility`).
    pub(super) fn publish_as(
        &self,
        id: &LocalId,
        note: Option<&str>,
        named: Option<Visibility>,
    ) -> Result<PublishOutcome> {
        if self.item(id).is_some_and(|i| i.status == Status::Scratch) {
            let note = note.map(str::to_string);
            return self
                .promote(id, Promote::Publish { note })?
                .published
                .ok_or_else(|| CoreError::Other("not published".into()));
        }
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        // As LiveBackend's `ensure_on_server`: a conflict blocks the push.
        if self.item(id).is_some_and(|i| i.conflict) {
            return Err(CoreError::Rejected {
                status: 409,
                message: "resolve the sync conflict first".into(),
                details: vec![],
            });
        }
        // --- private items --- what this publish does: the author's choice,
        // else the blyg's default while the item was never public.
        let version = self.item(id).map(|i| i.version).unwrap_or(0);
        if named.is_some_and(|v| v.is_private()) && version > 0 {
            // The studio answers 409; Burrow refuses it before anything is
            // sent, because it knows the item's version.
            return Err(CoreError::CannotMakePrivate);
        }
        if version == 0
            && named
                .unwrap_or_else(|| self.default_visibility())
                .is_private()
        {
            return self.private_publish_now(id, note);
        }
        let (outcome, sink) = {
            let mut st = self.lock();
            let n = st.next_id;
            st.next_id += 1;
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.over_limit() {
                return Err(CoreError::Rejected {
                    status: 400,
                    message: "fragment exceeds 1000 characters".into(),
                    details: vec![],
                });
            }
            if let Some(e) = tangle_seed::confirm(it.kind, &it.content_md) {
                return Err(e); // --- tangle ---
            }
            let sid = it
                .server_id
                .get_or_insert_with(|| ServerId(format!("01J9R{n:021}")))
                .0
                .clone();
            it.version += 1;
            it.status = Status::Public;
            it.dirty = false;
            it.pending_sync = false;
            it.updated = Utc::now().to_rfc3339();
            it.server_updated = Some(it.updated.clone());
            let link = permalink(it.kind, &sid);
            it.permalink = Some(link.clone());
            let version = it.version;
            st.versions.entry(id.clone()).or_default().push(Version {
                version,
                published_at: Utc::now().to_rfc3339(),
                note: note.map(str::to_string),
                pinned: false,
                endcap: false,
            });
            (
                PublishOutcome {
                    version,
                    permalink: link,
                    ..Default::default()
                },
                st.sink.clone(),
            )
        };
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(outcome)
    }

    pub(super) fn withdraw(&self, id: &LocalId, note: Option<&str>) -> Result<u32> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        // As LiveBackend's `ensure_on_server`: a conflict blocks the push.
        if self.item(id).is_some_and(|i| i.conflict) {
            return Err(CoreError::Rejected {
                status: 409,
                message: "resolve the sync conflict first".into(),
                details: vec![],
            });
        }
        let mut st = self.lock();
        let it = st
            .items
            .iter_mut()
            .find(|i| &i.local_id == id)
            .ok_or(CoreError::NotFound)?;
        it.status = Status::Withdrawn;
        it.version += 1;
        let v = it.version;
        // The withdraw marker: an endcap version carrying the note.
        st.versions.entry(id.clone()).or_default().push(Version {
            version: v,
            published_at: Utc::now().to_rfc3339(),
            note: note.map(str::to_string),
            pinned: false,
            endcap: true,
        });
        Ok(v)
    }

    pub(super) fn pin(&self, id: &LocalId, version: u32) -> Result<()> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let mut st = self.lock();
        let v = st
            .versions
            .get_mut(id)
            .and_then(|vs| vs.iter_mut().find(|v| v.version == version))
            .ok_or(CoreError::NotFound)?;
        v.pinned = true;
        Ok(())
    }

    pub(super) fn versions(&self, id: &LocalId) -> Result<Vec<Version>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(self.lock().versions.get(id).cloned().unwrap_or_default())
    }

    pub(super) fn restore(&self, id: &LocalId, version: u32) -> Result<()> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let sink = {
            let mut st = self.lock();
            let text = st
                .rd
                .own_texts
                .get(&(id.clone(), version))
                .cloned()
                .unwrap_or_else(|| format!("(the text of v{version})"));
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            // Restoring the published version is "discard changes": clean,
            // and the edits waiting to sync are gone (like blyg-core).
            it.dirty = it.version != version;
            it.pending_sync = false;
            it.content_md = text;
            it.updated = Utc::now().to_rfc3339();
            st.sink.clone()
        };
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(())
    }

    pub(super) fn delete_draft(&self, id: &LocalId) -> Result<()> {
        let mut st = self.lock();
        if st.fail_deletes {
            return Err(CoreError::Rejected {
                status: 500,
                message: "the blyg refused the delete".into(),
                details: vec![],
            });
        }
        let before = st.items.len();
        st.items.retain(|i| {
            !(&i.local_id == id && matches!(i.status, Status::Draft | Status::Scratch))
        });
        if st.items.len() == before {
            return Err(CoreError::Rejected {
                status: 400,
                message: "only drafts can be deleted".into(),
                details: vec![],
            });
        }
        Ok(())
    }

    pub(super) fn upload_media(
        &self,
        bytes: Vec<u8>,
        mime: &str,
        _item: Option<&LocalId>,
        _alt: Option<&str>,
    ) -> Result<MediaRef> {
        simulate_latency(self.timing.upload);
        self.remote_guard()?;
        let n = {
            let mut st = self.lock();
            if st.fail_uploads {
                return Err(CoreError::Rejected {
                    status: 415,
                    message: "unsupported type".into(),
                    details: vec![],
                });
            }
            st.uploads += 1;
            st.next_id += 1;
            st.next_id
        };
        let name = format!(
            "01J9M{:07}{}.{}",
            n,
            Utc::now().timestamp_millis() % 100_000,
            ext_for(mime)
        );
        if let Some(dir) = &self.media_dir {
            std::fs::create_dir_all(dir).map_err(|e| CoreError::Storage(e.to_string()))?;
            std::fs::write(dir.join(&name), &bytes)
                .map_err(|e| CoreError::Storage(e.to_string()))?;
        }
        Ok(MediaRef {
            url: format!("media/{name}"),
            mime: mime.to_string(),
        })
    }

    pub(super) fn fork(&self, of: &RemoteRef) -> Result<LocalId> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        // --- own posts --- your own pin forks as the studio does: its kind
        // and text, `forked_from` naming your origin.
        let (text, kind) = {
            let st = self.lock();
            match Self::own_pin(&st, &of.origin, &of.id, of.version) {
                Some((pin, kind)) => (pin.content_md, kind),
                None => st
                    .rd
                    .pins
                    .values()
                    .find(|p| p.origin == of.origin && p.id == of.id && p.version == of.version)
                    .map(|p| (p.content_md.clone(), Kind::Thread))
                    .ok_or(CoreError::Rejected {
                        status: 404,
                        message: "not pinned".into(),
                        details: vec![],
                    })?,
            }
        };
        let id = self.create_draft(kind, &text)?;
        if let Some(it) = self.lock().items.iter_mut().find(|i| i.local_id == id) {
            it.forked_from = Some(of.clone());
        }
        Ok(id)
    }

    pub(super) fn set_responses(&self, id: &LocalId, mode: ResponsesMode) -> Result<bool> {
        let mut st = self.lock();
        let default = st.rd.settings.show_responses_default.unwrap_or(false);
        let it = st
            .items
            .iter_mut()
            .find(|i| &i.local_id == id)
            .ok_or(CoreError::NotFound)?;
        it.responses_mode = Some(mode);
        it.show_responses = shows_responses(mode, default);
        Ok(it.show_responses)
    }

    pub(super) fn set_highlight(&self, id: &LocalId, mode: HighlightMode) -> Result<bool> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let mut st = self.lock();
        let default = st.rd.settings.highlight_generated_default.unwrap_or(false);
        let it = st
            .items
            .iter_mut()
            .find(|i| &i.local_id == id)
            .ok_or(CoreError::NotFound)?;
        it.highlight_mode = Some(mode);
        it.highlight = shows_responses(mode, default);
        Ok(it.highlight)
    }

    pub(super) fn picker_typing(&self) -> PickerTyping {
        self.lock().rd.settings.picker_typing.unwrap_or_default()
    }

    pub(super) fn sync_now(&self) -> Result<()> {
        self.remote_guard()
    }

    pub(super) fn create_stub(&self, of: &RemoteRef, content_md: &str) -> Result<LocalId> {
        let id = self.create_draft(Kind::Thread, content_md)?;
        if let Some(it) = self.lock().items.iter_mut().find(|i| i.local_id == id) {
            it.stub_of = Some(of.clone());
        }
        Ok(id)
    }

    /// --- writing additions --- Clear Reply: as the studio's PATCH does it,
    /// a working-copy change (a published post has unpublished changes).
    pub(super) fn clear_stub(&self, id: &LocalId) -> Result<()> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let mut st = self.lock();
        let it = st
            .items
            .iter_mut()
            .find(|i| &i.local_id == id)
            .ok_or(CoreError::NotFound)?;
        it.stub_of = None;
        if it.version > 0 {
            it.dirty = true;
        }
        Ok(())
    }

    // --- conflicts --- (issue #52)
    pub(super) fn conflict_texts(&self, id: &LocalId) -> Option<(String, String)> {
        let st = self.lock();
        let it = st.items.iter().find(|i| &i.local_id == id && i.conflict)?;
        Some((
            it.content_md.clone(),
            st.theirs.get(id).cloned().unwrap_or_default(),
        ))
    }
}
