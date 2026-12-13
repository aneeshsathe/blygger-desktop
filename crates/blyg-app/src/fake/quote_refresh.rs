//! --- quote refresh --- The fake's answers for studio 0.79's quote
//! refresh, editorial queue, "in response to" and the TK records' gate
//! (`quote_refresh_seed`).

use blyg_core::editorial::{ActionResult, EditorialAction, EditorialEntry};
use blyg_core::in_response_to::{Held, InResponseTo, OWN_SUB, describe, quotes_target, target};
use blyg_core::quote_refresh::{QuoteRefreshSettings, RefreshRun, RunScope};

use super::*;

impl FakeBackend {
    pub(super) fn quote_refresh_served(&self) -> bool {
        self.lock().quote_refresh.served
    }

    pub(super) fn quote_refresh_runnable(&self) -> bool {
        self.lock().quote_refresh.served
    }

    pub(super) fn refresh_runs(&self) -> Result<Option<Vec<RefreshRun>>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let st = self.lock();
        Ok(st
            .quote_refresh
            .served
            .then(|| st.quote_refresh.runs.clone()))
    }

    pub(super) fn run_quote_refresh(&self, scope: &RunScope) -> Result<RefreshRun> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        if !self.quote_refresh_served() {
            return Err(blyg_core::CoreError::Other(
                blyg_core::api::quote_refresh_api::NOT_SERVED.into(),
            ));
        }
        let (run, sink) = {
            let mut st = self.lock();
            let run = quote_refresh_seed::run_now(&mut st, scope)?;
            (run, st.sink.clone())
        };
        if run.threads > 0 {
            Self::emit(&sink, CoreEvent::ItemsChanged);
        }
        Ok(run)
    }

    pub(super) fn quote_refresh_settings(&self) -> Result<Option<QuoteRefreshSettings>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let st = self.lock();
        Ok(st.quote_refresh.served.then_some(st.quote_refresh.settings))
    }

    /// A partial write: only the keys that are `Some` change.
    pub(super) fn save_quote_refresh_settings(
        &self,
        s: &QuoteRefreshSettings,
    ) -> Result<QuoteRefreshSettings> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let mut st = self.lock();
        let kept = &mut st.quote_refresh.settings;
        if let Some(v) = s.schedule {
            kept.schedule = Some(v);
        }
        if let Some(n) = s
            .limit
            .filter(|n| blyg_core::quote_refresh::LIMITS.contains(n))
        {
            kept.limit = Some(n);
        }
        Ok(*kept)
    }

    pub(super) fn editorial_served(&self) -> bool {
        self.lock().quote_refresh.editorial
    }

    pub(super) fn editorial_queue(&self) -> Result<Option<Vec<EditorialEntry>>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let st = self.lock();
        Ok(st
            .quote_refresh
            .editorial
            .then(|| quote_refresh_seed::queue(&st)))
    }

    pub(super) fn dismiss_editorial_entry(&self, id: &str) -> Result<()> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        quote_refresh_seed::dismiss(&mut self.lock(), id)
    }

    pub(super) fn editorial_action(
        &self,
        action: EditorialAction,
        threads: &[ServerId],
    ) -> Result<Vec<ActionResult>> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let (results, sink) = {
            let mut st = self.lock();
            let r = quote_refresh_seed::act(&mut st, action, threads)?;
            (r, st.sink.clone())
        };
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(results)
    }

    /// The core's own reading of a stub (`blyg_core::in_response_to`) over
    /// the sample's reading list and posts.
    pub(super) fn in_response_to(
        &self,
        sub_id: &SubId,
        remote_id: &RemoteId,
    ) -> Option<InResponseTo> {
        let mut st = self.lock();
        st.quote_refresh.irt_calls += 1;
        let reply = st
            .rd
            .reading
            .iter()
            .find(|r| &r.subscription_id == sub_id && &r.remote_id == remote_id)?;
        let mut answer = target(reply.stub_of.as_ref()?)?;
        answer.quoted = quotes_target(reply, answer.id.as_deref());
        let held = answer.id.as_deref().and_then(|id| {
            let origin = answer.origin.as_deref().map(|o| blyg_core::post_key(o, id));
            st.rd
                .reading
                .iter()
                .filter(|r| r.state == "current")
                .find(|r| origin.as_ref() == Some(&blyg_core::post_key(&r.origin, &r.remote_id)))
                .map(|r| Held {
                    sub: r.subscription_id.clone(),
                    kind: r.kind,
                    html: r.content_html.clone(),
                    md: r.content_md.clone(),
                })
                .or_else(|| {
                    st.items
                        .iter()
                        .filter(|i| i.status == Status::Public)
                        .find(|i| {
                            i.server_id
                                .as_ref()
                                .is_some_and(|s| s.0.eq_ignore_ascii_case(id))
                        })
                        .map(|i| Held {
                            sub: SubId::from(OWN_SUB),
                            kind: i.kind,
                            html: String::new(),
                            md: i.content_md.clone(),
                        })
                })
        });
        Some(describe(answer, held))
    }

    pub(super) fn tk_records_follow_content(&self) -> bool {
        self.lock().quote_refresh.tk_records_follow_content
    }
}

