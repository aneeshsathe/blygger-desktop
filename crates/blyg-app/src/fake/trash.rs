//! --- trash --- The unsubscribe trash (studio 0.78, `blyg_core::trash`),
//! in memory: an unsubscribed source waits here with its rows, read marks
//! and thumbs, until it's restored (or subscribed to again) or deleted now.

use blyg_core::trash::{Trash, TrashedSubscription};

use super::*;

/// One trashed subscription: the entry, the subscription as it was, and
/// its rows as they were.
pub(super) struct Trashed {
    entry: TrashedSubscription,
    sub: Subscription,
    rows: Vec<ReadingItem>,
}

/// The trash, newest first, and whether the sample blyg keeps one.
pub(super) struct Bin {
    entries: Vec<Trashed>,
    /// False: a studio before 0.78 (test hook `set_trash_offered`).
    offered: bool,
}

impl Default for Bin {
    fn default() -> Self {
        Bin {
            entries: Vec::new(),
            offered: true,
        }
    }
}

impl Bin {
    pub(super) fn offered(&self) -> bool {
        self.offered
    }

    /// Unsubscribed: `sub` and its rows wait here.
    pub(super) fn put(&mut self, sub: Subscription, rows: Vec<ReadingItem>) {
        let mut entry = TrashedSubscription::here(&sub, Utc::now().timestamp_millis());
        entry.kept.read_marks = rows.iter().filter(|r| r.read_version.is_some()).count() as u32;
        entry.kept.signals = rows.iter().filter(|r| r.thumb.is_some()).count() as u32;
        self.entries.retain(|t| t.entry.id != sub.id);
        self.entries.insert(0, Trashed { entry, sub, rows });
    }

    /// The trashed copy of the source at `feed` or `origin`, taken out.
    pub(super) fn take_source(
        &mut self,
        feed: &str,
        origin: &str,
    ) -> Option<(Subscription, Vec<ReadingItem>)> {
        let at = self.entries.iter().position(|t| {
            t.sub.feed_url == feed
                || (t.sub.kind == SubscriptionKind::Blyg && t.sub.origin == origin)
        })?;
        let t = self.entries.remove(at);
        Some((t.sub, t.rows))
    }

    fn take(&mut self, id: &SubId) -> Option<Trashed> {
        let at = self.entries.iter().position(|t| t.entry.id == *id)?;
        Some(self.entries.remove(at))
    }
}

impl FakeBackend {
    /// Test hook: a blyg before studio 0.78, which keeps no trash.
    #[cfg(test)]
    pub fn set_trash_offered(&self, on: bool) {
        self.lock().trash.offered = on;
        self.reading_changed();
    }

    /// Test hook: flag `sub_id` as studio 0.78's daily check does when two
    /// subscriptions are one blyg (`same-blyg`, with its words).
    #[cfg(test)]
    pub fn flag_same_blyg(&self, sub_id: &str, detail: &str) {
        if let Some(s) = self.lock().rd.subs.iter_mut().find(|s| s.id == sub_id) {
            s.poll.flags.push(blyg_core::SubscriptionFlag {
                kind: "same-blyg".into(),
                at: Utc::now().to_rfc3339(),
                detail: Some(detail.into()),
            });
        }
        self.reading_changed();
    }

    pub(super) fn subscription_trash(&self) -> Option<Trash> {
        let st = self.lock();
        st.trash.offered.then(|| Trash {
            entries: st.trash.entries.iter().map(|t| t.entry.clone()).collect(),
            writes: true,
        })
    }

    pub(super) fn restore_subscription(&self, sub_id: &SubId) -> Result<Subscription> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let sub = {
            let mut st = self.lock();
            let t = st.trash.take(sub_id).ok_or(CoreError::NotFound)?;
            st.rd.subs.push(t.sub.clone());
            st.rd.reading.extend(t.rows);
            t.sub
        };
        self.reading_changed();
        Ok(sub)
    }

    pub(super) fn purge_subscription(&self, sub_id: &SubId) -> Result<()> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        self.lock().trash.take(sub_id);
        self.reading_changed();
        Ok(())
    }
}
