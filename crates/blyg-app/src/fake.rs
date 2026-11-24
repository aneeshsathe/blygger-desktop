//! In-memory `Backend` seeded with the mock's six items, so the UI runs with no
//! server (`BLYGGER_FAKE=1`). Local calls are instant; remote calls sleep to
//! simulate latency. Saves run the real status cycle: `Saving` immediately,
//! then after an 800 ms debounce and a ~350 ms "network" hop, `Synced`.
//!
//! Test hooks (not on the trait): [`FakeBackend::set_offline`] and
//! [`FakeBackend::trigger_conflict`]. The app binds them to ⌃⌥⌘O / ⌃⌥⌘C in
//! fake mode.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use blyg_core::*;
use chrono::{Duration as ChronoDuration, Utc};

#[path = "fake_reading.rs"]
pub mod reading_seed;
// --- profiles ---
#[path = "fake_profiles.rs"]
pub mod profile_seed;
// --- access-ai ---
#[path = "fake_access_ai.rs"]
pub mod access_ai_seed;
// --- studio 0.69 --- the Agentic feed's edition, the dictionary, Catch up's summary
#[path = "fake_studio069.rs"]
pub mod studio069;
// --- studio 0.71 --- generate on the blyg, its checkpoint
#[path = "fake_studio071.rs"]
pub mod studio071;
// --- contacts ---
#[path = "fake_contacts.rs"]
pub mod contacts_seed;
// --- upkeep --- stale quotes, signals and activity log
#[path = "fake_upkeep.rs"]
pub mod upkeep_seed;
// --- discover --- the sample blygger.com directory
#[path = "fake_discover.rs"]
pub mod discover_seed;
// --- tangle --- `![[+ …]]` answered as studio 0.63 does
#[path = "fake_tangle.rs"]
pub mod tangle_seed;
// --- background --- (studio 0.64's rules and "+N parts")
#[path = "fake_background.rs"]
pub mod background_seed;
// --- maths ---
#[path = "fake_maths.rs"]
pub mod maths_seed;
// --- render --- studio 0.64.1 provenance, lazy quotes, comments
#[path = "fake_render.rs"]
pub mod render_seed;

type Sink = Arc<dyn Fn(CoreEvent) + Send + Sync>;

pub const ORIGIN: &str = "https://blyg.example.com";

// --- full editor: one imported post, so a thread can quote it ---
const SAMPLE_SUB: &str = "sub-shoreline";
const SAMPLE_ORIGIN: &str = "https://notes.example.org/";
/// A quotable blyg item id (26 chars of the blyg alphabet).
pub const SAMPLE_QUOTE_ID: &str = "01j9t4r7c8m2q5v6w3x8y9z0ab";

fn sample_reading() -> ReadingItem {
    let when = (Utc::now() - ChronoDuration::days(1)).to_rfc3339();
    ReadingItem {
        subscription_id: SAMPLE_SUB.into(),
        remote_id: SAMPLE_QUOTE_ID.into(),
        subscription_title: "Shoreline Notes".into(),
        origin: SAMPLE_ORIGIN.into(),
        kind: Kind::Fragment,
        state: "current".into(),
        version: 2,
        created: Some(when.clone()),
        updated: Some(when.clone()),
        observed_at: when,
        content_md: "A tide pool is a small ocean that forgets, twice a day, that it belongs to a larger one.".into(),
        content_html: "<p>A tide pool is a small ocean that forgets, twice a day, that it belongs to a larger one.</p>\n".into(),
        author: Some(Author {
            name: Some("Shoreline Notes".into()),
            extra: Default::default(),
            url: None,
        }),
        page: None,
        thumb: None,
        hoppers: vec![],
        pinned_version_retained: None,
        read_version: None,
        stub_of: None,
        forked_from: None,
        transclusions: vec![],
        lineage_known: false,
        source_url: None,
        generated: None,
        background: None,
    }
}

/// The tour's thread whose generated text echoed a quote its instruction
/// never asked for (decision #60): the publish sheet warns about it, and
/// the preview shows the quote publishing would make.
pub fn echoed_quote_sample() -> String {
    format!(
        "Rock pools at dusk\n\n\
         The light leaves the shelf before the water does.\n\n\
         [TK]a closing line about the tide coming back[=]The tide comes back for everything it lent.\n\n\
         ![[{SAMPLE_QUOTE_ID}]][/TK]\n"
    )
}

/// The full editor's sample thread (`BLYGGER_DEMO=studio`): a quote, a
/// generated TK span, a YouTube link and a quote that can't be resolved.
pub fn studio_sample() -> String {
    format!(
        "Notes from the tide pools\n\n\
         Low tide came at six, and the rock shelf opened like a *book*.\n\n\
         ![[{SAMPLE_QUOTE_ID}]]\n\n\
         [TK]one sentence on why the pools reset[=]Twice a day the sea refills every pool, so each low tide starts a fresh page.[/TK]\n\n\
         The best short film about it is still this one:\n\n\
         https://www.youtube.com/watch?v=Qa1b2C3d4E5\n\n\
         ![[0123456789abcdefghjkmnpqrs]]\n\n\
         More after the next [low tide](https://example.com/tides)."
    )
}

/// Block this (background) thread for `d`, standing in for a network or
/// disk round trip in fake mode and the fake AI providers. Fake code only;
/// tests wait with `crate::test_wait`.
pub(crate) fn simulate_latency(d: Duration) {
    #[expect(
        clippy::disallowed_methods,
        reason = "simulated latency is the fake backend's job"
    )]
    thread::sleep(d);
}

#[derive(Clone)]
pub struct Timing {
    pub debounce: Duration,
    pub network: Duration,
    pub publish: Duration,
    pub upload: Duration,
}

impl Timing {
    pub fn realistic() -> Self {
        Self {
            debounce: Duration::from_millis(800),
            network: Duration::from_millis(350),
            publish: Duration::from_millis(650),
            upload: Duration::from_millis(900),
        }
    }
    #[cfg(test)]
    pub fn instant() -> Self {
        Self {
            debounce: Duration::ZERO,
            network: Duration::ZERO,
            publish: Duration::ZERO,
            upload: Duration::ZERO,
        }
    }
}

/// --- reader order --- the sample blyg's `readerOrder` and this
/// computer's copy, as `LiveBackend` keeps them (`reader.order` and
/// `reader.order.served` in the store's meta), and how a save answers.
#[derive(Default)]
struct FakeReaderOrder {
    blyg: blyg_core::order::ReaderOrder,
    local: Option<blyg_core::order::ReaderOrder>,
    served: bool,
    keeps: Option<blyg_core::order::ReaderOrder>,
    fails: bool,
}

struct State {
    items: Vec<Item>,
    versions: HashMap<LocalId, Vec<Version>>,
    /// Server-side copies of items in conflict.
    theirs: HashMap<LocalId, String>,
    /// What the "server" last acknowledged per item (base for fake conflicts).
    synced: HashMap<LocalId, String>,
    status: SyncStatus,
    offline: bool,
    sink: Option<Sink>,
    next_id: u64,
    /// TK provenance per item, keyed to the text it describes (as blyg-core tracks it).
    prov: HashMap<LocalId, (String, Vec<Option<ScopeProvenance>>)>,
    /// Every `save_with_provenance`: the item and its scope count (tests).
    prov_saves: Vec<(LocalId, usize)>,
    /// --- syndication --- copies elsewhere, by local id: this fake's own
    /// (a process-wide list leaked between parallel tests' fakes).
    syndication: HashMap<LocalId, Vec<blyg_core::syndication::SyndicationEntry>>,
    /// Simulate a Worker without the provenance extension (404).
    prov_unavailable: bool,
    /// The Agentic feed has no edition yet (the feed is offered).
    no_edition: bool,
    /// Reading, subscriptions, mentions, site settings (see `fake_reading.rs`).
    rd: reading_seed::Seed,
    /// The server has the owner-API read extensions (test hook).
    read_ext: bool,
    /// --- discover --- `Settings.discoverSeenAt`.
    discover_seen: String,
    /// The "server" is older than blygger-studio 0.9 (test hook).
    outdated: bool,
    // --- follow-ups --- (scratch media)
    /// `upload_media` calls that reached the "server" (tests).
    uploads: usize,
    /// Refuse uploads with a 415 (test hook).
    fail_uploads: bool,
    // --- profiles ---
    /// Profiles as last "fetched", by the URL asked and by origin.
    profiles: HashMap<String, Profile>,
    /// Profile fetches that reached the "network" (tests).
    profile_fetches: Vec<String>,
    /// Public item documents fetched (`public_item`), for tests.
    public_fetches: Vec<String>,
    /// Every row a read mark or a signal was sent for (`kind:sub:id`).
    reading_sends: Vec<String>,
    // --- reader folders --- ids handed out by `create_folder`.
    folder_seq: u64,
    // --- browse --- the private browsing log, oldest first.
    browse: Vec<blyg_core::browse::BrowseStep>,
    // --- shelf --- in order; may name posts since deleted.
    shelf: Vec<LocalId>,
    /// --- shelf sync --- others' posts on the shelf (the sample data's
    /// shelf is local, so they follow yours).
    shelf_reading: Vec<blyg_core::shelf::Entry>,
    /// --- background --- the sample blyg serves Background (studio 0.61):
    /// the owner's choices in order (key, withdrawn, placement), the blygs
    /// moved there, and the rules (rule → on).
    bg_choices: Vec<(
        blyg_core::background::Key,
        bool,
        Option<blyg_core::background::Placement>,
    )>,
    bg_blygs: Vec<SubId>,
    bg_rules: Vec<(String, bool)>,
    /// --- reader order --- the Feed's order (`Settings.readerOrder`).
    reader_order: FakeReaderOrder,
    /// --- studio 0.71 --- `readerMarkRead` as the blyg holds it, and
    /// whether this computer has read it (until then, not offered).
    mark_read: blyg_core::mark_read::MarkRead,
    mark_read_served: bool,
    /// False: the blyg predates the setting (studio before 0.70).
    mark_read_offered: bool,
    // --- trails --- (trail, its stops in order), in order.
    trails: Vec<(blyg_core::Trail, Vec<blyg_core::TrailStop>)>,
    trail_seq: u64,
    // --- access-ai --- client access and the blyg's AI settings.
    access_ai: access_ai_seed::Seed,
    // --- dictionary --- the blyg's dictionary (studio 0.69), and the words
    // Learn Spelling taught this computer.
    dictionary: blyg_core::dictionary::Dictionary,
    dictionary_taught: Vec<String>,
    // --- agentic writer --- the Agentic feed's edition as written here.
    agentic: studio069::AgenticState,
    // --- site --- the public site's settings (`blyg_core::site`).
    site: blyg_core::site::SiteConfig,
    // --- contacts --- the address book and what the blyg sent.
    book: contacts_seed::Book,
    // --- upkeep --- stale quotes refreshed, asked yet (`fake_upkeep.rs`).
    upkeep: upkeep_seed::FakeUpkeep,
}

pub struct FakeBackend {
    state: Arc<Mutex<State>>,
    generation: Arc<AtomicU64>,
    timing: Timing,
    media_dir: Option<std::path::PathBuf>,
    /// Where scratch-note images are kept (`blyg_core::scratch_media`).
    scratch_dir: std::path::PathBuf,
}

impl FakeBackend {
    /// --- own posts --- your pinned version `version` of `id`, as your
    /// public pin file would serve it, with the post's kind.
    fn own_pin(st: &State, origin: &str, id: &str, version: u32) -> Option<(PinnedVersion, Kind)> {
        if !blyg_core::profile::same_origin(origin, ORIGIN) {
            return None;
        }
        let item = st.items.iter().find(|i| {
            i.server_id
                .as_ref()
                .is_some_and(|s| s.0.eq_ignore_ascii_case(id))
        })?;
        let v = st
            .versions
            .get(&item.local_id)?
            .iter()
            .find(|v| v.version == version && v.pinned)?;
        let text = st
            .rd
            .own_texts
            .get(&(item.local_id.clone(), version))
            .cloned()
            .or_else(|| (version == item.version).then(|| item.content_md.clone()))?;
        Some((
            PinnedVersion {
                version,
                at: v.published_at.clone(),
                note: v.note.clone(),
                content_html: blyg_render::render_markdown(&text),
                content_hash: blyg_core::content_hash(&text),
                content_md: text,
                origin: format!("{ORIGIN}/"),
                id: id.to_string(),
                author: None,
                hash_mismatch: false,
            },
            item.kind,
        ))
    }

    pub fn new() -> Self {
        Self::with_timing(Timing::realistic())
    }

