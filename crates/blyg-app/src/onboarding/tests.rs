//! Headless GPUI tests of onboarding and the tutorial: real keystrokes on
//! the test platform, the app's `SwitchBackend` in place, and a recording
//! backend standing in for the user's real blyg.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use blyg_core::config::MemoryTokenStore;
use blyg_core::*;
use gpui_kit::{Entity, Pixels, TestAppContext, VisualTestContext};

use super::FlowStep;
use super::steps::{self, Pick, Region, STEPS, TOURS};
use crate::app::MainView;
use crate::app::studio::webview::{FactoryGlobal, PreviewSurface};
use crate::connection::{Connection, Mode, SwitchBackend};
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

/// The user's "real" backend: a FakeBackend with one post of its own, and
/// a log of every call that reaches it.
struct Recording {
    inner: FakeBackend,
    calls: Mutex<Vec<&'static str>>,
}

impl Recording {
    fn new() -> Arc<Recording> {
        let inner = FakeBackend::with_timing(Timing::instant()).without_media_cache();
        inner
            .create_draft(Kind::Fragment, "Only on the real blyg: harbour gulls")
            .unwrap();
        Arc::new(Recording {
            inner,
            calls: Mutex::new(vec![]),
        })
    }
    fn rec(&self, name: &'static str) {
        self.calls.lock().unwrap().push(name);
    }
    fn take(&self) -> Vec<&'static str> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }
}

impl Backend for Recording {
    fn items(&self) -> Vec<Item> {
        self.rec("items");
        self.inner.items()
    }
    fn search(&self, q: &str) -> Vec<Item> {
        self.rec("search");
        self.inner.search(q)
    }
    // --- contacts ---
    fn contacts(&self) -> Vec<blyg_core::contacts::Contact> {
        self.inner.contacts()
    }
    fn refresh_contacts(&self) -> blyg_core::Result<()> {
        self.inner.refresh_contacts()
    }
    fn rewrites_handles(&self) -> bool {
        self.inner.rewrites_handles()
    }
    fn studio_version(&self) -> Option<String> {
        self.inner.studio_version()
    }
    fn reading_mentions(&self) -> Option<Vec<(SubId, RemoteId)>> {
        self.inner.reading_mentions()
    }
    fn reading_mentions_cached(&self) -> Option<Vec<(SubId, RemoteId)>> {
        self.inner.reading_mentions_cached()
    }
    fn page_title(&self, url: &str) -> Option<String> {
        self.inner.page_title(url) // --- capture ---
    }
    fn loose_facts(&self) -> blyg_core::loose::Facts {
        self.inner.loose_facts() // --- loose ends ---
    }
    fn item(&self, id: &LocalId) -> Option<Item> {
        self.rec("item");
        self.inner.item(id)
    }
    fn create_draft(&self, kind: Kind, md: &str) -> Result<LocalId> {
        self.rec("create_draft");
        self.inner.create_draft(kind, md)
    }
    fn save(&self, id: &LocalId, md: &str) -> Result<()> {
        self.rec("save");
        self.inner.save(id, md)
    }
    fn set_kind(&self, id: &LocalId, kind: Kind) -> Result<()> {
        self.rec("set_kind");
        self.inner.set_kind(id, kind)
    }
    fn save_with_provenance(
        &self,
        id: &LocalId,
        md: &str,
        scopes: &[Option<ScopeProvenance>],
    ) -> Result<()> {
        self.rec("save_with_provenance");
        self.inner.save_with_provenance(id, md, scopes)
    }
    fn sync_status(&self) -> SyncStatus {
        self.rec("sync_status");
        self.inner.sync_status()
    }
    fn base_url(&self) -> Option<String> {
        self.rec("base_url");
        self.inner.base_url()
    }
    fn set_event_sink(&self, sink: Box<dyn Fn(CoreEvent) + Send + Sync>) {
        self.rec("set_event_sink");
        self.inner.set_event_sink(sink)
    }
    fn resolve_conflict(&self, id: &LocalId, how: Resolution) -> Result<()> {
        self.rec("resolve_conflict");
        self.inner.resolve_conflict(id, how)
    }
    fn reading(&self) -> Vec<ReadingItem> {
        self.rec("reading");
        self.inner.reading()
    }
    fn subscriptions(&self) -> Vec<Subscription> {
        self.rec("subscriptions");
        self.inner.subscriptions()
    }
    fn create_scratch(&self, kind: Kind, md: &str) -> Result<LocalId> {
        self.rec("create_scratch");
        self.inner.create_scratch(kind, md)
    }
    fn promote(&self, id: &LocalId, to: Promote) -> Result<Promoted> {
        self.rec("promote");
        self.inner.promote(id, to)
    }
    fn publish(&self, id: &LocalId, note: Option<&str>) -> Result<PublishOutcome> {
        self.rec("publish");
        self.inner.publish(id, note)
    }
    fn withdraw(&self, id: &LocalId, note: Option<&str>) -> Result<u32> {
        self.rec("withdraw");
        self.inner.withdraw(id, note)
    }
    fn pin(&self, id: &LocalId, v: u32) -> Result<()> {
        self.rec("pin");
        self.inner.pin(id, v)
    }
    fn versions(&self, id: &LocalId) -> Result<Vec<Version>> {
        self.rec("versions");
        self.inner.versions(id)
    }
    fn restore(&self, id: &LocalId, v: u32) -> Result<()> {
        self.rec("restore");
        self.inner.restore(id, v)
    }
    fn delete_draft(&self, id: &LocalId) -> Result<()> {
        self.rec("delete_draft");
        self.inner.delete_draft(id)
    }
    fn upload_media(
        &self,
        bytes: Vec<u8>,
        mime: &str,
        item: Option<&LocalId>,
        alt: Option<&str>,
    ) -> Result<MediaRef> {
        self.rec("upload_media");
        self.inner.upload_media(bytes, mime, item, alt)
    }
    fn fork(&self, of: &RemoteRef) -> Result<LocalId> {
        self.rec("fork");
        self.inner.fork(of)
    }
    fn set_responses(&self, id: &LocalId, mode: ResponsesMode) -> Result<bool> {
        self.rec("set_responses");
        self.inner.set_responses(id, mode)
    }
    fn set_highlight(&self, id: &LocalId, mode: HighlightMode) -> Result<bool> {
        self.rec("set_highlight");
        self.inner.set_highlight(id, mode)
    }
    fn sync_now(&self) -> Result<()> {
        self.rec("sync_now");
        self.inner.sync_now()
    }
    fn preview_subscription(&self, url: &str) -> Result<SubscribePreview> {
        self.rec("preview_subscription");
        self.inner.preview_subscription(url)
    }
    fn subscribe(&self, url: &str, title: Option<&str>) -> Result<Subscription> {
        self.rec("subscribe");
        self.inner.subscribe(url, title)
    }
    fn unsubscribe(&self, sub: &SubId) -> Result<()> {
        self.rec("unsubscribe");
        self.inner.unsubscribe(sub)
    }
    fn set_subscription(&self, sub: &SubId, b: Option<bool>, t: Option<&str>) -> Result<()> {
        self.rec("set_subscription");
        self.inner.set_subscription(sub, b, t)
    }
    fn pause_subscription(&self, sub: &SubId, paused: bool) -> Result<()> {
        self.rec("pause_subscription");
        self.inner.pause_subscription(sub, paused)
    }
    fn signal(&self, sub: &SubId, id: &RemoteId, thumb: Option<i8>) -> Result<()> {
        self.rec("signal");
        self.inner.signal(sub, id, thumb)
    }
    fn mentions(&self) -> Result<Vec<Mention>> {
        self.rec("mentions");
        self.inner.mentions()
    }
    fn set_mention_hidden(&self, id: &str, hidden: bool) -> Result<()> {
        self.rec("set_mention_hidden");
        self.inner.set_mention_hidden(id, hidden)
    }
    fn settings(&self) -> Result<Settings> {
        self.rec("settings");
        self.inner.settings()
    }
    fn save_settings(&self, s: &Settings) -> Result<()> {
        self.rec("save_settings");
        self.inner.save_settings(s)
    }
    fn read_extensions_available(&self) -> bool {
        self.rec("read_extensions_available");
        self.inner.read_extensions_available()
    }
    fn provenance_available(&self) -> bool {
        self.rec("provenance_available");
        self.inner.provenance_available()
    }
    fn generate_on_blyg(
        &self,
        id: &LocalId,
        scope: u32,
        proceed: bool,
    ) -> blyg_core::Result<blyg_core::generate::GenerateOutcome> {
        self.rec("generate_on_blyg");
        self.inner.generate_on_blyg(id, scope, proceed)
    }
    fn tracked_tk_provenance(
        &self,
        id: &LocalId,
    ) -> Option<(String, Vec<Option<ScopeProvenance>>)> {
        self.rec("tracked_tk_provenance");
        self.inner.tracked_tk_provenance(id)
    }
    fn refresh_subscriptions(&self) -> Result<()> {
        self.rec("refresh_subscriptions");
        self.inner.refresh_subscriptions()
    }
    fn mark_read(&self, sub: &SubId, id: &RemoteId) -> Result<()> {
        self.rec("mark_read");
        self.inner.mark_read(sub, id)
    }
    fn set_read(&self, rows: &[(SubId, RemoteId)], read: bool) -> Result<usize> {
        self.rec("set_read");
        self.inner.set_read(rows, read)
    }
    fn server_outdated(&self) -> bool {
        self.rec("server_outdated");
        self.inner.server_outdated()
    }
    fn read_state_sync(&self) -> bool {
        self.rec("read_state_sync");
        self.inner.read_state_sync()
    }
    fn shelf(&self) -> Vec<LocalId> {
        self.rec("shelf");
        self.inner.shelf()
    }
    fn shelf_entries(&self) -> Vec<blyg_core::shelf::Entry> {
        self.rec("shelf_entries");
        self.inner.shelf_entries()
    }
    fn shelf_state(&self) -> blyg_core::shelf::SyncState {
        self.rec("shelf_state");
        self.inner.shelf_state()
    }
    fn clear_browse(&self, trail: Option<&str>) -> Result<()> {
        self.rec("clear_browse");
        self.inner.clear_browse(trail)
    }
    fn background_set(&self) -> Option<blyg_core::background::BackgroundSet> {
        self.rec("background_set");
        self.inner.background_set()
    }
    fn conflict_texts(&self, id: &LocalId) -> Option<(String, String)> {
        self.rec("conflict_texts");
        self.inner.conflict_texts(id)
    }
    fn put_nearby_vectors(
        &self,
        model: &str,
        docs: &[String],
        rows: &[blyg_core::nearby::NearbyVector],
    ) -> Result<()> {
        self.rec("put_nearby_vectors");
        self.inner.put_nearby_vectors(model, docs, rows)
    }
    fn retain_nearby_vectors(
        &self,
        model: &str,
        keep: &std::collections::HashSet<String>,
    ) -> Result<()> {
        self.rec("retain_nearby_vectors");
        self.inner.retain_nearby_vectors(model, keep)
    }
}

struct Env<'a> {
    view: Entity<MainView>,
    real: Arc<Recording>,
    switch: Arc<SwitchBackend>,
    dir: tempfile::TempDir,
    cx: &'a mut VisualTestContext,
}

/// The window as main.rs builds it: a `SwitchBackend` over the "real"
/// backend in the `Connection` global, with a data dir for `state.json`.
fn setup<'a>(cx: &'a mut TestAppContext, config: &str, onboarded: bool) -> Env<'a> {
    setup_mode(cx, config, onboarded, Mode::Fake)
}

fn setup_mode<'a>(
    cx: &'a mut TestAppContext,
    config: &str,
    onboarded: bool,
    mode: Mode,
) -> Env<'a> {
    // This version already seen: no what's-new card.
    let seen = onboarded.then_some(env!("CARGO_PKG_VERSION"));
    setup_full(cx, config, seen, mode, false)
}

/// Whether a tour test runs the tour's sample extensions (the bundled
/// ones, as this test binary's children; see `extensions::test_launch`).
/// They are four processes per test: only the tests whose steps show them
/// run them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Samples {
    Run,
    /// The tour on the UI alone: no extension processes.
    Without,
}

/// The tours whose steps show the sample extensions (the notes drawer, the
/// reading slots, cross-post sites in the Publish sheet, the palette).
fn samples_for(tour: &str) -> Samples {
    match tour {
        "writing" | "ai" | "lineage" | "blyg" => Samples::Without,
        _ => Samples::Run,
    }
}

/// An onboarded, connected window for a tour test.
fn setup_tour<'a>(cx: &'a mut TestAppContext, samples: Samples) -> Env<'a> {
    setup_full(
        cx,
        CONNECTED,
        Some(env!("CARGO_PKG_VERSION")),
        Mode::Fake,
        samples == Samples::Run,
    )
}

/// Show the tutorial and, with `samples`, wait for its sample extensions.
fn show_tutorial(e: &mut Env, samples: Samples) {
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    if samples == Samples::Run {
        tour_extensions_ready(e);
    }
}

/// `seen`: onboarded, having last launched that version.
fn setup_full<'a>(
    cx: &'a mut TestAppContext,
    config: &str,
    seen: Option<&str>,
    mode: Mode,
    extensions: bool,
) -> Env<'a> {
    let dir = tempfile::tempdir().unwrap();
    if let Some(seen) = seen {
        state::AppState::update(dir.path(), |s| {
            s.onboarded = true;
            s.seen_version = Some(seen.into());
        })
        .unwrap();
    }
    if extensions {
        let launch = crate::app::extensions::test_launch(dir.path().join("ext-data"));
        cx.update(|cx| cx.set_global(launch));
    }
    let real = Recording::new();
    let switch = SwitchBackend::new(real.clone(), mode);
    let config = config.to_string();
    let prefs = Prefs::from_config(ConfigStore::in_memory(&config).config());
    let data_dir = dir.path().to_path_buf();
    let sw = switch.clone();
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(&config),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
        cx.set_global(Connection {
            switch: sw,
            data_dir,
            verify: |_, _| Ok(1),
        });
    });
    let backend: Arc<dyn Backend> = switch.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(backend, None, prefs, std::time::Instant::now(), window, cx)
    });
    cx.run_until_parked();
    Env {
        view,
        real,
        switch,
        dir,
        cx,
    }
}

fn config_text(cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| {
        crate::settings::get(cx)
            .store
            .text()
            .unwrap_or_default()
            .to_string()
    })
}

fn flow_step(e: &mut Env) -> Option<FlowStep> {
    e.view
        .read_with(e.cx, |v, _| v.onboarding.flow.as_ref().map(|f| f.step))
}

fn tour_step(e: &mut Env) -> Option<&'static str> {
    e.view.read_with(e.cx, |v, _| {
        v.onboarding.tutorial.as_ref().map(|t| STEPS[t.step].id)
    })
}

fn tour_pick(e: &mut Env) -> Option<Pick> {
    e.view
        .read_with(e.cx, |v, _| v.onboarding.tutorial.as_ref().map(|t| t.pick))
}

fn chooser_up(e: &mut Env) -> bool {
    e.view.read_with(e.cx, |v, _| {
        v.onboarding.tutorial.as_ref().is_some_and(|t| t.chooser)
    })
}

/// Where the running tour is: (its card, its length).
fn tour_pos(e: &mut Env) -> (usize, usize) {
    e.view.read_with(e.cx, |v, _| {
        let t = v.onboarding.tutorial.as_ref().expect("a tour");
        (t.pos, t.run.len())
    })
}

/// Let a step's ✓ pause run out.
fn settle(e: &mut Env) {
    e.cx.executor().advance_clock(Duration::from_secs(4));
    e.cx.run_until_parked();
}

fn real_is_back(e: &Env) -> bool {
    let cur = e.switch.current();
    std::ptr::addr_eq(Arc::as_ptr(&cur), Arc::as_ptr(&e.real))
}

/// Run the window until `done`: the tour's extensions answer from other
/// processes, in real time.
fn wait(e: &mut Env, what: &str, mut done: impl FnMut(&mut Env) -> bool) {
    crate::test_wait::poll(what, || {
        e.cx.run_until_parked();
        e.view
            .update_in(e.cx, |v, window, cx| v.ext_pump(window, cx));
        e.cx.update(|window, _| window.refresh());
        e.cx.run_until_parked();
        done(e)
    });
}