impl FakeBackend {
    /// --- in response to --- Scenes: a one-line reply from Rue to your
    /// fragment "On friction" (01J9M2A), quoting none of it, newest of all.
    pub fn add_unquoted_reply(&self) -> Option<RemoteId> {
        let target = self
            .item(&blyg_core::LocalId("01J9M2A".into()))?
            .server_id?;
        let sink = {
            let mut st = self.lock();
            let mut r = st
                .rd
                .reading
                .iter()
                .find(|r| r.remote_id == super::reading_seed::RUE_TRUST)?
                .clone();
            r.remote_id = RemoteId::from("01k2rue0rep1y0fr1ct10n00001");
            r.kind = Kind::Fragment;
            r.version = 1;
            r.read_version = None;
            r.content_md =
                "Yes, and the slow part is the point: it's where the noticing happens.".into();
            r.content_html = format!("<p>{}</p>", r.content_md);
            r.transclusions = Vec::new();
            let now = chrono::Utc::now().to_rfc3339();
            r.created = Some(now.clone());
            r.updated = Some(now.clone());
            r.observed_at = now;
            r.stub_of = Some(blyg_core::StubOf {
                origin: Some(super::ORIGIN.into()),
                id: Some(target.0),
                version: Some(1),
                url: None,
                cited: None,
            });
            let id = r.remote_id.clone();
            st.rd.reading.push(r);
            (st.sink.clone(), id)
        };
        Self::emit(&sink.0, CoreEvent::ReadingChanged);
        Some(sink.1)
    }
}

// --- quote refresh --- test hooks
#[cfg(test)]
impl FakeBackend {
    /// Tests: answer as a blyg that keeps TK records with their scopes
    /// (studio 0.79.1+), or by position (before 0.79).
    pub fn set_tk_records_follow_content(&self, on: bool) {
        self.lock().quote_refresh.tk_records_follow_content = on;
    }

    /// Tests: answer as a blyg that runs quote refresh (studio 0.79+), or
    /// one that doesn't.
    pub fn set_quote_refresh_served(&self, on: bool) {
        self.lock().quote_refresh.served = on;
    }

    /// Tests: list the editorial queue to this sign-in, or not.
    pub fn set_editorial_served(&self, on: bool) {
        self.lock().quote_refresh.editorial = on;
    }

    /// --- in response to --- How many times anything has asked this
    /// backend what a reply answers, counted where it is answered
    /// (skill `work-counting`).
    pub fn in_response_to_calls(&self) -> u64 {
        self.lock().quote_refresh.irt_calls
    }
}
