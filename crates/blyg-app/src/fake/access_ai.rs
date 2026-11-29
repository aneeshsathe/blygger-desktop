//! Client access and the blyg's AI (`access_ai_seed`).

use super::*;

impl FakeBackend {
    // --- access-ai --- as a browser sign-in: client access needs the
    // studio password once (any but "wrong").
    pub(super) fn access_gate(&self) -> blyg_core::access_ai::AccessGate {
        if self.lock().access_ai.session {
            blyg_core::access_ai::AccessGate::Ready
        } else {
            blyg_core::access_ai::AccessGate::NeedsPassword
        }
    }

    pub(super) fn access_sign_in(&self, password: &str) -> Result<()> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        if password.is_empty() || password == "wrong" {
            return Err(CoreError::Unauthorized);
        }
        self.lock().access_ai.session = true;
        Ok(())
    }

    pub(super) fn own_client_id(&self) -> Option<String> {
        Some(access_ai_seed::OWN_CLIENT.to_string())
    }

    pub(super) fn authorizations(&self) -> Result<Vec<blyg_core::access_ai::Authorization>> {
        self.remote_guard()?;
        let st = self.lock();
        if !st.access_ai.session {
            return Err(CoreError::Unauthorized);
        }
        Ok(st.access_ai.authorizations.clone())
    }

    pub(super) fn create_authorization(
        &self,
        new: &blyg_core::access_ai::NewAuthorization,
    ) -> Result<blyg_core::access_ai::NewToken> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let mut st = self.lock();
        if !st.access_ai.session {
            return Err(CoreError::Unauthorized);
        }
        let name = new.name.trim();
        if name.is_empty() || name.chars().count() > 100 || new.scope.is_empty() {
            return Err(CoreError::Rejected {
                status: 400,
                message: "a name (1–100 characters) and at least one permission".into(),
                details: vec![],
            });
        }
        st.access_ai.seq += 1;
        let n = st.access_ai.seq;
        let now = Utc::now().timestamp();
        let a = blyg_core::access_ai::Authorization {
            id: format!("gr-new-{n}"),
            client_id: format!("cl-new-{n}"),
            name: name.to_string(),
            manual: true,
            resource: match new.resource {
                blyg_core::access_ai::TokenResource::Api => format!("{ORIGIN}/api"),
                blyg_core::access_ai::TokenResource::Mcp => format!("{ORIGIN}/mcp"),
            },
            scope: new.scope.clone(),
            created_at: now,
            expires_at: Some(now + 30 * 86_400),
        };
        st.access_ai.authorizations.push(a.clone());
        Ok(blyg_core::access_ai::NewToken {
            authorization: a,
            access_token: format!("fake-token-{n}-0123456789abcdef"),
            expires_in: 30 * 86_400,
        })
    }

    pub(super) fn revoke_authorization(&self, id: &str) -> Result<()> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let mut st = self.lock();
        if !st.access_ai.session {
            return Err(CoreError::Unauthorized);
        }
        st.access_ai.authorizations.retain(|a| a.id != id);
        Ok(())
    }

    pub(super) fn revoke_all_authorizations(&self) -> Result<()> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let mut st = self.lock();
        if !st.access_ai.session {
            return Err(CoreError::Unauthorized);
        }
        st.access_ai.authorizations.clear();
        Ok(())
    }

    pub(super) fn ai_models(&self) -> Result<blyg_core::access_ai::AiModels> {
        self.remote_guard()?;
        Ok(self.lock().access_ai.models.clone())
    }

    pub(super) fn server_ai_settings(&self) -> Result<blyg_core::access_ai::ServerAiSettings> {
        self.remote_guard()?;
        Ok(self.lock().access_ai.ai.clone())
    }

    pub(super) fn save_server_ai_settings(
        &self,
        s: &blyg_core::access_ai::ServerAiSettings,
    ) -> Result<()> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let mut st = self.lock();
        let ai = &mut st.access_ai.ai;
        // Only the keys sent change, as a PATCH.
        for f in blyg_core::access_ai::AiFunction::ALL {
            if let Some(v) = s.model(f) {
                *ai.model_mut(f) = Some(v.trim().to_string());
            }
        }
        let keep = |to: &mut Option<String>, from: &Option<String>| {
            if let Some(v) = from {
                *to = Some(v.trim().to_string());
            }
        };
        keep(&mut ai.style_prompt, &s.style_prompt);
        keep(&mut ai.feed_prompt, &s.feed_prompt);
        // --- studio 0.69 ---
        keep(&mut ai.agentic_title, &s.agentic_title);
        keep(&mut ai.bg_instruction, &s.bg_instruction);
        if s.bg_model_imported.is_some() {
            ai.bg_model_imported = s.bg_model_imported;
        }
        if s.bg_flag_disagreement.is_some() {
            ai.bg_flag_disagreement = s.bg_flag_disagreement;
        }
        if s.auto_change_notes.is_some() {
            ai.auto_change_notes = s.auto_change_notes;
        }
        if s.change_category_in_note.is_some() {
            ai.change_category_in_note = s.change_category_in_note;
        }
        Ok(())
    }

    pub(super) fn draft_note(&self, id: &LocalId) -> Result<blyg_core::access_ai::DraftedNote> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let st = self.lock();
        let model = st.access_ai.ai.model_changelog.clone().unwrap_or_default();
        if model.is_empty() {
            return Err(CoreError::Rejected {
                status: 409,
                message: "no change-notes model is set: choose one in Blyg › AI on Your Blyg"
                    .into(),
                details: vec![],
            });
        }
        let item = st
            .items
            .iter()
            .find(|i| &i.local_id == id)
            .ok_or(CoreError::NotFound)?;
        if item.version == 0 {
            return Err(CoreError::Rejected {
                status: 409,
                message: "a first version has no previous version to describe".into(),
                details: vec![],
            });
        }
        Ok(blyg_core::access_ai::DraftedNote {
            note: "Tightened the opening and added a closing example.".into(),
            model,
        })
    }

    pub(super) fn classify_change(
        &self,
        id: &LocalId,
    ) -> Result<blyg_core::access_ai::ChangeClass> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let st = self.lock();
        let model = st.access_ai.ai.model_classify.clone().unwrap_or_default();
        if model.is_empty() {
            return Err(CoreError::Rejected {
                status: 409,
                message: "the change classifier is off: choose a decision model in Settings → AI"
                    .into(),
                details: vec![],
            });
        }
        let item = st
            .items
            .iter()
            .find(|i| &i.local_id == id)
            .ok_or(CoreError::NotFound)?;
        if item.version == 0 {
            return Err(CoreError::Rejected {
                status: 409,
                message: "a first version has no previous version to compare".into(),
                details: vec![],
            });
        }
        Ok(blyg_core::access_ai::ChangeClass {
            category: Some(blyg_core::access_ai::ChangeCategory::Minor),
            probability: Some(0.82),
            model: Some(model),
            reason: None,
        })
    }

    pub(super) fn publish_with(
        &self,
        id: &LocalId,
        note: Option<&str>,
        extras: &blyg_core::access_ai::PublishExtras,
    ) -> Result<PublishOutcome> {
        let tangled = match extras.tangle {
            true => tangle_seed::tangle(self, id)?, // --- tangle ---
            false => None,
        };
        // --- private items --- the blyg decides as the studio does: the
        // author's choice when they made one in this action, else
        // `defaultVisibility`, and only for an item that was never public.
        let version = self.item(id).map(|i| i.version).unwrap_or(0);
        let chosen = extras.visibility.unwrap_or_else(|| self.default_visibility());
        if version == 0 && chosen.is_private() {
            let out = self.publish_privately(id, note)?;
            self.lock().access_ai.last_extras = Some(*extras);
            return Ok(out);
        }
        if version > 0 && extras.visibility.is_some_and(|v| v.is_private()) {
            return Err(CoreError::CannotMakePrivate);
        }
        let mut out = self.publish(id, note)?;
        self.lock().access_ai.last_extras = Some(*extras);
        if let Some((text, parts)) = tangled {
            out.rewritten = Some(text);
            out.parts = parts;
        }
        Ok(out)
    }
}