    pub fn with_timing(timing: Timing) -> Self {
        let now = Utc::now();
        let ago = |d: ChronoDuration| (now - d).to_rfc3339();
        let seed: [(&str, Kind, Status, u32, ChronoDuration, &str); 6] = [
            (
                "01J9QK3",
                Kind::Fragment,
                Status::Draft,
                0,
                ChronoDuration::minutes(2),
                "A lighthouse keeper's log is mostly weather, and that is the point.",
            ),
            (
                "01J9PX1",
                Kind::Fragment,
                Status::Public,
                1,
                ChronoDuration::days(2),
                "Band on Harbour Road: the trombone came in half a beat late and the tune was better for it.",
            ),
            (
                "01J9M2A",
                Kind::Fragment,
                Status::Public,
                3,
                ChronoDuration::days(4),
                "On friction: every extra step between noticing something and writing it down is a chance to lose it.",
            ),
            (
                "01J9K7T",
                Kind::Thread,
                Status::Public,
                2,
                ChronoDuration::days(6),
                "Notes on The Field Guide to Small Gardens\n\nThe guide argues that a garden is a *conversation* before it is a plan. Three things stuck with me…\n\n1. Soil matters more than seeds.\n2. Watering is a habit, not a chore.\n3. Weeds are **information**.\n\n> A garden is something you do together with the weather.\n\nMore in [the guide](https://example.com/field-guide).",
            ),
            (
                "01J9H4C",
                Kind::Thread,
                Status::Draft,
                0,
                ChronoDuration::days(9),
                "Slow mornings: a reply to a letter from a friend\n\nThe letter frames it as a question of time. I think it's rhythm…",
            ),
            (
                "01J9E8B",
                Kind::Fragment,
                Status::Public,
                1,
                ChronoDuration::days(13),
                "Marginalia were comment threads before paper had a word for it.",
            ),
        ];
        let mut rd = reading_seed::seed(now);
        rd.reading.extend(background_seed::rows(now)); // --- background ---
        maths_seed::add(&mut rd, now); // --- maths ---
        render_seed::add(&mut rd, now); // --- render ---
        let mut items = Vec::new();
        let mut versions = HashMap::new();
        for (id, kind, status, version, age, body) in seed {
            let local_id = LocalId(id.to_string());
            let public = status == Status::Public;
            let server = format!("{id}ABCDEFGHJKMNPQRS");
            if public {
                versions.insert(
                    local_id.clone(),
                    (1..=version)
                        .map(|v| Version {
                            version: v,
                            published_at: ago(age),
                            note: None,
                            pinned: false,
                            endcap: false,
                        })
                        .collect(),
                );
            }
            items.push(Item {
                local_id,
                server_id: Some(ServerId(server.clone())),
                kind,
                status,
                version,
                dirty: false,
                content_md: body.to_string(),
                created: ago(age),
                updated: ago(age),
                permalink: public.then(|| permalink(kind, &server)),
                stub_of: None,
                forked_from: None,
                show_responses: true,
                responses_mode: Some(ResponsesMode::Show),
                pending_sync: false,
                conflict: false,
                highlight: false,
                highlight_mode: Some(HighlightMode::Default),
            });
        }
        for (id, vs) in &rd.own_versions {
            versions.insert(id.clone(), vs.clone());
        }
        let synced = items
            .iter()
            .map(|i| (i.local_id.clone(), i.content_md.clone()))
            .collect();
        Self {
            state: Arc::new(Mutex::new(State {
                items,
                versions,
                theirs: HashMap::new(),
                synced,
                status: SyncStatus::Synced,
                offline: false,
                sink: None,
                next_id: 1,
                syndication: HashMap::new(),
                prov: HashMap::new(),
                prov_saves: Vec::new(),
                prov_unavailable: false,
                no_edition: false,
                rd,
                // BLYGGER_FAKE_NO_READ=1: a server without the read extensions.
                read_ext: !crate::dev_flags::get().fake.no_read,
                discover_seen: discover_seed::seen_at(), // --- discover ---
                outdated: false,
                uploads: 0,
                fail_uploads: false,
                profiles: HashMap::new(),    // --- profiles ---
                profile_fetches: Vec::new(), // --- profiles ---
                public_fetches: Vec::new(),
                reading_sends: Vec::new(),
                folder_seq: 0,
                browse: Vec::new(),
                shelf: Vec::new(), // --- shelf ---
                shelf_reading: Vec::new(),
                bg_choices: Vec::new(), // --- background ---
                bg_blygs: Vec::new(),
                bg_rules: background_seed::rules(),
                reader_order: FakeReaderOrder::default(), // --- reader order ---
                mark_read: blyg_core::mark_read::MarkRead::Seen, // --- studio 0.71 ---
                mark_read_served: false,
                mark_read_offered: true,
                trails: Vec::new(), // --- trails ---
                trail_seq: 0,
                access_ai: access_ai_seed::Seed::default(), // --- access-ai ---
                dictionary: studio069::dictionary(),        // --- dictionary ---
                dictionary_taught: Vec::new(),              // --- dictionary ---
                agentic: Default::default(),                // --- agentic writer ---
                site: fake_site(),                          // --- site ---
                book: Default::default(),                   // --- contacts ---
                upkeep: Default::default(),                 // --- upkeep ---
            })),
            generation: Arc::new(AtomicU64::new(0)),
            timing,
            media_dir: media_cache_dir(),
            scratch_dir: blyg_core::scratch_media::dir(&blyg_core::config::data_dir()),
        }
    }

    /// --- hover cards --- Tests: give a post a server id of the blyg
    /// alphabet (the seed's are placeholders the bracket grammar won't
    /// read).
    #[cfg(test)]
    pub fn set_server_id(&self, id: &LocalId, server: &str) {
        let mut st = self.lock();
        if let Some(it) = st.items.iter_mut().find(|i| &i.local_id == id) {
            it.server_id = Some(ServerId(server.into()));
        }
    }

    /// Tests written to the chronological list (newest first, edited since
    /// read on top): the Feed set to Chronological, as a user can. The
    /// pace-layered Feed has its own tests (`reading/feed_tests.rs`).
    #[cfg(test)]
    pub fn chronological(self) -> Self {
        let mut s = self.lock();
        s.reader_order.blyg = blyg_core::order::ReaderOrder::Newest;
        s.reader_order.local = None;
        drop(s);
        self
    }

    /// Tests: the blyg's reader order, the one kept on this computer, and
    /// whether the blyg was seen to keep it (as `LiveBackend`'s meta).
    #[cfg(test)]
    pub fn set_reader_order_state(
        &self,
        blyg: blyg_core::order::ReaderOrder,
        local: Option<blyg_core::order::ReaderOrder>,
        served: bool,
    ) {
        let mut s = self.lock();
        s.reader_order.blyg = blyg;
        s.reader_order.local = local;
        s.reader_order.served = served;
    }

    /// Tests: how a save answers: the blyg keeps `keeps` instead of what
    /// was asked, or the save `fails`.
    #[cfg(test)]
    pub fn reader_order_answers(&self, keeps: Option<blyg_core::order::ReaderOrder>, fails: bool) {
        let mut s = self.lock();
        s.reader_order.keeps = keeps;
        s.reader_order.fails = fails;
    }

    /// Tests: the order the blyg holds.
    #[cfg(test)]
    pub fn blyg_reader_order(&self) -> blyg_core::order::ReaderOrder {
        self.lock().reader_order.blyg
    }

    /// Tests: the author pins the post's current version (the changelog
    /// marks it, and its text becomes a pin others may fork).
    #[cfg(test)]
    pub fn pin_current(&self, sub_id: &str, remote_id: &str) {
        let mut st = self.lock();
        let Some(it) = st
            .rd
            .reading
            .iter()
            .find(|r| r.subscription_id == sub_id && r.remote_id == remote_id)
            .cloned()
        else {
            return;
        };
        let key: (SubId, RemoteId) = (sub_id.to_string().into(), remote_id.to_string().into());
        if let Some(log) = st.rd.changelogs.get_mut(&key) {
            for v in log.iter_mut().filter(|v| v.current) {
                v.pinned = true;
            }
        }
        st.rd.pins.insert(
            (key.0, key.1, it.version),
            PinnedVersion {
                version: it.version,
                at: it.updated.clone().unwrap_or_default(),
                note: None,
                content_hash: blyg_core::content_hash(&it.content_md),
                content_md: it.content_md.clone(),
                content_html: it.content_html.clone(),
                origin: it.origin.clone(),
                id: it.remote_id.to_string(),
                author: None,
                hash_mismatch: false,
            },
        );
    }

    /// --- studio 0.71 --- Tests: a blyg without "Count an entry as read"
    /// (`readerMarkRead`, before studio 0.70), so Burrow's earlier read
    /// marks hold.
    #[cfg(test)]
    pub fn without_reader_mark_read(self) -> Self {
        self.lock().mark_read_offered = false;
        self
    }