/// The tour's sample extensions are up: both notes folders listed and the
/// reading slots running.
fn tour_extensions_ready(e: &mut Env) {
    wait(e, "the tour's sample extensions", |e| {
        e.view.read_with(e.cx, |v, _| {
            let slots = v
                .ext
                .host
                .as_ref()
                .map(|h| h.entry_slots().len())
                .unwrap_or(0);
            v.ext_tour_on() && v.ext_libraries().len() >= 2 && slots >= 2
        })
    });
}

fn in_reader(e: &mut Env) -> bool {
    e.view.read_with(e.cx, |v, _| {
        v.reading.mode == crate::app::reading::stream_vm::ReadMode::Reader && v.reading.sources_open
    })
}

fn drawn(e: &mut Env, sel: &'static str) -> bool {
    e.cx.debug_bounds(sel).is_some()
}

fn wait_drawn(e: &mut Env, step: &str, sel: &'static str) {
    wait(e, &format!("{step}: {sel} on screen"), |e| drawn(e, sel));
}

#[gpui_kit::test]
fn first_launch_without_a_blyg_shows_onboarding(cx: &mut TestAppContext) {
    let mut e = setup(cx, "# fresh\n", false);
    assert_eq!(flow_step(&mut e), Some(FlowStep::Welcome));
    assert!(
        e.view.read_with(e.cx, |v, _| !v.sheet.is_open()),
        "the Connect sheet waits for its step"
    );
    // ⏎ goes on to "Connect your blyg"; ⏎ there opens the existing sheet.
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert_eq!(flow_step(&mut e), Some(FlowStep::Connect));
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert!(
        e.view
            .read_with(e.cx, |v, _| v.sheet.is::<crate::app::ConnectSheet>())
    );
    // esc on the sheet comes back to the step.
    e.cx.simulate_keystrokes("escape");
    e.cx.run_until_parked();
    assert_eq!(flow_step(&mut e), Some(FlowStep::Connect));
    assert!(e.view.read_with(e.cx, |v, _| !v.sheet.is_open()));
}

#[gpui_kit::test]
fn connected_but_never_onboarded_skips_onboarding(cx: &mut TestAppContext) {
    // Set up before onboarding existed: don't make them walk through it.
    let mut e = setup(cx, CONNECTED, false);
    assert_eq!(flow_step(&mut e), None);
}

#[gpui_kit::test]
fn onboarded_and_connected_launches_straight_in(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    assert_eq!(flow_step(&mut e), None);
    assert_eq!(tour_step(&mut e), None);
}

#[gpui_kit::test]
fn skip_lands_in_the_app(cx: &mut TestAppContext) {
    let mut e = setup_mode(cx, "# fresh\n", false, Mode::Disconnected);
    assert_eq!(flow_step(&mut e), Some(FlowStep::Welcome));
    e.cx.simulate_keystrokes("escape");
    e.cx.run_until_parked();
    assert_eq!(flow_step(&mut e), None);
    assert_eq!(tour_step(&mut e), None);
    assert!(state::AppState::load(e.dir.path()).onboarded, "remembered");
    assert!(
        !config_text(e.cx).contains("onboard"),
        "app state, not config"
    );
    // The omnibar has the keyboard: typing filters.
    e.cx.simulate_input("harbour");
    e.cx.run_until_parked();
    // (the seed's Harbour Road post and the real backend's own)
    assert_eq!(e.view.read_with(e.cx, |v, _| v.list.results().len()), 2);
}

#[gpui_kit::test]
fn sample_data_runs_the_session_on_the_fake(cx: &mut TestAppContext) {
    let mut e = setup_mode(cx, "# fresh\n", false, Mode::Disconnected);
    e.cx.simulate_keystrokes("enter");
    e.cx.simulate_keystrokes("s");
    e.cx.run_until_parked();
    assert_eq!(flow_step(&mut e), Some(FlowStep::Ai));
    assert!(!real_is_back(&e), "the switch holds sample data");
    assert_eq!(e.switch.mode(), Mode::Fake);
    assert!(e.view.read_with(e.cx, |v, _| v.list.results().len() >= 6));
    assert!(!config_text(e.cx).contains("blyg-url"));
}

#[gpui_kit::test]
fn buttons_or_keyboard_writes_the_config(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    // Straight to the step (as "Show onboarding again" would get there).
    e.view.update_in(e.cx, |v, window, cx| {
        v.open_onboarding(FlowStep::Buttons, window, cx)
    });
    e.cx.run_until_parked();
    assert_eq!(flow_step(&mut e), Some(FlowStep::Buttons));
    e.cx.simulate_keystrokes("2");
    e.cx.run_until_parked();
    assert!(
        config_text(e.cx).contains("show-buttons = false"),
        "{}",
        config_text(e.cx)
    );
    assert_eq!(flow_step(&mut e), Some(FlowStep::Tutorial));
    // Back, and choose buttons: the same line is rewritten in place.
    e.cx.simulate_keystrokes("left 1");
    e.cx.run_until_parked();
    let text = config_text(e.cx);
    assert!(text.contains("show-buttons = true"), "{text}");
    assert_eq!(text.matches("show-buttons").count(), 1, "{text}");
    // ⏎ on the last step starts the quick tour.
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert_eq!(tour_step(&mut e), Some("search"));
    assert_eq!(tour_pick(&mut e), Some(Pick::Quick));
    assert!(!chooser_up(&mut e));
    assert!(state::AppState::load(e.dir.path()).onboarded);
}

/// "Take the tour?" is the chooser: 1–9 start a feature tour.
#[gpui_kit::test]
fn the_onboarding_card_offers_the_feature_tours(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    e.view.update_in(e.cx, |v, window, cx| {
        v.open_onboarding(FlowStep::Tutorial, window, cx)
    });
    e.cx.run_until_parked();
    assert!(drawn(&mut e, "tour-quick") && drawn(&mut e, "tour-workspace"));
    e.cx.simulate_keystrokes("2");
    e.cx.run_until_parked();
    assert_eq!(flow_step(&mut e), None);
    assert_eq!(tour_pick(&mut e), Some(Pick::Feature(1)));
    assert_eq!(tour_step(&mut e), Some(TOURS[1].steps[0]));
}

#[gpui_kit::test]
fn tutorial_steps_advance_on_their_key_only(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    // The chooser: the step under it waits for a pick.
    assert!(chooser_up(&mut e));
    e.cx.simulate_keystrokes("down");
    settle(&mut e);
    assert!(!tour_done(&mut e), "no step while the chooser is up");
    // 1: Writing.
    e.cx.simulate_keystrokes("1");
    e.cx.run_until_parked();
    assert!(!chooser_up(&mut e));
    assert_eq!(tour_pick(&mut e), Some(Pick::Feature(0)));
    assert_eq!(tour_step(&mut e), Some("search"));

    // ⌃⌘T isn't this step's key.
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-t"));
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("search"));
    // ↓ is.
    e.cx.simulate_keystrokes("down");
    e.cx.run_until_parked();
    assert!(
        e.view
            .read_with(e.cx, |v, _| v.onboarding.tutorial.as_ref().unwrap().done)
    );
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("create"));

    // ⏎ with no match creates the seeded draft (in the sample data).
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-t"));
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("create"));
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    let (cur, fake) = e
        .view
        .read_with(e.cx, |v, _| (v.current.clone(), v.fake.clone()));
    assert!(cur.unwrap().content_md.starts_with("tide pools"));
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("new"));

    // ⌘N opens the empty editor; the step stays for a look, then Next.
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-n"));
    settle(&mut e);
    assert!(tour_done(&mut e));
    assert_eq!(tour_step(&mut e), Some("new"), "it stays");
    e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-right"));
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("autosave"));

    // Typing advances "Just write"; ↓ doesn't.
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-l down"));
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("autosave"));
    let autosave = STEPS.iter().position(|s| s.id == "autosave").unwrap();
    e.view.update_in(e.cx, |v, window, cx| {
        v.tutorial_enter(autosave, window, cx);
    });
    e.cx.simulate_input(" at low tide");
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("kinds"));
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-t"));
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("full-editor"), "Writing's next");

    // Quick capture is in its own tour; entering it there runs that tour.
    enter(&mut e, "capture");
    assert_eq!(tour_pick(&mut e), Some(Pick::Feature(5)));
    // The scratch note is in the tutorial's fake; ⌘D makes it a draft.
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-d"));
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("capture-link"));
    let fake = fake.expect("the tutorial's fake");
    assert!(
        fake.items()
            .iter()
            .any(|i| i.content_md.contains("quick capture") && i.status == Status::Draft)
    );

    // Next and Back work at any time.
    e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-right"));
    e.cx.run_until_parked();
    assert_eq!(tour_step(&mut e), Some("notes"));
    e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-left"));
    e.cx.run_until_parked();
    assert_eq!(tour_step(&mut e), Some("capture-link"));
}

#[gpui_kit::test]
fn tutorial_ring_never_draws_over_a_picker(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    let quotes = STEPS.iter().position(|s| s.id == "quotes").unwrap();
    e.view.update_in(e.cx, |v, window, cx| {
        v.tutorial_enter(quotes, window, cx);
    });
    settle(&mut e);
    let region = STEPS[quotes].region;
    let ring = |e: &mut Env| {
        e.view
            .update_in(e.cx, |v, window, cx| v.tutorial_ring(region, window, cx))
    };
    assert!(ring(&mut e).is_some(), "the editor is ringed before ⌘K");
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-k"));
    e.cx.run_until_parked();
    assert!(e.view.read_with(e.cx, |v, _| v.reading.sheet.is_some()));
    assert_eq!(ring(&mut e), None, "the picker covers the editor");
}

fn enter(e: &mut Env, id: &str) -> usize {
    let i = STEPS
        .iter()
        .position(|s| s.id == id)
        .unwrap_or_else(|| panic!("no step {id}"));
    e.view
        .update_in(e.cx, |v, window, cx| v.tutorial_enter(i, window, cx));
    e.cx.run_until_parked();
    i
}

fn ring_now(e: &mut Env, region: Region) -> Option<(f32, f32, f32, f32)> {
    e.view
        .update_in(e.cx, |v, window, cx| v.tutorial_ring(region, window, cx))
}

/// The regions worked out from the bars' heights are where the bars are, at
/// any size of the interface's text (HIG 01:A17).
#[gpui_kit::test]
fn the_tours_rings_follow_the_bars_at_larger_text(cx: &mut TestAppContext) {
    let mut e = setup_tour(cx, Samples::Without);
    show_tutorial(&mut e, Samples::Without);
    for percent in [100., 150., 200.] {
        let scale = crate::type_scale::UiScale::from_percent(percent);
        e.view
            .update_in(e.cx, |v, window, cx| v.set_ui_scale(scale, window, cx));
        for (step, region, bar, whole) in [
            ("search", Region::Omnibar, "omnibar", true),
            ("search", Region::Counter, "status", false),
            ("opml", Region::ScreenHeader, "screen-header", true),
            ("browser", Region::BrowserChrome, "chrome-bar", false),
            // --- 0.37.0 --- the toolbar step rings the toolbar (it rang the
            // editor), whatever region the step names: --- 0.39 scenes ---
            // its groups' grounds, all three.
            (
                "toolbar-groups",
                STEPS[steps::index("toolbar-groups").unwrap()].region,
                "tb-group-",
                true,
            ),
        ] {
            enter(&mut e, step);
            settle(&mut e);
            let place = e
                .view
                .update_in(e.cx, |v, window, _| v.tutorial_region(region, window));
            let (_, y, w, h) =
                place.unwrap_or_else(|| panic!("{region:?} is nowhere at {percent}%"));
            let b = match bar.strip_suffix('-') {
                // The groups' grounds, together.
                Some(_) => (0..crate::app::toolbar::GROUP_NAMES.len())
                    .filter_map(|g| e.cx.debug_bounds(format!("{bar}{g}").leak()))
                    .reduce(|a, b| a.union(&b)),
                None => e.cx.debug_bounds(bar),
            };
            let b = b.expect("the bar");
            let near = |a: f32, b: Pixels| (a - f32::from(b)).abs() < 1.;
            assert!(
                near(y, b.top()) && near(h, b.size.height) && (!whole || near(w, b.size.width)),
                "{region:?} at {percent}%: ring {y} {w}×{h}, {bar} {b:?}"
            );
        }
    }
}

/// --- 0.39 scenes --- The toolbar step's ring goes round the three groups'
/// grounds (it stopped at Publish's right edge, the last group's ground
/// about 10 pt past it), and it is the one ring: the button ring the
/// step's `button` draws elsewhere would ring Publish inside it, and stood
/// out past the short ring's edge.
#[gpui_kit::test]
fn the_toolbar_steps_one_ring_holds_every_group(cx: &mut TestAppContext) {
    let mut e = setup_tour(cx, Samples::Without);
    show_tutorial(&mut e, Samples::Without);
    for (w, percent) in [(1100., 100.), (1400., 100.), (1600., 150.)] {
        e.cx.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(800.)));
        let scale = crate::type_scale::UiScale::from_percent(percent);
        e.view
            .update_in(e.cx, |v, window, cx| v.set_ui_scale(scale, window, cx));
        enter(&mut e, "toolbar-groups");
        settle(&mut e);
        e.cx.update(|window, _| window.refresh());
        e.cx.run_until_parked();
        let (x, y, rw, rh) = ring_now(&mut e, Region::Toolbar)
            .unwrap_or_else(|| panic!("no ring at {w} pt, {percent}%"));
        let mut groups = 0;
        for g in 0..crate::app::toolbar::GROUP_NAMES.len() {
            let sel: &'static str = format!("tb-group-{g}").leak();
            let Some(b) = e.cx.debug_bounds(sel) else {
                continue;
            };
            groups += 1;
            let inside = f32::from(b.left()) >= x - 0.5
                && f32::from(b.right()) <= x + rw + 0.5
                && f32::from(b.top()) >= y - 0.5
                && f32::from(b.bottom()) <= y + rh + 0.5;
            assert!(
                inside,
                "{w} pt, {percent}%: {sel} {b:?} is outside the ring ({x}, {y}) {rw}×{rh}"
            );
        }
        assert!(groups >= 2, "{w} pt: the toolbar's groups are drawn");
        assert!(
            e.cx.debug_bounds("tutorial-toolbar").is_none(),
            "{w} pt, {percent}%: a second ring, round Publish"
        );
        assert!(e.cx.debug_bounds("tutorial-ring").is_some(), "the ring");
    }
}

fn tour_done(e: &mut Env) -> bool {
    e.view.read_with(e.cx, |v, _| {
        v.onboarding.tutorial.as_ref().is_some_and(|t| t.done)
    })
}

