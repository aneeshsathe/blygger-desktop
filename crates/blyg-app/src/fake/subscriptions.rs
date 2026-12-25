//! Subscriptions: preview, follow, rename, check, pause.

use super::*;

impl FakeBackend {
    /// Subscriptions are in memory: nothing to read again.
    pub(super) fn refresh_subscriptions(&self) -> Result<()> {
        Ok(())
    }

    pub(super) fn subscriptions(&self) -> Vec<Subscription> {
        let mut v = self.lock().rd.subs.clone();
        v.push(Subscription {
            id: SAMPLE_SUB.into(),
            kind: SubscriptionKind::Blyg,
            origin: SAMPLE_ORIGIN.into(),
            feed_url: format!("{SAMPLE_ORIGIN}items.json"),
            title: "Shoreline Notes".into(),
            status: "active".into(),
            in_blogroll: false,
            title_follows_source: true,
            poll: Default::default(),
        });
        contacts_seed::poll(&mut v); // --- contacts ---
        v
    }

    pub(super) fn preview_subscription(&self, url: &str) -> Result<SubscribePreview> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let p = fake_preview(url)?;
        // --- trash --- The same blyg under another address (studio 0.78):
        // `<name>.workers.example.com` beside a followed `<name>.…` blyg is
        // refused, naming the subscription, in the studio's words.
        if let Some(twin) = same_blyg(url, &self.lock().rd.subs) {
            return Err(CoreError::Rejected {
                status: 409,
                message: format!(
                    "already subscribed: this is the same blyg as {} ({}): its items have the same ids",
                    twin.title, twin.origin
                ),
                details: vec![],
            });
        }
        Ok(p)
    }

    pub(super) fn subscribe(&self, url: &str, title: Option<&str>) -> Result<Subscription> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let p = fake_preview(url)?;
        let sub = {
            let mut st = self.lock();
            // One subscription per source, as the studio refuses a second.
            let feed = p.feed_url.clone().unwrap_or_else(|| url.to_string());
            // A feed under a blyg's origin resolves to that blyg.
            let origin = p.origin.clone().unwrap_or_default();
            if let Some(s) = st.rd.subs.iter().find(|s| {
                s.feed_url == feed || (s.kind == SubscriptionKind::Blyg && s.origin == origin)
            }) {
                return Err(CoreError::Rejected {
                    status: 409,
                    message: format!("already subscribed to {}", s.title),
                    details: vec![],
                });
            }
            // --- trash --- Subscribing again to a source in the trash
            // restores it, under its own id, rows and marks and all.
            if let Some((sub, rows)) = st.trash.take_source(&feed, &origin) {
                st.rd.subs.push(sub.clone());
                st.rd.reading.extend(rows);
                drop(st);
                self.reading_changed();
                return Ok(sub);
            }
            st.next_id += 1;
            let sub = Subscription {
                id: format!("sub-{}", st.next_id).into(),
                kind: p.kind,
                origin: p.origin.clone().unwrap_or_else(|| url.to_string()),
                feed_url: p.feed_url.clone().unwrap_or_else(|| url.to_string()),
                title: title
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .unwrap_or(&p.title)
                    .to_string(),
                status: "active".into(),
                in_blogroll: false,
                title_follows_source: true,
                poll: Default::default(),
            };
            st.rd.subs.push(sub.clone());
            sub
        };
        self.reading_changed();
        Ok(sub)
    }

    // --- subscription names & checks --- (studio 0.30)
    pub(super) fn rename_subscription(&self, sub_id: &SubId, title: Option<&str>) -> Result<()> {
        self.remote_guard()?;
        {
            let mut st = self.lock();
            let s = st
                .rd
                .subs
                .iter_mut()
                .find(|s| s.id == *sub_id)
                .ok_or(CoreError::NotFound)?;
            match title.map(str::trim) {
                Some("") => {
                    return Err(CoreError::Rejected {
                        status: 400,
                        message: "a name can't be empty".into(),
                        details: vec![],
                    });
                }
                Some(t) => {
                    s.title = t.to_string();
                    s.title_follows_source = false;
                }
                None => {
                    // The source's own name: its host, here.
                    s.title = crate::app::reading::vm::host(&s.origin);
                    s.title_follows_source = true;
                }
            }
        }
        self.reading_changed();
        Ok(())
    }

    pub(super) fn poll_subscriptions(&self) -> Result<u32> {
        self.remote_guard()?;
        let st = self.lock();
        Ok(st.rd.subs.iter().filter(|s| s.status != "paused").count() as u32 + 1)
    }

    /// A blyg's resync says every post of it changed; a feed is polled
    /// with the rest (no count), as the live backend does.
    pub(super) fn check_subscription(&self, sub_id: &SubId) -> Result<Option<u32>> {
        self.remote_guard()?;
        let st = self.lock();
        let feed = st
            .rd
            .subs
            .iter()
            .any(|s| s.id == *sub_id && s.kind == SubscriptionKind::Rss);
        Ok((!feed).then(|| {
            st.rd
                .reading
                .iter()
                .filter(|r| r.subscription_id == *sub_id)
                .count() as u32
        }))
    }

    pub(super) fn unsubscribe(&self, sub_id: &SubId) -> Result<()> {
        self.remote_guard()?;
        {
            let mut st = self.lock();
            let sub = st.rd.subs.iter().find(|s| s.id == *sub_id).cloned();
            st.rd.subs.retain(|s| s.id != *sub_id);
            let (rows, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut st.rd.reading)
                .into_iter()
                .partition(|r| r.subscription_id == *sub_id);
            st.rd.reading = kept;
            // --- trash --- To the trash for 30 days, rows and marks with it.
            if let Some(sub) = sub.filter(|_| st.trash.offered()) {
                st.trash.put(sub, rows);
            }
        }
        self.reading_changed();
        Ok(())
    }

    pub(super) fn set_subscription(
        &self,
        sub_id: &SubId,
        in_blogroll: Option<bool>,
        title: Option<&str>,
    ) -> Result<()> {
        self.remote_guard()?;
        {
            let mut st = self.lock();
            let s = st
                .rd
                .subs
                .iter_mut()
                .find(|s| s.id == *sub_id)
                .ok_or(CoreError::NotFound)?;
            if let Some(b) = in_blogroll {
                s.in_blogroll = b;
            }
            if let Some(t) = title {
                s.title = t.to_string();
            }
        }
        self.reading_changed();
        Ok(())
    }

    pub(super) fn pause_subscription(&self, sub_id: &SubId, paused: bool) -> Result<()> {
        self.remote_guard()?;
        {
            let mut st = self.lock();
            let s = st
                .rd
                .subs
                .iter_mut()
                .find(|s| s.id == *sub_id)
                .ok_or(CoreError::NotFound)?;
            s.status = if paused { "paused" } else { "active" }.into();
        }
        self.reading_changed();
        Ok(())
    }
}

