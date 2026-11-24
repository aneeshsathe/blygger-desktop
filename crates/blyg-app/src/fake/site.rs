//! The public site's settings and the studio's updates.

use super::*;

impl FakeBackend {
    // --- site --- the "server" checks what Studio checks, and refuses as it
    // does (400 with its words).
    pub(super) fn site_config(&self) -> Result<blyg_core::site::SiteConfig> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(self.lock().site.clone())
    }

    pub(super) fn save_site_config(
        &self,
        base: &blyg_core::site::SiteConfig,
        next: &blyg_core::site::SiteConfig,
    ) -> Result<blyg_core::site::SiteConfig> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let refuse = |message: String| CoreError::Rejected {
            status: 400,
            message,
            details: vec![],
        };
        if let Some(e) = next.error() {
            return Err(refuse(e));
        }
        let mut st = self.lock();
        if let Some(fp) = next.front_page.as_deref().filter(|f| !f.is_empty()) {
            let ok = st.items.iter().any(|i| {
                i.kind == Kind::Thread
                    && i.status == Status::Public
                    && i.server_id.as_ref().is_some_and(|s| s.0 == fp)
            });
            if !ok {
                return Err(refuse("frontPage must be a published thread".to_string()));
            }
        }
        if let Some(on) = &next.extensions
            && let Some(bad) = on.iter().find(|n| {
                !st.site
                    .server_extensions
                    .iter()
                    .any(|e| &e.name == *n && e.compiled)
            })
        {
            return Err(refuse(format!(
                "extension not compiled into this build: {bad}"
            )));
        }
        let patch = next.patch(base);
        let mut stored = serde_json::to_value(&st.site).unwrap_or_default();
        if let Some(o) = stored.as_object_mut() {
            o.extend(patch);
        }
        let mut saved: blyg_core::site::SiteConfig =
            serde_json::from_value(stored).map_err(|e| CoreError::Other(e.to_string()))?;
        saved.feed_orders = st.site.feed_orders.clone();
        saved.server_extensions = st.site.server_extensions.clone();
        let on = saved.extensions.clone().unwrap_or_default();
        for e in &mut saved.server_extensions {
            e.enabled = on.contains(&e.name);
        }
        saved.update = if saved.update_check == Some(false) {
            None
        } else {
            fake_studio_update()
        };
        st.site = saved.clone();
        Ok(saved)
    }

    pub(super) fn studio_update(&self) -> Option<blyg_core::site::StudioUpdate> {
        self.lock().site.update.clone()
    }

    pub(super) fn refresh_studio_update(
        &self,
        _: bool,
    ) -> Result<Option<blyg_core::site::StudioUpdate>> {
        Ok(self.lock().site.update.clone())
    }
}
