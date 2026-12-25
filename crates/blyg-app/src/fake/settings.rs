//! The blyg's settings.

use super::*;

impl FakeBackend {
    pub(super) fn settings(&self) -> Result<Settings> {
        simulate_latency(self.timing.network);
        self.read_guard()?;
        Ok(self.lock().rd.settings.clone())
    }

    pub(super) fn save_settings(&self, settings: &Settings) -> Result<()> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let mut st = self.lock();
        // As the blyg's `PATCH`: the keys the write names, the rest kept.
        st.rd.settings.apply(settings);
        // Items without a choice of their own follow the new default.
        let default = st.rd.settings.show_responses_default.unwrap_or(false);
        let highlight = st.rd.settings.highlight_generated_default.unwrap_or(false);
        for it in &mut st.items {
            if let Some(m) = it.responses_mode {
                it.show_responses = shows_responses(m, default);
            }
            if let Some(m) = it.highlight_mode {
                it.highlight = shows_responses(m, highlight);
            }
        }
        Ok(())
    }

    /// Tests: the blyg's settings become `settings`, whole: a field left
    /// `None` is one this blyg doesn't report (a write can't say that).
    #[cfg(test)]
    pub(crate) fn replace_settings(&self, settings: Settings) {
        self.lock().rd.settings = settings;
    }
}