/// Do what step `id` asks, the way the user would (keys where there are
/// keys; the click's own call for a click).
fn do_step(e: &mut Env, id: &str) {
    match id {
        "search" => e.cx.simulate_keystrokes("down"),
        "create" => e.cx.simulate_keystrokes("enter"),
        "autosave" => e.cx.simulate_input(" at dusk"),
        "kinds" => e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-t")),
        "capture" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-d")),
        "publish" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter")),
        // --- 0.37.0 --- the toolbar's prominent Publish, by its key.
        "toolbar-groups" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter")),
        "publish-note" => e.cx.simulate_keystrokes("enter"),
        // --- 0.30.0 --- Notebook mode: ⌘⏎ opens the publish sheet.
        "notebook" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter")),
        "agentic-driver" => {
            e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-e"))
        }
        // --- 0.27.0 --- ⌘⏎, then the publish sheet's ⏎: the confirm step.
        "tangle" => {
            e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter"));
            e.cx.run_until_parked();
            e.cx.simulate_keystrokes("enter");
        }
        "maths" => e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-m")),
        // --- 0.33.0 --- Format › Formatting Buttons (no key).
        "format-row" => {
            e.cx.dispatch_action(crate::app::format::row::ToggleFormatRow)
        }
        "parts" => e.cx.simulate_keystrokes("p"),
        "full-editor" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-3")),
        "write-view" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-1")),
        "tk" => e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g")),
        // --- studio 0.71 --- ⌃⌘G on the tour's blyg, once the gap has
        // reached it: the checkpoint sheet.
        "tk-checkpoint" => {
            gap_on_the_tours_blyg(e);
            e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
            crate::test_wait::poll("the checkpoint sheet", || {
                e.cx.executor().advance_clock(Duration::from_millis(500));
                e.cx.run_until_parked();
                checkpoint_heading(e).is_some()
            });
        }
        "shorten" => {
            e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-shift-cmd-g"))
        }
        "versions" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-y")),
        "quotes" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-k")),
        // The Post menu's item (Windows has no key for it).
        "discard" => e.cx.dispatch_action(crate::app::discard::DiscardChanges),
        "own-post" => e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-r")),
        "shelf" => e.cx.dispatch_action(crate::app::shelf::ToggleShelf),
        // --- lineage ---
        "lineage-writing" => e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-j")),
        "neighbourhood" => e.cx.simulate_keystrokes("-"),
        // --- hover cards --- the pointer resting on the sample's quote (what
        // the delay ends in; a pointer can't rest headless).
        "hover-cards" => e.view.update(e.cx, |v, cx| {
            let text = v.editor.read(cx).value().to_string();
            let d = crate::app::hover_card::directives(&text)
                .into_iter()
                .next()
                .expect("the sample quotes a post");
            v.hover_show(d, cx)
        }),
        // --- flow ---
        "palette" => e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-p")),
        "focus" => {
            e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-f"))
        }
        "serendipity" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-n")),
        // --- tangles ---
        "trails" => e.cx.simulate_keystrokes("t"),
        // --- studio parity (0.19.0) --- menu items (no keys).
        "site" | "studio-theme" => e.cx.dispatch_action(crate::app::site::ShowSite),
        "contacts-book" => {
            e.cx.dispatch_action(crate::app::reading::contacts::ShowContacts)
        }
        "stale-quotes" | "stale-needs-you" | "stale-refs" => {
            e.cx.dispatch_action(crate::app::upkeep::ShowStaleQuotes)
        }
        "client-access" | "grants-renew" => {
            e.cx.dispatch_action(crate::app::access::ShowClientAccess)
        }
        // --- 0.41.0 --- Post › Scan Text… (no key); its file panel waits.
        "scan-text" => e.cx.dispatch_action(crate::app::edit::scan_text::ScanText),
        "interface-size" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-,")), // --- 0.35.0 ---
        // --- 0.36.0 --- the find bar, the moved keys, undo, the Settings window.
        "find-bar" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-f")),
        "moved-keys" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-b")),
        "undo-commands" => {
            e.cx.simulate_keystrokes("shift-r");
            e.cx.run_until_parked();
            e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-z"));
        }
        "settings-window" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-,")),
        // --- 0.37.0 --- the theme pairs: Settings, where ☾ Dark names them.
        "theme-pairs" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-,")),
        // --- 0.38.0 --- the studio's words: the palette finds the old ones.
        "studio-words" => e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-p")),
        "quote-tray" => e.cx.simulate_keystrokes("q"),
        "split-view" => {
            e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-enter"))
        }
        "nearby" => e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-u")), // --- nearby ---
        // --- capture ---
        "loose-ends" | "capture-link" => e.cx.simulate_keystrokes("enter"),
        "contacts" => e.cx.simulate_input("@"),
        "mentions" => e.cx.simulate_input("@"),
        "stream" | "generated" => e.cx.simulate_keystrokes("enter"),
        "echoed-quote" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter")),
        "original" => e.view.update_in(e.cx, |v, window, cx| {
            let origin = v
                .reading
                .rows
                .iter()
                .find(|r| r.remote_id == steps::QUOTED)
                .map(|r| r.origin.clone())
                .expect("the quoted post is held");
            v.open_original(origin, steps::QUOTED.into(), Some(1), window, cx)
        }),
        "lineage" => e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-j")),
        "ring" => e.cx.simulate_keystrokes("space"),
        "catch-up" => e.cx.simulate_keystrokes("shift-c"), // --- catch up ---
        // --- 0.24.0 --- `b`; the chip's and the source's own calls; the
        // Discover menu item.
        "background" => e.cx.simulate_keystrokes("b"),
        "shelf-add" => e.view.update(e.cx, |v, cx| {
            let key = v
                .reading
                .rows
                .iter()
                .find(|r| r.remote_id == steps::SHELVED)
                .map(crate::app::reading::vm::key)
                .expect("the sample post is held");
            v.toggle_reading_shelf(key, cx)
        }),
        // --- 0.26.0 --- a click on On (the chip's own call).
        "quiet-writing" => e.view.update(e.cx, |v, cx| {
            v.set_quiet_writing(true, cx);
        }),
        // A click on ⋯ More (the chip's own call, at the chip).
        "more-menu" => e.view.update(e.cx, |v, cx| {
            let at = v
                .onboarding
                .more_chip
                .get()
                .expect("the chip is drawn")
                .bottom_left();
            v.open_source_menu(
                crate::app::reading::sources::MenuTarget::PostMore,
                at,
                false,
                cx,
            )
        }),
        "mentions-feed" => e.view.update(e.cx, |v, cx| {
            v.select_source(crate::app::reading::sources_vm::Source::Mentions, cx)
        }),
        // --- 0.28.0 --- clicks on Chronological and on Raw (their own calls).
        "feed-order" => e.view.update(e.cx, |v, cx| {
            v.set_reader_order(blyg_core::order::ReaderOrder::Newest, cx)
        }),
        "raw-tab" => e.view.update(e.cx, |v, cx| {
            v.select_source(
                crate::app::reading::sources_vm::Source::Smart(
                    crate::app::reading::sources_vm::Smart::Raw,
                ),
                cx,
            )
        }),
        // --- studio 0.71 --- a click on the selected card's date.
        "count-read" => {
            let at = crate::test_wait::still(e.cx, "stream-date-0");
            e.cx.simulate_click(at.center(), gpui_kit::Modifiers::none());
        }
        "agentic-edition" => e.view.update(e.cx, |v, cx| {
            v.select_source(
                crate::app::reading::sources_vm::Source::Smart(
                    crate::app::reading::sources_vm::Smart::Agentic,
                ),
                cx,
            )
        }),
        // --- agentic writer --- ⌥⌘E (the tutorial's provider answers).
        "agentic-write" => e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-e")),
        "shelf-lens" => e.view.update(e.cx, |v, cx| {
            v.select_source(
                crate::app::reading::sources_vm::Source::Smart(
                    crate::app::reading::sources_vm::Smart::Shelf,
                ),
                cx,
            )
        }),
        "discover" => {
            e.cx.dispatch_action(crate::app::reading::discover::ShowDiscover)
        }
        "reader" | "author-site" => e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-2")),
        "copies-elsewhere" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-y")),
        "side-dock" => {
            e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-n"))
        }
        "notes" => {
            e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-n"))
        }
        "browser" => e.cx.simulate_keystrokes("escape"),
        // --- browser on Windows --- its key hides the pane (and brings it
        // back): ⇧⌘B, Ctrl+Shift+B on Windows.
        "browser-windows" => {
            e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-b"))
        }
        "new" => e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-n")),
        // A click on Import OPML… (the chip's own call).
        "opml" => e
            .view
            .update_in(e.cx, |v, window, cx| v.opml_pick(window, cx)),
        // --- 0.33.0 --- a click on the trashed sample source's Restore.
        "trash" => {
            let b =
                e.cx.debug_bounds("trash-restore-0")
                    .expect("the trash step shows a trashed source");
            e.cx.simulate_click(b.center(), gpui_kit::Modifiers::none());
        }
        // A click on ⋯ (the chip's own call).
        "slots" => e.view.update_in(e.cx, |v, window, cx| {
            let item = v
                .reading
                .sel
                .as_ref()
                .and_then(|k| {
                    v.reading
                        .rows
                        .iter()
                        .find(|r| r.subscription_id == k.0 && r.remote_id == k.1)
                })
                .cloned()
                .expect("a post is selected");
            v.slots_open(item, window, cx)
        }),
        // A click on the second folder's chip.
        "notes-library" => e.view.update_in(e.cx, |v, window, cx| {
            let second = v.ext_libraries().into_iter().nth(1).expect("two folders");
            v.ext_lib_choose(Some(second.library.id), window, cx)
        }),
        "clip" => e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-k")),
        "cross-post" => e.cx.simulate_keystrokes("escape"),
        // ⌃⌘P: the command palette, with the open post's on/off rows.
        "auto-crosspost" => e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-p")),
        // The Post menu's item (the palette has ⌃⌘P now).
        "extensions" => e.cx.dispatch_action(crate::app::extensions::ShowExtensions),
        // Manage extensions… is the palette's last row.
        "manage" => e.cx.simulate_keystrokes("up enter"),
        "consent" => {
            e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-backspace"))
        }
        // --- 0.14.0 ---
        "switcher" => e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-0")),
        "compose" => e.cx.simulate_keystrokes("c"),
        // A click on the quote box (the reading pane's own call).
        "thicket" => follow_quote(e),
        "history" => {
            e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-h"))
        }
        // A passage chosen in the preview and quoted: what "❝ quote only
        // this" writes (a selection in the WebView can't be made headless;
        // `the_0_14_steps_land_on_their_features` drives the page's path).
        "stub-passage" => quote_a_passage(e),
        // --- hoppers ---
        "hoppers" => e.cx.simulate_keystrokes("h"),
        "hopper-several" => e.cx.simulate_keystrokes("h"),
        "conflict" => {
            // The sheet opens through the fake's Conflict event.
            let view = e.view.clone();
            crate::test_wait::until(e.cx, "the conflict sheet", |cx| {
                view.read_with(cx, |v, _| v.sheet.is::<crate::app::ConflictSheet>())
            });
            e.cx.simulate_keystrokes("1");
        }
        other => panic!("no way to do step {other}"),
    }
    e.cx.run_until_parked();
}

/// The thicket step's click: the quote in Ada's reply, followed.
fn follow_quote(e: &mut Env) {
    e.view.update_in(e.cx, |v, window, cx| {
        let origin = v
            .reading
            .rows
            .iter()
            .find(|r| r.remote_id == steps::QUOTED)
            .map(|r| r.origin.clone())
            .expect("the quoted post is held");
        v.browse_follow(
            blyg_core::browse::BrowseVia::Quote,
            origin,
            steps::QUOTED.into(),
            Some(1),
            window,
            cx,
        )
    })
}

/// The open stub's quote narrowed to a passage, as "❝ quote only this"
/// writes it.
fn quote_a_passage(e: &mut Env) {
    e.view.update_in(e.cx, |v, window, cx| {
        let (_, id, _) = v.stub_target().expect("a stub is open");
        let text = v.editor.read(cx).value().to_string();
        let new = blyg_render::stub_quote::with_stub_quote_nth(
            &text,
            &id,
            Some("Gardens, not streams"),
            0,
        );
        v.splice_editor(&text, &new, None, window, cx);
    })
}

/// Walk the running tour from where it is to its end card, each step by
/// its own key: each moves on to the tour's next card, whatever the step
/// before it left on screen.
fn walk_tour(e: &mut Env, name: &str) {
    loop {
        let (pos, len) = tour_pos(e);
        let id = tour_step(e).expect("a step");
        let step = &STEPS[steps::index(id).unwrap()];
        if step.keys.is_empty() {
            assert_eq!(pos + 1, len, "{name}: {id} is its end card");
            return;
        }
        assert!(!tour_done(e), "{name}/{id}: done before its key");
        do_step(e, id);
        assert!(tour_done(e), "{name}/{id}: its key didn't count");
        // Leave what the key opened (a proposal, the picker) so it moves on.
        settle(e);
        if step.stay {
            // It opened something to look at: it waits for Next.
            assert_eq!(tour_step(e), Some(id), "{name}/{id} stays");
            e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-right"));
            settle(e);
        } else if tour_step(e) == Some(id) {
            e.cx.simulate_keystrokes("escape");
            settle(e);
        }
        assert_eq!(tour_pos(e).0, pos + 1, "{name}/{id} moves on after its key");
    }
}

/// A fresh window on the tour chooser, the tour's sample extensions up and
/// the real backend's calls so far forgotten.
fn on_the_chooser(cx: &mut TestAppContext, samples: Samples) -> Env<'_> {
    let mut e = setup_tour(cx, samples);
    show_tutorial(&mut e, samples);
    e.real.take();
    e
}

/// Pick `pick` from the chooser (opened again if a tour's end card is up)
/// and walk it to its end card on its steps' own keys; a feature tour is
/// ticked.
fn walk_pick(e: &mut Env, pick: Pick) {
    let key = match pick {
        Pick::Quick => "enter".to_string(),
        Pick::Feature(n) => (n + 1).to_string(),
        Pick::News => unreachable!("what's new isn't on the chooser"),
    };
    if !chooser_up(e) {
        e.view
            .update_in(e.cx, |v, window, cx| v.tour_chooser(window, cx));
        e.cx.run_until_parked();
    }
    e.cx.simulate_keystrokes(&key);
    e.cx.run_until_parked();
    assert_eq!(tour_pick(e), Some(pick));
    assert_eq!(tour_pos(e).0, 0, "{pick:?} starts at its start");
    walk_tour(e, &format!("{pick:?}"));
    if let Pick::Feature(n) = pick {
        let done = e.view.read_with(e.cx, |v, _| {
            v.onboarding.finished_tours.iter().any(|t| t == TOURS[n].id)
        });
        assert!(done, "{}: ticked", TOURS[n].id);
    }
}

/// `TOURS` index of the tour `id`.
fn feature(id: &str) -> usize {
    TOURS
        .iter()
        .position(|t| t.id == id)
        .unwrap_or_else(|| panic!("no tour {id}"))
}

/// Feature tour `id`, picked from the chooser, walks to its end card on its
/// steps' own keys (so every step does, in the tour it is in), all on
/// sample data, and is remembered as walked.
fn walk_feature_tour(cx: &mut TestAppContext, id: &str) {
    let mut e = on_the_chooser(cx, samples_for(id));
    walk_pick(&mut e, Pick::Feature(feature(id)));
    assert_eq!(e.real.take(), Vec::<&str>::new(), "all on sample data");
    assert_eq!(state::AppState::load(e.dir.path()).tours_done, [id]);
}

/// Each step `which` picks out, entered in table order, rings something on
/// screen that holds what its caption points at.
fn steps_ring_something_on_screen(
    cx: &mut TestAppContext,
    samples: Samples,
    which: impl Fn(&str) -> bool,
) {
    let mut e = setup_tour(cx, samples);
    show_tutorial(&mut e, samples);
    let (vw, vh) = e.cx.update(|window, _| {
        let s = window.viewport_size();
        (f32::from(s.width), f32::from(s.height))
    });
    let mut checked = 0;
    let mut covered = Vec::new();
    for step in STEPS.iter().filter(|s| which(s.id)) {
        checked += 1;
        enter(&mut e, step.id);
        settle(&mut e);
        let ring = ring_now(&mut e, step.region);
        if step.region == Region::Whole {
            assert_eq!(ring, None, "{}: no ring", step.id);
            continue;
        }
        let (x, y, w, h) =
            ring.unwrap_or_else(|| panic!("{}: no ring on {:?}", step.id, step.region));
        assert!(w > 20. && h > 20., "{}: {w}×{h}", step.id);
        // --- ux 0.30 --- The card is clear of the ring, a web view under
        // it or not (it stayed bottom left whenever one was up).
        if let Some(card) = e.cx.debug_bounds("tutorial-card") {
            let (cx0, cy0) = (f32::from(card.left()), f32::from(card.top()));
            let (cx1, cy1) = (f32::from(card.right()), f32::from(card.bottom()));
            let over =
                (cx1.min(x + w) - cx0.max(x)).max(0.) * (cy1.min(y + h) - cy0.max(y)).max(0.);
            if over > 1. && !CARD_MAY_COVER.contains(&step.id) {
                covered.push(format!(
                    "  {}: the card ({cx0}, {cy0})–({cx1}, {cy1}) covers {over:.0} px² of the ring \
                     ({x}, {y}, {w}, {h})",
                    step.id
                ));
            }
        }
        assert!(
            x >= -1. && y >= -1. && x + w <= vw + 1. && y + h <= vh + 1.,
            "{}: ({x}, {y}, {w}, {h}) is off the {vw}×{vh} window",
            step.id
        );
        // What the caption points at is inside the ring.
        let inside: &[&str] = match step.region {
            // The toggle in the Stream; in Reader mode, the sources pane.
            Region::Reader if !in_reader(&mut e) => &["mode-stream", "mode-reader"],
            Region::StreamPost => &["stream-actions"],
            // The post pane: its breadcrumb row is at the top of every post.
            Region::ReaderPost => &["trail-bar"],
            Region::BrowserChrome => &["browser-shield", "browser-clip", "browser-close"],
            Region::MacroRun => &["browser-macro-stop", "browser-close"],
            Region::ScreenHeader => &["opml-import-chip"],
            Region::NotesDrawer => &["notes-tab-library", "lib-vault-0", "lib-vault-add"],
            Region::MoreChip => &["act-more"],
            _ => &[],
        };
        // The drawer's folders come from the extension: wait for them.
        if step.region == Region::NotesDrawer {
            wait_drawn(&mut e, step.id, "lib-vault-1");
        }
        for sel in inside {
            let b =
                e.cx.debug_bounds(sel)
                    .unwrap_or_else(|| panic!("{}: no {sel} on screen", step.id));
            let (bx, by) = (f32::from(b.left()), f32::from(b.top()));
            let (bx1, by1) = (f32::from(b.right()), f32::from(b.bottom()));
            // The browser pane may still be sliding in from the right (the
            // ring is where it lands): only its left and vertical edges.
            let sliding = matches!(step.region, Region::BrowserChrome | Region::MacroRun);
            assert!(
                bx >= x - 1. && by >= y - 1. && (sliding || bx1 <= x + w + 1.) && by1 <= y + h + 1.,
                "{}: {sel} ({bx}, {by})–({bx1}, {by1}) is outside the ring ({x}, {y}, {w}, {h})",
                step.id
            );
        }
    }
    assert!(checked > 0, "no steps to check");
    assert!(
        covered.is_empty(),
        "the tour card covers what its step rings:\n{}",
        covered.join("\n")
    );
}