    /// Tests: keep uploads in memory only (don't touch the data dir).
    #[cfg(test)]
    pub fn without_media_cache(mut self) -> Self {
        self.media_dir = None;
        static N: AtomicU64 = AtomicU64::new(0);
        self.scratch_dir = std::env::temp_dir().join(format!(
            "blygger-fake-scratch-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        self
    }

    /// Tests: how many uploads reached the "server".
    #[cfg(test)]
    pub fn upload_count(&self) -> usize {
        self.lock().uploads
    }

    /// Tests: make every upload fail (415) or succeed again.
    #[cfg(test)]
    pub fn set_fail_uploads(&self, fail: bool) {
        self.lock().fail_uploads = fail;
    }

    /// Upload a scratch note's local images and swap in their URLs, as
    /// blyg-core's promotion does. Offline leaves them for later.
    fn upload_scratch_media(&self, id: &LocalId, content: &str) -> Result<()> {
        use blyg_core::scratch_media as sm;
        let mut done: Vec<(String, String)> = Vec::new();
        for name in sm::refs(content) {
            let url = format!("{}{name}", sm::SCHEME);
            let r = sm::file(&self.scratch_dir, &url)
                .ok_or_else(|| CoreError::Other(format!("an image ({name}) is missing")))
                .and_then(|p| std::fs::read(p).map_err(|e| CoreError::Storage(e.to_string())))
                .and_then(|bytes| self.upload_media(bytes, sm::mime_for(&name), None, None));
            match r {
                Ok(m) => done.push((name, sm::absolute(&m.url, ORIGIN))),
                Err(CoreError::Offline) => break,
                Err(e) => {
                    return Err(CoreError::Other(format!(
                        "an image couldn't be uploaded ({e})"
                    )));
                }
            }
        }
        if !done.is_empty() {
            let mut st = self.lock();
            if let Some(it) = st.items.iter_mut().find(|i| &i.local_id == id) {
                it.content_md = sm::rewrite(&it.content_md, &done);
            }
        }
        Ok(())
    }

    /// Tests: a reading pull finds a stock server older than 0.40 (no
    /// `/api/reading/imported`).
    #[cfg(test)]
    pub fn trigger_server_limited(&self) {
        let sink = self.lock().sink.clone();
        Self::emit(&sink, CoreEvent::ServerLimited);
    }

    /// Tests: sync finds the server older than blygger-studio 0.47.
    #[cfg(test)]
    pub fn trigger_server_outdated(&self) {
        let sink = {
            let mut st = self.lock();
            st.outdated = true;
            st.sink.clone()
        };
        Self::emit(&sink, CoreEvent::ServerOutdated);
    }

    /// Tests / fake mode: behave like a Worker that answers 404 to the
    /// provenance endpoint (or not).
    pub fn set_provenance_available(&self, available: bool) {
        self.lock().prov_unavailable = !available;
    }

    /// Whether the Agentic feed has an edition (`false`: a blyg whose
    /// assistant hasn't written one yet; the feed is still offered).
    #[cfg(test)]
    pub fn set_agentic_edition(&self, written: bool) {
        self.lock().no_edition = !written;
    }

    /// --- blyg switcher --- Replace the sample posts with these drafts (a
    /// second sample blyg in fake mode: the same reading, its own posts).
    pub fn replace_posts(&self, drafts: &[(Kind, &str)]) {
        {
            let mut s = self.lock();
            s.items.clear();
            s.versions.clear();
            s.theirs.clear();
            s.synced.clear();
        }
        for (kind, text) in drafts {
            let _ = self.create_draft(*kind, text);
        }
    }

    /// Tests: every `save_with_provenance` so far, as (item, scope count).
    #[cfg(test)]
    pub fn provenance_saves(&self) -> Vec<(LocalId, usize)> {
        self.lock().prov_saves.clone()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn emit(sink: &Option<Sink>, ev: CoreEvent) {
        if let Some(s) = sink {
            s(ev);
        }
    }

    fn sorted(items: &[Item]) -> Vec<Item> {
        let mut v = items.to_vec();
        blyg_core::order::sort_own(&mut v);
        v
    }

    fn pending(st: &State) -> usize {
        st.items.iter().filter(|i| i.pending_sync).count()
    }

    fn set_status(st: &mut State, status: SyncStatus) -> Option<(Sink, SyncStatus)> {
        if st.status == status {
            return None;
        }
        st.status = status;
        st.sink.clone().map(|s| (s, status))
    }

    /// Mark a local change and schedule the debounced "push".
    fn touched(&self) {
        let fire = {
            let mut st = self.lock();
            let status = if st.offline {
                SyncStatus::Offline {
                    pending: Self::pending(&st),
                }
            } else {
                SyncStatus::Saving
            };
            Self::set_status(&mut st, status)
        };
        if let Some((sink, s)) = fire {
            sink(CoreEvent::SyncStatus(s));
        }
        if self.lock().offline {
            return;
        }
        self.schedule_flush();
    }

    fn schedule_flush(&self) {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        if self.timing.debounce.is_zero() && self.timing.network.is_zero() {
            // Zero-latency (tests): flush on the caller's thread so event
            // delivery stays deterministic.
            Self::flush(&self.state);
            return;
        }
        let gen_ref = self.generation.clone();
        let state = self.state.clone();
        let timing = self.timing.clone();
        thread::spawn(move || {
            simulate_latency(timing.debounce);
            if gen_ref.load(Ordering::SeqCst) != generation {
                return; // superseded by a newer keystroke
            }
            // The push is on the wire.
            let fire = {
                let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
                if st.offline {
                    None
                } else {
                    Self::set_status(&mut st, SyncStatus::Syncing)
                }
            };
            if let Some((sink, s)) = fire {
                sink(CoreEvent::SyncStatus(s));
            }
            simulate_latency(timing.network);
            if gen_ref.load(Ordering::SeqCst) != generation {
                return;
            }
            Self::flush(&state);
        });
    }

    /// The "server" acknowledges every pending change.
    fn flush(state: &Mutex<State>) {
        let (sink, changed) = {
            let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
            if st.offline {
                return;
            }
            let mut acked = Vec::new();
            for it in st.items.iter_mut() {
                if it.pending_sync {
                    acked.push((it.local_id.clone(), it.content_md.clone()));
                }
                it.pending_sync = false;
            }
            st.synced.extend(acked);
            let changed = Self::set_status(&mut st, SyncStatus::Synced).is_some();
            (st.sink.clone(), changed)
        };
        if changed {
            Self::emit(&sink, CoreEvent::SyncStatus(SyncStatus::Synced));
            Self::emit(&sink, CoreEvent::ItemsChanged);
        }
    }

    // ------------------------------------------------------------ test hooks

    #[cfg(test)]
    /// --- access-ai --- the last `publish_with`'s extras.
    pub fn last_publish_extras(&self) -> Option<blyg_core::access_ai::PublishExtras> {
        self.lock().access_ai.last_extras
    }

    #[cfg(test)]
    /// --- access-ai --- the blyg's AI settings, changed in place (tests).
    pub fn set_server_ai(&self, f: impl FnOnce(&mut blyg_core::access_ai::ServerAiSettings)) {
        f(&mut self.lock().access_ai.ai);
    }

    pub fn is_offline(&self) -> bool {
        self.lock().offline
    }

    /// --- dictionary --- A sign-in that may read the dictionary but not
    /// change it (`false`: the capabilities don't list
    /// `putDictionarySource`).
    #[cfg(test)]
    pub fn set_dictionary_writable(&self, writable: bool) {
        self.lock().dictionary.writable = writable;
    }

    /// Simulate the network dropping / coming back. Coming back flushes.
    pub fn set_offline(&self, offline: bool) {
        let fire = {
            let mut st = self.lock();
            st.offline = offline;
            let status = if offline {
                SyncStatus::Offline {
                    pending: Self::pending(&st),
                }
            } else if Self::pending(&st) > 0 {
                SyncStatus::Saving
            } else {
                SyncStatus::Synced
            };
            Self::set_status(&mut st, status)
        };
        if let Some((sink, s)) = fire {
            sink(CoreEvent::SyncStatus(s));
        }
        if !offline {
            self.schedule_flush();
        }
    }

    /// Pretend the server copy of `id` changed underneath a local edit.
    pub fn trigger_conflict(&self, id: &LocalId) {
        let (sink, mine, theirs) = {
            let mut st = self.lock();
            let base = st.synced.get(id).cloned();
            let Some(it) = st.items.iter_mut().find(|i| &i.local_id == id) else {
                return;
            };
            it.conflict = true;
            let mine = it.content_md.clone();
            // "Someone else" edited the last synced copy.
            let base = base.unwrap_or_else(|| mine.clone());
            let mut lines = base.lines();
            let first = lines.next().unwrap_or("").replacen("The ", "", 1);
            let rest: Vec<&str> = lines.collect();
            let mut theirs = format!("{first}, part 1");
            if !rest.is_empty() {
                theirs.push('\n');
                theirs.push_str(&rest.join("\n"));
            }
            st.theirs.insert(id.clone(), theirs.clone());
            (st.sink.clone(), mine, theirs)
        };
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Self::emit(
            &sink,
            CoreEvent::Conflict {
                local_id: id.clone(),
                mine,
                theirs,
            },
        );
    }

    /// A new local item (a draft, or a scratch note that never syncs).
    fn insert(&self, kind: Kind, content_md: &str, status: Status) -> LocalId {
        let mut st = self.lock();
        let n = st.next_id;
        st.next_id += 1;
        let id = LocalId(format!("local-{n}-{}", Utc::now().timestamp_millis()));
        let now = Utc::now().to_rfc3339();
        st.items.push(Item {
            local_id: id.clone(),
            server_id: None,
            kind,
            status,
            version: 0,
            dirty: false,
            content_md: content_md.to_string(),
            created: now.clone(),
            updated: now,
            permalink: None,
            stub_of: None,
            forked_from: None,
            show_responses: true,
            responses_mode: Some(ResponsesMode::Show),
            pending_sync: status != Status::Scratch,
            conflict: false,
            highlight: false,
            highlight_mode: Some(HighlightMode::Default),
        });
        id
    }

    // --- contacts ---
    /// Pretend the blyg rewrites `@handle` at publish (studio 0.56).
    #[cfg(test)]
    pub fn set_rewrites_handles(&self, on: bool) {
        self.lock().book.rewrites = on;
    }
    /// The studio version `blyg.json` names (`None`: unknown), which decides
    /// whether handles read in natural grammar (studio 0.66).
    #[cfg(test)]
    pub fn set_studio_version(&self, version: Option<&str>) {
        self.lock().site.update = version.map(|v| blyg_core::site::StudioUpdate {
            current: Some(v.into()),
            latest: v.into(),
            checked_at: String::new(),
        });
    }
    /// Serve the blyg's Mentions lens (`None`: not served).
    #[cfg(test)]
    pub fn set_mentions_lens(&self, keys: Option<Vec<(SubId, RemoteId)>>) {
        self.lock().book.lens = keys;
    }

    /// --- agentic writer --- No edition on the blyg (the empty tab).
    pub fn agentic_clear(&self) {
        let mut st = self.lock();
        st.agentic.written = None;
        st.agentic.cleared = true;
    }

    /// Whether this sign-in may write an edition (`putAgentic`).
    #[cfg(test)]
    pub fn set_agentic_writable(&self, on: bool) {
        self.lock().agentic.writable = on;
    }

    /// Editions written to the fake blyg.
    #[cfg(test)]
    pub fn agentic_puts(&self) -> usize {
        self.lock().agentic.puts
    }

    /// The Mentions feed's sample: three posts that point at your blyg,
    /// and the lens served (the `rd-mentions-feed` demo, tests).
    pub fn add_mentions_sample(&self) {
        let (rows, lens) = reading_seed::mentions_sample(Utc::now());
        let sink = {
            let mut st = self.lock();
            st.rd
                .reading
                .retain(|r| !rows.iter().any(|n| n.remote_id == r.remote_id));
            st.rd.reading.extend(rows);
            st.book.lens = Some(lens);
            st.sink.clone()
        };
        Self::emit(&sink, CoreEvent::ReadingChanged);
    }
    // --- end contacts ---

    /// Pretend the server lacks (or has) the owner-API read extensions.
    #[cfg(test)]
    pub fn set_read_extensions(&self, on: bool) {
        let sink = {
            let mut st = self.lock();
            st.read_ext = on;
            st.sink.clone()
        };
        Self::emit(&sink, CoreEvent::ReadingChanged);
    }

    /// Tests: change the reading list (then it's re-read, as after a sync).
    #[cfg(test)]
    pub fn with_reading(&self, f: impl FnOnce(&mut Vec<ReadingItem>)) {
        let sink = {
            let mut st = self.lock();
            f(&mut st.rd.reading);
            st.sink.clone()
        };
        Self::emit(&sink, CoreEvent::ReadingChanged);
    }

    /// Tests: the site settings as last saved.
    #[cfg(test)]
    pub fn saved_settings(&self) -> Settings {
        self.lock().rd.settings.clone()
    }

    // --- profiles ---

    /// Tests: the rows read marks and signals were sent for.
    #[cfg(test)]
    pub fn reading_sends(&self) -> Vec<String> {
        self.lock().reading_sends.clone()
    }

    /// Tests: every public item document fetched, in order.
    #[cfg(test)]
    pub fn public_fetches(&self) -> Vec<String> {
        self.lock().public_fetches.clone()
    }

    /// Tests: every URL a profile was fetched for, in order.
    #[cfg(test)]
    pub fn profile_fetches(&self) -> Vec<String> {
        self.lock().profile_fetches.clone()
    }

    /// Connections from the sample reading list (and your own posts on your
    /// own profile), the way blyg-core computes them.
    fn finish_profile(&self, mut p: Profile) -> Profile {
        use blyg_core::profile::{connections, own_connections, same_origin};
        let st = self.lock();
        p.own = same_origin(&p.origin, ORIGIN);
        p.connections = if p.own {
            own_connections(&p.origin, &st.items, &st.rd.reading)
        } else {
            // Lineage the reading rows lack comes from the item documents
            // already "fetched" (the sample changelogs), as in LiveBackend.
            let mut held = st.rd.reading.clone();
            for r in held.iter_mut() {
                if let Some(l) = st
                    .rd
                    .changelogs
                    .get(&(r.subscription_id.clone(), r.remote_id.clone()))
                    .and_then(|c| blyg_core::Lineage::of_changelog(c))
                {
                    r.fill_lineage(l);
                }
            }
            connections(&p.origin, &held, &p.feed_quotes)
        };
        p
    }

    fn read_guard(&self) -> Result<()> {
        self.remote_guard()?;
        if self.lock().read_ext {
            Ok(())
        } else {
            Err(CoreError::NotFound)
        }
    }

    fn reading_changed(&self) {
        let sink = self.lock().sink.clone();
        Self::emit(&sink, CoreEvent::ReadingChanged);
    }

    fn remote_guard(&self) -> Result<()> {
        if self.lock().offline {
            Err(CoreError::Offline)
        } else {
            Ok(())
        }
    }
}

impl Default for FakeBackend {
    fn default() -> Self {
        Self::new()
    }
}

fn permalink(kind: Kind, server_id: &str) -> String {
    let k = if kind == Kind::Thread { "t" } else { "f" };
    format!("{ORIGIN}/{k}/{server_id}")
}

/// Where uploaded media is cached locally (the app resolves `media/…` here first).
pub fn media_cache_dir() -> Option<std::path::PathBuf> {
    Some(blyg_core::config::data_dir().join("media"))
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

fn ext_for(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/heic" => "heic",
        "image/avif" => "avif",
        "image/tiff" => "tiff",
        "image/svg+xml" => "svg",
        _ => "bin",
    }
}

impl Backend for FakeBackend {
    fn items(&self) -> Vec<Item> {
        Self::sorted(&self.lock().items)
    }

    fn search(&self, query: &str) -> Vec<Item> {
        // --- loose ends --- operators filter what the words find.
        blyg_core::loose::search(
            query,
            |query| {
                let q = query.trim().to_lowercase();
                let st = self.lock();
                if q.is_empty() {
                    return Self::sorted(&st.items);
                }
                let hits: Vec<Item> = st
                    .items
                    .iter()
                    .filter(|i| i.content_md.to_lowercase().contains(&q))
                    .cloned()
                    .collect();
                Self::sorted(&hits)
            },
            || self.items(),
            || self.loose_facts(),
        )
    }

    // --- contacts --- a sample address book (a blyg the sample reading
    // holds; `contacts_seed`). The sample blyg keeps contacts as studio
    // 0.56 does, but rewrites `@handle` only when a test asks
    // (`set_rewrites_handles`), so picking a contact writes the plain link.
    // --- syndication --- for looking (BLYGGER_FAKE=1): kept in memory, and
    // one sample post you read lists a copy elsewhere.
    fn syndication(&self, id: &LocalId) -> Vec<blyg_core::syndication::SyndicationEntry> {
        self.lock().syndication.get(id).cloned().unwrap_or_default()
    }
    fn set_syndication(
        &self,
        id: &LocalId,
        entries: &[blyg_core::syndication::SyndicationEntry],
    ) -> Result<Vec<blyg_core::syndication::SyndicationEntry>> {
        if self.item(id).is_none_or(|i| i.status != Status::Public) {
            return Err(CoreError::Other("Publish the post first".into()));
        }
        let kept = blyg_core::syndication::normalize(entries);
        self.lock().syndication.insert(id.clone(), kept.clone());
        Ok(kept)
    }
    fn syndication_served(&self) -> bool {
        true
    }
    fn reading_syndication(
        &self,
        _sub_id: &SubId,
        remote_id: &RemoteId,
    ) -> Vec<blyg_core::syndication::SyndicationEntry> {
        if remote_id == reading_seed::KIT_TIDES {
            vec![blyg_core::syndication::SyndicationEntry::new(
                "https://social.example.net/@kit/113",
                1,
            )]
        } else {
            vec![]
        }
    }
    // --- end syndication ---

    fn contacts(&self) -> Vec<blyg_core::contacts::Contact> {
        self.lock().book.contacts.clone()
    }

    /// The book is in memory: nothing to fetch again.
    fn refresh_contacts(&self) -> Result<()> {
        Ok(())
    }

    /// Subscriptions are in memory: nothing to read again.
    fn refresh_subscriptions(&self) -> Result<()> {
        Ok(())
    }

    /// Keeps no Nearby vectors: the app embeds again each run.
    fn put_nearby_vectors(
        &self,
        _: &str,
        _: &[String],
        _: &[blyg_core::nearby::NearbyVector],
    ) -> Result<()> {
        Ok(())
    }

    fn retain_nearby_vectors(&self, _: &str, _: &std::collections::HashSet<String>) -> Result<()> {
        Ok(())
    }

    fn rewrites_handles(&self) -> bool {
        self.lock().book.rewrites
    }

    fn keeps_contacts(&self) -> bool {
        true
    }

    fn reading_mentions(&self) -> Option<Vec<(SubId, RemoteId)>> {
        self.lock().book.lens.clone()
    }

    fn reading_mentions_cached(&self) -> Option<Vec<(SubId, RemoteId)>> {
        self.reading_mentions()
    }

    fn create_contact(
        &self,
        c: &blyg_core::contacts::ContactInput,
    ) -> Result<blyg_core::contacts::Contact> {
        simulate_latency(self.timing.network);
        self.lock().book.create(c)
    }

    fn update_contact(
        &self,
        id: &str,
        c: &blyg_core::contacts::ContactInput,
    ) -> Result<blyg_core::contacts::Contact> {
        simulate_latency(self.timing.network);
        self.lock().book.update(id, c)
    }

    fn delete_contact(&self, id: &str) -> Result<()> {
        simulate_latency(self.timing.network);
        self.lock().book.delete(id)
    }

    fn resolve_contact(&self, id: &str) -> Result<blyg_core::contacts::Contact> {
        simulate_latency(self.timing.network);
        self.lock().book.resolve(id)
    }

    fn contact_seed(&self, origin: &str, title: &str) -> Option<blyg_core::contacts::ContactSeed> {
        // The sample blygs' manifests name their author as the title.
        let seed = blyg_core::contacts::ContactSeed::from_author(None, title, origin);
        blyg_core::contacts::held(&self.contacts(), &seed.url, Some(origin))
            .is_none()
            .then_some(seed)
    }

    fn outbound_mentions(&self) -> Result<Option<Vec<blyg_core::outbound::OutboundMention>>> {
        simulate_latency(self.timing.network);
        self.read_guard()?;
        Ok(Some(self.lock().book.outbound.clone()))
    }

    fn mention_summary(&self) -> Result<Option<blyg_core::outbound::MentionSummary>> {
        self.read_guard()?;
        let st = self.lock();
        let mut groups: Vec<&str> = st
            .rd
            .mentions
            .iter()
            .map(|m| m.target_item_id.as_str())
            .collect();
        groups.sort();
        groups.dedup();
        Ok(Some(blyg_core::outbound::MentionSummary {
            inbound: st.rd.mentions.len() as u64,
            outbound: st.book.outbound.len() as u64,
            groups: groups.len() as u64,
        }))
    }

    fn mention_groups(&self) -> Result<Option<Vec<blyg_core::outbound::MentionGroup>>> {
        self.read_guard()?;
        let st = self.lock();
        let mut ms: Vec<&Mention> = st.rd.mentions.iter().collect();
        ms.sort_by(|a, b| b.verified_at.cmp(&a.verified_at));
        let mut out: Vec<blyg_core::outbound::MentionGroup> = Vec::new();
        for m in ms {
            if !out.iter().any(|g| g.target_item_id == m.target_item_id) {
                out.push(blyg_core::outbound::MentionGroup {
                    target_item_id: m.target_item_id.clone(),
                    verified_at: m.verified_at.clone().unwrap_or_default(),
                    ..Default::default()
                });
            }
        }
        Ok(Some(out))
    }

    fn mention_source(&self, id: &str) -> Result<Option<blyg_core::outbound::MentionSource>> {
        self.read_guard()?;
        let st = self.lock();
        let m = st
            .rd
            .mentions
            .iter()
            .find(|m| m.id == id)
            .ok_or(CoreError::NotFound)?;
        let holder = m.source_id.as_ref().and_then(|sid| {
            st.rd
                .reading
                .iter()
                .find(|r| &r.remote_id == sid)
                .map(|r| r.subscription_id.clone())
        });
        let subscription = m.source_origin.as_ref().and_then(|o| {
            st.rd
                .subs
                .iter()
                .find(|s| blyg_core::profile::same_origin(&s.origin, o))
                .map(|s| (s.id.clone(), s.title.clone()))
        });
        Ok(Some(blyg_core::outbound::MentionSource {
            holder,
            subscription,
        }))
    }
    // --- end contacts ---

    // --- capture --- a page on the sample blog has a title; others none.
    fn page_title(&self, url: &str) -> Option<String> {
        crate::vm::url_host(url)
            .is_some_and(|h| h == "lin.example.org")
            .then(|| "Rock pool economics".to_string())
    }

    // --- loose ends --- held posts' references, and verified mentions.
    fn loose_facts(&self) -> blyg_core::loose::Facts {
        let mut f =
            blyg_core::loose::Facts::from_reading(self.base_url().as_deref(), &self.reading());
        let st = self.lock();
        f.inbound.extend(
            st.rd
                .mentions
                .iter()
                .filter(|m| m.status == "verified")
                .map(|m| m.target_item_id.to_ascii_lowercase()),
        );
        // --- upkeep ---
        f.stale_quotes = upkeep_seed::cached(&st)
            .into_iter()
            .map(|t| t.id.to_ascii_lowercase())
            .collect();
        f
    }

    fn item(&self, id: &LocalId) -> Option<Item> {
        self.lock()
            .items
            .iter()
            .find(|i| &i.local_id == id)
            .cloned()
    }

    fn create_draft(&self, kind: Kind, content_md: &str) -> Result<LocalId> {
        let id = self.insert(kind, content_md, Status::Draft);
        self.touched();
        Ok(id)
    }

    fn save(&self, id: &LocalId, content_md: &str) -> Result<()> {
        let scratch = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.content_md == content_md {
                return Ok(());
            }
            // The first edit of a clean published post: what it replaces is
            // that version's text (so a restore of it, Discard changes,
            // brings it back).
            let published = (it.status == Status::Public && !it.dirty)
                .then(|| (it.version, it.content_md.clone()));
            it.content_md = content_md.to_string();
            it.updated = Utc::now().to_rfc3339();
            let scratch = it.status == Status::Scratch;
            it.pending_sync = !scratch;
            if it.status == Status::Public {
                it.dirty = true;
            }
            // Like blyg-core: tracked provenance follows its scopes.
            if let Some((old_md, old)) = st.prov.get(id).cloned()
                && let Some(new) = blyg_core::tk::remap(&old_md, &old, content_md)
            {
                st.prov.insert(id.clone(), (content_md.to_string(), new));
            }
            if let Some((v, md)) = published {
                st.rd.own_texts.entry((id.clone(), v)).or_insert(md);
            }
            scratch
        };
        if !scratch {
            self.touched();
        }
        Ok(())
    }

    fn save_with_provenance(
        &self,
        id: &LocalId,
        content_md: &str,
        scopes: &[Option<ScopeProvenance>],
    ) -> Result<()> {
        blyg_core::tk::validate(content_md, scopes).map_err(|message| CoreError::Rejected {
            status: 400,
            message,
            details: vec![],
        })?;
        let scratch = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            it.content_md = content_md.to_string();
            it.updated = Utc::now().to_rfc3339();
            let scratch = it.status == Status::Scratch;
            it.pending_sync = !scratch;
            if it.status == Status::Public {
                it.dirty = true;
            }
            st.prov
                .insert(id.clone(), (content_md.to_string(), scopes.to_vec()));
            st.prov_saves.push((id.clone(), scopes.len()));
            scratch
        };
        if !scratch {
            self.touched();
        }
        Ok(())
    }

    fn set_kind(&self, id: &LocalId, kind: Kind) -> Result<()> {
        let scratch = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.kind == kind {
                return Ok(());
            }
            it.kind = kind;
            it.updated = Utc::now().to_rfc3339();
            let scratch = it.status == Status::Scratch;
            it.pending_sync = !scratch;
            if it.status == Status::Public {
                it.dirty = true;
                if let Some(sid) = &it.server_id {
                    it.permalink = Some(permalink(kind, &sid.0));
                }
            }
            scratch
        };
        if !scratch {
            self.touched();
        }
        Ok(())
    }

