//! Blyg profiles (`profile_seed`).

use super::*;

impl FakeBackend {
    // --- profiles ---
    pub(super) fn profile(&self, url: &str, refresh: bool) -> Result<Profile> {
        let key = blyg_core::profile::clean_url(url).unwrap_or_else(|| url.to_string());
        // Bind first: a guard in an `if let`/`match` scrutinee would be held
        // across `finish_profile`, which locks again.
        let cached = self.lock().profiles.get(&key).cloned();
        if !refresh && let Some(p) = cached {
            return Ok(self.finish_profile(p));
        }
        simulate_latency(self.timing.network);
        if let Err(e) = self.remote_guard() {
            let cached = self.lock().profiles.get(&key).cloned();
            return match cached {
                Some(mut p) => {
                    p.stale = true;
                    Ok(self.finish_profile(p))
                }
                None => Err(e),
            };
        }
        let (settings, subs) = {
            let st = self.lock();
            (st.rd.settings.clone(), st.rd.subs.clone())
        };
        let mut p = profile_seed::profile_for(&key, ORIGIN, &settings, &subs)?;
        p.fetched_at = Utc::now().timestamp_millis();
        {
            let mut st = self.lock();
            st.profile_fetches.push(key.clone());
            st.profiles.insert(key, p.clone());
            st.profiles.insert(p.origin.clone(), p.clone());
        }
        Ok(self.finish_profile(p))
    }

    pub(super) fn cached_profile(&self, url: &str) -> Option<Profile> {
        let key = blyg_core::profile::clean_url(url)?;
        let p = self.lock().profiles.get(&key).cloned()?;
        Some(self.finish_profile(p))
    }

    pub(super) fn cached_profiles(&self) -> Vec<Profile> {
        let mut out: Vec<Profile> = Vec::new();
        for p in self.lock().profiles.values() {
            if !out.iter().any(|o| o.origin == p.origin) {
                out.push(p.clone());
            }
        }
        out
    }
}