/// Steps whose ring leaves no corner of the window for the card: the
/// card keeps to the bottom left.
const CARD_MAY_COVER: &[&str] = &[
    // The stream, the whole window wide with no post open.
    "stream", "parts",
];

/// One test per feature tour (`walk::<tour>`, `rings::<tour>`): small tests
/// run in parallel where one walk through every tour took half a minute.
/// `every_tour_has_its_own_tests` fails when a tour is added without them.
macro_rules! per_tour {
    ($($tour:ident),* $(,)?) => {
        /// The tours with their own tests, in `TOURS` order.
        const COVERED: &[&str] = &[$(stringify!($tour)),*];

        mod walk {
            use super::*;
            $(
                #[gpui_kit::test]
                fn $tour(cx: &mut TestAppContext) {
                    walk_feature_tour(cx, stringify!($tour));
                }
            )*
        }

        /// Every step of the tour (the steps `tour_of` puts in it).
        mod rings {
            use super::*;
            $(
                #[gpui_kit::test]
                fn $tour(cx: &mut TestAppContext) {
                    let id = stringify!($tour);
                    let n = feature(id);
                    steps_ring_something_on_screen(cx, samples_for(id), |id| {
                        steps::tour_of(id) == Some(n)
                    });
                }
            )*
        }
    };
}

per_tour!(
    writing, ai, publishing, reading, lineage, notes, extensions, blyg, workspace,
);

#[test]
fn every_tour_has_its_own_tests() {
    let ids: Vec<&str> = TOURS.iter().map(|t| t.id).collect();
    assert_eq!(COVERED, ids, "add the new tour to per_tour!");
}

/// The quick tour walks to its end card on its steps' own keys, all on
/// sample data; it isn't one of the feature tours remembered as walked.
#[gpui_kit::test]
fn the_quick_tour_walks_on_its_own_keys(cx: &mut TestAppContext) {
    let mut e = on_the_chooser(cx, Samples::Run);
    walk_pick(&mut e, Pick::Quick);
    assert_eq!(e.real.take(), Vec::<&str>::new(), "all on sample data");
    assert!(state::AppState::load(e.dir.path()).tours_done.is_empty());
}

/// Tours chain: each picked from the chooser after the one before it walks
/// from its start, and both are remembered.
#[gpui_kit::test]
fn tours_chain_one_after_another(cx: &mut TestAppContext) {
    let mut e = on_the_chooser(cx, samples_for("extensions"));
    walk_pick(&mut e, Pick::Feature(feature("ai")));
    walk_pick(&mut e, Pick::Feature(feature("extensions")));
    assert_eq!(e.real.take(), Vec::<&str>::new(), "all on sample data");
    let mut kept = state::AppState::load(e.dir.path()).tours_done;
    kept.sort();
    assert_eq!(kept, ["ai", "extensions"]);
}

/// What's new walks only 0.21.0's steps, then the end card.
#[gpui_kit::test]
fn whats_new_walks_on_its_own_keys(cx: &mut TestAppContext) {
    let mut e = on_the_chooser(cx, Samples::Without);
    e.view.update_in(e.cx, |v, window, cx| {
        v.start_whats_new(vec![&RELEASE_0_21], window, cx)
    });
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert_eq!(tour_pick(&mut e), Some(Pick::News));
    assert_eq!(tour_step(&mut e), Some("author-site"));
    assert_eq!(tour_pos(&mut e).1, 3);
    walk_tour(&mut e, "news");
    assert_eq!(e.real.take(), Vec::<&str>::new(), "all on sample data");
}

/// The steps in no feature tour (the end cards) ring nothing or the right
/// thing too.
#[gpui_kit::test]
fn steps_outside_the_feature_tours_ring_something_on_screen(cx: &mut TestAppContext) {
    steps_ring_something_on_screen(cx, Samples::Without, |id| steps::tour_of(id).is_none());
}

static RELEASE_0_21: super::whats_new::Release = super::whats_new::Release {
    version: "0.21.0",
    first_step: Some("author-site"),
};

/// Each tour's first step sets up its own screen: started on a fresh
/// tour, its key works.
#[gpui_kit::test]
fn every_tour_starts_cold(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    let picks = [Pick::Quick, Pick::News]
        .into_iter()
        .chain((0..TOURS.len()).map(Pick::Feature));
    for pick in picks {
        if pick == Pick::News {
            e.view.update_in(e.cx, |v, window, cx| {
                v.start_whats_new(vec![&RELEASE_0_21], window, cx)
            });
            e.cx.run_until_parked();
            e.cx.simulate_keystrokes("enter");
        } else {
            e.view
                .update_in(e.cx, |v, window, cx| v.start_tour(pick, window, cx));
        }
        e.cx.run_until_parked();
        let id = tour_step(&mut e).unwrap();
        assert_eq!(tour_pos(&mut e).0, 0, "{pick:?}");
        assert!(!tour_done(&mut e), "{pick:?}/{id}");
        do_step(&mut e, id);
        assert!(
            tour_done(&mut e),
            "{pick:?}/{id}: its key didn't count cold"
        );
        e.view
            .update_in(e.cx, |v, window, cx| v.finish_tutorial(window, cx));
        e.cx.run_until_parked();
        assert!(real_is_back(&e));
    }
}

/// The chooser: ⏎ the quick tour, a number a feature tour, esc skips; a
/// feature tour's end card goes back to it, or ends.
#[gpui_kit::test]
fn the_chooser_and_the_end_cards(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    assert!(chooser_up(&mut e));
    for sel in [
        "tour-chooser",
        "tour-quick",
        "tour-writing",
        "tour-workspace",
    ] {
        assert!(drawn(&mut e, sel), "{sel}");
    }
    e.cx.simulate_keystrokes("escape");
    e.cx.run_until_parked();
    assert!(
        e.view
            .read_with(e.cx, |v, _| v.onboarding.tutorial.is_none())
    );
    assert!(real_is_back(&e));

    // 3: Publishing and versions, walked with Next to its end card.
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes("3");
    e.cx.run_until_parked();
    assert_eq!(tour_step(&mut e), Some("publish"));
    let len = tour_pos(&mut e).1;
    for _ in 1..len {
        e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-right"));
        e.cx.run_until_parked();
    }
    assert_eq!(tour_step(&mut e), Some(steps::END));
    assert!(drawn(&mut e, "tutorial-tours"), "Back to the tours");
    assert_eq!(
        state::AppState::load(e.dir.path()).tours_done,
        ["publishing"]
    );
    // Back to the tours: the chooser, the tour ticked.
    e.view
        .update_in(e.cx, |v, window, cx| v.tour_chooser(window, cx));
    e.cx.run_until_parked();
    assert!(chooser_up(&mut e));
    // ⌥⌘→ on the chooser is its first choice, the quick tour; its end card
    // lists the feature tours; Done ends.
    e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-right"));
    e.cx.run_until_parked();
    assert_eq!(tour_pick(&mut e), Some(Pick::Quick));
    enter(&mut e, steps::QUICK_END);
    assert_eq!(tour_pick(&mut e), Some(Pick::Quick));
    assert!(
        drawn(&mut e, "tour-reading"),
        "the feature tours are listed"
    );
    e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-right"));
    e.cx.run_until_parked();
    assert_eq!(tour_step(&mut e), None, "Done ends it");
}

#[gpui_kit::test]
fn the_ring_steps_aside_for_the_drawer_the_browser_and_popups(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();

    // --- side --- The notes pane docks beside the post pane the notes step
    // rings: the ring moves left of it, never under it.
    enter(&mut e, "notes");
    assert!(ring_now(&mut e, Region::ReaderPost).is_some());
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-n"));
    e.cx.run_until_parked();
    assert!(e.view.read_with(e.cx, |v, _| v.notes.open));
    let ring = ring_now(&mut e, Region::ReaderPost).expect("beside the pane");
    let drawer = e.cx.debug_bounds("notes-drawer").expect("the pane");
    assert!(
        ring.0 + ring.2 <= f32::from(drawer.left()) + 1.,
        "{ring:?} under {drawer:?}"
    );

    // The browser pane covers the Reader, but its own step rings it.
    enter(&mut e, "browser");
    assert!(e.view.read_with(e.cx, |v, _| v.browser.open));
    assert!(ring_now(&mut e, Region::BrowserChrome).is_some());
    assert_eq!(ring_now(&mut e, Region::ReaderPost), None, "under the pane");
    assert!(
        ring_now(&mut e, Region::Reader).is_some(),
        "the sources pane is left of it"
    );
    // Nothing was loaded for the sample.
    e.view.read_with(e.cx, |v, _| {
        assert!(v.browser.loads.is_empty(), "{:?}", v.browser.loads);
        assert!(!v.browser.alive(), "no web view for the sample");
    });

    // The stream's side pane: the post list's ring shrinks beside it.
    enter(&mut e, "stream");
    assert!(e.view.read_with(e.cx, |v, _| !v.browser.open), "tidied");
    let full = ring_now(&mut e, Region::Stream).expect("the stream");
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    let beside = ring_now(&mut e, Region::Stream).expect("beside the pane");
    assert!(beside.2 < full.2 * 0.6, "{beside:?} vs {full:?}");

    // The @-mention popup sits in the editor: no ring over it.
    enter(&mut e, "mentions");
    assert!(ring_now(&mut e, Region::Editor).is_some());
    e.cx.simulate_input("@");
    e.cx.run_until_parked();
    assert!(
        e.view
            .read_with(e.cx, |v, cx| v.assist.read(cx).mention_open())
    );
    assert_eq!(ring_now(&mut e, Region::Editor), None, "the popup is up");
}

#[gpui_kit::test]
fn the_tour_puts_reading_mode_notes_and_browser_back(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    // The user reads in Reader mode.
    e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-2"));
    e.cx.run_until_parked();
    assert_eq!(
        state::AppState::load(e.dir.path()).reading_mode.as_deref(),
        Some("reader")
    );
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    enter(&mut e, "stream");
    assert_eq!(
        state::AppState::load(e.dir.path()).reading_mode.as_deref(),
        Some("stream")
    );
    enter(&mut e, "notes");
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-n"));
    e.cx.simulate_input("a note in the tour");
    e.cx.run_until_parked();
    enter(&mut e, "browser");
    e.view
        .update_in(e.cx, |v, window, cx| v.finish_tutorial(window, cx));
    e.cx.run_until_parked();
    assert_eq!(
        state::AppState::load(e.dir.path()).reading_mode.as_deref(),
        Some("reader"),
        "the user's mode"
    );
    assert_eq!(
        state::AppState::load(e.dir.path()).notes_note,
        None,
        "the tour's note isn't remembered"
    );
    e.view.read_with(e.cx, |v, _| {
        assert!(!v.notes.open && !v.browser.open);
        assert!(v.browser.page.url.is_empty(), "no sample page left for ⇧⌘B");
        assert_eq!(
            v.reading.mode,
            crate::app::reading::stream_vm::ReadMode::Reader
        );
    });
}

#[gpui_kit::test]
fn tutorial_on_launch_shows_it_on_start(cx: &mut TestAppContext) {
    let mut e = setup(cx, &format!("{CONNECTED}tutorial-on-launch = true\n"), true);
    assert!(chooser_up(&mut e), "on the chooser");
    assert_eq!(
        tour_step(&mut e),
        Some("search"),
        "the quick tour's under it"
    );
    assert_eq!(flow_step(&mut e), None);
    // The checkbox writes the key back.
    e.view
        .update(e.cx, |v, cx| v.set_tutorial_on_launch(false, cx));
    assert!(config_text(e.cx).contains("tutorial-on-launch = false"));
}

#[gpui_kit::test]
fn finishing_restores_the_real_backend(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    e.cx.simulate_input("harb");
    e.cx.run_until_parked();
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    assert!(!real_is_back(&e));
    // From here on nothing may reach the real backend.
    e.real.take();

    // Publish in the tour: jump to the step, ⌘⏎, a note, ⏎.
    let publish = STEPS.iter().position(|s| s.id == "publish").unwrap();
    e.view
        .update_in(e.cx, |v, window, cx| v.tutorial_enter(publish, window, cx));
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter"));
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("publish-note"));
    e.cx.simulate_input("first version");
    e.cx.simulate_keystrokes("enter");
    settle(&mut e);
    let fake = e.view.read_with(e.cx, |v, _| v.fake.clone()).unwrap();
    assert!(
        fake.item(&LocalId(super::steps::DRAFT.into()))
            .is_some_and(|i| i.status == Status::Public),
        "published in the sample data"
    );
    // Walk the rest of the tour with its keys and Next.
    for _ in 0..STEPS.len() {
        e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-right"));
        e.cx.run_until_parked();
    }
    settle(&mut e);
    assert_eq!(tour_step(&mut e), None, "finished");
    let during: Vec<_> = e.real.take();
    // Finishing re-attaches the real backend (its event sink) and reads it.
    let first_other = during.iter().position(|c| *c == "set_event_sink");
    assert!(first_other.is_some(), "{during:?}");
    assert!(real_is_back(&e));
    assert_eq!(e.switch.mode(), Mode::Fake, "the mode it had before");
    e.view.read_with(e.cx, |v, _| {
        assert_eq!(v.list.query(), "harb", "the query came back");
        assert!(
            v.list
                .results()
                .iter()
                .all(|i| i.content_md.contains("arb"))
        );
        assert!(v.fake.is_none());
    });
    // The real backend never saw the tour's publish.
    assert!(
        e.real
            .inner
            .item(&LocalId(super::steps::DRAFT.into()))
            .is_some_and(|i| i.status == Status::Draft)
    );
}

#[gpui_kit::test]
fn no_call_reaches_the_real_backend_during_the_tour(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    e.real.take();
    for step in 0..STEPS.len() {
        e.view
            .update_in(e.cx, |v, window, cx| v.tutorial_enter(step, window, cx));
        e.cx.run_until_parked();
    }
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-3 cmd-1 cmd-r cmd-r cmd-y"));
    settle(&mut e);
    assert_eq!(e.real.take(), Vec::<&str>::new());
    e.view
        .update_in(e.cx, |v, window, cx| v.finish_tutorial(window, cx));
    e.cx.run_until_parked();
    assert!(real_is_back(&e));
    assert!(
        !e.real.take().is_empty(),
        "the window reads the real backend again"
    );
}

#[gpui_kit::test]
fn replay_from_settings(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
    e.cx.run_until_parked();
    assert!(e.view.read_with(e.cx, |v, _| v.settings.is_some()));
    // Settings' button: it leaves Settings (its own window) for the tour.
    e.view.update(e.cx, |v, cx| {
        v.leave_settings_for(MainView::help_replay, cx)
    });
    e.cx.run_until_parked();
    assert!(chooser_up(&mut e), "Take a tour… opens the chooser");
    assert!(e.view.read_with(e.cx, |v, _| !v.sheet.is_open()));
    assert!(e.view.read_with(e.cx, |v, _| v.settings.is_none()));
    // Mid-tour, it's the chooser again.
    e.cx.simulate_keystrokes("4");
    e.cx.run_until_parked();
    assert_eq!(tour_step(&mut e), Some("stream"));
    e.view
        .update_in(e.cx, |v, window, cx| v.help_replay(window, cx));
    e.cx.run_until_parked();
    assert!(chooser_up(&mut e));
    // "Show onboarding again" ends the tour and opens the flow.
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
    e.cx.run_until_parked();
    e.view.update(e.cx, |v, cx| {
        v.leave_settings_for(MainView::help_onboarding, cx)
    });
    e.cx.run_until_parked();
    assert_eq!(tour_step(&mut e), None);
    assert_eq!(flow_step(&mut e), Some(FlowStep::Welcome));
    assert!(real_is_back(&e));
}