    // --- scratch notes ---

    fn create_scratch(&self, kind: Kind, content_md: &str) -> Result<LocalId> {
        let id = self.insert(kind, content_md, Status::Scratch);
        let sink = self.lock().sink.clone();
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(id)
    }

    fn promote(&self, id: &LocalId, to: Promote) -> Result<Promoted> {
        // --- follow-ups --- local images go up first.
        if let Some(it) = self.item(id).filter(|i| i.status == Status::Scratch) {
            self.upload_scratch_media(id, &it.content_md)?;
        }
        let (kind, promoted) = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.status == Status::Scratch {
                it.kind = promotion_kind(it.kind, &it.content_md);
                it.status = Status::Draft;
                it.pending_sync = true;
                it.updated = Utc::now().to_rfc3339();
                (it.kind, true)
            } else {
                (it.kind, false)
            }
        };
        if promoted {
            self.touched();
            let sink = self.lock().sink.clone();
            Self::emit(&sink, CoreEvent::ItemsChanged);
        }
        let published = match to {
            Promote::Draft => None,
            Promote::Publish { note } => Some(self.publish(id, note.as_deref())?),
        };
        Ok(Promoted { kind, published })
    }

    fn sync_status(&self) -> SyncStatus {
        self.lock().status
    }

    fn base_url(&self) -> Option<String> {
        Some(ORIGIN.to_string())
    }

    fn tracked_tk_provenance(
        &self,
        id: &LocalId,
    ) -> Option<(String, Vec<Option<ScopeProvenance>>)> {
        self.lock().prov.get(id).cloned()
    }

    fn provenance_available(&self) -> bool {
        !self.lock().prov_unavailable
    }

    // --- studio 0.71 --- generate on the fake blyg (`studio071::generate`).
    fn generate_on_blyg(
        &self,
        id: &LocalId,
        scope: u32,
        proceed: bool,
    ) -> Result<blyg_core::generate::GenerateOutcome> {
        self.remote_guard()?;
        let sink = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.server_id.is_none() || it.pending_sync {
                return Err(CoreError::NotSynced);
            }
            let now = Utc::now().to_rfc3339();
            let old = it.content_md.clone();
            let filled = studio071::generate(&old, scope as usize, proceed, 0, &now)?;
            let Some((md, p)) = filled.spliced else {
                return Ok(filled.outcome);
            };
            it.content_md = md.clone();
            it.updated = now;
            if it.status == Status::Public {
                it.dirty = true;
            }
            let n = blyg_core::tk::scope_count(&md).unwrap_or(0);
            let mut scopes = st
                .prov
                .get(id)
                .and_then(|(k, v)| blyg_core::tk::remap(k, v, &md))
                .unwrap_or_else(|| vec![None; n]);
            if let Some(slot) = scopes.get_mut(scope as usize) {
                *slot = Some(p);
            }
            st.prov.insert(id.clone(), (md.clone(), scopes));
            st.synced.insert(id.clone(), md);
            (st.sink.clone(), filled.outcome)
        };
        Self::emit(&sink.0, CoreEvent::ItemsChanged);
        Ok(sink.1)
    }

    /// Like blyg-core: the blyg's text becomes what was synced, and the
    /// merged text the edit that waits to go.
    fn keep_generated(
        &self,
        id: &LocalId,
        generated: &str,
        _revision: u64,
        merged: &str,
    ) -> Result<bool> {
        let push = {
            let mut st = self.lock();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.conflict {
                return Ok(false);
            }
            it.content_md = merged.to_string();
            it.pending_sync = merged != generated;
            let push = it.pending_sync;
            st.synced.insert(id.clone(), generated.to_string());
            if let Some((old_md, old)) = st.prov.get(id).cloned()
                && let Some(new) = blyg_core::tk::remap(&old_md, &old, merged)
            {
                st.prov.insert(id.clone(), (merged.to_string(), new));
            }
            push
        };
        if push {
            self.touched();
        }
        Ok(true)
    }

    fn set_event_sink(&self, sink: Box<dyn Fn(CoreEvent) + Send + Sync>) {
        self.lock().sink = Some(Arc::from(sink));
    }

    fn resolve_conflict(&self, id: &LocalId, how: Resolution) -> Result<()> {
        let extra = {
            let mut st = self.lock();
            let theirs = st.theirs.remove(id).unwrap_or_default();
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            it.conflict = false;
            match how {
                Resolution::KeepMine => None,
                Resolution::TakeServer => {
                    it.content_md = theirs;
                    None
                }
                Resolution::KeepBoth => {
                    let mine = std::mem::replace(&mut it.content_md, theirs);
                    Some((it.kind, mine))
                }
            }
        };
        if let Some((kind, mine)) = extra {
            self.create_draft(kind, &mine)?;
        }
        let sink = self.lock().sink.clone();
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(())
    }

    fn reading(&self) -> Vec<ReadingItem> {
        let st = self.lock();
        if !st.read_ext {
            return Vec::new();
        }
        let mut v = st.rd.reading.clone();
        // The full editor's sample thread quotes this imported post.
        v.push(sample_reading());
        fake_hoppered(&st.rd.hopper_items, &mut v); // --- hoppers ---
        // Newest first by the post's own date, as the store sorts (#6).
        blyg_core::order::sort_reading(&mut v);
        v
    }

    fn subscriptions(&self) -> Vec<Subscription> {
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

    fn mark_read(&self, sub_id: &SubId, remote_id: &RemoteId) -> Result<()> {
        let changed = {
            let mut st = self.lock();
            st.reading_sends.push(format!("read:{sub_id}:{remote_id}"));
            let mut changed = Vec::new();
            for r in st.rd.reading.iter_mut() {
                if r.subscription_id == *sub_id
                    && r.remote_id == *remote_id
                    && r.read_version != Some(r.version)
                {
                    r.read_version = Some(r.version);
                    changed.push(blyg_core::ReadMarked {
                        sub: r.subscription_id.clone(),
                        remote_id: r.remote_id.clone(),
                        version: r.version,
                    });
                }
            }
            changed
        };
        // As the live backend: only these rows changed.
        if !changed.is_empty() {
            let sink = self.lock().sink.clone();
            Self::emit(&sink, CoreEvent::ReadMarked(changed));
        }
        Ok(())
    }

    fn publish(&self, id: &LocalId, note: Option<&str>) -> Result<PublishOutcome> {
        if self.item(id).is_some_and(|i| i.status == Status::Scratch) {
            let note = note.map(str::to_string);
            return self
                .promote(id, Promote::Publish { note })?
                .published
                .ok_or_else(|| CoreError::Other("not published".into()));
        }
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        // As LiveBackend's `ensure_on_server`: a conflict blocks the push.
        if self.item(id).is_some_and(|i| i.conflict) {
            return Err(CoreError::Rejected {
                status: 409,
                message: "resolve the sync conflict first".into(),
                details: vec![],
            });
        }
        let (outcome, sink) = {
            let mut st = self.lock();
            let n = st.next_id;
            st.next_id += 1;
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            if it.over_limit() {
                return Err(CoreError::Rejected {
                    status: 400,
                    message: "fragment exceeds 1000 characters".into(),
                    details: vec![],
                });
            }
            if let Some(e) = tangle_seed::confirm(it.kind, &it.content_md) {
                return Err(e); // --- tangle ---
            }
            let sid = it
                .server_id
                .get_or_insert_with(|| ServerId(format!("01J9R{n:021}")))
                .0
                .clone();
            it.version += 1;
            it.status = Status::Public;
            it.dirty = false;
            it.pending_sync = false;
            it.updated = Utc::now().to_rfc3339();
            let link = permalink(it.kind, &sid);
            it.permalink = Some(link.clone());
            let version = it.version;
            st.versions.entry(id.clone()).or_default().push(Version {
                version,
                published_at: Utc::now().to_rfc3339(),
                note: note.map(str::to_string),
                pinned: false,
                endcap: false,
            });
            (
                PublishOutcome {
                    version,
                    permalink: link,
                    ..Default::default()
                },
                st.sink.clone(),
            )
        };
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(outcome)
    }

    fn withdraw(&self, id: &LocalId, note: Option<&str>) -> Result<u32> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        // As LiveBackend's `ensure_on_server`: a conflict blocks the push.
        if self.item(id).is_some_and(|i| i.conflict) {
            return Err(CoreError::Rejected {
                status: 409,
                message: "resolve the sync conflict first".into(),
                details: vec![],
            });
        }
        let mut st = self.lock();
        let it = st
            .items
            .iter_mut()
            .find(|i| &i.local_id == id)
            .ok_or(CoreError::NotFound)?;
        it.status = Status::Withdrawn;
        it.version += 1;
        let v = it.version;
        // The withdraw marker: an endcap version carrying the note.
        st.versions.entry(id.clone()).or_default().push(Version {
            version: v,
            published_at: Utc::now().to_rfc3339(),
            note: note.map(str::to_string),
            pinned: false,
            endcap: true,
        });
        Ok(v)
    }

    fn pin(&self, id: &LocalId, version: u32) -> Result<()> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let mut st = self.lock();
        let v = st
            .versions
            .get_mut(id)
            .and_then(|vs| vs.iter_mut().find(|v| v.version == version))
            .ok_or(CoreError::NotFound)?;
        v.pinned = true;
        Ok(())
    }

    fn versions(&self, id: &LocalId) -> Result<Vec<Version>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(self.lock().versions.get(id).cloned().unwrap_or_default())
    }

    fn restore(&self, id: &LocalId, version: u32) -> Result<()> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let sink = {
            let mut st = self.lock();
            let text = st
                .rd
                .own_texts
                .get(&(id.clone(), version))
                .cloned()
                .unwrap_or_else(|| format!("(the text of v{version})"));
            let it = st
                .items
                .iter_mut()
                .find(|i| &i.local_id == id)
                .ok_or(CoreError::NotFound)?;
            // Restoring the published version is "discard changes": clean,
            // and the edits waiting to sync are gone (like blyg-core).
            it.dirty = it.version != version;
            it.pending_sync = false;
            it.content_md = text;
            it.updated = Utc::now().to_rfc3339();
            st.sink.clone()
        };
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(())
    }

    fn delete_draft(&self, id: &LocalId) -> Result<()> {
        let mut st = self.lock();
        let before = st.items.len();
        st.items.retain(|i| {
            !(&i.local_id == id && matches!(i.status, Status::Draft | Status::Scratch))
        });
        if st.items.len() == before {
            return Err(CoreError::Rejected {
                status: 400,
                message: "only drafts can be deleted".into(),
                details: vec![],
            });
        }
        Ok(())
    }

    fn upload_media(
        &self,
        bytes: Vec<u8>,
        mime: &str,
        _item: Option<&LocalId>,
        _alt: Option<&str>,
    ) -> Result<MediaRef> {
        simulate_latency(self.timing.upload);
        self.remote_guard()?;
        let n = {
            let mut st = self.lock();
            if st.fail_uploads {
                return Err(CoreError::Rejected {
                    status: 415,
                    message: "unsupported type".into(),
                    details: vec![],
                });
            }
            st.uploads += 1;
            st.next_id += 1;
            st.next_id
        };
        let name = format!(
            "01J9M{:07}{}.{}",
            n,
            Utc::now().timestamp_millis() % 100_000,
            ext_for(mime)
        );
        if let Some(dir) = &self.media_dir {
            std::fs::create_dir_all(dir).map_err(|e| CoreError::Storage(e.to_string()))?;
            std::fs::write(dir.join(&name), &bytes)
                .map_err(|e| CoreError::Storage(e.to_string()))?;
        }
        Ok(MediaRef {
            url: format!("media/{name}"),
            mime: mime.to_string(),
        })
    }

    fn fork(&self, of: &RemoteRef) -> Result<LocalId> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        // --- own posts --- your own pin forks as the studio does: its kind
        // and text, `forked_from` naming your origin.
        let (text, kind) = {
            let st = self.lock();
            match Self::own_pin(&st, &of.origin, &of.id, of.version) {
                Some((pin, kind)) => (pin.content_md, kind),
                None => st
                    .rd
                    .pins
                    .values()
                    .find(|p| p.origin == of.origin && p.id == of.id && p.version == of.version)
                    .map(|p| (p.content_md.clone(), Kind::Thread))
                    .ok_or(CoreError::Rejected {
                        status: 404,
                        message: "not pinned".into(),
                        details: vec![],
                    })?,
            }
        };
        let id = self.create_draft(kind, &text)?;
        if let Some(it) = self.lock().items.iter_mut().find(|i| i.local_id == id) {
            it.forked_from = Some(of.clone());
        }
        Ok(id)
    }

    fn set_responses(&self, id: &LocalId, mode: ResponsesMode) -> Result<bool> {
        let mut st = self.lock();
        let default = st.rd.settings.show_responses_default.unwrap_or(false);
        let it = st
            .items
            .iter_mut()
            .find(|i| &i.local_id == id)
            .ok_or(CoreError::NotFound)?;
        it.responses_mode = Some(mode);
        it.show_responses = shows_responses(mode, default);
        Ok(it.show_responses)
    }

    fn set_highlight(&self, id: &LocalId, mode: HighlightMode) -> Result<bool> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let mut st = self.lock();
        let default = st.rd.settings.highlight_generated_default.unwrap_or(false);
        let it = st
            .items
            .iter_mut()
            .find(|i| &i.local_id == id)
            .ok_or(CoreError::NotFound)?;
        it.highlight_mode = Some(mode);
        it.highlight = shows_responses(mode, default);
        Ok(it.highlight)
    }

    fn picker_typing(&self) -> PickerTyping {
        self.lock().rd.settings.picker_typing.unwrap_or_default()
    }

    fn sync_now(&self) -> Result<()> {
        self.remote_guard()
    }

    fn preview_subscription(&self, url: &str) -> Result<SubscribePreview> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        fake_preview(url)
    }

    fn subscribe(&self, url: &str, title: Option<&str>) -> Result<Subscription> {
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
    fn rename_subscription(&self, sub_id: &SubId, title: Option<&str>) -> Result<()> {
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

    fn poll_subscriptions(&self) -> Result<u32> {
        self.remote_guard()?;
        let st = self.lock();
        Ok(st.rd.subs.iter().filter(|s| s.status != "paused").count() as u32 + 1)
    }

    fn check_subscription(&self, sub_id: &SubId) -> Result<bool> {
        self.remote_guard()?;
        let _ = sub_id;
        Ok(false)
    }

    // --- read/unread ---
    fn set_read(&self, rows: &[(SubId, RemoteId)], read: bool) -> Result<usize> {
        let n = {
            let mut st = self.lock();
            for (s, id) in rows {
                st.reading_sends.push(format!("set_read:{s}:{id}"));
            }
            let mut n = 0;
            for r in st.rd.reading.iter_mut() {
                if !rows
                    .iter()
                    .any(|(s, id)| *s == r.subscription_id && *id == r.remote_id)
                {
                    continue;
                }
                let want = read.then_some(r.version);
                if r.read_version != want {
                    r.read_version = want;
                    n += 1;
                }
            }
            n
        };
        if n > 0 {
            self.reading_changed();
        }
        Ok(n)
    }

    fn unsubscribe(&self, sub_id: &SubId) -> Result<()> {
        self.remote_guard()?;
        {
            let mut st = self.lock();
            st.rd.subs.retain(|s| s.id != *sub_id);
            st.rd.reading.retain(|r| r.subscription_id != *sub_id);
        }
        self.reading_changed();
        Ok(())
    }

    fn set_subscription(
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

    fn pause_subscription(&self, sub_id: &SubId, paused: bool) -> Result<()> {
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

    fn signal(&self, sub_id: &SubId, remote_id: &RemoteId, thumb: Option<i8>) -> Result<()> {
        self.remote_guard()?;
        {
            let mut st = self.lock();
            st.reading_sends
                .push(format!("signal:{sub_id}:{remote_id}"));
            for r in st
                .rd
                .reading
                .iter_mut()
                .filter(|r| r.subscription_id == *sub_id && r.remote_id == *remote_id)
            {
                r.thumb = thumb;
            }
        }
        self.reading_changed();
        Ok(())
    }

    fn mentions(&self) -> Result<Vec<Mention>> {
        simulate_latency(self.timing.network);
        self.read_guard()?;
        Ok(self.lock().rd.mentions.clone())
    }

    fn set_mention_hidden(&self, mention_id: &str, hidden: bool) -> Result<()> {
        self.read_guard()?;
        let mut st = self.lock();
        let m = st
            .rd
            .mentions
            .iter_mut()
            .find(|m| m.id == mention_id)
            .ok_or(CoreError::NotFound)?;
        m.hidden = hidden;
        Ok(())
    }

    fn settings(&self) -> Result<Settings> {
        simulate_latency(self.timing.network);
        self.read_guard()?;
        Ok(self.lock().rd.settings.clone())
    }

    // --- discover --- the sample directory; the fake never reaches the
    // network.
    fn discover_directory(&self) -> Result<Vec<blyg_core::discover::DirectoryBlyg>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(discover_seed::directory())
    }

    fn discover_seen_at(&self) -> Result<Option<String>> {
        self.remote_guard()?;
        Ok(Some(self.lock().discover_seen.clone()))
    }

    fn set_discover_seen_at(&self, at: &str) -> Result<()> {
        self.remote_guard()?;
        self.lock().discover_seen = at.to_string();
        Ok(())
    }
    // --- end discover ---

    fn save_settings(&self, settings: &Settings) -> Result<()> {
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

    fn remote_versions(&self, sub_id: &SubId, remote_id: &RemoteId) -> Result<Vec<RemoteVersion>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let st = self.lock();
        if let Some(log) = st.rd.changelogs.get(&(sub_id.clone(), remote_id.clone())) {
            return Ok(log.clone());
        }
        let it = st
            .rd
            .reading
            .iter()
            .find(|r| r.subscription_id == *sub_id && r.remote_id == *remote_id)
            .ok_or(CoreError::NotFound)?;
        Ok(vec![RemoteVersion {
            version: it.version,
            at: it.updated.clone().unwrap_or_else(|| it.observed_at.clone()),
            note: None,
            pinned: false,
            current: true,
            media: vec![],
            lineage: Default::default(),
        }])
    }

    fn remote_pinned(
        &self,
        sub_id: &SubId,
        remote_id: &RemoteId,
        version: u32,
    ) -> Result<PinnedVersion> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        self.lock()
            .rd
            .pins
            .get(&(sub_id.clone(), remote_id.clone(), version))
            .cloned()
            .ok_or(CoreError::Rejected {
                status: 404,
                message: "not pinned".into(),
                details: vec![],
            })
    }

    fn pinned_diff_base(&self, sub_id: &SubId, remote_id: &RemoteId) -> Option<PinnedVersion> {
        let read = self
            .lock()
            .rd
            .reading
            .iter()
            .find(|r| r.subscription_id == *sub_id && r.remote_id == *remote_id)?
            .read_version?;
        self.remote_pinned(sub_id, remote_id, read).ok()
    }

    // --- reading ---

    fn read_extensions_available(&self) -> bool {
        self.lock().read_ext
    }

    // --- scratch media ---

    fn save_scratch_media(&self, bytes: &[u8], mime: &str) -> Result<String> {
        blyg_core::scratch_media::store(&self.scratch_dir, bytes, mime)
    }

    fn scratch_media_file(&self, url: &str) -> Option<std::path::PathBuf> {
        blyg_core::scratch_media::file(&self.scratch_dir, url)
    }

    fn create_stub(&self, of: &RemoteRef, content_md: &str) -> Result<LocalId> {
        let id = self.create_draft(Kind::Thread, content_md)?;
        if let Some(it) = self.lock().items.iter_mut().find(|i| i.local_id == id) {
            it.stub_of = Some(of.clone());
        }
        Ok(id)
    }

    // --- profiles ---

    fn profile(&self, url: &str, refresh: bool) -> Result<Profile> {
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

    fn cached_profile(&self, url: &str) -> Option<Profile> {
        let key = blyg_core::profile::clean_url(url)?;
        let p = self.lock().profiles.get(&key).cloned()?;
        Some(self.finish_profile(p))
    }

    // --- about --- The sample server syncs read state whenever it has the
    // read extensions.
    fn read_state_sync(&self) -> bool {
        self.lock().read_ext
    }

    fn server_outdated(&self) -> bool {
        self.lock().outdated
    }

    fn cached_profiles(&self) -> Vec<Profile> {
        let mut out: Vec<Profile> = Vec::new();
        for p in self.lock().profiles.values() {
            if !out.iter().any(|o| o.origin == p.origin) {
                out.push(p.clone());
            }
        }
        out
    }

    // --- shelf --- the same rules as the store (pinned.rs).
    fn shelf(&self) -> Vec<LocalId> {
        let st = self.lock();
        st.shelf
            .iter()
            .filter(|id| {
                st.items
                    .iter()
                    .any(|i| &i.local_id == *id && i.status != Status::Withdrawn)
            })
            .cloned()
            .collect()
    }

    fn set_on_shelf(&self, id: &LocalId, on: bool) -> Result<()> {
        let mut st = self.lock();
        if !st.items.iter().any(|i| &i.local_id == id) {
            st.shelf.retain(|p| p != id);
            return if on { Err(CoreError::NotFound) } else { Ok(()) };
        }
        let at = st.shelf.iter().position(|p| p == id);
        match (on, at) {
            (true, None) if st.shelf.len() >= 50 => {
                return Err(CoreError::Rejected {
                    status: 400,
                    message: "Saved holds at most 50 posts. Remove one first.".into(),
                    details: vec![],
                });
            }
            (true, None) => st.shelf.push(id.clone()),
            (false, Some(ix)) => {
                st.shelf.remove(ix);
            }
            _ => {}
        }
        Ok(())
    }

    /// The fake shelf lives on this computer only.
    fn shelf_state(&self) -> blyg_core::shelf::SyncState {
        blyg_core::shelf::SyncState::Local
    }

    // --- shelf sync --- yours (by server id), then others'.
    fn shelf_entries(&self) -> Vec<blyg_core::shelf::Entry> {
        let own: Vec<blyg_core::shelf::Entry> = self
            .shelf()
            .iter()
            .filter_map(|id| self.item(id)?.server_id)
            .map(|s| blyg_core::shelf::Entry::own(s.0))
            .collect();
        let st = self.lock();
        own.into_iter()
            .chain(st.shelf_reading.iter().cloned())
            .collect()
    }

    fn set_entry_on_shelf(&self, entry: &blyg_core::shelf::Entry, on: bool) -> Result<()> {
        if entry.is_own() {
            let local = self
                .lock()
                .items
                .iter()
                .find(|i| i.server_id.as_ref().is_some_and(|s| s.0 == entry.remote_id))
                .map(|i| i.local_id.clone());
            return match local {
                Some(id) => self.set_on_shelf(&id, on),
                None => Err(CoreError::NotFound),
            };
        }
        let mut st = self.lock();
        let at = st.shelf_reading.iter().position(|e| e == entry);
        match (on, at) {
            (true, None) => st.shelf_reading.push(entry.clone()),
            (false, Some(ix)) => {
                st.shelf_reading.remove(ix);
            }
            _ => {}
        }
        Ok(())
    }

    fn move_on_shelf(&self, id: &LocalId, index: usize) -> Result<()> {
        let visible = self.shelf();
        let mut st = self.lock();
        let Some(from) = st.shelf.iter().position(|p| p == id) else {
            return Err(CoreError::NotFound);
        };
        let anchor = visible.into_iter().filter(|v| v != id).nth(index);
        let f = st.shelf.remove(from);
        let to = anchor
            .and_then(|a| st.shelf.iter().position(|p| *p == a))
            .unwrap_or(st.shelf.len());
        st.shelf.insert(to, f);
        Ok(())
    }

    // --- trails --- the same rules as the store (store/trails.rs).
    fn trails(&self) -> Vec<blyg_core::Trail> {
        self.lock()
            .trails
            .iter()
            .map(|(t, s)| blyg_core::Trail {
                stops: s.len(),
                ..t.clone()
            })
            .collect()
    }

    fn create_trail(&self, name: &str) -> Result<blyg_core::Trail> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CoreError::Rejected {
                status: 400,
                message: "A trail needs a name.".into(),
                details: vec![],
            });
        }
        let mut st = self.lock();
        st.trail_seq += 1;
        let t = blyg_core::Trail {
            id: format!("trail-{}", st.trail_seq),
            name: name.into(),
            stops: 0,
        };
        st.trails.push((t.clone(), Vec::new()));
        Ok(t)
    }

    fn rename_trail(&self, id: &str, name: &str) -> Result<()> {
        let mut st = self.lock();
        let t = st.trails.iter_mut().find(|(t, _)| t.id == id);
        let Some((t, _)) = t else {
            return Err(CoreError::NotFound);
        };
        t.name = name.trim().to_string();
        Ok(())
    }

    fn delete_trail(&self, id: &str) -> Result<()> {
        self.lock().trails.retain(|(t, _)| t.id != id);
        Ok(())
    }

    fn trail_stops(&self, trail: &str) -> Vec<blyg_core::TrailStop> {
        let mut st = self.lock();
        let withdrawn: Vec<bool> = st
            .trails
            .iter()
            .find(|(t, _)| t.id == trail)
            .map(|(_, stops)| stops.iter().map(|s| fake_withdrawn(&st, s)).collect())
            .unwrap_or_default();
        let Some((_, stops)) = st.trails.iter_mut().find(|(t, _)| t.id == trail) else {
            return vec![];
        };
        for (s, w) in stops.iter_mut().zip(withdrawn) {
            s.withdrawn = w;
            if w {
                s.title = None;
            }
        }
        stops.clone()
    }

    fn add_trail_stop(&self, trail: &str, stop: &blyg_core::TrailStop) -> Result<usize> {
        let mut st = self.lock();
        if fake_withdrawn(&st, stop) {
            return Err(CoreError::Rejected {
                status: 400,
                message: "That post was withdrawn.".into(),
                details: vec![],
            });
        }
        let Some((_, stops)) = st.trails.iter_mut().find(|(t, _)| t.id == trail) else {
            return Err(CoreError::NotFound);
        };
        let why = stop.why.trim().to_string();
        if let Some(i) = stops.iter().position(|s| s.key() == stop.key()) {
            if !why.is_empty() {
                stops[i].why = why;
            }
            return Ok(i);
        }
        stops.push(blyg_core::TrailStop {
            why,
            withdrawn: false,
            ..stop.clone()
        });
        Ok(stops.len() - 1)
    }

    fn set_trail_why(&self, trail: &str, index: usize, why: &str) -> Result<()> {
        let mut st = self.lock();
        let s = st
            .trails
            .iter_mut()
            .find(|(t, _)| t.id == trail)
            .and_then(|(_, s)| s.get_mut(index))
            .ok_or(CoreError::NotFound)?;
        s.why = why.trim().to_string();
        Ok(())
    }

    fn remove_trail_stop(&self, trail: &str, index: usize) -> Result<()> {
        let mut st = self.lock();
        let stops = st
            .trails
            .iter_mut()
            .find(|(t, _)| t.id == trail)
            .map(|(_, s)| s)
            .ok_or(CoreError::NotFound)?;
        if index >= stops.len() {
            return Err(CoreError::NotFound);
        }
        stops.remove(index);
        Ok(())
    }

    fn move_trail_stop(&self, trail: &str, from: usize, to: usize) -> Result<()> {
        let mut st = self.lock();
        let stops = st
            .trails
            .iter_mut()
            .find(|(t, _)| t.id == trail)
            .map(|(_, s)| s)
            .ok_or(CoreError::NotFound)?;
        if from >= stops.len() {
            return Err(CoreError::NotFound);
        }
        let s = stops.remove(from);
        let to = to.min(stops.len());
        stops.insert(to, s);
        Ok(())
    }

    // --- reader folders --- the same rules as the store (folders.rs).
    fn folders(&self) -> Vec<Folder> {
        let mut v = self.lock().rd.folders.clone();
        v.sort_by_key(|f| f.position);
        v
    }

    fn subscription_folders(&self) -> HashMap<SubId, String> {
        self.lock().rd.filed.clone()
    }

    fn create_folder(&self, name: &str) -> Result<Folder> {
        let name = fake_folder_name(name)?;
        let mut st = self.lock();
        fake_folder_unique(&st.rd.folders, &name, None)?;
        st.folder_seq += 1;
        let f = Folder {
            id: format!("fld-{}", st.folder_seq),
            name,
            position: st.rd.folders.len() as u32,
        };
        st.rd.folders.push(f.clone());
        Ok(f)
    }

    fn rename_folder(&self, id: &str, name: &str) -> Result<()> {
        let name = fake_folder_name(name)?;
        let mut st = self.lock();
        fake_folder_unique(&st.rd.folders, &name, Some(id))?;
        let f = st
            .rd
            .folders
            .iter_mut()
            .find(|f| f.id == id)
            .ok_or(CoreError::NotFound)?;
        f.name = name;
        Ok(())
    }

    fn delete_folder(&self, id: &str) -> Result<()> {
        let mut st = self.lock();
        let before = st.rd.folders.len();
        st.rd.folders.retain(|f| f.id != id);
        if st.rd.folders.len() == before {
            return Err(CoreError::NotFound);
        }
        st.rd.filed.retain(|_, f| f != id);
        st.rd.folders.sort_by_key(|f| f.position);
        for (i, f) in st.rd.folders.iter_mut().enumerate() {
            f.position = i as u32;
        }
        Ok(())
    }

    fn move_folder(&self, id: &str, index: usize) -> Result<()> {
        let mut st = self.lock();
        st.rd.folders.sort_by_key(|f| f.position);
        let from = st
            .rd
            .folders
            .iter()
            .position(|f| f.id == id)
            .ok_or(CoreError::NotFound)?;
        let f = st.rd.folders.remove(from);
        let at = index.min(st.rd.folders.len());
        st.rd.folders.insert(at, f);
        for (i, f) in st.rd.folders.iter_mut().enumerate() {
            f.position = i as u32;
        }
        Ok(())
    }

    fn set_subscription_folder(&self, sub_id: &SubId, folder: Option<&str>) -> Result<()> {
        let mut st = self.lock();
        match folder {
            None => {
                st.rd.filed.remove(sub_id);
            }
            Some(fid) => {
                if !st.rd.folders.iter().any(|f| f.id == fid) {
                    return Err(CoreError::NotFound);
                }
                st.rd.filed.insert(sub_id.clone(), fid.to_string());
            }
        }
        Ok(())
    }

    // --- responses --- the sample reading list's references, newest first.
    fn responses(&self, origin: &str, id: &str) -> Vec<blyg_core::Response> {
        let key = blyg_core::post_key(origin, id);
        self.reading()
            .into_iter()
            .filter(|r| r.state != "tombstone" || r.thumb.is_some() || !r.hoppers.is_empty())
            .flat_map(|r| {
                r.references()
                    .into_iter()
                    .filter(|f| (f.origin.clone(), f.id.clone()) == key)
                    .map(|f| blyg_core::Response {
                        item: r.clone(),
                        relation: f.relation,
                        version: f.version,
                        partial: f.partial,
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    // --- quote targets --- posts nobody here follows, "served" publicly.

    fn public_item(&self, origin: &str, id: &str) -> Result<blyg_core::PublicItem> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let mut st = self.lock();
        st.public_fetches.push(format!("{origin}items/{id}.json"));
        st.rd
            .public
            .iter()
            .find(|p| {
                blyg_core::profile::same_origin(&p.item.origin, origin) && p.item.remote_id == id
            })
            .cloned()
            .ok_or(CoreError::NotFound)
    }

    fn public_pinned(&self, origin: &str, id: &str, version: u32) -> Result<PinnedVersion> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        // --- own posts --- your own pin files.
        if let Some((pin, _)) = Self::own_pin(&self.lock(), origin, id, version) {
            return Ok(pin);
        }
        self.lock()
            .rd
            .public_pins
            .iter()
            .find(|p| {
                blyg_core::profile::same_origin(&p.origin, origin)
                    && p.id == id
                    && p.version == version
            })
            .cloned()
            .ok_or(CoreError::Rejected {
                status: 404,
                message: "not pinned".into(),
                details: vec![],
            })
    }
    // --- browse --- the log in memory; no link names a blyg item except a
    // `{origin}f/{id}/` or `t/{id}/` page of an origin this fake knows.
    fn classify_links(&self, urls: &[String]) -> Result<Vec<blyg_core::browse::LinkTarget>> {
        let st = self.lock();
        let known: Vec<String> = st.rd.subs.iter().map(|s| s.origin.clone()).collect();
        Ok(urls
            .iter()
            .map(|u| blyg_core::browse::LinkTarget {
                url: u.clone(),
                target: known.iter().find_map(|o| {
                    let rest = u.strip_prefix(o.as_str())?;
                    let rest = rest
                        .strip_prefix("f/")
                        .or_else(|| rest.strip_prefix("t/"))?;
                    let id = rest.trim_end_matches('/');
                    (!id.is_empty() && !id.contains('/')).then(|| blyg_core::browse::ItemRef {
                        origin: o.clone(),
                        id: id.to_string(),
                    })
                }),
            })
            .collect())
    }

    fn log_browse(&self, step: &blyg_core::browse::NewBrowseStep) -> Result<i64> {
        let mut st = self.lock();
        let id = st.browse.len() as i64 + 1;
        st.browse.push(blyg_core::browse::BrowseStep {
            id,
            at: Utc::now().to_rfc3339(),
            trail: step.trail.clone(),
            parent_id: step.parent_id,
            origin: step.origin.clone(),
            remote_id: step.remote_id.clone(),
            version: step.version,
            via: step.via,
            title: step.title.clone(),
        });
        Ok(id)
    }

    fn browse_history(
        &self,
        trail: Option<&str>,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<blyg_core::browse::BrowseStep>> {
        Ok(self
            .lock()
            .browse
            .iter()
            .rev()
            .filter(|s| trail.is_none_or(|t| s.trail == t))
            .skip(offset)
            .take(limit)
            .cloned()
            .collect())
    }

    fn clear_browse(&self, trail: Option<&str>) -> Result<()> {
        self.lock()
            .browse
            .retain(|s| trail.is_some_and(|t| s.trail != t));
        Ok(())
    }

    // --- background --- every tombstone the sample blygs hold, signalled
    // or not, newest first (`reading()` keeps hiding the unsignalled ones).
    // --- conflicts --- (issue #52)
    fn conflict_texts(&self, id: &LocalId) -> Option<(String, String)> {
        let st = self.lock();
        let it = st.items.iter().find(|i| &i.local_id == id && i.conflict)?;
        Some((
            it.content_md.clone(),
            st.theirs.get(id).cloned().unwrap_or_default(),
        ))
    }

    // --- site --- the "server" checks what Studio checks, and refuses as it
    // does (400 with its words).
    fn site_config(&self) -> Result<blyg_core::site::SiteConfig> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(self.lock().site.clone())
    }

    fn save_site_config(
        &self,
        base: &blyg_core::site::SiteConfig,
        next: &blyg_core::site::SiteConfig,
    ) -> Result<blyg_core::site::SiteConfig> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let refuse = |message: String| CoreError::Rejected {
            status: 400,
            message,
            details: vec![],
        };
        if let Some(e) = next.error() {
            return Err(refuse(e));
        }
        let mut st = self.lock();
        if let Some(fp) = next.front_page.as_deref().filter(|f| !f.is_empty()) {
            let ok = st.items.iter().any(|i| {
                i.kind == Kind::Thread
                    && i.status == Status::Public
                    && i.server_id.as_ref().is_some_and(|s| s.0 == fp)
            });
            if !ok {
                return Err(refuse("frontPage must be a published thread".to_string()));
            }
        }
        if let Some(on) = &next.extensions
            && let Some(bad) = on.iter().find(|n| {
                !st.site
                    .server_extensions
                    .iter()
                    .any(|e| &e.name == *n && e.compiled)
            })
        {
            return Err(refuse(format!(
                "extension not compiled into this build: {bad}"
            )));
        }
        let patch = next.patch(base);
        let mut stored = serde_json::to_value(&st.site).unwrap_or_default();
        if let Some(o) = stored.as_object_mut() {
            o.extend(patch);
        }
        let mut saved: blyg_core::site::SiteConfig =
            serde_json::from_value(stored).map_err(|e| CoreError::Other(e.to_string()))?;
        saved.feed_orders = st.site.feed_orders.clone();
        saved.server_extensions = st.site.server_extensions.clone();
        let on = saved.extensions.clone().unwrap_or_default();
        for e in &mut saved.server_extensions {
            e.enabled = on.contains(&e.name);
        }
        saved.update = if saved.update_check == Some(false) {
            None
        } else {
            fake_studio_update()
        };
        st.site = saved.clone();
        Ok(saved)
    }

    fn studio_update(&self) -> Option<blyg_core::site::StudioUpdate> {
        self.lock().site.update.clone()
    }

    fn refresh_studio_update(&self, _: bool) -> Result<Option<blyg_core::site::StudioUpdate>> {
        Ok(self.lock().site.update.clone())
    }
    // --- end site ---

    fn background_reading(&self) -> Vec<ReadingItem> {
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
    fn background_served(&self) -> bool {
        self.lock().read_ext
    }

    fn background_placing(&self) -> bool {
        self.background_served()
    }

    fn background_set(&self) -> Option<blyg_core::background::BackgroundSet> {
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

    fn set_reading_placement(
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

    fn set_blyg_background(&self, sub: &SubId, on: bool) -> Result<()> {
        self.remote_guard()?;
        let mut st = self.lock();
        st.bg_blygs.retain(|s| s != sub);
        if on {
            st.bg_blygs.push(sub.clone());
        }
        Ok(())
    }

    fn background_rules(&self) -> Result<Option<blyg_core::background::BackgroundRules>> {
        Ok(Some(blyg_core::background::BackgroundRules {
            rules: self.lock().bg_rules.clone(),
        }))
    }

    fn save_background_rule(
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
    // --- end background ---

    // --- reader order --- the blyg's setting and this computer's copy, in
    // memory, gated as LiveBackend's: sent only once the blyg was seen to
    // keep it.
    fn reader_order(&self) -> blyg_core::order::ReaderOrder {
        let s = self.lock();
        s.reader_order.local.unwrap_or(s.reader_order.blyg)
    }

    fn load_reader_order(&self) -> Result<Option<blyg_core::order::ReaderOrder>> {
        let mut s = self.lock();
        let o = &mut s.reader_order;
        o.served = true;
        o.local = Some(o.blyg);
        Ok(Some(o.blyg))
    }

    fn save_reader_order(
        &self,
        order: blyg_core::order::ReaderOrder,
    ) -> Result<blyg_core::order::ReaderOrder> {
        let mut s = self.lock();
        let o = &mut s.reader_order;
        if !o.served {
            o.local = Some(order);
            return Ok(order);
        }
        drop(s);
        self.remote_guard()?;
        let mut s = self.lock();
        let o = &mut s.reader_order;
        if o.fails {
            return Err(blyg_core::CoreError::Other("the blyg didn't answer".into()));
        }
        o.blyg = o.keeps.unwrap_or(order);
        o.local = Some(o.blyg);
        Ok(o.blyg)
    }

    // --- studio 0.71 --- readerMarkRead, gated as LiveBackend's: offered
    // once read from the blyg.
    fn reader_mark_read(&self) -> Option<blyg_core::mark_read::MarkRead> {
        let s = self.lock();
        s.mark_read_served.then_some(s.mark_read)
    }

    fn load_reader_mark_read(&self) -> Result<Option<blyg_core::mark_read::MarkRead>> {
        self.remote_guard()?;
        let mut s = self.lock();
        if !s.mark_read_offered {
            return Ok(None);
        }
        s.mark_read_served = true;
        Ok(Some(s.mark_read))
    }

    fn save_reader_mark_read(
        &self,
        m: blyg_core::mark_read::MarkRead,
    ) -> Result<blyg_core::mark_read::MarkRead> {
        if !self.lock().mark_read_served {
            return Err(CoreError::Other(
                "your blyg doesn't have this setting".into(),
            ));
        }
        self.remote_guard()?;
        self.lock().mark_read = m;
        Ok(m)
    }

    // --- hoppers --- the store's rules: membership is local and instant;
    // a hopper's own fields go to the "server" (refused offline).
    fn hoppers(&self) -> Vec<Hopper> {
        self.lock().rd.hoppers.clone()
    }

    fn hopper_members(&self) -> HashMap<(SubId, RemoteId), Vec<String>> {
        let st = self.lock();
        let mut out: HashMap<(SubId, RemoteId), Vec<String>> = HashMap::new();
        for (h, s, r) in &st.rd.hopper_items {
            out.entry((s.clone(), r.clone()))
                .or_default()
                .push(h.clone());
        }
        for v in out.values_mut() {
            v.sort();
        }
        out
    }

    /// The memberships were added in the list's order: the last added
    /// first.
    fn hopper_order(&self) -> HashMap<String, Vec<(SubId, RemoteId)>> {
        let st = self.lock();
        let mut out: HashMap<String, Vec<(SubId, RemoteId)>> = HashMap::new();
        for (h, s, r) in st.rd.hopper_items.iter().rev() {
            out.entry(h.clone())
                .or_default()
                .push((s.clone(), r.clone()));
        }
        out
    }

    fn create_hopper(&self, name: &str) -> Result<Hopper> {
        self.remote_guard()?;
        let name = name.trim();
        if name.is_empty() {
            return Err(CoreError::Rejected {
                status: 400,
                message: "A hopper needs a name".into(),
                details: vec![],
            });
        }
        let h = {
            let mut st = self.lock();
            st.folder_seq += 1;
            let h = Hopper {
                id: format!("hop-{}", st.folder_seq),
                name: name.into(),
                slug: Some(fake_slug(name)),
                public: false,
                count: 0,
                description: None,
                slug_frozen: false,
            };
            st.rd.hoppers.push(h.clone());
            h
        };
        self.reading_changed();
        Ok(h)
    }

    fn update_hopper(&self, id: &str, edit: &HopperEdit) -> Result<Hopper> {
        self.remote_guard()?;
        if edit.name.as_deref().is_some_and(|n| n.trim().is_empty()) {
            return Err(CoreError::Rejected {
                status: 400,
                message: "A hopper needs a name".into(),
                details: vec![],
            });
        }
        if edit
            .description
            .as_deref()
            .is_some_and(|d| d.trim().chars().count() > HOPPER_DESCRIPTION_MAX)
        {
            return Err(CoreError::Rejected {
                status: 400,
                message: format!("A description is at most {HOPPER_DESCRIPTION_MAX} characters"),
                details: vec![],
            });
        }
        let h = {
            let mut st = self.lock();
            let h = st
                .rd
                .hoppers
                .iter_mut()
                .find(|h| h.id == id)
                .ok_or(CoreError::NotFound)?;
            if let Some(n) = &edit.name {
                h.name = n.trim().into();
                if !h.slug_frozen {
                    h.slug = Some(fake_slug(n));
                }
            }
            if let Some(p) = edit.public {
                h.public = p;
                h.slug_frozen |= p;
            }
            if let Some(d) = &edit.description {
                h.description = Some(d.trim().to_string()).filter(|d| !d.is_empty());
            }
            h.clone()
        };
        self.reading_changed();
        Ok(h)
    }

    fn delete_hopper(&self, id: &str) -> Result<()> {
        self.remote_guard()?;
        {
            let mut st = self.lock();
            st.rd.hoppers.retain(|h| h.id != id);
            st.rd.hopper_items.retain(|(h, _, _)| h != id);
        }
        self.reading_changed();
        Ok(())
    }

    fn set_in_hopper(
        &self,
        hopper: &str,
        sub_id: &SubId,
        remote_id: &RemoteId,
        on: bool,
    ) -> Result<()> {
        let changed = {
            let mut st = self.lock();
            let st = &mut *st;
            let Some(h) = st.rd.hoppers.iter_mut().find(|h| h.id == hopper) else {
                return Ok(());
            };
            let at = st
                .rd
                .hopper_items
                .iter()
                .position(|(x, s, r)| x == hopper && s == sub_id && r == remote_id);
            let changed = match (at, on) {
                (None, true) => {
                    st.rd
                        .hopper_items
                        .push((hopper.into(), sub_id.clone(), remote_id.clone()));
                    h.count += 1;
                    true
                }
                (Some(i), false) => {
                    st.rd.hopper_items.remove(i);
                    h.count = h.count.saturating_sub(1);
                    true
                }
                _ => false,
            };
            if changed {
                st.reading_sends
                    .push(format!("hopper:{hopper}:{sub_id}:{remote_id}:{on}"));
            }
            changed
        };
        if changed {
            self.reading_changed();
        }
        Ok(())
    }

    // --- access-ai --- as a browser sign-in: client access needs the
    // studio password once (any but "wrong").
    fn access_gate(&self) -> blyg_core::access_ai::AccessGate {
        if self.lock().access_ai.session {
            blyg_core::access_ai::AccessGate::Ready
        } else {
            blyg_core::access_ai::AccessGate::NeedsPassword
        }
    }

    fn access_sign_in(&self, password: &str) -> Result<()> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        if password.is_empty() || password == "wrong" {
            return Err(CoreError::Unauthorized);
        }
        self.lock().access_ai.session = true;
        Ok(())
    }

    fn own_client_id(&self) -> Option<String> {
        Some(access_ai_seed::OWN_CLIENT.to_string())
    }

    fn authorizations(&self) -> Result<Vec<blyg_core::access_ai::Authorization>> {
        self.remote_guard()?;
        let st = self.lock();
        if !st.access_ai.session {
            return Err(CoreError::Unauthorized);
        }
        Ok(st.access_ai.authorizations.clone())
    }

    fn create_authorization(
        &self,
        new: &blyg_core::access_ai::NewAuthorization,
    ) -> Result<blyg_core::access_ai::NewToken> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let mut st = self.lock();
        if !st.access_ai.session {
            return Err(CoreError::Unauthorized);
        }
        let name = new.name.trim();
        if name.is_empty() || name.chars().count() > 100 || new.scope.is_empty() {
            return Err(CoreError::Rejected {
                status: 400,
                message: "a name (1–100 characters) and at least one permission".into(),
                details: vec![],
            });
        }
        st.access_ai.seq += 1;
        let n = st.access_ai.seq;
        let now = Utc::now().timestamp();
        let a = blyg_core::access_ai::Authorization {
            id: format!("gr-new-{n}"),
            client_id: format!("cl-new-{n}"),
            name: name.to_string(),
            manual: true,
            resource: match new.resource {
                blyg_core::access_ai::TokenResource::Api => format!("{ORIGIN}/api"),
                blyg_core::access_ai::TokenResource::Mcp => format!("{ORIGIN}/mcp"),
            },
            scope: new.scope.clone(),
            created_at: now,
            expires_at: Some(now + 30 * 86_400),
        };
        st.access_ai.authorizations.push(a.clone());
        Ok(blyg_core::access_ai::NewToken {
            authorization: a,
            access_token: format!("fake-token-{n}-0123456789abcdef"),
            expires_in: 30 * 86_400,
        })
    }

    fn revoke_authorization(&self, id: &str) -> Result<()> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let mut st = self.lock();
        if !st.access_ai.session {
            return Err(CoreError::Unauthorized);
        }
        st.access_ai.authorizations.retain(|a| a.id != id);
        Ok(())
    }

    fn revoke_all_authorizations(&self) -> Result<()> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let mut st = self.lock();
        if !st.access_ai.session {
            return Err(CoreError::Unauthorized);
        }
        st.access_ai.authorizations.clear();
        Ok(())
    }

    fn ai_models(&self) -> Result<blyg_core::access_ai::AiModels> {
        self.remote_guard()?;
        Ok(self.lock().access_ai.models.clone())
    }

    // --- studio 0.69 ---
    fn agentic_feeds(&self) -> Result<Option<Vec<blyg_core::agentic::Feed>>> {
        self.remote_guard()?;
        let title = self.lock().access_ai.ai.agentic_title.clone();
        Ok(Some(vec![blyg_core::agentic::Feed {
            id: blyg_core::agentic::DEFAULT_FEED.into(),
            title: blyg_core::agentic::title_or_default(title.as_deref().unwrap_or_default()),
            revision: 7,
            updated_at: Some("2026-11-21T07:30:00Z".into()),
        }]))
    }

    fn agentic_edition(&self, feed: &str) -> Result<Option<blyg_core::agentic::Edition>> {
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
    fn agentic_writable(&self) -> Result<bool> {
        self.remote_guard()?;
        Ok(self.lock().agentic.writable)
    }

    fn put_agentic_edition(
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

    fn dictionary(&self) -> Result<Option<blyg_core::dictionary::Dictionary>> {
        self.remote_guard()?;
        Ok(Some(self.lock().dictionary.clone()))
    }

    fn edit_dictionary(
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

    fn dictionary_taught(&self) -> Result<Vec<String>> {
        Ok(self.lock().dictionary_taught.clone())
    }

    fn dictionary_teach(&self, word: &str, taught: bool) -> Result<()> {
        let mut st = self.lock();
        st.dictionary_taught.retain(|w| w != word);
        if taught {
            st.dictionary_taught.push(word.to_string());
        }
        Ok(())
    }

    fn summarize_catch_up(
        &self,
        _entry: &blyg_core::shelf::Entry,
    ) -> Result<Option<blyg_core::helpers::CatchUpSummary>> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        Ok(Some(studio069::catch_up_summary()))
    }

    fn server_ai_settings(&self) -> Result<blyg_core::access_ai::ServerAiSettings> {
        self.remote_guard()?;
        Ok(self.lock().access_ai.ai.clone())
    }

    fn save_server_ai_settings(&self, s: &blyg_core::access_ai::ServerAiSettings) -> Result<()> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let mut st = self.lock();
        let ai = &mut st.access_ai.ai;
        // Only the keys sent change, as a PATCH.
        for f in blyg_core::access_ai::AiFunction::ALL {
            if let Some(v) = s.model(f) {
                *ai.model_mut(f) = Some(v.trim().to_string());
            }
        }
        let keep = |to: &mut Option<String>, from: &Option<String>| {
            if let Some(v) = from {
                *to = Some(v.trim().to_string());
            }
        };
        keep(&mut ai.style_prompt, &s.style_prompt);
        keep(&mut ai.feed_prompt, &s.feed_prompt);
        // --- studio 0.69 ---
        keep(&mut ai.agentic_title, &s.agentic_title);
        keep(&mut ai.bg_instruction, &s.bg_instruction);
        if s.bg_model_imported.is_some() {
            ai.bg_model_imported = s.bg_model_imported;
        }
        if s.bg_flag_disagreement.is_some() {
            ai.bg_flag_disagreement = s.bg_flag_disagreement;
        }
        if s.auto_change_notes.is_some() {
            ai.auto_change_notes = s.auto_change_notes;
        }
        if s.change_category_in_note.is_some() {
            ai.change_category_in_note = s.change_category_in_note;
        }
        Ok(())
    }

    fn draft_note(&self, id: &LocalId) -> Result<blyg_core::access_ai::DraftedNote> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let st = self.lock();
        let model = st.access_ai.ai.model_changelog.clone().unwrap_or_default();
        if model.is_empty() {
            return Err(CoreError::Rejected {
                status: 409,
                message: "no change-notes model is set: choose one in Blyg › AI on Your Blyg"
                    .into(),
                details: vec![],
            });
        }
        let item = st
            .items
            .iter()
            .find(|i| &i.local_id == id)
            .ok_or(CoreError::NotFound)?;
        if item.version == 0 {
            return Err(CoreError::Rejected {
                status: 409,
                message: "a first version has no previous version to describe".into(),
                details: vec![],
            });
        }
        Ok(blyg_core::access_ai::DraftedNote {
            note: "Tightened the opening and added a closing example.".into(),
            model,
        })
    }

    fn classify_change(&self, id: &LocalId) -> Result<blyg_core::access_ai::ChangeClass> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let st = self.lock();
        let model = st.access_ai.ai.model_classify.clone().unwrap_or_default();
        if model.is_empty() {
            return Err(CoreError::Rejected {
                status: 409,
                message: "the change classifier is off: choose a decision model in Settings → AI"
                    .into(),
                details: vec![],
            });
        }
        let item = st
            .items
            .iter()
            .find(|i| &i.local_id == id)
            .ok_or(CoreError::NotFound)?;
        if item.version == 0 {
            return Err(CoreError::Rejected {
                status: 409,
                message: "a first version has no previous version to compare".into(),
                details: vec![],
            });
        }
        Ok(blyg_core::access_ai::ChangeClass {
            category: Some(blyg_core::access_ai::ChangeCategory::Minor),
            probability: Some(0.82),
            model: Some(model),
            reason: None,
        })
    }

    fn publish_with(
        &self,
        id: &LocalId,
        note: Option<&str>,
        extras: &blyg_core::access_ai::PublishExtras,
    ) -> Result<PublishOutcome> {
        let tangled = match extras.tangle {
            true => tangle_seed::tangle(self, id)?, // --- tangle ---
            false => None,
        };
        let mut out = self.publish(id, note)?;
        self.lock().access_ai.last_extras = Some(*extras);
        if let Some((text, parts)) = tangled {
            out.rewritten = Some(text);
            out.parts = parts;
        }
        Ok(out)
    }
    // --- end access-ai ---
    // --- upkeep --- the sample's stale quotes and signals (`fake_upkeep.rs`).
    fn cached_stale_quotes(&self) -> Vec<blyg_core::upkeep::ThreadFreshness> {
        upkeep_seed::cached(&self.lock())
    }

    fn stale_quotes(&self) -> Result<Vec<blyg_core::upkeep::ThreadFreshness>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(upkeep_seed::stale(&self.lock()))
    }

    fn quote_freshness(&self, id: &LocalId) -> Result<blyg_core::upkeep::ThreadFreshness> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        upkeep_seed::one(&self.lock(), id)
    }

    fn refresh_quotes(
        &self,
        id: &LocalId,
        note: Option<&str>,
    ) -> Result<blyg_core::upkeep::Refreshed> {
        simulate_latency(self.timing.publish);
        self.remote_guard()?;
        let (r, sink) = {
            let mut st = self.lock();
            let r = upkeep_seed::refresh(&mut st, id, note)?;
            (r, st.sink.clone())
        };
        Self::emit(&sink, CoreEvent::ItemsChanged);
        Ok(r)
    }

    fn version_text(&self, id: &LocalId, version: u32) -> Result<String> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        upkeep_seed::version_text(&self.lock(), id, version)
    }

    fn thumbs_page(
        &self,
        thumb: i8,
        _cursor: Option<&str>,
    ) -> Result<blyg_core::upkeep::Page<blyg_core::upkeep::Thumb>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(upkeep_seed::thumbs(&self.lock(), thumb))
    }

    fn interactions_page(
        &self,
        _cursor: Option<&str>,
    ) -> Result<blyg_core::upkeep::Page<blyg_core::upkeep::Interaction>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(upkeep_seed::interactions(&self.lock()))
    }
    // --- end upkeep ---
}