/// The followed blyg that `url` is another address of: a
/// `<name>.workers.example.com` host beside a blyg whose host starts
/// `<name>.` (a `workers.dev` host beside its custom domain).
fn same_blyg<'a>(url: &str, subs: &'a [Subscription]) -> Option<&'a Subscription> {
    let host = url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()?;
    let name = host.strip_suffix(".workers.example.com")?;
    subs.iter().find(|s| {
        s.kind == SubscriptionKind::Blyg
            && crate::app::reading::vm::host(&s.origin).split('.').next() == Some(name)
            && !crate::app::reading::vm::host(&s.origin).ends_with(".workers.example.com")
    })
}

/// What a pasted URL resolves to: an `example.` address ending in `.xml`
/// (or mentioning rss) → a feed, any other `example.` address → a blyg,
/// anything else → nothing found.
fn fake_preview(url: &str) -> Result<SubscribePreview> {
    let u = url.trim();
    if !u.contains("example.") {
        return Err(CoreError::Rejected {
            status: 422,
            message: "no blyg or feed found at that address".into(),
            details: vec![],
        });
    }
    let host = u
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or(u)
        .to_string();
    let origin = format!("https://{host}/");
    if u.ends_with(".xml") || u.contains("rss") {
        return Ok(SubscribePreview {
            kind: SubscriptionKind::Rss,
            title: format!("{host} (feed)"),
            origin: Some(origin),
            feed_url: Some(u.to_string()),
            site_mismatch: None,
        });
    }
    let mut title = host.split('.').next().unwrap_or(&host).to_string();
    if let Some(f) = title.get_mut(0..1) {
        f.make_ascii_uppercase();
    }
    Ok(SubscribePreview {
        kind: SubscriptionKind::Blyg,
        title,
        feed_url: Some(format!("{origin}feed.json")),
        origin: Some(origin),
        site_mismatch: Some(false),
    })
}
