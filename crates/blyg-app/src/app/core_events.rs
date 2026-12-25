//! The main window's reaction to the core: the first pull after connecting,
//! the batch of core events the store raises, and a refused credential.

use super::*;
// --- precise changes --- the one place that decides what this event
// costs the Posts list (`app/posts_index.rs`).
use super::posts::posts_index::ListPath;

impl MainView {
    /// Pull everything once, showing "loading your posts…" until it's done;
    /// the list fills in from SQLite as the pull lands.
    pub(crate) fn initial_sync(
        &mut self,
        connected_to: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.loading = true;
        cx.notify();
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move {
            let r = backend.sync_now();
            (r, backend.items().len())
        });
        cx.spawn_in(window, async move |this, cx| {
            let (result, n) = task.await;
            let _ = this.update_in(cx, |v, window, cx| {
                v.loading = false;
                v.requery(window, cx);
                if crate::dev_flags::get().timing {
                    println!("initial-sync items={n} ok={}", result.is_ok());
                }
                // --- parity WP11 --- a synced blyg may be due its setup walk.
                let synced = result.is_ok() && !v.backend.server_outdated();
                match (result, connected_to) {
                    // Connected to a blyg below the studio floor: say that,
                    // not "connected" (the status bar keeps saying it).
                    (Ok(()) | Err(CoreError::ServerOutdated), _) if v.backend.server_outdated() => {
                        v.server_outdated(cx)
                    }
                    (Ok(()), Some(host)) => v.show_toast(
                        format!("Connected to {host}"),
                        Some(
                            crate::keymap::hint_owned(format!(
                                "{n} post{} loaded · the token is in your Keychain",
                                if n == 1 { "" } else { "s" }
                            ))
                            .into(),
                        ),
                        cx,
                    ),
                    (Ok(()), None) => {}
                    (Err(CoreError::Offline), _) => v.show_toast(
                        crate::keymap::hint("Offline: showing what's on this Mac"),
                        Some("Changes sync when the blyg is reachable".into()),
                        cx,
                    ),
                    // An ended browser sign-in: ask for a new one (the
                    // sheet says why) rather than retrying.
                    (Err(CoreError::Unauthorized), _) if !v.sheet.is_open() => {
                        v.signed_out(window, cx);
                    }
                    (Err(e), _) => {
                        v.show_toast(format!("Couldn't load from the blyg: {e}"), None, cx)
                    }
                }
                if synced {
                    v.offer_blyg_setup(window, cx); // --- parity WP11 ---
                }
            });
        })
        .detach();
    }

    /// A batch of queued core events (`coalesce_core_events`): one refresh
    /// for a burst of "something changed" events.
    pub(crate) fn on_core_events(
        &mut self,
        batch: Vec<CoreEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let batch = coalesce_core_events(batch);
        // ReadingChanged refreshes the reading rows itself: ItemsChanged in
        // the same batch needn't (both re-read the store as it is now).
        let reading_follows = batch.iter().any(|e| matches!(e, CoreEvent::ReadingChanged));
        for ev in batch {
            self.handle_core_event(ev, reading_follows, window, cx);
        }
    }

    pub(crate) fn on_core_event(
        &mut self,
        ev: CoreEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.handle_core_event(ev, false, window, cx);
    }

    fn handle_core_event(
        &mut self,
        ev: CoreEvent,
        reading_follows: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.note_sync_event(&ev, cx); // --- parity WP12 --- error log
        if ev.coarse().is_some() {
            self.lineage_strip.stale(); // --- lineage ---
            self.nearby_store_changed(&ev, cx); // --- nearby ---
            // --- own posts --- the ⌘Y history's cached post and responses.
            if !(reading_follows && matches!(ev, CoreEvent::ItemsChanged)) {
                self.refresh_own_post(cx);
            }
        }
        match ev {
            ev @ (CoreEvent::ItemsChanged | CoreEvent::ItemRows(_)) => {
                // --- follow-ups --- a queued promotion uploaded local images.
                if let Some(id) = self.current.as_ref().map(|c| c.local_id.clone()) {
                    self.scratch_sync_editor(&id, window, cx);
                }
                // --- own posts --- your published posts are reading rows too.
                if self.reading.view == reading::View::Reading && !reading_follows {
                    self.reading_changed(cx);
                }
                // --- precise changes --- one place decides: patch the
                // rows the event carries into the list, or read it again.
                match self.posts_for_core_event(&ev, window, cx) {
                    ListPath::Stepped => {}
                    ListPath::Repull => self.requery_later(window, cx),
                }
            }
            CoreEvent::SyncStatus(s) => {
                self.sync_changed(s, cx);
                cx.notify();
            }
            // --- blyg switcher --- a conflict queued by a blyg switched away
            // from just now names an item this blyg doesn't have.
            CoreEvent::Conflict { local_id, .. } if self.backend.item(&local_id).is_none() => {}
            CoreEvent::Conflict {
                local_id,
                mine,
                theirs,
            } => self.show_conflict_sheet(local_id, &mine, &theirs, window, cx),
            CoreEvent::ReadingChanged => {
                // Withdrawn posts are background: never unread (studio 0.49).
                self.unread = self.backend.unread_count();
                // --- reading & versions ---
                self.reading_changed(cx);
                cx.notify();
            }
            CoreEvent::ReadMarked(rows) => self.read_marked(&rows, reading_follows, cx),
            CoreEvent::Error(msg) => self.show_toast(msg, None, cx),
            CoreEvent::ServerOutdated => self.server_outdated(cx),
            CoreEvent::ServerNewer(contract) => self.server_newer(&contract, cx),
            CoreEvent::ProvenanceUnavailable => self.provenance_unavailable(cx),
            CoreEvent::PrivateItemsHidden => self.private_items_hidden(cx),
            // The "older than 0.40" sheet is gone: below the 0.47 floor the
            // outdated notice already says it all (`server_notice`).
            CoreEvent::ServerLimited => {}
            CoreEvent::SignedOut if !self.sheet.is_open() => self.signed_out(window, cx),
            CoreEvent::SignedOut => {}
        }
    }

    /// The blyg refused the stored credential (401): a revoked or expired
    /// token, an ended browser sign-in, or an owner token a blyg no longer
    /// takes. Sync has stopped (no retries) and changes wait in the outbox;
    /// ask for a new sign-in, browser first.
    fn signed_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_toast(
            "Your blyg signed Burrow out",
            Some(
                crate::keymap::hint("Sign in again to sync; your changes wait on this Mac").into(),
            ),
            cx,
        );
        self.open_connect(window, cx);
        if let Some(ConnectSheet { error, .. }) = self.sheet.get_mut()
            && error.is_none()
        {
            *error = Some(
                "Your blyg no longer accepts Burrow's saved sign-in. Sign in with the \
                 browser, or paste a new API token from Studio → Access, or use the \
                 Studio password. Changes made meanwhile are kept and sync after."
                    .into(),
            );
        }
    }
}