// --- upkeep --- test hooks
#[cfg(test)]
impl FakeBackend {
    /// Tests: make another of the sample's published posts stale.
    pub fn add_stale_quote(&self, id: &LocalId) {
        self.lock().upkeep.add(id.clone());
    }
}
// --- end upkeep ---

/// --- hoppers --- Each row's `hoppers` from the memberships.
/// --- site --- The sample blyg's site settings, as studio 0.56 reports a
/// fresh blyg's (with `inspect` and `reading-time` compiled in).
fn fake_site() -> blyg_core::site::SiteConfig {
    use blyg_core::site::{ServerExtension, SiteConfig, core_feed_orders};
    let ext = |name: &str| ServerExtension {
        name: name.into(),
        compiled: true,
        enabled: false,
    };
    SiteConfig {
        author_url: Some(String::new()),
        site_url: Some(String::new()),
        avatar_media_id: Some(String::new()),
        theme: Some("auto".into()),
        custom_theme: Some(None),
        custom_theme_dark: Some(None),
        custom_theme_name: Some(String::new()),
        font: Some("book".into()),
        feed_order: Some("pace-layered".into()),
        feed_orders: Some(core_feed_orders()),
        front_page: Some(String::new()),
        posts_path: Some("posts".into()),
        links_position: Some("left".into()),
        links_threads: Some(vec![]),
        links_external: Some(vec![]),
        links_collections: Some(true),
        links_opml: Some(true),
        links_blygger_org: Some(true),
        links_blygger_com: Some(true),
        hopper_feeds: Some(false),
        update_check: Some(true),
        update_feed_url: Some(String::new()),
        update_notice_ack: Some(false),
        extensions: Some(vec![]),
        server_extensions: vec![ext("inspect"), ext("reading-time")],
        update: fake_studio_update(),
    }
}