/// ⏎ in the @ popup inserts the mention; the tour stays on the step (it
/// used to move on as soon as @ opened the popup).
#[gpui_kit::test]
fn the_mentions_step_lets_you_pick_someone(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    enter(&mut e, "mentions");
    e.cx.simulate_input("@");
    settle(&mut e);
    assert!(tour_done(&mut e));
    assert_eq!(tour_step(&mut e), Some("mentions"));
    assert!(
        e.view
            .read_with(e.cx, |v, cx| v.assist.read(cx).mention_open())
    );
    e.cx.simulate_keystrokes("enter");
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("mentions"), "still here after ⏎");
    let text = e
        .view
        .read_with(e.cx, |v, cx| v.editor.read(cx).value().to_string());
    assert!(text.contains("]("), "a mention link was inserted: {text}");
}

// --- studio 0.71 --- the AI tour's checkpoint step: ⌃⌘G goes to the tour's
// (fake) blyg, which can't read the gap's `.invalid` link.

/// The tour's draft has reached the tour's blyg with its gap (⌃⌘G on the
/// blyg asks first).
fn gap_on_the_tours_blyg(e: &mut Env) {
    let view = e.view.clone();
    crate::test_wait::until(e.cx, "the tour's draft on its blyg", move |cx| {
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            v.backend
                .item(&LocalId(steps::DRAFT.into()))
                .is_some_and(|i| !i.pending_sync && i.content_md.contains("forecast.invalid"))
        })
    });
}

/// The checkpoint sheet's question, while it's up.
fn checkpoint_heading(e: &mut Env) -> Option<String> {
    e.view.read_with(e.cx, |v, _| {
        v.sheet
            .get::<crate::app::ai_view::checkpoint::TkCheckpointSheet>()
            .map(|s| crate::app::ai_view::checkpoint::heading(&s.checkpoint))
    })
}

/// ⌃⌘G stops at the checkpoint (the canned AI would have filled the gap at
/// once), the step stays for ⏎, and ⏎ fills the gap with what the blyg
/// read listed under the preview.
#[gpui_kit::test]
fn the_checkpoint_step_stops_on_the_tours_blyg_then_generates_anyway(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    enter(&mut e, "tk-checkpoint");
    do_step(&mut e, "tk-checkpoint");
    assert_eq!(
        checkpoint_heading(&mut e).as_deref(),
        Some("1 of 2 links in this TK could not be read. Generate anyway?")
    );
    assert!(tour_done(&mut e), "the sheet is what the step waits for");
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("tk-checkpoint"), "it stays for ⏎");
    e.cx.simulate_keystrokes("enter");
    let view = e.view.clone();
    crate::test_wait::until(e.cx, "the gap filled on the blyg", move |cx| {
        cx.executor().advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
        view.read_with(cx, |v, cx| v.editor.read(cx).value().contains("[=]"))
    });
    assert_eq!(tour_step(&mut e), Some("tk-checkpoint"));
    let read = e.view.read_with(e.cx, |v, cx| v.tk_read(cx));
    // What the preview lists under the page (headless, the preview itself
    // isn't drawn).
    assert_eq!(read.len(), 1, "what the blyg read: {read:?}");
    let split = e.view.read_with(e.cx, |v, _| {
        v.studio.view == crate::app::studio::ViewMode::Split
    });
    assert!(split, "the step shows the preview, where the list goes");
    // Leaving the step puts the canned AI back: the next ⌃⌘G never asks
    // the blyg.
    enter(&mut e, "tk");
    assert_eq!(
        checkpoint_heading(&mut e),
        None,
        "the sheet went with the step"
    );
    // Asked of the provider ⌃⌘G would pick, not by waiting for the canned
    // words: they land after a real-time sleep, and the "tk" step moves on
    // (its next step rewrites the draft) once they do, so a wait for them
    // raced the tour under a loaded test run.
    let kind = e.cx.update(|_, cx| {
        cx.global::<crate::ai::AiGlobal>()
            .test_provider
            .as_ref()
            .map(|p| p.kind())
    });
    assert_eq!(
        kind,
        Some(blyg_ai::ProviderKind::LocalCodex),
        "the canned AI, not the blyg"
    );
}

// --- what's new --- the first launch after an update.

static NEWS: super::whats_new::Release = super::whats_new::Release {
    version: "0.8.0",
    first_step: Some("lineage"),
};

fn news_up(e: &Env) -> bool {
    e.view.read_with(e.cx, |v, _| {
        v.onboarding
            .tutorial
            .as_ref()
            .is_some_and(|t| !t.news.is_empty())
    })
}

#[gpui_kit::test]
fn whats_new_opens_the_tour_with_a_way_out(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    assert!(
        e.view
            .read_with(e.cx, |v, _| v.onboarding.tutorial.is_none()),
        "seen: no card"
    );
    e.view.update_in(e.cx, |v, window, cx| {
        v.start_whats_new(vec![&NEWS], window, cx)
    });
    e.cx.run_until_parked();
    assert!(news_up(&e));
    // The step's own key does nothing while the card is up.
    e.cx.simulate_keystrokes("down");
    e.cx.run_until_parked();
    assert!(news_up(&e) && !tour_done(&mut e));
    // ⌥⌘→: what's new, straight to its first step.
    e.cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-right"));
    e.cx.run_until_parked();
    assert!(!news_up(&e));
    let step = e.view.read_with(e.cx, |v, _| {
        v.onboarding.tutorial.as_ref().map(|t| STEPS[t.step].id)
    });
    assert_eq!(step, Some("lineage"));
    // Only that release's steps, then the end card.
    let run: Vec<_> = e.view.read_with(e.cx, |v, _| {
        let t = v.onboarding.tutorial.as_ref().unwrap();
        t.run.iter().map(|&i| STEPS[i].id).collect()
    });
    assert_eq!(run, ["lineage", "ring", steps::END]);
    // Choose a tour…: the chooser.
    e.view.update_in(e.cx, |v, window, cx| {
        v.finish_tutorial(window, cx);
        v.start_whats_new(vec![&NEWS], window, cx);
    });
    e.cx.run_until_parked();
    e.view
        .update_in(e.cx, |v, window, cx| v.whats_new_go(false, window, cx));
    e.cx.run_until_parked();
    assert!(!news_up(&e) && chooser_up(&mut e));
    // Skip: the card's other way out ends the tour.
    e.view.update_in(e.cx, |v, window, cx| {
        v.finish_tutorial(window, cx);
        v.start_whats_new(vec![&NEWS], window, cx);
    });
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes("escape");
    e.cx.run_until_parked();
    assert!(
        e.view
            .read_with(e.cx, |v, _| v.onboarding.tutorial.is_none()),
        "esc skips"
    );
}

#[gpui_kit::test]
fn an_update_remembers_the_version_once_seen(cx: &mut TestAppContext) {
    let e = setup(cx, CONNECTED, true);
    assert_eq!(
        state::AppState::load(e.dir.path()).seen_version.as_deref(),
        Some(env!("CARGO_PKG_VERSION"))
    );
}

// --- 0.10.0 and 0.11.0 --- the steps that teach them, on the real UI.

/// Each new step lands on its feature: what its caption names is drawn in
/// the state the step sets up, and after its key.
#[gpui_kit::test]
fn the_new_steps_show_their_features(cx: &mut TestAppContext) {
    let mut e = setup_tour(cx, Samples::Run);
    let before = config_text(e.cx);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    tour_extensions_ready(&mut e);

    // ⌘N: an empty editor, a scratch note once typed in.
    enter(&mut e, "new");
    do_step(&mut e, "new");
    assert!(e.view.read_with(e.cx, |v, _| v.new_post.is_some()));
    assert!(tour_done(&mut e));

    // reading-time's "· N min" and inspect's ⋯, then its sheet.
    enter(&mut e, "slots");
    wait_drawn(&mut e, "slots", "slot-byline-reading-time");
    assert!(drawn(&mut e, "slot-more"), "the ⋯ chip");
    do_step(&mut e, "slots");
    wait_drawn(&mut e, "slots", "slot-sheet");
    assert!(tour_done(&mut e));

    // The lineage glyph's counts, and the map's.
    enter(&mut e, "lineage");
    wait_drawn(&mut e, "lineage", "lineage-glyph-counts");
    do_step(&mut e, "lineage");
    wait_drawn(&mut e, "lineage", "lineage-count-up");
    assert!(drawn(&mut e, "lineage-count-down"));

    // Import OPML… on Subscriptions: the preview of a sample file, the
    // feed the sample data follows already marked.
    enter(&mut e, "opml");
    assert!(drawn(&mut e, "opml-import-chip"));
    do_step(&mut e, "opml");
    assert!(tour_done(&mut e));
    wait_drawn(&mut e, "opml", "opml-row-2");
    e.view.read_with(e.cx, |v, _| {
        assert!(matches!(
            v.reading.sheet,
            Some(crate::app::reading::RSheet::Opml(_))
        ))
    });

    // The drawer's Notes tab: a chip per folder, Add folder…, Remove.
    enter(&mut e, "notes-library");
    for sel in [
        "notes-tab-library",
        "lib-vault-0",
        "lib-vault-1",
        "lib-vault-2",
        "lib-vault-add",
        "lib-vault-remove",
    ] {
        wait_drawn(&mut e, "notes-library", sel);
    }
    do_step(&mut e, "notes-library");
    assert!(tour_done(&mut e));
    // Remove from Burrow and Add folder… write nothing in the tour.
    e.view.update_in(e.cx, |v, window, cx| {
        v.ext_remove_vault("vault-garden", window, cx);
        v.ext_pick_vaults(window, cx);
    });
    e.cx.run_until_parked();

    // ✂ Clip on the sample page: a quote with its link in a draft.
    enter(&mut e, "clip");
    assert!(drawn(&mut e, "browser-clip"));
    do_step(&mut e, "clip");
    assert!(tour_done(&mut e));
    let text = e
        .view
        .read_with(e.cx, |v, cx| v.editor.read(cx).value().to_string());
    assert!(
        text.contains("blyg.example.com/tide-tables"),
        "clipped: {text}"
    );

    // cross-post's run in the pane, then folded: the status bar's mark.
    enter(&mut e, "cross-post");
    wait_drawn(&mut e, "cross-post", "browser-macro-stop");
    assert!(!drawn(&mut e, "macro-folded"));
    do_step(&mut e, "cross-post");
    wait_drawn(&mut e, "cross-post", "macro-folded");
    assert!(tour_done(&mut e));
    assert!(
        ring_now(&mut e, Region::MacroRun).is_some(),
        "the ring moves to the status bar"
    );

    // Automatic cross-post: the tour runs a sample cross-post, the
    // published sample post is open with one site on, and ⌃⌘P lists its
    // on/off rows (user testing, 0.28: the step showed none).
    enter(&mut e, "auto-crosspost");
    wait(&mut e, "the sample cross-post's sites", |e| {
        e.view
            .read_with(e.cx, |v, _| v.auto_crosspost_sites().len() >= 3)
    });
    do_step(&mut e, "auto-crosspost");
    e.cx.run_until_parked();
    assert!(tour_done(&mut e));
    let auto: Vec<String> = e.view.read_with(e.cx, |v, _| {
        v.cmd_palette
            .open
            .as_ref()
            .map(|o| {
                o.entries
                    .iter()
                    .filter(|x| x.label.starts_with("Cross-post automatically to"))
                    .map(|x| x.label.clone())
                    .collect()
            })
            .unwrap_or_default()
    });
    assert_eq!(auto.len(), 3, "{auto:?}");
    // The palette opens on them (typed for you), not on Post's commands.
    let first = e.view.read_with(e.cx, |v, _| {
        v.cmd_palette
            .open
            .as_ref()
            .and_then(|o| o.shown.first().map(|&i| o.entries[i].label.clone()))
    });
    assert!(
        first
            .as_deref()
            .is_some_and(|l| l.starts_with("Cross-post automatically to")),
        "{first:?}"
    );
    assert_eq!(
        auto.iter().filter(|l| l.ends_with(": on")).count(),
        1,
        "one site on in the sample: {auto:?}"
    );
    // Nothing loads a real website from the tour: a macro is refused.
    let started = e.view.update_in(e.cx, |v, window, cx| {
        let m = v.auto_crosspost_sites().remove(0);
        v.ext_run_macro_for(m.ext, m.spec.id, None, window, cx)
    });
    assert!(!started, "the tour runs no macro");
    assert!(
        e.view
            .read_with(e.cx, |v, _| !v.browser.automation.running())
    );

    // ⌃⌘P, then Manage: Turn off and Forget permissions on the sample.
    enter(&mut e, "extensions");
    do_step(&mut e, "extensions");
    wait_drawn(&mut e, "extensions", "ext-sheet");
    assert!(drawn(&mut e, "ext-pal-0"));
    enter(&mut e, "manage");
    do_step(&mut e, "manage");
    wait_drawn(&mut e, "manage", "ext-off-markdown-notes");
    assert!(drawn(&mut e, "ext-forget-markdown-notes"));
    assert!(tour_done(&mut e));
    e.view.update_in(e.cx, |v, window, cx| {
        v.ext_turn_off(crate::app::extensions::NOTES, true, window, cx)
    });
    e.cx.run_until_parked();

    // The consent sheet's ⌘⌫: the sheet goes, nothing is written.
    enter(&mut e, "consent");
    wait_drawn(&mut e, "consent", "ext-turn-off");
    do_step(&mut e, "consent");
    assert!(tour_done(&mut e));
    e.view.read_with(e.cx, |v, _| {
        assert!(v.ext.overlay.is_none());
        assert!(v.ext.notices.is_empty(), "{:?}", v.ext.notices);
    });

    // Nothing the tour did reached the config file.
    assert_eq!(config_text(e.cx), before);
}

/// Finishing the tour stops its extensions and puts the user's back.
#[gpui_kit::test]
fn the_tour_puts_the_users_extensions_back(cx: &mut TestAppContext) {
    let mut e = setup_tour(cx, Samples::Run);
    let mine = e
        .view
        .read_with(e.cx, |v, _| v.ext.host.as_ref().map(|h| h.status().len()));
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    tour_extensions_ready(&mut e);
    enter(&mut e, "notes-library");
    wait_drawn(&mut e, "notes-library", "lib-vault-1");
    enter(&mut e, "consent");
    e.view
        .update_in(e.cx, |v, window, cx| v.finish_tutorial(window, cx));
    e.cx.run_until_parked();
    e.view.read_with(e.cx, |v, _| {
        assert!(!v.ext_tour_on());
        assert!(v.ext.overlay.is_none(), "the sample sheet went");
        assert!(!v.ext.lib.tab);
        assert!(v.ext.notices.is_empty(), "{:?}", v.ext.notices);
        // The user's host: nothing on, as before the tour.
        assert_eq!(v.ext.host.as_ref().map(|h| h.status().len()), mine);
        assert!(v.ext_libraries().is_empty());
        assert!(!v.ext.started, "not started before the tour, nor after");
    });
    assert_eq!(
        state::AppState::load(e.dir.path()).notes_vault,
        None,
        "the sample folder isn't remembered"
    );
}

/// The first launch after updating from 0.10.0 to 0.11.0: the card lists
/// 0.11.0's news, and "Show me what's new" lands on its first step.
#[gpui_kit::test]
fn a_launch_after_updating_from_0_10_starts_at_0_11s_first_step(cx: &mut TestAppContext) {
    super::whats_new::TEST_VERSION.with(|v| *v.borrow_mut() = Some("0.11.0"));
    let mut e = setup_full(cx, CONNECTED, Some("0.10.0"), Mode::Fake, false);
    super::whats_new::TEST_VERSION.with(|v| *v.borrow_mut() = None);
    assert!(news_up(&e), "the card is up");
    let versions: Vec<_> = e.view.read_with(e.cx, |v, _| {
        v.onboarding
            .tutorial
            .as_ref()
            .unwrap()
            .news
            .iter()
            .map(|r| r.version)
            .collect()
    });
    assert_eq!(versions, ["0.11.0"]);
    assert_eq!(
        state::AppState::load(e.dir.path()).seen_version.as_deref(),
        Some("0.11.0")
    );
    // ⏎ on the card: Show me what's new.
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert!(!news_up(&e));
    let first_new = STEPS.iter().find(|s| s.since == "0.11.0").map(|s| s.id);
    assert_eq!(tour_step(&mut e), first_new);
    assert_eq!(tour_step(&mut e), Some("slots"));
}

