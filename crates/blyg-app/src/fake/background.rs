//! The Background lens, worked out as the studio does (`background_seed`).

use super::*;

impl FakeBackend {
    // --- background --- every tombstone the sample blygs hold, signalled
    // or not, newest first (`reading()` keeps hiding the unsignalled ones).
    pub(super) fn background_reading(&self) -> Vec<ReadingItem> {
        let st = self.lock();
        if !st.read_ext {
            return Vec::new();
        }
        let mut v: Vec<ReadingItem> = st
            .rd
            .reading
            .iter()
            .filter(|r| r.state == "tombstone")
            .cloned()
            .collect();
        fake_hoppered(&st.rd.hopper_items, &mut v); // --- hoppers ---
        blyg_core::order::sort_reading(&mut v);
        v
    }

    // --- background --- the sample blyg's Background lens, worked out as
    // the studio does: withdrawn posts, then the blygs moved there, then the
    // owner's choices (local and instant; the fake has no minor changes).
    pub(super) fn background_served(&self) -> bool {
        self.lock().read_ext
    }

    pub(super) fn background_placing(&self) -> bool {
        self.background_served()
    }

    pub(super) fn background_set(&self) -> Option<blyg_core::background::BackgroundSet> {
        use blyg_core::background::{BackgroundSet, EntryBackground};
        if !self.background_served() {
            return None;
        }
        let mut rows = self.background_reading();
        rows.extend(self.reading());
        let (blygs, choices, own_withdrawn, rules) = {
            let st = self.lock();
            let own: Vec<blyg_core::background::Key> = st
                .items
                .iter()
                .filter(|i| i.status == Status::Withdrawn)
                .filter_map(|i| i.server_id.as_ref())
                .map(|s| {
                    (
                        SubId::from(blyg_core::OWN_SUBSCRIPTION),
                        RemoteId::from(&s.0),
                    )
                })
                .collect();
            (
                st.bg_blygs.clone(),
                st.bg_choices.clone(),
                own,
                st.bg_rules.clone(),
            )
        };
        let mut set = BackgroundSet::default();
        let mut seen = std::collections::HashSet::new();
        let withdrawn = rows
            .iter()
            .filter(|r| r.state == "tombstone")
            .map(|r| (r.subscription_id.clone(), r.remote_id.clone()))
            .chain(own_withdrawn);
        for key in withdrawn {
            if seen.insert(key.clone()) {
                set.entries.push((
                    key,
                    EntryBackground {
                        on: true,
                        reasons: vec!["withdrawn".into()],
                        ..Default::default()
                    },
                ));
            }
        }
        // Studio 0.64's rules: a burst's parts, wordless, maintenance.
        for (key, e) in background_seed::entries(&rules) {
            if seen.insert(key.clone()) {
                set.entries.push((key, e));
            }
        }
        for sub in &blygs {
            set.place_blyg(sub, true, &rows);
        }
        for (key, withdrawn, placement) in &choices {
            set.place(key, *withdrawn, *placement);
        }
        Some(set.indexed())
    }

    pub(super) fn set_reading_placement(
        &self,
        key: &blyg_core::background::Key,
        withdrawn: bool,
        placement: Option<blyg_core::background::Placement>,
    ) -> Result<()> {
        self.remote_guard()?;
        let mut st = self.lock();
        st.bg_choices.retain(|(k, _, _)| k != key);
        st.bg_choices.push((key.clone(), withdrawn, placement));
        Ok(())
    }

    pub(super) fn set_blyg_background(&self, sub: &SubId, on: bool) -> Result<()> {
        self.remote_guard()?;
        let mut st = self.lock();
        st.bg_blygs.retain(|s| s != sub);
        if on {
            st.bg_blygs.push(sub.clone());
        }
        Ok(())
    }

    pub(super) fn background_rules(
        &self,
    ) -> Result<Option<blyg_core::background::BackgroundRules>> {
        Ok(Some(blyg_core::background::BackgroundRules {
            rules: self.lock().bg_rules.clone(),
        }))
    }

    pub(super) fn save_background_rule(
        &self,
        rule: &str,
        on: bool,
    ) -> Result<blyg_core::background::BackgroundRules> {
        self.remote_guard()?;
        if let Some(r) = self.lock().bg_rules.iter_mut().find(|(r, _)| r == rule) {
            r.1 = on;
        }
        Ok(self.background_rules()?.unwrap_or_default())
    }
}