/// --- site --- The sample studio's update state: current, unless
/// `BLYGGER_FAKE_STUDIO_LATEST` names a newer release.
fn fake_studio_update() -> Option<blyg_core::site::StudioUpdate> {
    Some(blyg_core::site::StudioUpdate {
        current: Some("0.56.0".into()),
        latest: crate::dev_flags::get()
            .fake
            .studio_latest
            .clone()
            .unwrap_or_else(|| "0.56.0".into()),
        checked_at: "2026-11-07T08:00:00Z".into(),
    })
}

fn fake_hoppered(items: &[(String, SubId, RemoteId)], rows: &mut [ReadingItem]) {
    for r in rows {
        r.hoppers = items
            .iter()
            .filter(|(_, s, id)| *s == r.subscription_id && *id == r.remote_id)
            .map(|(h, _, _)| h.clone())
            .collect();
        r.hoppers.sort();
    }
}

/// --- hoppers --- A page slug from a name, as the studio makes one.
fn fake_slug(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    s.split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

// --- reader folders --- the store's name rules (blyg-core `store/folders.rs`).
fn fake_folder_name(name: &str) -> Result<String> {
    let n = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() {
        return Err(CoreError::Rejected {
            status: 400,
            message: "A folder needs a name".into(),
            details: vec![],
        });
    }
    Ok(n)
}

fn fake_folder_unique(folders: &[Folder], name: &str, except: Option<&str>) -> Result<()> {
    let clash = folders
        .iter()
        .any(|f| Some(f.id.as_str()) != except && f.name.to_lowercase() == name.to_lowercase());
    if clash {
        return Err(CoreError::Rejected {
            status: 409,
            message: format!("There's already a folder called “{name}”"),
            details: vec![],
        });
    }
    Ok(())
}

/// The studio's `itemShowsResponses`: the item's choice, else the default.
fn shows_responses(mode: ResponsesMode, default: bool) -> bool {
    match mode {
        ResponsesMode::Default => default,
        ResponsesMode::Show => true,
        ResponsesMode::Hide => false,
    }
}

/// --- trails --- Is the post a stop names withdrawn here?
fn fake_withdrawn(st: &State, s: &blyg_core::TrailStop) -> bool {
    if s.subscription_id == blyg_core::OWN_SUBSCRIPTION {
        st.items.iter().any(|i| {
            i.server_id.as_ref().is_some_and(|x| x.0 == s.remote_id)
                && i.status == Status::Withdrawn
        })
    } else {
        st.rd.reading.iter().any(|r| {
            r.subscription_id == s.subscription_id
                && r.remote_id == s.remote_id
                && r.state == "tombstone"
        })
    }
}

#[cfg(test)]
mod sample_html_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn fake() -> (FakeBackend, mpsc::Receiver<CoreEvent>) {
        let mut b = FakeBackend::with_timing(Timing::instant());
        b.media_dir = None; // don't write into the data dir from tests
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        b.set_event_sink(Box::new(move |e| {
            let _ = tx.lock().unwrap().send(e);
        }));
        (b, rx)
    }

    fn wait_for(rx: &mpsc::Receiver<CoreEvent>, want: CoreEvent) -> bool {
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
            match rx.recv_timeout(left) {
                Ok(e) if e == want => return true,
                Ok(_) => continue,
                Err(_) => return false,
            }
        }
        false
    }

    /// --- syndication --- Copies elsewhere belong to one fake blyg: fakes
    /// in parallel tests never see each other's, even under the same local
    /// id (`local-<n>-<ms>` repeats across tests started in the same
    /// millisecond). A shared list once made the auto cross-post test skip
    /// a site another test had recorded a copy on.
    #[test]
    fn copies_elsewhere_belong_to_one_fake() {
        let (a, _) = fake();
        let (b, _) = fake();
        let id = a.create_draft(Kind::Fragment, "Low water.").unwrap();
        a.publish(&id, None).unwrap();
        let copy = blyg_core::syndication::SyndicationEntry::new(
            "https://substack.com/@tidepools/note/c-7",
            1,
        );
        a.set_syndication(&id, &[copy]).unwrap();
        assert_eq!(a.syndication(&id).len(), 1);
        assert!(
            b.syndication(&id).is_empty(),
            "another fake's copies leaked"
        );
    }

    #[test]
    fn seeded_newest_first_and_search() {
        let (b, _) = fake();
        let items = b.items();
        assert_eq!(items.len(), 6);
        assert!(items[0].title().starts_with("A lighthouse"));
        assert_eq!(b.search("HARB").len(), 1);
        assert_eq!(b.search("").len(), 6);
        assert!(b.search("zzz").is_empty());
    }

    #[test]
    fn save_cycles_saving_then_synced() {
        let (b, rx) = fake();
        let id = b.items()[0].local_id.clone();
        b.save(&id, "changed").unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(1)).unwrap(),
            CoreEvent::SyncStatus(SyncStatus::Saving)
        );
        assert!(wait_for(&rx, CoreEvent::SyncStatus(SyncStatus::Synced)));
        let it = b.item(&id).unwrap();
        assert_eq!(it.content_md, "changed");
        assert!(!it.pending_sync);
        assert_eq!(b.items()[0].local_id, id, "most recently updated first");
    }

    #[test]
    fn editing_public_marks_dirty_and_publish_bumps_version() {
        let (b, _) = fake();
        let id = LocalId("01J9M2A".into());
        b.save(&id, "On friction, revised.").unwrap();
        assert!(b.item(&id).unwrap().dirty);
        let out = b.publish(&id, Some("typo")).unwrap();
        assert_eq!(out.version, 4);
        assert!(out.permalink.contains("/f/"));
        let it = b.item(&id).unwrap();
        assert!(!it.dirty);
        assert_eq!(
            b.versions(&id).unwrap().last().unwrap().note.as_deref(),
            Some("typo")
        );
    }

    #[test]
    fn offline_queues_and_blocks_remote() {
        let (b, rx) = fake();
        b.set_offline(true);
        let id = b.items()[0].local_id.clone();
        b.save(&id, "on a plane").unwrap();
        assert!(wait_for(
            &rx,
            CoreEvent::SyncStatus(SyncStatus::Offline { pending: 1 })
        ));
        assert!(matches!(b.publish(&id, None), Err(CoreError::Offline)));
        b.set_offline(false);
        assert!(wait_for(&rx, CoreEvent::SyncStatus(SyncStatus::Synced)));
    }

    #[test]
    fn over_limit_fragment_rejected() {
        let (b, _) = fake();
        let id = b.create_draft(Kind::Fragment, &"x".repeat(1001)).unwrap();
        assert!(matches!(
            b.publish(&id, None),
            Err(CoreError::Rejected { status: 400, .. })
        ));
        b.set_kind(&id, Kind::Thread).unwrap();
        assert!(b.publish(&id, None).unwrap().permalink.contains("/t/"));
    }

    #[test]
    fn conflict_resolution() {
        let (b, rx) = fake();
        let id = LocalId("01J9K7T".into());
        b.trigger_conflict(&id);
        let mut theirs = None;
        while let Ok(e) = rx.recv_timeout(Duration::from_secs(1)) {
            if let CoreEvent::Conflict { theirs: t, .. } = e {
                theirs = Some(t);
                break;
            }
        }
        let theirs = theirs.expect("conflict event");
        assert!(theirs.starts_with("Notes on Field Guide to Small Gardens, part 1"));
        assert!(b.item(&id).unwrap().conflict);
        let before = b.items().len();
        b.resolve_conflict(&id, Resolution::KeepBoth).unwrap();
        assert_eq!(b.items().len(), before + 1);
        assert_eq!(b.item(&id).unwrap().content_md, theirs);
        assert!(!b.item(&id).unwrap().conflict);
    }

    #[test]
    fn upload_returns_relative_media_url() {
        let (b, _) = fake();
        let m = b
            .upload_media(vec![1, 2, 3], "image/png", None, None)
            .unwrap();
        assert!(m.url.starts_with("media/") && m.url.ends_with(".png"));
    }
}