/// A burst of queued core events, as one batch to handle: the "something
/// changed" events (`ItemsChanged`, `ReadingChanged`) and the sync status
/// are kept once, at their last place, since their handlers only re-read
/// (or keep the latest); every other event is kept, in order.
pub(crate) fn coalesce_core_events(batch: Vec<CoreEvent>) -> Vec<CoreEvent> {
    fn idempotent(e: &CoreEvent) -> Option<u8> {
        match e {
            CoreEvent::ItemsChanged => Some(0),
            CoreEvent::ReadingChanged => Some(1),
            CoreEvent::SyncStatus(_) => Some(2),
            _ => None,
        }
    }
    let mut last = [None::<usize>; 3];
    for (i, e) in batch.iter().enumerate() {
        if let Some(k) = idempotent(e) {
            last[k as usize] = Some(i);
        }
    }
    batch
        .into_iter()
        .enumerate()
        .filter(|(i, e)| idempotent(e).is_none_or(|k| last[k as usize] == Some(*i)))
        .map(|(_, e)| e)
        .collect()
}

#[cfg(test)]
mod coalesce_tests {
    use super::{CoreEvent, coalesce_core_events};

    fn names(b: &[CoreEvent]) -> Vec<String> {
        b.iter()
            .map(|e| match e {
                CoreEvent::Error(m) => format!("Error({m})"),
                CoreEvent::SyncStatus(_) => "SyncStatus".into(),
                e => format!("{e:?}"),
            })
            .collect()
    }

    #[test]
    fn a_burst_of_reading_changed_is_one() {
        let out = coalesce_core_events(vec![CoreEvent::ReadingChanged; 50]);
        assert_eq!(names(&out), ["ReadingChanged"]);
    }

    #[test]
    fn events_with_data_keep_their_order() {
        let out = coalesce_core_events(vec![
            CoreEvent::ReadingChanged,
            CoreEvent::Error("a".into()),
            CoreEvent::ItemsChanged,
            CoreEvent::ReadingChanged,
            CoreEvent::Error("b".into()),
            CoreEvent::ItemsChanged,
        ]);
        assert_eq!(
            names(&out),
            ["Error(a)", "ReadingChanged", "Error(b)", "ItemsChanged"]
        );
    }
}