/// The first launch after updating from 0.11.0 to 0.12.0: "Show me what's
/// new" lands on the publish warning's step.
#[gpui_kit::test]
fn a_launch_after_updating_from_0_11_starts_at_0_12s_first_step(cx: &mut TestAppContext) {
    super::whats_new::TEST_VERSION.with(|v| *v.borrow_mut() = Some("0.12.0"));
    let mut e = setup_full(cx, CONNECTED, Some("0.11.0"), Mode::Fake, false);
    super::whats_new::TEST_VERSION.with(|v| *v.borrow_mut() = None);
    assert!(news_up(&e), "the card is up");
    let versions: Vec<_> = e.view.read_with(e.cx, |v, _| {
        let t = v.onboarding.tutorial.as_ref().unwrap();
        t.news.iter().map(|r| r.version).collect()
    });
    assert_eq!(versions, ["0.12.0"]);
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert!(!news_up(&e));
    let first_new = STEPS.iter().find(|s| s.since == "0.12.0").map(|s| s.id);
    assert_eq!(tour_step(&mut e), first_new);
    assert_eq!(tour_step(&mut e), Some("echoed-quote"));
}

/// 0.12.0's steps land on what they teach: the publish sheet warns about
/// the quote generated text echoed, and the post opened in the stream ends
/// with the note that its generated mark is the publisher's own.
#[gpui_kit::test]
fn the_0_12_steps_show_the_warning_and_the_note(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let surfaces = Rc::new(RefCell::new(0usize));
    let (l2, n2) = (log.clone(), surfaces.clone());
    e.cx.update(|_, cx| {
        cx.set_global(FactoryGlobal(Rc::new(move |_, _| {
            let id = {
                let mut n = n2.borrow_mut();
                *n += 1;
                *n - 1
            };
            Ok(Box::new(Surface(id, l2.clone())) as Box<dyn PreviewSurface>)
        })))
    });
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    e.real.take();

    enter(&mut e, "echoed-quote");
    let preview_view = e.view.read_with(e.cx, |v, _| v.studio.view);
    assert_eq!(preview_view, crate::app::studio::ViewMode::Studio);
    do_step(&mut e, "echoed-quote");
    assert!(tour_done(&mut e));
    let warning = e.view.update_in(e.cx, |v, _, cx| {
        assert!(v.sheet.is::<crate::app::PublishSheet>(), "the sheet is up");
        v.studio_publish_warning(cx)
    });
    let warning = warning.expect("the sheet warns");
    assert!(
        warning.contains(&format!("![[{}]]", crate::fake::SAMPLE_QUOTE_ID)),
        "{warning}"
    );
    assert!(warning.contains("notifies the author"), "{warning}");

    enter(&mut e, "generated");
    let selected = e.view.read_with(e.cx, |v, _| v.reading.sel.clone());
    assert_eq!(selected.map(|k| k.1).as_deref(), Some(steps::GENERATED));
    do_step(&mut e, "generated");
    settle(&mut e);
    assert!(tour_done(&mut e));
    let page = e.view.read_with(e.cx, |v, _| {
        v.studio.reader.pages.last().cloned().unwrap_or_default()
    });
    let note = crate::app::studio::reader::GENERATED_NOTE;
    assert!(page.contains(&format!("title=\"{note}\"")), "{page}");
    assert!(page.contains("class=\"blyg-gen-note\""), "{page}");
    // The side pane is clear of the tour card: the post shows.
    let log = log.borrow();
    let reader = log
        .iter()
        .find_map(|(i, c)| matches!(c, Shown::Load(h) if h.contains("blyg-gen-note")).then_some(*i))
        .expect("the reader loaded the post");
    let visible = log.iter().rev().find_map(|(i, c)| match c {
        Shown::Visible(v) if *i == reader => Some(*v),
        _ => None,
    });
    assert_eq!(visible, Some(true), "the tour shows the post");
    assert_eq!(e.real.take(), Vec::<&str>::new(), "all on sample data");
}

/// The first launch after updating from 0.12.0 to 0.13.0: "Show me what's
/// new" lands on Discard changes.
#[gpui_kit::test]
fn a_launch_after_updating_from_0_12_starts_at_0_13s_first_step(cx: &mut TestAppContext) {
    super::whats_new::TEST_VERSION.with(|v| *v.borrow_mut() = Some("0.13.0"));
    let mut e = setup_full(cx, CONNECTED, Some("0.12.0"), Mode::Fake, false);
    super::whats_new::TEST_VERSION.with(|v| *v.borrow_mut() = None);
    assert!(news_up(&e), "the card is up");
    let versions: Vec<_> = e.view.read_with(e.cx, |v, _| {
        let t = v.onboarding.tutorial.as_ref().unwrap();
        t.news.iter().map(|r| r.version).collect()
    });
    assert_eq!(versions, ["0.13.0"]);
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert!(!news_up(&e));
    let first_new = STEPS.iter().find(|s| s.since == "0.13.0").map(|s| s.id);
    assert_eq!(tour_step(&mut e), first_new);
    assert_eq!(tour_step(&mut e), Some("discard"));
}

/// 0.13.0's steps land on what they teach: Discard asks about the edited
/// published post, your own post's chips make a stub of it, typing `[[`
/// opens the link picker, and the Reader lists Your blyg.
#[gpui_kit::test]
fn the_0_13_steps_show_discard_own_posts_and_links(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    e.real.take();

    // The published post has unpublished edits; Discard asks, ⏎ discards.
    enter(&mut e, "discard");
    let dirty = e.view.read_with(e.cx, |v, _| {
        v.current
            .as_ref()
            .map(|c| (c.local_id.0.clone(), c.status, c.dirty))
    });
    assert_eq!(
        dirty,
        Some((steps::VERSIONED.to_string(), Status::Public, true))
    );
    do_step(&mut e, "discard");
    assert!(tour_done(&mut e));
    let asked = e.view.read_with(e.cx, |v, _| {
        v.sheet.is::<crate::app::discard::DiscardChangesSheet>()
    });
    assert!(asked, "the confirm sheet is up");
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    let clean = e.view.read_with(e.cx, |v, _| {
        v.backend
            .item(&LocalId(steps::VERSIONED.into()))
            .map(|i| (i.dirty, i.version))
    });
    assert_eq!(clean, Some((false, 3)), "back to v3 as published");

    // Your published post's chips; ⌥⌘R makes a stub of it.
    enter(&mut e, "own-post");
    assert!(drawn(&mut e, "own-post-bar"));
    assert!(drawn(&mut e, "own-act-Reply"));
    do_step(&mut e, "own-post");
    assert!(tour_done(&mut e));
    let stub = e.view.read_with(e.cx, |v, _| {
        v.current
            .as_ref()
            .map(|c| (c.local_id.0.clone(), c.status, c.stub_of.is_some()))
    });
    let (id, status, is_stub) = stub.expect("a draft is open");
    assert_ne!(id, steps::VERSIONED);
    assert_eq!(status, Status::Draft);
    assert!(is_stub, "a stub of your own post");

    // ⌘K opens the picker (a typed [[ is plain text by default, #53).
    enter(&mut e, "quotes");
    do_step(&mut e, "quotes");
    assert!(tour_done(&mut e), "⌘K counts");

    // Reader: Your blyg in the sources pane.
    enter(&mut e, "reader");
    do_step(&mut e, "reader");
    wait_drawn(&mut e, "reader", "src-own");
    assert_eq!(e.real.take(), Vec::<&str>::new(), "all on sample data");
}

/// The first launch after updating from 0.13 to 0.14.0: "Show me what's
/// new" lands on the blyg switcher's step.
#[gpui_kit::test]
fn a_launch_after_updating_from_0_13_starts_at_0_14s_first_step(cx: &mut TestAppContext) {
    super::whats_new::TEST_VERSION.with(|v| *v.borrow_mut() = Some("0.14.0"));
    let mut e = setup_full(cx, CONNECTED, Some("0.13.1"), Mode::Fake, false);
    super::whats_new::TEST_VERSION.with(|v| *v.borrow_mut() = None);
    assert!(news_up(&e), "the card is up");
    let versions: Vec<_> = e.view.read_with(e.cx, |v, _| {
        let t = v.onboarding.tutorial.as_ref().unwrap();
        t.news.iter().map(|r| r.version).collect()
    });
    assert_eq!(versions, ["0.14.0"]);
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert!(!news_up(&e));
    let first_new = STEPS.iter().find(|s| s.since == "0.14.0").map(|s| s.id);
    assert_eq!(tour_step(&mut e), first_new);
    assert_eq!(tour_step(&mut e), Some("switcher"));
}

/// Burrow opens on Reading (0.14.0): the tour still starts on Posts, its
/// steps walk to Reading themselves, and finishing comes back to Reading.
#[gpui_kit::test]
fn the_tour_starts_on_posts_when_burrow_opened_on_reading(cx: &mut TestAppContext) {
    use crate::app::reading::View;
    let mut e = setup(cx, CONNECTED, true);
    let view = |e: &mut Env| e.view.read_with(e.cx, |v, _| v.reading.view);
    // (main.rs calls this once the window is up.)
    e.view
        .update_in(e.cx, |v, window, cx| v.launch_into_reading(window, cx));
    e.cx.run_until_parked();
    assert_eq!(view(&mut e), View::Reading, "Burrow opened on Reading");
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    // ⏎ on the chooser: the quick tour.
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert_eq!(tour_step(&mut e), Some("search"));
    assert_eq!(view(&mut e), View::Posts, "the first step is on Posts");
    assert!(ring_now(&mut e, Region::Search).is_some());
    e.cx.simulate_keystrokes("down");
    settle(&mut e);
    assert_eq!(tour_step(&mut e), Some("new"), "its key works there");
    enter(&mut e, "stream");
    assert_eq!(view(&mut e), View::Reading);
    e.view
        .update_in(e.cx, |v, window, cx| v.finish_tutorial(window, cx));
    e.cx.run_until_parked();
    assert_eq!(view(&mut e), View::Reading, "back where Burrow opens");
}

/// 0.14.0's steps land on what they teach: the switcher sheet (which never
/// switches the tour's blyg), a revised post's lead, the compose box, a
/// walk through a quote and its history, and a stub replying in the
/// preview, whose passage counts.
#[gpui_kit::test]
fn the_0_14_steps_land_on_their_features(cx: &mut TestAppContext) {
    let mut e = setup(cx, CONNECTED, true);
    let log = Rc::new(RefCell::new(Vec::new()));
    let surfaces = Rc::new(RefCell::new(0usize));
    let (l2, n2) = (log.clone(), surfaces.clone());
    e.cx.update(|_, cx| {
        cx.set_global(FactoryGlobal(Rc::new(move |_, _| {
            let id = {
                let mut n = n2.borrow_mut();
                *n += 1;
                *n - 1
            };
            Ok(Box::new(Surface(id, l2.clone())) as Box<dyn PreviewSurface>)
        })))
    });
    let before = config_text(e.cx);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    e.real.take();
    let fake = e.view.read_with(e.cx, |v, _| v.fake.clone()).unwrap();

    // ⌃⌘0 opens the switcher; choosing a blyg in the tour switches nothing.
    enter(&mut e, "switcher");
    assert!(!tour_done(&mut e));
    do_step(&mut e, "switcher");
    assert!(tour_done(&mut e));
    assert!(
        e.view
            .read_with(e.cx, |v, _| v.sheet.is::<crate::app::switcher::BlygSheet>())
    );
    e.view
        .update_in(e.cx, |v, window, cx| v.switch_nth(1, window, cx));
    e.cx.run_until_parked();
    assert!(!real_is_back(&e), "still the tour's sample data");
    assert_eq!(config_text(e.cx), before, "no blyg-url written");

    // The stream lands on a revised post, which leads with "V2: …".
    enter(&mut e, "stream");
    let sel = e.view.read_with(e.cx, |v, _| v.reading.sel.clone());
    assert_eq!(sel.map(|k| k.1).as_deref(), Some(steps::REVISED));
    let lead: &'static str = Box::leak(format!("change-lead-{}", steps::REVISED).into_boxed_str());
    wait_drawn(&mut e, "stream", lead);

    // The compose box: ringed, the card above it; c takes the keyboard,
    // ⌘⏎ posts to the sample data.
    enter(&mut e, "compose");
    settle(&mut e);
    let ring = ring_now(&mut e, Region::Compose).expect("the compose box is ringed");
    let b = e.cx.debug_bounds("reading-compose").expect("the box");
    assert!(
        (ring.1 - f32::from(b.top())).abs() < 1.5,
        "{ring:?} vs {b:?}"
    );
    let card = e.cx.debug_bounds("tutorial-card");
    if let Some(card) = card {
        assert!(
            f32::from(card.bottom()) <= f32::from(b.top()) + 1.,
            "the card sits above the box"
        );
    }
    do_step(&mut e, "compose");
    assert!(tour_done(&mut e));
    e.cx.simulate_input("Fog again at the harbour");
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter"));
    settle(&mut e);
    assert!(
        fake.items()
            .iter()
            .any(|i| i.content_md.contains("Fog again at the harbour")),
        "posted to the sample data"
    );
    assert_eq!(tour_step(&mut e), Some("compose"), "it stays");

    // The quote in Ada's reply opens Lin's note; the breadcrumb and back.
    enter(&mut e, "thicket");
    assert!(drawn(&mut e, "trail-bar"));
    assert!(!tour_done(&mut e));
    do_step(&mut e, "thicket");
    assert!(tour_done(&mut e));
    let open = e.view.read_with(e.cx, |v, _| {
        v.reading.opened.as_ref().map(|o| o.item.remote_id.clone())
    });
    assert_eq!(open.as_deref(), Some(steps::QUOTED));
    let ring = ring_now(&mut e, Region::ReaderPost).expect("the post pane");
    let back = e.cx.debug_bounds("trail-back").expect("‹ back");
    assert!(
        f32::from(back.left()) >= ring.0 - 1.,
        "‹ back is in the ring"
    );

    // ⇧⌘H: the history pane beside the post, listing the walk.
    enter(&mut e, "history");
    assert!(!tour_done(&mut e));
    do_step(&mut e, "history");
    assert!(tour_done(&mut e));
    wait_drawn(&mut e, "history", "browse-history");
    assert!(
        !fake.browse_history(None, 0, 10).unwrap().is_empty(),
        "logged in the sample data"
    );

    // Reply made a stub; a passage selected in the preview's quote, then
    // ⇧⌘D, quotes only it.
    enter(&mut e, "stub-passage");
    assert!(drawn(&mut e, "stub-hint"));
    assert!(
        e.view
            .read_with(e.cx, |v, _| v.studio.view.preview_visible())
    );
    assert!(!tour_done(&mut e));
    // (A selection inside the WebView preview can't be made headless; the
    // studio's own tests drive "❝ quote only this" from the page's report.)
    quote_a_passage(&mut e);
    assert!(tour_done(&mut e), "the passage counts");
    let text = e
        .view
        .read_with(e.cx, |v, cx| v.editor.read(cx).value().to_string());
    assert!(text.contains("> Gardens, not streams"), "{text}");
    assert_eq!(e.real.take(), Vec::<&str>::new(), "all on sample data");
}

enum Shown {
    Load(String),
    Visible(bool),
}

/// A WebView stand-in that logs what it was asked to show.
struct Surface(usize, Rc<RefCell<Vec<(usize, Shown)>>>);

impl PreviewSurface for Surface {
    fn set_frame(&mut self, _: gpui_kit::Bounds<gpui_kit::Pixels>) {}
    fn set_visible(&mut self, v: bool) {
        self.1.borrow_mut().push((self.0, Shown::Visible(v)));
    }
    fn load(&mut self, html: &str) {
        self.1.borrow_mut().push((self.0, Shown::Load(html.into())));
    }
    fn eval(&mut self, _: &str) {}
    fn focus_parent(&mut self) {}
    fn set_dark(&mut self, _: bool) {}
}

// --- hoppers ---

