//! Studio 0.69: the Agentic feed, the dictionary, Catch up's summary.

use super::*;

impl FakeBackend {
    // --- studio 0.69 ---
    pub(super) fn agentic_feeds(&self) -> Result<Option<Vec<blyg_core::agentic::Feed>>> {
        self.remote_guard()?;
        let title = self.lock().access_ai.ai.agentic_title.clone();
        Ok(Some(vec![blyg_core::agentic::Feed {
            id: blyg_core::agentic::DEFAULT_FEED.into(),
            title: blyg_core::agentic::title_or_default(title.as_deref().unwrap_or_default()),
            revision: 7,
            updated_at: Some("2026-11-21T07:30:00Z".into()),
        }]))
    }

    pub(super) fn agentic_edition(
        &self,
        feed: &str,
    ) -> Result<Option<blyg_core::agentic::Edition>> {
        self.remote_guard()?;
        if feed != blyg_core::agentic::DEFAULT_FEED || self.lock().no_edition {
            return Ok(None);
        }
        let title = self.lock().access_ai.ai.agentic_title.clone();
        let title = blyg_core::agentic::title_or_default(title.as_deref().unwrap_or_default());
        let rows = self.reading();
        Ok(Some(self.lock().agentic.edition(&rows, &title)))
    }

    // --- agentic writer ---
    pub(super) fn agentic_writable(&self) -> Result<bool> {
        self.remote_guard()?;
        Ok(self.lock().agentic.writable)
    }

    pub(super) fn put_agentic_edition(
        &self,
        feed: &str,
        expected_revision: u64,
        edition: &blyg_core::agentic_write::EditionInput,
    ) -> Result<blyg_core::agentic_write::Put> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        if feed != blyg_core::agentic::DEFAULT_FEED {
            return Ok(blyg_core::agentic_write::Put::NotOffered);
        }
        let title = self.lock().access_ai.ai.agentic_title.clone();
        let title = blyg_core::agentic::title_or_default(title.as_deref().unwrap_or_default());
        let rows = self.reading();
        Ok(self
            .lock()
            .agentic
            .put(&rows, &title, expected_revision, edition))
    }

    /// --- agentic driver --- "Regenerate now": the digest writes only
    /// while it's the driver (else 409, as the studio answers).
    pub(super) fn regenerate_agentic(&self, feed: &str) -> Result<blyg_core::agentic::Regenerate> {
        use blyg_core::agentic::{DEFAULT_FEED, Driver, Regenerate};
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        if feed != DEFAULT_FEED || self.lock().access_ai.ai.agentic_driver != Some(Driver::Resident)
        {
            return Ok(Regenerate::NotResident);
        }
        let title = self.lock().access_ai.ai.agentic_title.clone();
        let title = blyg_core::agentic::title_or_default(title.as_deref().unwrap_or_default());
        let rows = self.reading();
        let mut st = self.lock();
        st.agentic.regenerations += 1;
        st.agentic.written = None;
        st.agentic.cleared = false;
        Ok(Regenerate::Written(Box::new(
            st.agentic.edition(&rows, &title),
        )))
    }

    pub(super) fn dictionary(&self) -> Result<Option<blyg_core::dictionary::Dictionary>> {
        self.remote_guard()?;
        Ok(Some(self.lock().dictionary.clone()))
    }

    pub(super) fn edit_dictionary(
        &self,
        edit: &blyg_core::dictionary::Edit,
    ) -> Result<blyg_core::dictionary::Dictionary> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        // The blyg's own rules: it refuses a word that breaks them.
        if let Some(p) = blyg_core::dictionary::word_problem(&edit.word()) {
            return Err(CoreError::Other(format!("“{}” {p}", edit.word())));
        }
        let mut st = self.lock();
        let d = &mut st.dictionary;
        if !d.writable {
            // A read-only sign-in: nothing sent.
            return Ok(d.clone());
        }
        let mine = blyg_core::dictionary::apply(d.owner_words(), edit);
        d.sources
            .retain(|s| s.source != blyg_core::dictionary::OWNER);
        d.sources.insert(
            0,
            blyg_core::dictionary::Source {
                source: blyg_core::dictionary::OWNER.into(),
                words: mine,
            },
        );
        d.revision += 1;
        Ok(d.clone())
    }

    pub(super) fn dictionary_taught(&self) -> Result<Vec<String>> {
        Ok(self.lock().dictionary_taught.clone())
    }

    pub(super) fn dictionary_teach(&self, word: &str, taught: bool) -> Result<()> {
        let mut st = self.lock();
        st.dictionary_taught.retain(|w| w != word);
        if taught {
            st.dictionary_taught.push(word.to_string());
        }
        Ok(())
    }

    pub(super) fn summarize_catch_up(
        &self,
        _entry: &blyg_core::shelf::Entry,
    ) -> Result<Option<blyg_core::helpers::CatchUpSummary>> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        Ok(Some(studio069_seed::catch_up_summary()))
    }
}
