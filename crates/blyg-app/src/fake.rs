//! In-memory `Backend` seeded with the mock's six items, so the UI runs with no
//! server (`BLYGGER_FAKE=1`). Local calls are instant; remote calls sleep to
//! simulate latency. Saves run the real status cycle: `Saving` immediately,
//! then after an 800 ms debounce and a ~350 ms "network" hop, `Synced`.
//!
//! Test hooks (not on the trait): [`FakeBackend::set_offline`] and
//! [`FakeBackend::trigger_conflict`]. The app binds them to ⌃⌥⌘O / ⌃⌥⌘C in
//! fake mode.
//!
//! This file holds the state, its seeding and the helpers features share.
//! Each feature's answers live in `fake/<feature>.rs` as inherent
//! `impl FakeBackend` methods named as the `Backend` trait's, beside its
//! sample data (`fake/<feature>_seed.rs`); build_forwarding.rs writes
//! `impl Backend for FakeBackend` to call them, and fails the build naming
//! any required method none of them writes.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use blyg_core::*;
use chrono::{Duration as ChronoDuration, Utc};

pub mod reading_seed;
// --- profiles ---
pub mod profile_seed;
// --- access-ai ---
pub mod access_ai_seed;
// --- studio 0.69 --- the Agentic feed's edition, the dictionary, Catch up's summary
pub mod studio069_seed;
// --- studio 0.71 --- generate on the blyg, its checkpoint
pub mod studio071_seed;
// --- contacts ---
pub mod contacts_seed;
// --- upkeep --- stale quotes, signals and activity log
pub mod upkeep_seed;
// --- quote refresh --- runs, settings, the editorial queue (studio 0.79)
pub mod quote_refresh_seed;
// --- discover --- the sample blygger.com directory
pub mod discover_seed;
// --- tangle --- `![[+ …]]` answered as studio 0.63 does
pub mod tangle_seed;
// --- background --- (studio 0.64's rules and "+N parts")
pub mod background_seed;
// --- maths ---
pub mod maths_seed;
// --- render --- studio 0.64.1 provenance, lazy quotes, comments
pub mod render_seed;
// --- title marks --- (studio 0.80)
pub mod title_marks_seed;

// The fake's `Backend` answers, one file per feature: inherent
// `impl FakeBackend` methods named as the trait's (build_forwarding.rs).
mod access_ai;
mod background;
mod browse;
mod clips; // --- video clips --- and impyrt sources (studio 0.81-0.83)
pub use clips::CLIP_POST;
mod contacts;
mod discover;
mod folders;
mod hoppers;
mod mentions;
mod nearby;
mod posts;
mod private; // --- private items ---
mod profiles;
mod quote_refresh; // --- quote refresh ---
mod reader_order;
mod reading;
mod render;
mod scratch;
mod settings;
mod shelf;
mod site;
mod studio069;
mod studio071;
mod subscriptions;
mod syndication;
mod trails;
mod trash; // --- trash ---
mod upkeep;

type Sink = Arc<dyn Fn(CoreEvent) + Send + Sync>;

pub const ORIGIN: &str = "https://blyg.example.com";

// --- full editor: one imported post, so a thread can quote it ---
const SAMPLE_SUB: &str = "sub-shoreline";
const SAMPLE_ORIGIN: &str = "https://notes.example.org/";
/// A quotable blyg item id (26 chars of the blyg alphabet).
pub const SAMPLE_QUOTE_ID: &str = "01j9t4r7c8m2q5v6w3x8y9z0ab";

fn sample_reading() -> ReadingItem {
    // A minute before Lin's harbour thread (seeded a day back at startup):
    // made on every call, it would otherwise share that thread's second on
    // some calls and not others, and the list order with it.
    let when = (Utc::now() - ChronoDuration::days(1) - ChronoDuration::minutes(1)).to_rfc3339();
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
    /// --- impyrt sources --- the sample blyg reads the names in an
    /// `impyrt` scope (studio 0.83); tests turn it off and on.
    names_sources: bool,
    /// --- impyrt sources --- names a save couldn't resolve, by item.
    unresolved: HashMap<LocalId, Vec<String>>,
    /// --- video clips --- the sample blyg's clip settings; `None` (the
    /// default, so the demo scenes stay as they were): a blyg before 0.81.
    clips: Option<blyg_core::video_clips::ClipSettings>,
    /// The Agentic feed has no edition yet (the feed is offered).
    no_edition: bool,
    /// Reading, subscriptions, mentions, site settings (see `fake/reading_seed.rs`).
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
    /// --- optimistic overlay --- Refuse every `delete_draft` (test
    /// hook), so the rollback path runs against a real `Err` from the
    /// trait rather than one a test handed the outcome handler.
    fail_deletes: bool,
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
    agentic: studio069_seed::AgenticState,
    // --- site --- the public site's settings (`blyg_core::site`).
    site: blyg_core::site::SiteConfig,
    // --- contacts --- the address book and what the blyg sent.
    book: contacts_seed::Book,
    // --- upkeep --- stale quotes refreshed, asked yet (`fake/upkeep_seed.rs`).
    upkeep: upkeep_seed::FakeUpkeep,
    // --- private items --- the notebook: each private post's history.
    private: private::Notebook,
    // --- trash --- the unsubscribe trash (studio 0.78), newest first.
    trash: trash::Bin,
    // --- quote refresh --- runs, settings and the queue (studio 0.79).
    quote_refresh: quote_refresh_seed::Seed,
}

