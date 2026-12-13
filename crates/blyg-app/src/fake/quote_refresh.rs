//! --- quote refresh --- The fake's answers for studio 0.79's quote
//! refresh, editorial queue, "in response to" and the TK records' gate
//! (`quote_refresh_seed`).

use blyg_core::editorial::{ActionResult, EditorialAction, EditorialEntry};
use blyg_core::in_response_to::{Held, InResponseTo, OWN_SUB, describe, quotes_target, target};
use blyg_core::quote_refresh::{QuoteRefreshSettings, RefreshRun, RunScope};

use super::*;

impl FakeBackend {
    pub(super) fn quote_refresh_served(&self) -> bool {
        true
    }

    pub(super) fn quote_refresh_runnable(&self) -> bool {
        true
    }

    pub(super) fn refresh_runs(&self) -> Result<Option<Vec<RefreshRun>>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(Some(self.lock().quote_refresh.runs.clone()))
    }

    pub(super) fn run_quote_refresh(&self, scope: &RunScope) -> Result<RefreshRun> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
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
        Ok(Some(self.lock().quote_refresh.settings))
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
        true
    }

    pub(super) fn editorial_queue(&self) -> Result<Option<Vec<EditorialEntry>>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(Some(quote_refresh_seed::queue(&self.lock())))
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
        let st = self.lock();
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

// --- quote refresh --- test hooks
#[cfg(test)]
impl FakeBackend {
    /// Tests: answer as a blyg that keeps TK records with their scopes
    /// (studio 0.79.1+), or by position (before 0.79).
    pub fn set_tk_records_follow_content(&self, on: bool) {
        self.lock().quote_refresh.tk_records_follow_content = on;
    }
}
