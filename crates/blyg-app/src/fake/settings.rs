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
        st.rd.settings = settings.clone();
        // Items without a choice of their own follow the new default.
        let default = settings.show_responses_default.unwrap_or(false);
        let highlight = settings.highlight_generated_default.unwrap_or(false);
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
}