pub struct FakeBackend {
    state: Arc<Mutex<State>>,
    generation: Arc<AtomicU64>,
    /// --- shelf sync --- How many times `shelf_state` has been asked.
    /// A real backend answers it out of the store, so what matters is who
    /// asks and how often, not what it says: `shelf_state_calls` lets a
    /// test count the asking where it is answered
    /// (`reading/sources_tests.rs`, the Reader's list header).
    shelf_state_calls: Arc<AtomicU64>,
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
                server_updated: Some(ago(age)),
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
        // --- private items --- the sample blyg's notebook starts empty, as
        // a blyg with no private posts does. Seeding one would add a row to
        // the sample list and move every test that counts or indexes it;
        // the wave that builds the Notebook screens seeds its own, with the
        // tests that read it. `publish_privately` fills this in a session.
        let private = private::Notebook::new();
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
                names_sources: false,
                unresolved: HashMap::new(),
                clips: None,
                no_edition: false,
                rd,
                // BLYGGER_FAKE_NO_READ=1: a server without the read extensions.
                read_ext: !crate::dev_flags::get().fake.no_read,
                discover_seen: discover_seed::seen_at(), // --- discover ---
                outdated: false,
                uploads: 0,
                fail_uploads: false,
                fail_deletes: false,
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
                dictionary: studio069_seed::dictionary(),   // --- dictionary ---
                dictionary_taught: Vec::new(),              // --- dictionary ---
                agentic: Default::default(),                // --- agentic writer ---
                site: fake_site(),                          // --- site ---
                book: Default::default(),                   // --- contacts ---
                upkeep: Default::default(),                 // --- upkeep ---
                private,                                    // --- private items ---
                trash: Default::default(),                  // --- trash ---
                quote_refresh: Default::default(),          // --- quote refresh ---
            })),
            generation: Arc::new(AtomicU64::new(0)),
            shelf_state_calls: Arc::new(AtomicU64::new(0)), // --- shelf sync ---
            timing,
            media_dir: media_cache_dir(),
            scratch_dir: blyg_core::scratch_media::dir(&blyg_core::config::data_dir()),
        }
        // --- private items --- BLYGGER_FAKE_NOTEBOOK=1: the sample blyg is
        // a notebook (`defaultVisibility: private`) with one private post in
        // it, so the Notebook screens can be seen and shot. Off by default,
        // so the sample list stays the length ~25 tests count on; the tests
        // for these screens publish privately through the backend instead.
        .notebook_if(crate::dev_flags::get().fake.notebook)
    }

    /// Seed the notebook: a draft of yours, published privately, through the
    /// path a publish takes. `on == false` leaves the sample blyg alone.
    fn notebook_if(self, on: bool) -> Self {
        if !on {
            return self;
        }
        {
            let mut st = self.lock();
            st.rd.settings.default_visibility = Some(blyg_core::Visibility::Private);
        }
        let id = self.insert(Kind::Fragment, private::SAMPLE_MD, Status::Draft);
        let _ = self.private_publish_now(&id, Some("first pass"));
        self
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

    /// Tests: make every `delete_draft` fail, or succeed again.
    #[cfg(test)]
    pub fn set_fail_deletes(&self, fail: bool) {
        self.lock().fail_deletes = fail;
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

    /// Tests: behave like a blyg that reads the sources an `impyrt` scope
    /// names (studio 0.83), or one before it.
    #[cfg(test)]
    pub fn set_names_impyrt_sources(&self, read: bool) {
        self.lock().names_sources = read;
    }

    /// Tests: names the last save of `id` couldn't resolve.
    #[cfg(test)]
    pub fn set_unresolved_sources(&self, id: &LocalId, names: &[&str]) {
        self.lock()
            .unresolved
            .insert(id.clone(), names.iter().map(|n| n.to_string()).collect());
    }

    /// Tests and the `clip-refused` scene: the clip settings this blyg
    /// serves (`None`: none).
    pub fn set_clip_settings(&self, s: Option<blyg_core::video_clips::ClipSettings>) {
        self.lock().clips = s;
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
            server_updated: None,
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
    /// A newer studio release than the sample blyg runs.
    #[cfg(test)]
    pub fn set_studio_latest(&self, latest: &str) {
        if let Some(u) = self.lock().site.update.as_mut() {
            u.latest = latest.into();
        }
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

    /// --- agentic driver --- Times "Regenerate now" was asked.
    #[cfg(test)]
    pub fn agentic_regenerations(&self) -> usize {
        self.lock().agentic.regenerations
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
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        _ => "bin",
    }
}

// `impl Backend for FakeBackend`, written by build_forwarding.rs: each
// method calls the inherent one of its name in its feature's file below.
include!(concat!(env!("OUT_DIR"), "/fake_forwarding.rs"));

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
        social_avatar: Some(true), // --- settings 0.78 ---
        theme: Some("auto".into()),
        custom_theme: Some(None),
        custom_theme_dark: Some(None),
        custom_theme_name: Some(String::new()),
        font: Some("book".into()),
        studio_theme: Some(String::new()), // --- studio theme ---
        feed_order: Some("pace-layered".into()),
        feed_orders: Some(core_feed_orders()),
        front_page: Some(String::new()),
        posts_path: Some("posts".into()),
        links_position: Some("left".into()),
        links_threads: Some(vec![]),
        links_external: Some(vec![]),
        links_collections: Some(true),
        links_opml: Some(true),
        links_blogroll: Some(false), // --- settings 0.78 ---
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

/// --- hoppers --- Each row's `hoppers` from the memberships.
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

/// The studio's `itemShowsResponses`: the item's choice, else the default.
fn shows_responses(mode: ResponsesMode, default: bool) -> bool {
    match mode {
        ResponsesMode::Default => default,
        ResponsesMode::Show => true,
        ResponsesMode::Hide => false,
    }
}

#[cfg(test)]
mod sample_html_tests;

#[cfg(test)]
mod tests;