/// The first launch after updating from 0.14 to 0.15.0: "Show me what's
/// new" lands on the hoppers step.
#[gpui_kit::test]
fn a_launch_after_updating_from_0_14_starts_at_0_15s_first_step(cx: &mut TestAppContext) {
    super::whats_new::TEST_VERSION.with(|v| *v.borrow_mut() = Some("0.15.0"));
    let mut e = setup_full(cx, CONNECTED, Some("0.14.0"), Mode::Fake, false);
    super::whats_new::TEST_VERSION.with(|v| *v.borrow_mut() = None);
    assert!(news_up(&e), "the card is up");
    let versions: Vec<_> = e.view.read_with(e.cx, |v, _| {
        let t = v.onboarding.tutorial.as_ref().unwrap();
        t.news.iter().map(|r| r.version).collect()
    });
    assert_eq!(versions, ["0.15.0"]);
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert_eq!(tour_step(&mut e), Some("hoppers"));
}

/// 0.15.0's step lands on a hopper: the sample "Slow media" picked in the
/// sources pane (ringed), its post open; h opens the picker, and what's
/// chosen there changes only the sample data.
#[gpui_kit::test]
fn the_0_15_step_lands_on_a_hopper(cx: &mut TestAppContext) {
    use crate::app::reading::sources_vm::Source;
    use crate::fake::reading_seed::HOPPER_SLOW;
    let mut e = setup(cx, CONNECTED, true);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    e.real.take();
    let fake = e.view.read_with(e.cx, |v, _| v.fake.clone()).unwrap();

    enter(&mut e, "hoppers");
    settle(&mut e);
    let source = e.view.read_with(e.cx, |v, _| v.reading.source.clone());
    assert_eq!(source, Source::Hopper(HOPPER_SLOW.into()));
    let open = e.view.read_with(e.cx, |v, _| {
        v.reading.opened.as_ref().map(|o| o.item.hoppers.clone())
    });
    assert!(
        open.is_some_and(|h| h.contains(&HOPPER_SLOW.to_string())),
        "a post in the hopper is open"
    );
    let row: &'static str = Box::leak(format!("src-hopper-{HOPPER_SLOW}").into_boxed_str());
    wait_drawn(&mut e, "hoppers", row);
    let ring = ring_now(&mut e, Region::Reader).expect("the sources pane");
    let b = e.cx.debug_bounds(row).expect("the hopper's row");
    assert!(
        f32::from(b.top()) >= ring.1 - 1. && f32::from(b.bottom()) <= ring.1 + ring.3 + 1.,
        "the hopper's row is in the ring"
    );

    assert!(!tour_done(&mut e));
    do_step(&mut e, "hoppers");
    assert!(tour_done(&mut e));
    assert!(drawn(&mut e, "hopper-pick-0"));
    // Its first row is the hopper the post is in: choosing takes it out,
    // on the sample data only.
    e.cx.simulate_keystrokes("enter");
    settle(&mut e);
    assert!(
        fake.reading_sends()
            .iter()
            .any(|s| s.starts_with(&format!("hopper:{HOPPER_SLOW}:"))),
        "{:?}",
        fake.reading_sends()
    );
    assert_eq!(e.real.take(), Vec::<&str>::new(), "all on sample data");
}

/// 0.28.0: cross-posting automatically, per post, has a step in the
/// Extensions tour, right after the cross-post step, on Posts.
#[test]
fn the_extensions_tour_teaches_automatic_cross_posting() {
    let step = STEPS
        .iter()
        .find(|s| s.id == "auto-crosspost")
        .expect("a step for automatic cross-posting");
    assert_eq!(step.since, "0.28.0");
    // A sample post with cross-post rows to show, and ⌃⌘P, which shows
    // them (the Post menu's Extensions palette had none in the tour).
    assert!(matches!(step.setup, steps::Setup::AutoCrossPost));
    assert_eq!(step.keys, &[steps::Key::Palette]);
    assert_eq!(
        step.key_label.on(crate::platform_text::Platform::Mac),
        "⌃⌘P"
    );
    let tour = TOURS
        .iter()
        .find(|t| t.id == "extensions")
        .expect("the Extensions tour");
    let at = |id: &str| tour.steps.iter().position(|s| *s == id);
    assert_eq!(
        at("auto-crosspost"),
        at("cross-post").map(|i| i + 1),
        "{:?}",
        tour.steps
    );
}

/// User testing of 0.71: "Click this card's date" while the ring sat on a
/// card the step's own panel covered (the selection an earlier step left,
/// one down). The step selects the newest card, says to click the date on
/// the highlighted card, and doesn't ask for "fully" on screen.
#[gpui_kit::test]
fn the_date_step_highlights_the_newest_card(cx: &mut TestAppContext) {
    let mut e = setup_tour(cx, Samples::Without);
    show_tutorial(&mut e, Samples::Without);
    enter(&mut e, "count-read");
    settle(&mut e);
    let newest = |e: &mut Env| {
        e.view.read_with(e.cx, |v, _| {
            let first = v
                .reading
                .shown_rows()
                .next()
                .map(crate::app::reading::vm::key);
            first.is_some() && v.reading.sel == first
        })
    };
    // Entered straight away, before the Stream's list has filled.
    assert!(newest(&mut e), "the newest card is selected");
    // An earlier step's selection, further down.
    e.view
        .update_in(e.cx, |v, window, cx| v.stream_move(2, window, cx));
    settle(&mut e);
    enter(&mut e, "count-read");
    settle(&mut e);
    let (sel, first) = e.view.read_with(e.cx, |v, _| {
        (
            v.reading.sel.clone(),
            v.reading
                .shown_rows()
                .next()
                .map(crate::app::reading::vm::key),
        )
    });
    assert!(first.is_some());
    assert_eq!(sel, first, "the newest card is selected");
    let step = &STEPS[steps::index("count-read").unwrap()];
    for p in [
        crate::platform_text::Platform::Mac,
        crate::platform_text::Platform::Windows,
    ] {
        let caption = step.caption.on(p);
        assert!(
            caption.contains("Click the date on the highlighted card"),
            "{caption}"
        );
        assert!(!caption.contains("fully on screen"), "{caption}");
    }
}

/// --- ux 0.29 I6 --- The tour card sits clear of what its step points at:
/// bottom left as before, else bottom right, else at the top.
#[test]
fn the_tour_card_moves_away_from_its_ring() {
    use super::tutorial::{Corner, card_corner};
    let (w, h, card_h) = (1100., 720., 260.);
    let card_corner = |ring, web: &[_]| card_corner(ring, web, (w, h), (34., 30.), card_h);
    assert_eq!(card_corner(None, &[]), Corner::BottomLeft);
    // A ring up top-left leaves the bottom left free.
    let top_left = Some((20., 80., 300., 120.));
    assert_eq!(card_corner(top_left, &[]), Corner::BottomLeft);
    // The editor's lower left: the card goes right.
    let lower_left = Some((20., 380., 420., 260.));
    assert_eq!(card_corner(lower_left, &[]), Corner::BottomRight);
    // A ring across the whole bottom: the card goes up.
    let bottom = Some((0., 400., 1100., 260.));
    assert_eq!(card_corner(bottom, &[]), Corner::TopRight);
    // A ring over the whole window: nowhere is clear, the usual corner.
    let whole = Some((0., 0., 1100., 720.));
    assert_eq!(card_corner(whole, &[]), Corner::BottomLeft);
    // --- ux 0.30 --- The sources down the left, the reader's web view on
    // the right: no corner is clear, so the card sits just right of the
    // ring.
    let sources = Some((0., 80., 210., 600.));
    let reader = [(700., 0., 400., 720.)];
    assert_eq!(card_corner(sources, &reader), Corner::BottomAt(224.));
    // No room beside it either: bottom left, which the reader keeps clear of.
    let wide = Some((0., 80., 500., 600.));
    assert_eq!(card_corner(wide, &reader), Corner::BottomLeft);
}

/// --- ux 0.29 --- A `tut-<id>+` scene exists only for a step whose key the
/// scene can do (`tutorial_demo_act` has an arm for it): 22 of them did
/// nothing after the key, and a pass took their shots for evidence.
#[test]
fn every_after_key_scene_does_its_steps_key() {
    let src = include_str!("tutorial.rs");
    let start = src
        .find("fn tutorial_demo_act(")
        .expect("tutorial_demo_act");
    let body = &src[start..];
    let body = &body[body.find("match id {").expect("its match")..];
    // The arms' patterns: string literals before a `=>` at the match's own
    // depth (one brace in).
    let mut acts = std::collections::BTreeSet::new();
    let mut depth = 0i32;
    for line in body.lines() {
        let t = line.trim_start();
        if depth == 1
            && t.starts_with('"')
            && let Some(pat) = t.split("=>").next().filter(|_| t.contains("=>"))
        {
            for alt in pat.split('|') {
                let a = alt.trim().trim_matches('"');
                if !a.is_empty() {
                    acts.insert(a.to_string());
                }
            }
        }
        depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
        if depth <= 0 && line.contains('}') {
            break;
        }
    }
    assert!(acts.len() > 30, "found the arms: {acts:?}");
    let scenes: std::collections::BTreeSet<String> = crate::scenes::Scene::all()
        .into_iter()
        .filter_map(|s| {
            s.strip_prefix("tut-")?
                .strip_suffix('+')
                .map(str::to_string)
        })
        .collect();
    let idle: Vec<_> = scenes.difference(&acts).collect();
    assert!(
        idle.is_empty(),
        "tut-<id>+ scenes whose key the scene doesn't do: {idle:?}"
    );
}

/// --- 0.30.0 --- What's new in 0.30.0 starts at Notebook mode, in the
/// publishing tour after the publish sheet, on both platforms' keys.
#[test]
fn the_0_30_card_starts_at_notebook_mode() {
    let news = super::whats_new::since(Some("0.29.4"), "0.30.0");
    assert_eq!(news.len(), 1);
    assert_eq!(news[0].version, "0.30.0");
    assert_eq!(news[0].first_step, Some("notebook"));
    let step = &STEPS[steps::index("notebook").expect("the notebook step")];
    assert_eq!(step.since, "0.30.0");
    assert_eq!(steps::tour_of("notebook"), Some(feature("publishing")));
    let tour = TOURS[feature("publishing")].steps;
    let at = |id: &str| tour.iter().position(|s| *s == id).unwrap();
    assert_eq!(
        at("notebook"),
        at("publish-note") + 1,
        "after the publish sheet"
    );
    for (p, key) in [
        (crate::platform_text::Platform::Mac, "⌘⏎"),
        (crate::platform_text::Platform::Windows, "Ctrl+Enter"),
    ] {
        let caption = step.caption.on(p);
        for words in [
            "Notebook mode",
            "“Private”",
            "“Make public”",
            "“Add a private version of …”",
        ] {
            assert!(caption.contains(words), "{p:?}: {words}: {caption}");
        }
        assert_eq!(step.key_label.on(p), key);
    }
}

/// --- 0.31.0 --- What's new starts at who writes the Agentic feed, in the
/// Reading tour after Burrow's own writer, and the step's key is the
/// built-in digest's Regenerate now on both platforms.
#[test]
fn the_0_31_card_starts_at_who_writes_the_feed() {
    let news = super::whats_new::since(Some("0.30.0"), "0.31.0");
    assert_eq!(news.len(), 1);
    assert_eq!(news[0].version, "0.31.0");
    assert_eq!(news[0].first_step, Some("agentic-driver"));
    let step = &STEPS[steps::index("agentic-driver").expect("the agentic-driver step")];
    assert_eq!(step.since, "0.31.0");
    assert_eq!(steps::tour_of("agentic-driver"), Some(feature("reading")));
    let tour = TOURS[feature("reading")].steps;
    let at = |id: &str| tour.iter().position(|s| *s == id).unwrap();
    assert_eq!(
        at("agentic-driver"),
        at("agentic-write") + 1,
        "after Burrow's own writer"
    );
    for (p, key) in [
        (crate::platform_text::Platform::Mac, "⇧⌘E"),
        (crate::platform_text::Platform::Windows, "Ctrl+Shift+X"),
    ] {
        let caption = step.caption.on(p);
        for words in [
            "built-in digest",
            "external agent",
            "Blyg › AI on Your Blyg…",
        ] {
            assert!(caption.contains(words), "{p:?}: {words}: {caption}");
        }
        assert_eq!(step.key_label.on(p), key);
    }
}

/// --- 0.35.0 --- What's new starts at the interface's size, in the
/// Workspace tour: ⌘, opens Settings, and the card keeps clear of the two
/// sizes it talks about, which are in view.
#[gpui_kit::test]
fn the_0_35_card_starts_at_the_interface_size(cx: &mut TestAppContext) {
    let news = super::whats_new::since(Some("0.34.0"), "0.35.0");
    assert_eq!(news.len(), 1);
    assert_eq!(news[0].version, "0.35.0");
    assert_eq!(news[0].first_step, Some("interface-size"));
    let step = &STEPS[steps::index("interface-size").expect("the interface size step")];
    assert_eq!(step.since, "0.35.0");
    assert_eq!(steps::tour_of("interface-size"), Some(feature("workspace")));
    for (p, key) in [
        (crate::platform_text::Platform::Mac, "⌘,"),
        (crate::platform_text::Platform::Windows, "Ctrl+,"),
    ] {
        let caption = step.caption.on(p);
        for words in ["“INTERFACE SIZE”", "“WRITING SIZE”", "100% to 200%"] {
            assert!(caption.contains(words), "{p:?}: {words}: {caption}");
        }
        // The Mac themes are named on a Mac only.
        assert_eq!(
            caption.contains("Mac Light and Mac Dark"),
            p == crate::platform_text::Platform::Mac,
            "{p:?}: {caption}"
        );
        assert_eq!(step.key_label.on(p), key);
    }

    let mut e = setup_tour(cx, Samples::Without);
    show_tutorial(&mut e, Samples::Without);
    enter(&mut e, "interface-size");
    settle(&mut e);
    do_step(&mut e, "interface-size");
    settle(&mut e);
    assert!(tour_done(&mut e), "⌘, is the step's key");
    assert_eq!(tour_step(&mut e), Some("interface-size"), "it stays");
    // The chips are in Settings' own window (HIG 02:T10), in view there; the
    // card stays in the main window, where it covers none of them.
    let scx = &mut crate::app::settings_window::test_cx(e.cx);
    let height = scx.update(|window, _| window.viewport_size().height);
    for chip in ["sz-value", "usz-100", "usz-200"] {
        let b = scx
            .debug_bounds(chip)
            .unwrap_or_else(|| panic!("no {chip}"));
        assert!(b.bottom() <= height, "{chip} is below the window: {b:?}");
    }
    assert!(e.cx.debug_bounds("tutorial-card").is_some(), "the card");
}

/// HIG 01 O3: with Reduce Motion on, the tour's ring holds still instead of
/// breathing (`app/reduce_motion_sites_tests.rs`).
#[gpui_kit::test]
fn the_tours_ring_holds_still_under_reduce_motion(cx: &mut TestAppContext) {
    let e = setup_tour(cx, Samples::Without);
    let search = STEPS.iter().position(|s| s.id == "search").expect("search");
    assert_eq!(STEPS[search].region, Region::Search, "a step with a ring");
    crate::app::chrome::reduce_motion_sites_tests::cuts(
        "tutorial-ring",
        &e.view,
        e.cx,
        |view, cx| {
            cx.dispatch_action(super::ShowTutorial);
            cx.run_until_parked();
            view.update_in(cx, |v, window, cx| v.tutorial_enter(search, window, cx));
            cx.run_until_parked();
        },
    );
}

/// HIG 01 O3: with Reduce Motion on, the reading slots' sheet fades in
/// where it rests (`app/reduce_motion_sites_tests.rs`).
#[gpui_kit::test]
fn the_slots_sheet_fades_in_place_under_reduce_motion(cx: &mut TestAppContext) {
    let mut e = setup_tour(cx, Samples::Run);
    e.cx.dispatch_action(super::ShowTutorial);
    e.cx.run_until_parked();
    tour_extensions_ready(&mut e);
    enter(&mut e, "slots");
    wait_drawn(&mut e, "slots", "slot-byline-reading-time");
    let view = e.view.clone();
    crate::app::chrome::reduce_motion_sites_tests::cuts("slot-sheet", &view, e.cx, |view, cx| {
        view.update_in(cx, |v, window, cx| {
            let item = v
                .reading
                .sel
                .as_ref()
                .and_then(|k| {
                    v.reading
                        .rows
                        .iter()
                        .find(|r| r.subscription_id == k.0 && r.remote_id == k.1)
                })
                .cloned()
                .expect("a post is selected");
            v.slots_open(item, window, cx)
        })
    });
}

