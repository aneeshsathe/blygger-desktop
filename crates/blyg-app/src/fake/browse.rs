//! The private browsing log.

use super::*;

impl FakeBackend {
    // --- browse --- the log in memory; no link names a blyg item except a
    // `{origin}f/{id}/` or `t/{id}/` page of an origin this fake knows.
    pub(super) fn classify_links(
        &self,
        urls: &[String],
    ) -> Result<Vec<blyg_core::browse::LinkTarget>> {
        let st = self.lock();
        let known: Vec<String> = st.rd.subs.iter().map(|s| s.origin.clone()).collect();
        Ok(urls
            .iter()
            .map(|u| blyg_core::browse::LinkTarget {
                url: u.clone(),
                target: known.iter().find_map(|o| {
                    let rest = u.strip_prefix(o.as_str())?;
                    let rest = rest
                        .strip_prefix("f/")
                        .or_else(|| rest.strip_prefix("t/"))?;
                    let id = rest.trim_end_matches('/');
                    (!id.is_empty() && !id.contains('/')).then(|| blyg_core::browse::ItemRef {
                        origin: o.clone(),
                        id: id.to_string(),
                    })
                }),
            })
            .collect())
    }

    pub(super) fn log_browse(&self, step: &blyg_core::browse::NewBrowseStep) -> Result<i64> {
        let mut st = self.lock();
        let id = st.browse.len() as i64 + 1;
        st.browse.push(blyg_core::browse::BrowseStep {
            id,
            at: Utc::now().to_rfc3339(),
            trail: step.trail.clone(),
            parent_id: step.parent_id,
            origin: step.origin.clone(),
            remote_id: step.remote_id.clone(),
            version: step.version,
            via: step.via,
            title: step.title.clone(),
        });
        Ok(id)
    }

    pub(super) fn browse_history(
        &self,
        trail: Option<&str>,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<blyg_core::browse::BrowseStep>> {
        Ok(self
            .lock()
            .browse
            .iter()
            .rev()
            .filter(|s| trail.is_none_or(|t| s.trail == t))
            .skip(offset)
            .take(limit)
            .cloned()
            .collect())
    }

    pub(super) fn clear_browse(&self, trail: Option<&str>) -> Result<()> {
        self.lock()
            .browse
            .retain(|s| trail.is_some_and(|t| s.trail != t));
        Ok(())
    }
}