/// The chooser's "9 steps" and the card's "1 OF 9" are one count: the steps,
/// without the end card, which has no number of its own. (The card counted
/// it: "1 of 10" for a tour of 9.)
#[test]
fn the_chooser_and_the_card_count_a_tour_alike() {
    for tour in TOURS.iter().chain([&steps::QUICK]) {
        let run = steps::run(tour);
        let n = steps::step_count(&run);
        assert_eq!(n, tour.steps.len(), "{}", tour.id);
        assert_eq!(steps::place(&run, 0), format!("1 OF {n}"), "{}", tour.id);
        assert_eq!(steps::place(&run, n - 1), format!("{n} OF {n}"));
        assert_eq!(steps::place(&run, n), "THE END", "{}", tour.id);
    }
    let news = steps::news_run(&["0.35.0"]);
    assert_eq!(steps::place(&news, 0), "1 OF 1");
    // Nothing in the card or the chooser counts for itself.
    let drawn = include_str!("tutorial.rs");
    assert!(!drawn.contains("steps.len()"), "use steps::step_count");
    assert!(drawn.contains("steps::step_count(") && drawn.contains("steps::place("));
}

/// The card's last row is "Press" and the step's key, so a caption that ends
/// "Press ⌥⌘2." says it twice ("Read it as its author made it" did).
#[test]
fn no_caption_repeats_the_cards_press_row() {
    for p in [
        crate::platform_text::Platform::Mac,
        crate::platform_text::Platform::Windows,
    ] {
        let twice: Vec<_> = STEPS
            .iter()
            .filter(|s| !s.keys.is_empty())
            .filter(|s| {
                let press = format!("Press {}.", s.key_label.on(p));
                s.caption.on(p).contains(&press)
            })
            .map(|s| s.id)
            .collect();
        assert!(twice.is_empty(), "{p:?}: {twice:?}");
    }
}

/// The Stream follows the order chosen over it, and starts pace-layered, so
/// the step names both and doesn't promise "newest first" for either.
#[test]
fn the_stream_step_is_true_in_both_orders() {
    let step = &STEPS[steps::index("stream").expect("the stream step")];
    let caption = step.caption.get();
    for o in blyg_core::order::ReaderOrder::ALL {
        let label = crate::app::reading::feed_vm::order_label(o);
        assert!(caption.contains(label), "{label}: {caption}");
    }
    assert!(!caption.contains("follow, newest first"), "{caption}");
}

/// 0.36.0's steps teach what it added: the find bar (⌘F), ⌘Z taking back
/// commands such as Mark All Read, Settings in a window of its own, and
/// the keys that moved (with where to look them all up); and what's new
/// starts at the first of them.
#[test]
fn the_0_36_0_steps_teach_find_undo_settings_and_the_moved_keys() {
    for p in [
        crate::platform_text::Platform::Mac,
        crate::platform_text::Platform::Windows,
    ] {
        let news: Vec<_> = STEPS.iter().filter(|s| s.since == "0.36.0").collect();
        let said: String = news
            .iter()
            .map(|s| s.caption.on(p))
            .collect::<Vec<_>>()
            .join(" ");
        for want in [
            spelled_on("⌘F", p),
            spelled_on("⌘Z", p),
            "Mark All Read".to_string(),
            "window of its own".to_string(),
            "Help › Keyboard Shortcuts".to_string(),
        ] {
            assert!(
                said.contains(&want),
                "{p:?}: 0.36.0 doesn't say {want}: {said}"
            );
        }
    }
    let entry = super::whats_new::RELEASES
        .iter()
        .find(|r| r.version == "0.36.0")
        .expect("a 0.36.0 entry");
    assert_eq!(
        entry.first_step,
        STEPS.iter().find(|s| s.since == "0.36.0").map(|s| s.id)
    );
}

/// 0.37.0's step teaches the toolbar's new shape: three groups, with
/// Publish the one prominent action, pointed at on the toolbar and waited
/// for by its key; and what's new starts there.
#[test]
fn the_0_37_0_step_teaches_the_toolbars_groups_and_publish() {
    // 0.37.0's toolbar step, and its theme pairs' (`the_0_37_steps_say_what_the_window_has`).
    let news: Vec<_> = STEPS.iter().filter(|s| s.since == "0.37.0").collect();
    assert_eq!(news.len(), 2, "0.37.0's toolbar and theme pairs");
    let s = news[0];
    assert_eq!(s.id, "toolbar-groups");
    assert_eq!(s.button, Some(crate::app::toolbar::PROMINENT));
    assert!(s.keys.contains(&steps::Key::Publish), "{}", s.id);
    for p in [
        crate::platform_text::Platform::Mac,
        crate::platform_text::Platform::Windows,
    ] {
        let said = s.caption.on(p);
        for want in [
            "three groups".to_string(),
            "Search, Versions and Publish".to_string(),
            "prominent".to_string(),
            spelled_on("⌘⏎", p),
        ] {
            assert!(
                said.contains(&want),
                "{p:?}: 0.37.0 doesn't say {want}: {said}"
            );
        }
    }
    assert!(
        steps::TOURS
            .iter()
            .any(|t| t.id == "publishing" && t.steps.contains(&s.id)),
        "{} isn't in the publishing tour",
        s.id
    );
    let first = super::whats_new::RELEASES
        .iter()
        .find(|r| r.version == "0.37.0")
        .expect("0.37.0's news");
    assert_eq!(first.first_step, Some(s.id));
}

/// 0.38.0's step teaches the studio's words: the renamed menu items, by
/// their new names, that the palette still finds them by their old ones,
/// and Copy + Link, the studio's command it brings; it waits for the
/// palette, and what's new starts there.
#[test]
fn the_0_38_0_step_teaches_the_studios_words() {
    let news: Vec<_> = STEPS.iter().filter(|s| s.since == "0.38.0").collect();
    assert_eq!(news.len(), 1, "0.38.0's studio words");
    let s = news[0];
    assert_eq!(s.id, "studio-words");
    assert!(s.keys.contains(&steps::Key::Palette), "{}", s.id);
    for p in [
        crate::platform_text::Platform::Mac,
        crate::platform_text::Platform::Windows,
    ] {
        let said = s.caption.on(p);
        for want in [
            "Blyg › Feeds › Resync All Feeds".to_string(),
            "Post › Discard Draft…".to_string(),
            "Blyg › Address Book…".to_string(),
            "Post › Copy + Link".to_string(),
            "old name".to_string(),
            spelled_on("⌃⌘P", p),
        ] {
            assert!(
                said.contains(&want),
                "{p:?}: 0.38.0 doesn't say {want}: {said}"
            );
        }
    }
    assert!(
        steps::TOURS
            .iter()
            .any(|t| t.id == "workspace" && t.steps.contains(&s.id)),
        "{} isn't in the workspace tour",
        s.id
    );
    let first = super::whats_new::RELEASES
        .iter()
        .find(|r| r.version == "0.38.0")
        .expect("0.38.0's news");
    assert_eq!(first.first_step, Some(s.id));
}

/// 0.39.0's step teaches the studio theme: Blyg › Site…'s “Studio theme”,
/// the web studio's own colours (not Burrow's, not the public pages'), its
/// “Same as public”, and the “Public theme” heading the old “Theme” became;
/// it waits for the Site sheet, sits after the Site step in the blyg tour,
/// and what's new starts there.
#[test]
fn the_0_39_0_step_teaches_the_studio_theme() {
    let news: Vec<_> = STEPS.iter().filter(|s| s.since == "0.39.0").collect();
    assert_eq!(news.len(), 1, "0.39.0's studio theme");
    let s = news[0];
    assert_eq!(s.id, "studio-theme");
    assert!(s.keys.contains(&steps::Key::SiteSheet), "{}", s.id);
    for p in [
        crate::platform_text::Platform::Mac,
        crate::platform_text::Platform::Windows,
    ] {
        let said = s.caption.on(p);
        for want in [
            "Blyg › Site…",
            "“Studio theme”",
            "“Same as public”",
            "“Public theme”",
            "web studio",
            "Settings",
        ] {
            assert!(
                said.contains(want),
                "{p:?}: 0.39.0 doesn't say {want}: {said}"
            );
        }
    }
    let blyg = steps::TOURS
        .iter()
        .find(|t| t.id == "blyg")
        .expect("the blyg tour");
    let at = |id: &str| blyg.steps.iter().position(|x| *x == id);
    assert_eq!(
        at(s.id),
        at("site").map(|i| i + 1),
        "{} isn't right after the Site step in the blyg tour",
        s.id
    );
    let first = super::whats_new::RELEASES
        .iter()
        .find(|r| r.version == "0.39.0")
        .expect("0.39.0's news");
    assert_eq!(first.first_step, Some(s.id));
}

/// 0.40.0's step teaches that a sign-in lasts while it is used (studio
/// 0.84): each renewal moves its end 90 days on, and only the blyg refusing
/// a renewal ends it; Blyg › Client Access… says when each was last renewed
/// and when it ends if unused, and a manual token still expires. It waits
/// for Client Access, sits after the Client Access step in the blyg tour
/// (and in the table, so it opens the sheet again after that step's), and
/// what's new starts there.
#[test]
fn the_0_40_0_step_teaches_grants_that_last_while_used() {
    let news: Vec<_> = STEPS.iter().filter(|s| s.since == "0.40.0").collect();
    assert_eq!(news.len(), 1, "0.40.0's sign-ins that last while used");
    let s = news[0];
    assert_eq!(s.id, "grants-renew");
    assert!(s.keys.contains(&steps::Key::ClientAccess), "{}", s.id);
    for p in [
        crate::platform_text::Platform::Mac,
        crate::platform_text::Platform::Windows,
    ] {
        let said = s.caption.on(p);
        for want in [
            "Blyg › Client Access…",
            "last renewed",
            "ends if unused",
            "90 days",
            "manual token",
        ] {
            assert!(
                said.contains(want),
                "{p:?}: 0.40.0 doesn't say {want}: {said}"
            );
        }
    }
    let blyg = steps::TOURS
        .iter()
        .find(|t| t.id == "blyg")
        .expect("the blyg tour");
    let at = |id: &str| blyg.steps.iter().position(|x| *x == id);
    assert_eq!(
        at(s.id),
        at("client-access").map(|i| i + 1),
        "{} isn't right after the Client Access step in the blyg tour",
        s.id
    );
    assert_eq!(
        steps::index(s.id),
        steps::index("client-access").map(|i| i + 1),
        "{} isn't right after the Client Access step in the table",
        s.id
    );
    let first = super::whats_new::RELEASES
        .iter()
        .find(|r| r.version == "0.40.0")
        .expect("0.40.0's news");
    assert_eq!(first.first_step, Some(s.id));
}

/// 0.41.0's step teaches Post › Scan Text…: an image's text read on this
/// Mac by macOS's own text recognition, never uploaded, at the caret as one
/// edit. It waits for Scan Text, is the Writing tour's last step, and
/// what's new starts there. Windows has no reader, so its card says the
/// command is the Mac's and names no menu item to look for.
#[test]
fn the_0_41_0_step_teaches_scan_text() {
    use crate::platform_text::Platform;
    let news: Vec<_> = STEPS.iter().filter(|s| s.since == "0.41.0").collect();
    assert_eq!(news.len(), 1, "0.41.0's Scan Text");
    let s = news[0];
    assert_eq!(s.id, "scan-text");
    assert!(s.keys.contains(&steps::Key::ScanText), "{}", s.id);
    let mac = s.caption.on(Platform::Mac);
    for want in [
        "Post › Scan Text…",
        "this Mac",
        "isn't uploaded",
        "caret",
        "undo",
    ] {
        assert!(
            mac.contains(want),
            "the Mac's card doesn't say {want}: {mac}"
        );
    }
    let win = s.caption.on(Platform::Windows);
    assert!(win.contains("Mac"), "{win}");
    assert!(
        !win.contains("Post › "),
        "no menu item Windows lacks: {win}"
    );
    let writing = steps::TOURS
        .iter()
        .find(|t| t.id == "writing")
        .expect("the writing tour");
    assert_eq!(
        writing.steps.last(),
        Some(&s.id),
        "the Writing tour's last step"
    );
    let first = super::whats_new::RELEASES[0];
    assert_eq!(first.version, "0.41.0");
    assert_eq!(first.first_step, Some(s.id));
}

/// The end cards send people where the tours are now: Help › Burrow
/// Tutorial (Settings has no Help section to open them from).
#[test]
fn the_end_cards_point_at_help_burrow_tutorial() {
    for id in [steps::QUICK_END, steps::END] {
        let s = &STEPS[steps::index(id).expect("an end card")];
        for p in [
            crate::platform_text::Platform::Mac,
            crate::platform_text::Platform::Windows,
        ] {
            let c = s.caption.on(p);
            assert!(c.contains("Help › Burrow Tutorial"), "{id} {p:?}: {c}");
            assert!(!c.contains("› Help"), "{id} {p:?}: {c}");
        }
    }
    let listed = crate::menu_bar::list(crate::platform_text::Platform::Mac);
    assert!(listed.contains("Burrow Tutorial"), "{listed}");
}

/// Windows has no Mac Light or Mac Dark theme to try, so its wording of the
/// interface-size step doesn't name them.
#[test]
fn the_interface_size_step_names_no_mac_theme_on_windows() {
    let s = &STEPS[steps::index("interface-size").expect("the step")];
    let win = s.caption.on(crate::platform_text::Platform::Windows);
    assert!(
        !win.contains("Mac Light") && !win.contains("Mac Dark"),
        "{win}"
    );
    let mac = s.caption.on(crate::platform_text::Platform::Mac);
    assert!(mac.contains("Mac Light"), "{mac}");
}

/// `text` as `p` spells its keys.
fn spelled_on(text: &str, p: crate::platform_text::Platform) -> String {
    match p {
        crate::platform_text::Platform::Mac => text.to_string(),
        crate::platform_text::Platform::Windows => crate::keymap::windows_hint(text),
    }
}

/// --- 0.37.0 --- With `show-buttons = false` there is no toolbar, so the
/// step about its groups isn't in the run (0.37's user test: it described
/// a toolbar the window didn't have, and rang the editor).
#[gpui_kit::test]
fn the_toolbar_step_is_skipped_without_buttons(cx: &mut TestAppContext) {
    let toolbar = steps::index("toolbar-groups").unwrap();
    let publishing = TOURS
        .iter()
        .position(|t| t.id == "publishing")
        .expect("the publishing tour");
    let config = format!("{CONNECTED}show-buttons = false\n");
    let mut e = setup_full(
        cx,
        &config,
        Some(env!("CARGO_PKG_VERSION")),
        Mode::Fake,
        false,
    );
    show_tutorial(&mut e, Samples::Without);
    for pick in [Pick::Feature(publishing), Pick::News] {
        e.view.update_in(e.cx, |v, window, cx| {
            if pick == Pick::News
                && let Some(t) = v.onboarding.tutorial.as_mut()
            {
                t.news = super::whats_new::RELEASES[..1].iter().collect();
            }
            v.tutorial_begin(pick, window, cx)
        });
        settle(&mut e);
        let run = e.view.read_with(e.cx, |v, _| {
            v.onboarding.tutorial.as_ref().map(|t| t.run.clone())
        });
        let run = run.expect("a tour runs");
        assert!(
            !run.contains(&toolbar),
            "{pick:?}: {:?}",
            run.iter().map(|&i| STEPS[i].id).collect::<Vec<_>>()
        );
        assert!(run.len() > 1, "{pick:?} has more than its end card");
    }
}

/// --- 0.37.0 --- The toolbar step names its groups as they are (New
/// doesn't act on the open post), says "prominent" rather than a colour a
/// screen reader can't see, and leaves "click Publish" to the card's own
/// line; and the release has a step saying a light theme follows the
/// system into its pair, and how to keep it.
#[test]
fn the_0_37_steps_say_what_the_window_has() {
    let step = &STEPS[steps::index("toolbar-groups").unwrap()];
    let caption = step.caption.get();
    assert!(caption.contains("prominent"), "{caption}");
    for bad in ["accent colour", "click it", "open post, such as New"] {
        assert!(!caption.contains(bad), "{bad}: {caption}");
    }
    let pairs = STEPS
        .iter()
        .find(|s| s.since == "0.37.0" && s.caption.get().contains("pair"))
        .expect("a 0.37.0 step about the theme pairs");
    let c = pairs.caption.get();
    assert!(c.contains("☾ Dark"), "says where to keep a theme: {c}");
}
