//! The interactive tutorial: an overlay on the real window that runs the
//! script in `steps.rs` on a fresh FakeBackend.
//!
//! Starting it *parks* the real backend: the app's `SwitchBackend` is
//! switched to the tutorial's FakeBackend (so quick capture and the status
//! bar follow), and the real backend's events are held back. Finishing
//! puts the real backend back, replays any held conflict or error, and
//! restores the query, selection and view mode, the reading mode (Stream or
//! Reader), the notes drawer's note and the browser pane's page. ⌃⌘G / ⌃⇧⌘G
//! get a canned provider meanwhile, so no AI is ever called, and the browser
//! step shows a blank sample page, so no web page is loaded.

use crate::a11y::{GrowHit as _, Scrolls as _};
use crate::type_scale::{TextSize, UiText as _, len};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use blyg_ai::{GenRequest, GenResult, Provider, ProviderKind};
use blyg_core::{Backend, CoreEvent, Kind, LocalId, Status};
use gpui_kit::base::input::{Enter, MoveDown, MoveUp};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::steps::{self, Key, Pick, Region, STEPS, Setup, TOURS};
use crate::a11y::A11y as _;
use crate::app::reading::View;
use crate::app::reading::stream_vm::{self, ReadMode};
use crate::app::scratch::MakeDraft;
use crate::app::studio::{ViewMode, ViewSplit, ViewStudio, ViewWrite};
use crate::app::{MainView, Mode as EditMode, Publish, ToggleKind};
use crate::connection::{Connection, Mode, SwitchBackend};
use crate::fake::FakeBackend;
use crate::theme::Rule; // --- themes --- dividers

/// What the tutorial set aside, to put back when it ends.
struct Parked {
    real: Arc<dyn Backend>,
    /// Switched through the app's `SwitchBackend` (and its previous mode);
    /// `None` = the window's own backend was swapped (headless tests).
    via: Option<(Arc<SwitchBackend>, Mode)>,
    /// The real backend's events while the tutorial runs.
    events: Arc<Mutex<Vec<CoreEvent>>>,
    fake: Option<Arc<FakeBackend>>,
    provider: Option<Arc<dyn Provider>>,
    view: ViewMode,
    query: String,
    current: Option<LocalId>,
    editing: bool,
    /// Stream or Reader (the tour switches it; it's remembered in state.json).
    read_mode: ReadMode,
    /// The notes drawer's note (the tour's drawer writes to the sample data).
    notes: Option<crate::app::notes::NotesPark>,
}

pub struct Tutorial {
    /// The step on screen (`STEPS` index): `run[pos]`.
    pub step: usize,
    /// The tour running, its steps (`STEPS` indices, its end card last),
    /// and where in them the tour is.
    pub pick: Pick,
    pub run: Vec<usize>,
    pub pos: usize,
    /// The chooser is up (the quick tour, the feature tours, Skip): the
    /// step under it waits.
    pub chooser: bool,
    /// The step's key was pressed; the card shows ✓ and moves on shortly.
    pub done: bool,
    /// Bumped on every step change (stale "move on" timers check it).
    generation: usize,
    /// The post and its text when a "type something" step began.
    typed_from: Option<(Option<LocalId>, String)>,
    /// What `tutorial_observed` saw when the step began: only a change
    /// after that counts.
    seen: Vec<Key>,
    /// Frames asked for while the step's region waits for its layout.
    retries: u8,
    /// --- ux 0.29 --- The step's setup ran on the reading screen before
    /// its list had filled (a window just opened, a scene's first step):
    /// it runs again once the list is there, so it finds its post.
    setup_waits: bool,
    /// Stay on the step after its key (`BLYGGER_DEMO=tut-<id>+` snapshots).
    hold: bool,
    /// After an update: what changed, shown before the first step until
    /// Take the tour, Start at what's new, or Skip.
    pub news: Vec<&'static super::whats_new::Release>,
    parked: Parked,
}

impl Tutorial {
    pub fn current(&self) -> &'static steps::Step {
        &STEPS[self.step]
    }

    /// The user is looking at a card, not a step: the chooser or what's new.
    pub fn on_card(&self) -> bool {
        self.chooser || !self.news.is_empty()
    }
}

fn same_backend(switch: &Arc<SwitchBackend>, backend: &Arc<dyn Backend>) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(switch), Arc::as_ptr(backend))
}

impl MainView {
    // ------------------------------------------------------------ start / end

    /// The tutorial, on its chooser (the quick tour, the feature tours,
    /// Skip). Already running: back to the chooser.
    pub(in crate::app) fn start_tutorial(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.onboarding.tutorial.is_some() {
            return self.tour_chooser(window, cx);
        }
        self.onboarding.flow = None;
        self.sheet.close();
        self.ai_escape(window, cx);
        self.reading.sheet = None;
        self.leave_reading();
        let read_mode = self.reading.mode;
        let notes = self.notes_tour_park(cx);
        self.browser_tour_park(cx);
        self.close_profile(window, cx);

        let fake = (self.onboarding.make_fake)();
        let events = Arc::new(Mutex::new(Vec::new()));
        let switch = cx
            .try_global::<Connection>()
            .map(|c| c.switch.clone())
            .filter(|s| same_backend(s, &self.backend));
        let real = match &switch {
            Some(s) => s.current(),
            None => self.backend.clone(),
        };
        {
            let held = events.clone();
            real.set_event_sink(Box::new(move |e| {
                held.lock().unwrap_or_else(|p| p.into_inner()).push(e)
            }));
        }
        let via = match switch {
            Some(s) => {
                let mode = s.mode();
                s.switch(fake.clone(), Mode::Fake, || {});
                Some((s, mode))
            }
            None => {
                let sink = self.onboarding_ui_sink(window, cx);
                fake.set_event_sink(sink);
                self.backend = fake.clone();
                None
            }
        };
        // --- extensions --- the sample extensions, over the tour's backend.
        self.ext_tour_start(window, cx);
        crate::ai::init(cx);
        let provider = cx
            .global_mut::<crate::ai::AiGlobal>()
            .test_provider
            .replace(Arc::new(CannedAi));
        let parked = Parked {
            real,
            via,
            events,
            fake: self.fake.replace(fake),
            provider,
            view: self.studio.view,
            query: self.list.query().to_string(),
            current: self.current.as_ref().map(|c| c.local_id.clone()),
            editing: self.mode == EditMode::Edit,
            read_mode,
            notes: Some(notes),
        };
        self.base_url = self.backend.base_url();
        self.reading_for_new_backend(cx);
        self.current = None;
        self.onboarding.finished_tours = finished_tours(cx);
        self.onboarding.tutorial = Some(Tutorial {
            step: 0,
            pick: Pick::Quick,
            run: steps::run(&steps::QUICK),
            pos: 0,
            chooser: true,
            done: false,
            generation: 0,
            typed_from: None,
            seen: Vec::new(),
            retries: 0,
            setup_waits: false,
            hold: false,
            news: Vec::new(),
            parked,
        });
        // The quick tour's first screen waits under the chooser.
        self.tutorial_show(0, window, cx);
        window.focus(&self.onboarding.focus, cx);
    }

    /// The tutorial, straight into `pick` (the onboarding card's choice).
    pub(in crate::app) fn start_tour(
        &mut self,
        pick: Pick,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_tutorial(window, cx);
        self.tutorial_begin(pick, window, cx);
    }

    /// A row of the chooser was picked, on the onboarding card or the
    /// tutorial's own chooser.
    pub(in crate::app) fn tour_pick(
        &mut self,
        pick: Pick,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.onboarding.flow.is_some() {
            self.finish_onboarding(Some(pick), window, cx);
        } else {
            self.start_tour(pick, window, cx);
        }
    }

    /// Back to the chooser, leaving the screen as it is under it.
    pub(in crate::app) fn tour_chooser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.onboarding.tutorial.as_mut() else {
            return;
        };
        t.chooser = true;
        t.news.clear();
        t.generation += 1; // a pending "move on" is stale
        window.focus(&self.onboarding.focus, cx);
        cx.notify();
    }

    /// Run `pick` from its first step.
    pub(in crate::app) fn tutorial_begin(
        &mut self,
        pick: Pick,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let run = match pick.tour() {
            Some(tour) => steps::run(tour),
            None => {
                let versions = self.tutorial_news_versions();
                steps::news_run(&versions)
            }
        };
        self.tutorial_run(pick, run, 0, window, cx);
    }

    /// The versions the what's-new card is about (those with a step).
    fn tutorial_news_versions(&self) -> Vec<&'static str> {
        self.onboarding
            .tutorial
            .as_ref()
            .map(|t| {
                t.news
                    .iter()
                    .filter(|r| r.first_step.is_some())
                    .map(|r| r.version)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn tutorial_run(
        &mut self,
        pick: Pick,
        run: Vec<usize>,
        pos: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(t) = self.onboarding.tutorial.as_mut() else {
            return;
        };
        let was_card = t.on_card();
        t.pick = pick;
        t.run = run;
        t.chooser = false;
        t.news.clear();
        // The card had the keyboard: the window gets it back (the step's
        // setup may take it on).
        if was_card {
            self.focus_after_sheet(window, cx);
        }
        self.tutorial_show(pos, window, cx);
    }

    /// After an update: the tutorial, opening on what changed.
    pub(in crate::app) fn start_whats_new(
        &mut self,
        news: Vec<&'static super::whats_new::Release>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_tutorial(window, cx);
        if let Some(t) = self.onboarding.tutorial.as_mut() {
            t.news = news;
            t.chooser = false;
        }
        // The card has the keyboard: ⏎ what's new, esc skips.
        window.focus(&self.onboarding.focus, cx);
        cx.notify();
    }

    /// Leave the what's-new card: for its new steps, or for the chooser.
    pub(super) fn whats_new_go(
        &mut self,
        at_new: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if at_new && !self.tutorial_news_versions().is_empty() {
            self.tutorial_begin(Pick::News, window, cx);
        } else {
            self.tour_chooser(window, cx);
        }
    }

    /// Back to the real backend, as the user left it.
    pub(in crate::app) fn finish_tutorial(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.onboarding.tutorial.take() else {
            return;
        };
        let mut p = t.parked;
        self.ai_escape(window, cx);
        self.sheet.close();
        self.reading.sheet = None;
        self.leave_reading();
        self.close_profile(window, cx);
        if let Some(notes) = p.notes.take() {
            self.notes_tour_restore(notes, cx);
        }
        self.browser.automation.tour_sample(false);
        self.browser_tour_end(cx);
        self.ext_tour_end(window, cx);
        // The reading mode as it was (the new reading state loads it).
        let data_dir = cx.try_global::<Connection>().map(|c| c.data_dir.clone());
        stream_vm::save_mode(data_dir.as_deref(), p.read_mode);
        if cx.has_global::<crate::ai::AiGlobal>() {
            cx.global_mut::<crate::ai::AiGlobal>().test_provider = p.provider;
        }
        match p.via {
            Some((switch, mode)) => switch.switch(p.real.clone(), mode, || {}),
            None => {
                let sink = self.onboarding_ui_sink(window, cx);
                p.real.set_event_sink(sink);
                self.backend = p.real.clone();
            }
        }
        self.fake = p.fake;
        self.base_url = self.backend.base_url();
        self.reading_for_new_backend(cx);
        self.studio_set_view(p.view, cx);

        self.current = None;
        self.omni
            .update(cx, |s, cx| s.set_value(p.query.clone(), window, cx));
        let results = self.backend.search(&p.query);
        self.list.set_query(&p.query, results);
        let back = p.current.filter(|id| self.backend.item(id).is_some());
        if let Some(id) = &back {
            self.list.select(id);
        }
        self.load_selected(window, cx);
        let editing = back.is_some() && p.editing;
        match back {
            Some(id) if p.editing => self.open(&id, window, cx),
            _ => self.back_to_search(window, cx),
        }
        // Reading is where Burrow opens; the tour ends there too, unless it
        // was started from a post being written.
        if !editing {
            self.launch_into_reading(window, cx);
        }
        let held = std::mem::take(&mut *p.events.lock().unwrap_or_else(|e| e.into_inner()));
        for ev in held {
            if matches!(ev, CoreEvent::Conflict { .. } | CoreEvent::Error(_)) {
                self.on_core_event(ev, window, cx);
            }
        }
        self.show_toast(
            "Tour finished",
            Some(crate::keymap::hint("⌘, › Help has the tours").into()),
            cx,
        );
        cx.notify();
    }

    // ------------------------------------------------------------ steps

    /// Step `i` of `STEPS`, in the tour that holds it: the running one if
    /// it does, else its feature tour (the demos and the tests enter steps
    /// by id).
    pub(super) fn tutorial_enter(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.onboarding.tutorial.as_ref() else {
            return;
        };
        let i = i.min(STEPS.len() - 1);
        if let Some(pos) = t.run.iter().position(|&s| s == i) {
            let (pick, run) = (t.pick, t.run.clone());
            return self.tutorial_run(pick, run, pos, window, cx);
        }
        let id = STEPS[i].id;
        let (pick, tour) = match steps::tour_of(id) {
            Some(n) => (Pick::Feature(n), &TOURS[n]),
            None if id == steps::QUICK_END => (Pick::Quick, &steps::QUICK),
            None => (Pick::Feature(0), &TOURS[0]),
        };
        let run = steps::run(tour);
        let pos = run.iter().position(|&s| s == i).unwrap_or(run.len() - 1);
        self.tutorial_run(pick, run, pos, window, cx);
    }

    /// The running tour's card `pos` (past the end: its end card).
    pub(super) fn tutorial_show(
        &mut self,
        pos: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(t) = self.onboarding.tutorial.as_mut() else {
            return;
        };
        let pos = pos.min(t.run.len().saturating_sub(1));
        let i = t.run.get(pos).copied().unwrap_or(0);
        t.pos = pos;
        t.step = i;
        t.done = false;
        // A feature tour walked to its end card is ticked in the chooser.
        if let Pick::Feature(n) = t.pick
            && pos + 1 == t.run.len()
            && pos > 0
            && !t.chooser
        {
            self.tour_finished(TOURS[n].id, cx);
        }
        let Some(t) = self.onboarding.tutorial.as_mut() else {
            return;
        };
        t.generation += 1;
        t.typed_from = None;
        t.retries = 0;
        let step = &STEPS[i];
        self.tutorial_setup(step.setup, window, cx);
        let seen = self.tutorial_observed(window, cx);
        let waits = self.tutorial_setup_waits(step.setup, window, cx);
        if let Some(t) = self.onboarding.tutorial.as_mut() {
            t.seen = seen;
            t.setup_waits = waits;
        }
        if step.accepts(Key::Typed) {
            let text = self.editor.read(cx).value().to_string();
            let id = self.current.as_ref().map(|c| c.local_id.clone());
            if let Some(t) = self.onboarding.tutorial.as_mut() {
                t.typed_from = Some((id, text));
            }
        }
        cx.notify();
    }

    pub(super) fn tutorial_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(t) = self.onboarding.tutorial.as_ref() else {
            return;
        };
        if !t.news.is_empty() {
            // ⌥⌘→: the primary choice, what's new (else the chooser).
            return self.whats_new_go(true, window, cx);
        }
        if t.chooser {
            // ⌥⌘→: the primary choice, the quick tour.
            return self.tutorial_begin(Pick::Quick, window, cx);
        }
        if t.pos + 1 >= t.run.len() {
            self.finish_tutorial(window, cx);
        } else {
            let pos = t.pos + 1;
            self.tutorial_show(pos, window, cx);
        }
    }

    pub(super) fn tutorial_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(t) = self.onboarding.tutorial.as_ref()
            && !t.on_card()
            && t.pos > 0
        {
            let pos = t.pos - 1;
            self.tutorial_show(pos, window, cx);
        }
    }

    /// The user did `key`. If the step waits for it, show ✓ and move on
    /// after the step's pause (once things have settled, if it asks), or,
    /// for a step that `stay`s, leave the moving on to Next.
    pub(in crate::app) fn tutorial_key(
        &mut self,
        key: Key,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(t) = self.onboarding.tutorial.as_mut() else {
            return;
        };
        let step = &STEPS[t.step];
        if t.done || !step.accepts(key) || t.on_card() {
            return;
        }
        t.done = true;
        let (generation, at, pause, settle) = (t.generation, t.pos, step.pause_ms, step.settle);
        cx.notify();
        if step.stay {
            return; // ✓, and Next when they're ready
        }
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(pause))
                .await;
            loop {
                let moved = this.update_in(cx, |v, window, cx| {
                    match v.onboarding.tutorial.as_ref() {
                        Some(t) if t.generation == generation => {}
                        _ => return true, // ended, or the user moved on
                    }
                    if (settle && v.tutorial_busy())
                        || v.onboarding.tutorial.as_ref().is_some_and(|t| t.hold)
                    {
                        return false;
                    }
                    let len = v.onboarding.tutorial.as_ref().map_or(0, |t| t.run.len());
                    if at + 1 >= len {
                        v.finish_tutorial(window, cx);
                    } else {
                        v.tutorial_show(at + 1, window, cx);
                    }
                    true
                });
                match moved {
                    Ok(false) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(150))
                            .await
                    }
                    _ => break,
                }
            }
        })
        .detach();
    }

    /// A chip on your own post was clicked (the chips call
    /// `post_action` directly rather than dispatching their action).
    pub(in crate::app) fn tutorial_own_post_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tutorial_key(Key::OwnPostAction, window, cx);
    }

    /// A sheet, an AI proposal or a generation is still on screen.
    fn tutorial_busy(&self) -> bool {
        self.sheet.is_open()
            || self.reading.sheet.is_some()
            || self.ai.has_overlay()
            || self.ext.has_overlay()
            || self.render_ai_status().is_some()
    }

    /// "Type something" steps: typing isn't an action, so watch the text.
    pub(super) fn tutorial_watch_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, from)) = self
            .onboarding
            .tutorial
            .as_ref()
            .filter(|t| !t.done)
            .and_then(|t| t.typed_from.clone())
        else {
            return;
        };
        // Only an edit of the same post counts, not the preview moving on.
        let same_post = self.current.as_ref().map(|c| &c.local_id) == id.as_ref();
        if self.mode == EditMode::Edit && same_post && self.editor.read(cx).value().as_ref() != from
        {
            self.tutorial_key(Key::Typed, window, cx);
        }
    }

    /// Keys that are states rather than actions (a pane that opened, a
    /// popup that showed): what's true now.
    fn tutorial_observed(&self, window: &Window, cx: &App) -> Vec<Key> {
        let reading = self.reading.view == View::Reading;
        // --- 0.14.0 --- the stub quotes a passage now.
        let passage = self.stub_target().is_some_and(|(_, id, _)| {
            blyg_render::stub_quote::passage_count(self.editor.read(cx).value().as_ref(), &id) > 0
        });
        let reader = reading && self.reading.mode == ReadMode::Reader;
        let opened = self.reading.opened.as_ref().filter(|_| reading);
        let assist = self.assist.read(cx);
        [
            (Key::ReadMore, opened.is_some() && !reader),
            (
                Key::OpenOriginal,
                opened.is_some_and(|o| o.item.remote_id == steps::QUOTED),
            ),
            (Key::OpenProfile, self.profile_sheet_open()),
            (Key::ReaderMode, reader),
            (Key::Notes, self.notes.open),
            (Key::CloseBrowser, !self.browser.open),
            (Key::Mention, assist.mention_open()),
            (
                Key::Picker,
                assist.picker_open()
                    || matches!(
                        self.reading.sheet,
                        Some(crate::app::reading::RSheet::Quote { .. })
                    ),
            ),
            (Key::SpellMenu, assist.menu_open()),
            (Key::Lineage, self.lineage_open()),
            (Key::LineageRing, self.lineage_ring_open()),
            // --- catch up ---
            (
                Key::CatchUp,
                reading
                    && matches!(
                        self.reading.sheet,
                        Some(crate::app::reading::RSheet::CatchUp(_))
                    ),
            ),
            // --- 0.24.0 --- Background, the shelf, Discover.
            (
                Key::Background,
                reading
                    && self
                        .reading
                        .rows
                        .iter()
                        .any(|r| r.remote_id == steps::BACKGROUND && r.is_background()),
            ),
            (
                Key::ShelfReading,
                reading && self.reading.shelved.iter().any(|k| k.1 == steps::SHELVED),
            ),
            (
                Key::ShelfLens,
                reader
                    && self.reading.source
                        == crate::app::reading::sources_vm::Source::Smart(
                            crate::app::reading::sources_vm::Smart::Shelf,
                        ),
            ),
            (
                Key::MentionsFeed,
                reader && self.reading.source == crate::app::reading::sources_vm::Source::Mentions,
            ),
            // --- 0.28.0 ---
            (
                Key::FeedOrder,
                reading && self.reading.feed.order == blyg_core::order::ReaderOrder::Newest,
            ),
            (
                Key::RawTab,
                reader
                    && self.reading.source
                        == crate::app::reading::sources_vm::Source::Smart(
                            crate::app::reading::sources_vm::Smart::Raw,
                        ),
            ),
            // --- studio 0.71 --- a card's date clicked: its post open
            // beside the Stream.
            (Key::StreamDate, opened.is_some() && !reader),
            // --- studio 0.71 --- ⌃⌘G on the blyg stopped at its checkpoint.
            (
                Key::TkCheckpoint,
                self.sheet
                    .is::<crate::app::ai_view::checkpoint::TkCheckpointSheet>(),
            ),
            (
                Key::AgenticTab,
                reader
                    && self.reading.source
                        == crate::app::reading::sources_vm::Source::Smart(
                            crate::app::reading::sources_vm::Smart::Agentic,
                        ),
            ),
            (
                Key::Discover,
                matches!(
                    self.reading.sheet,
                    Some(crate::app::reading::RSheet::Discover(_))
                ),
            ),
            // --- extensions ---
            (
                Key::ExtPalette,
                matches!(
                    self.ext.overlay,
                    Some(crate::app::extensions::Overlay::Palette { .. })
                ),
            ),
            (
                Key::ExtManage,
                matches!(
                    self.ext.overlay,
                    Some(crate::app::extensions::Overlay::Manage { .. })
                ),
            ),
            (
                Key::ConsentAnswered,
                !matches!(
                    self.ext.overlay,
                    Some(crate::app::extensions::Overlay::Consent { .. })
                ),
            ),
            (Key::SlotSheet, self.ext.slots.sheet.is_some()),
            // --- 0.16.0 ---
            (
                Key::ConflictAnswered,
                self.backend
                    .conflict_texts(&LocalId(steps::CONFLICTED.into()))
                    .is_none(),
            ),
            (
                Key::NotesVault,
                self.ext_lib_showing() && {
                    let first = self.ext_libraries().into_iter().next();
                    first.is_some() && self.ext_library() != first
                },
            ),
            (
                Key::MacroFolded,
                self.browser.automation.folded_run(self.browser.open),
            ),
            // --- 0.14.0 ---
            (
                Key::Compose,
                reading && self.reading.compose.has_keyboard(window, cx),
            ),
            (
                Key::FollowThicket,
                opened.is_some() && self.reading.browse.trail.can_go_back(),
            ),
            (
                Key::BrowseHistory,
                opened.is_some() && self.reading.browse.history_open,
            ),
            (Key::StubPassage, passage),
            (
                Key::BlygSwitcher,
                self.sheet.is::<crate::app::switcher::BlygSheet>(),
            ),
            // --- hoppers ---
            (
                Key::HopperPicker,
                reading
                    && matches!(
                        self.reading.sheet,
                        Some(crate::app::reading::RSheet::HopperPick { .. })
                    ),
            ),
            (
                Key::HopperSeveral,
                reading
                    && matches!(
                        &self.reading.sheet,
                        Some(crate::app::reading::RSheet::HopperPick { keys, .. }) if keys.len() > 1
                    ),
            ),
            // --- lineage ---
            (
                Key::LineageStrip,
                self.reading.view == crate::app::reading::View::Posts
                    && (self.lineage_strip.open || self.lineage_open()),
            ),
            (Key::LineageMap, self.lineage_map_open()),
            (Key::HoverCard, self.hover_card_shown()), // --- hover cards ---
            // --- flow ---
            (Key::Palette, self.cmd_palette.open.is_some()),
            (Key::Focus, self.focus_on()),
            (Key::Serendipity, self.serendipity_shown(cx)),
            (Key::QuietWriting, crate::app::quiet::on(cx)), // --- 0.26.0 ---
            (Key::Settings, self.sheet.is::<crate::app::SettingsSheet>()), // --- 0.35.0 ---
            // --- 0.27.0 --- the sample thread's parts listed, or one open.
            (
                Key::Parts,
                reading && {
                    let thread = crate::fake::background_seed::thread_key();
                    let bg = &self.reading.background;
                    bg.parts_listed(&thread, false)
                        || self
                            .reading
                            .opened
                            .as_ref()
                            .is_some_and(|o| bg.parts_of(&thread).contains(&o.key))
                },
            ),
            // --- 0.27.0 --- the tangle confirm step.
            (Key::Tangle, self.sheet.is::<crate::app::TangleSheet>()),
            (
                Key::MoreMenu,
                reading
                    && self.reading.src_menu.as_ref().is_some_and(|m| {
                        m.target == crate::app::reading::sources::MenuTarget::PostMore
                    }),
            ),
            // --- tangles ---
            (Key::Trail, self.reading.trails.field.is_some()),
            (Key::Tray, !self.tray.items.is_empty()),
            // --- studio parity (0.19.0) ---
            (Key::SiteSheet, self.site.sheet.is_some()),
            (
                Key::ContactsSheet,
                self.sheet
                    .is::<crate::app::reading::contacts::ContactsSheet>(),
            ),
            (
                Key::StaleQuotes,
                self.sheet.is::<crate::app::upkeep::StaleSheet>(),
            ),
            (
                Key::ClientAccess,
                self.sheet.is::<crate::app::access::ClientAccessSheet>(),
            ),
        ]
        .into_iter()
        .filter_map(|(k, on)| on.then_some(k))
        .collect()
    }

    /// Per frame: a state key the step waits for that has come true since
    /// the step began.
    pub(super) fn tutorial_watch_observed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.tutorial_observed(window, cx);
        let Some(t) = self.onboarding.tutorial.as_mut().filter(|t| !t.done) else {
            return;
        };
        let step = &STEPS[t.step];
        let hit = now
            .iter()
            .copied()
            .find(|k| step.accepts(*k) && !t.seen.contains(k));
        // Something that went away and comes back counts again.
        t.seen.retain(|k| now.contains(k));
        if let Some(k) = hit {
            self.tutorial_key(k, window, cx);
        }
    }

    /// Hook: every action a step can wait for, seen on its way down (the
    /// capture phase), so the app still does what the key does.
    pub(super) fn tutorial_listeners(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if self.onboarding.tutorial.is_none() {
            return d;
        }
        macro_rules! on {
            ($d:expr, $action:ty, $key:expr) => {
                $d.capture_action(
                    cx.listener(|this, _: &$action, window, cx| {
                        this.tutorial_key($key, window, cx)
                    }),
                )
            };
        }
        let d = d.capture_action(cx.listener(|this, a: &Enter, window, cx| {
            if !a.secondary {
                this.tutorial_key(Key::Enter, window, cx)
            }
        }));
        let d = on!(d, MoveUp, Key::MoveSelection);
        let d = on!(d, MoveDown, Key::MoveSelection);
        let d = on!(d, ToggleKind, Key::ToggleKind);
        let d = on!(d, MakeDraft, Key::MakeDraft);
        let d = on!(d, Publish, Key::Publish);
        let d = on!(d, ViewWrite, Key::ViewWrite);
        let d = on!(d, ViewSplit, Key::ViewSplit);
        let d = on!(d, ViewStudio, Key::ViewStudio);
        let d = on!(d, crate::ai::AiGenerate, Key::AiGenerate);
        let d = on!(d, crate::ai::AiShorten, Key::AiShorten);
        let d = on!(d, crate::app::reading::ShowVersions, Key::ShowVersions);
        let d = on!(d, crate::app::NewDraft, Key::NewPost);
        let d = on!(d, crate::app::discard::DiscardChanges, Key::DiscardChanges);
        let d = on!(d, crate::app::reading::own::ReplyToPost, Key::OwnPostAction);
        let d = on!(d, crate::app::reading::own::QuotePost, Key::OwnPostAction);
        let d = on!(d, crate::app::reading::own::LinkToPost, Key::OwnPostAction);
        let d = on!(d, crate::app::shelf::ToggleShelf, Key::Shelf); // --- shelf ---
        // --- agentic writer ---
        let d = on!(
            d,
            crate::app::reading::agentic_writer::WriteAgenticEdition,
            Key::AgenticWrite
        );
        // --- 0.31.0 ---
        let d = on!(
            d,
            crate::app::reading::agentic::RegenerateAgentic,
            Key::AgenticRegenerate
        );
        // --- tangles ---
        let d = on!(d, crate::app::trails::PublishTrail, Key::Trail);
        let d = on!(d, crate::app::tray::AddToTray, Key::Tray);
        let d = on!(d, crate::app::split::OpenBeside, Key::Split);
        // --- nearby ---
        let d = on!(d, crate::app::nearby::ToggleNearby, Key::Nearby);
        let d = on!(d, crate::app::nearby::NearbyDown, Key::Nearby);
        let d = on!(d, crate::app::nearby::NearbyLink, Key::Nearby);
        let d = on!(d, crate::app::format::InsertFormula, Key::Formula); // --- 0.27.0 ---
        let d = on!(d, crate::app::format::row::ToggleFormatRow, Key::FormatRow); // --- 0.33.0 ---
        on!(d, crate::app::reading::QuotePicker, Key::QuotePicker)
    }

    /// Close whatever the last step left open.
    fn tutorial_tidy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet.is_open() {
            self.sheet.close();
        }
        if self.ai.has_overlay() {
            self.ai_escape(window, cx);
        }
        self.cancel_catch_up_summary(); // --- catch up ---
        self.reading.sheet = None;
        self.leave_reading();
        self.reading.opened = None;
        // --- 0.14.0 --- the history pane and the walk.
        self.reading.browse.history_open = false;
        self.reading.browse.trail.end();
        if self.notes.drawn() {
            self.notes_tour_hide(cx);
            // Its keyboard comes back to the window: a step after the
            // side dock's or the notes' finds its keys working.
            self.focus_after_sheet(window, cx);
        }
        self.browser.automation.tour_sample(false);
        self.browser_tour_hide(cx);
        if self.profile_sheet_open() {
            self.close_profile(window, cx);
        }
        self.ext_tour_close_sheets(window, cx);
        // --- flow --- the palette closed, focus mode left.
        if self.cmd_palette.open.is_some() {
            self.close_palette(window, cx);
        }
        if self.focus_on() {
            self.leave_focus(window, cx);
        }
    }

    /// How far a reading sheet must start from the window's left edge to
    /// clear the tour card, while the card sits bottom left (the lineage
    /// sheet moves the card right instead). `None` when no card shows.
    pub(crate) fn tutorial_card_inset(&self) -> Option<f32> {
        let t = self.onboarding.tutorial.as_ref()?;
        (t.news.is_empty() && !t.chooser && !self.lineage_open())
            .then_some(CARD_LEFT + CARD_W + 12.)
    }

    /// --- flow --- Whether the tour is on the step `id` (serendipity's step
    /// shows the card on the samples, whatever the config says).
    pub(crate) fn tutorial_on_step(&self, id: &str) -> bool {
        self.onboarding
            .tutorial
            .as_ref()
            .is_some_and(|t| !t.done && STEPS.get(t.step).is_some_and(|s| s.id == id))
    }

    /// Reading, in `mode`, nothing open, the search cleared.
    fn tutorial_reading(&mut self, mode: ReadMode, window: &mut Window, cx: &mut Context<Self>) {
        self.tutorial_tidy(window, cx);
        if !self.reading.query.is_empty() {
            self.set_reading_query("", window, cx);
        }
        self.reading.sel = None;
        // --- reader folders --- All, as a fresh Reader starts.
        self.reading.source = Default::default();
        self.reading.sticky.clear();
        self.set_read_mode(mode, window, cx);
        self.reading.opened = None;
    }

    /// The sample reading post `remote_id`'s key.
    fn tutorial_reading_key(&self, remote_id: &str) -> Option<crate::app::reading::vm::Key> {
        self.reading
            .rows
            .iter()
            .find(|r| r.remote_id == remote_id)
            .map(crate::app::reading::vm::key)
    }

    fn tutorial_open(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = LocalId(id.into());
        if self.list.query() != "" {
            self.set_query_text("", window, cx);
        }
        self.open(&id, window, cx);
    }

    fn tutorial_setup(&mut self, setup: Setup, window: &mut Window, cx: &mut Context<Self>) {
        // --- studio 0.71 --- ⌃⌘G asks the tour's blyg in the checkpoint
        // step only; every other step has the canned AI.
        let provider: Arc<dyn Provider> = if setup == Setup::TkOnBlyg {
            Arc::new(crate::app::ai_view::checkpoint::OnBlyg)
        } else {
            Arc::new(CannedAi)
        };
        if cx.has_global::<crate::ai::AiGlobal>() {
            cx.global_mut::<crate::ai::AiGlobal>().test_provider = Some(provider);
        }
        match setup {
            Setup::TkOnBlyg => {
                self.tutorial_tidy(window, cx);
                self.studio_set_view(ViewMode::Split, cx);
                self.tutorial_open(steps::DRAFT, window, cx);
                let old = self.editor.read(cx).value().to_string();
                let base = match old.find(" [TK]") {
                    Some(i) => old[..i].to_string(),
                    None => old.clone(),
                };
                let new = format!("{base} {}", crate::app::ai_view::checkpoint::DEMO_GAP);
                let caret = new.len() - "[/TK]".len();
                self.splice_editor(&old, &new, Some(caret), window, cx);
            }
            Setup::Search => {
                self.tutorial_tidy(window, cx);
                self.studio_set_view(ViewMode::Write, cx);
                self.set_query_text("", window, cx);
                self.back_to_search(window, cx);
            }
            Setup::Query(q) => {
                self.tutorial_tidy(window, cx);
                self.studio_set_view(ViewMode::Write, cx);
                self.set_query_text(q, window, cx);
                self.mode = EditMode::Search;
                self.omni.update(cx, |s, cx| s.focus(window, cx));
            }
            // --- tangles --- a post to write beside, then the one to open.
            Setup::Pair => {
                self.tutorial_tidy(window, cx);
                self.tutorial_open(steps::DRAFT, window, cx);
                self.tutorial_open(steps::VERSIONED, window, cx);
            }
            Setup::EnsureOpen => {
                self.tutorial_tidy(window, cx);
                // Back from the full editor (Next on "Back to writing"
                // without ⌘1): the list and editor are what these ring.
                self.studio_set_view(ViewMode::Write, cx);
                match self.current.as_ref().map(|c| c.local_id.clone()) {
                    Some(id) if self.mode == EditMode::Edit => self.open(&id, window, cx),
                    _ => self.tutorial_open(steps::DRAFT, window, cx),
                }
            }
            Setup::Scratch(text) => {
                self.tutorial_tidy(window, cx);
                self.set_query_text("", window, cx);
                match self.backend.create_scratch(Kind::Fragment, text) {
                    Ok(id) => {
                        let results = self.backend.search("");
                        self.list.set_query("", results);
                        self.current = None;
                        self.open(&id, window, cx);
                    }
                    Err(e) => {
                        self.show_toast(format!("Couldn't make a scratch note: {e}"), None, cx)
                    }
                }
            }
            Setup::Publishable => {
                self.tutorial_tidy(window, cx);
                let keep = self
                    .current
                    .as_ref()
                    .filter(|c| {
                        matches!(c.status, Status::Draft | Status::Scratch)
                            && !c.content_md.trim().is_empty()
                    })
                    .map(|c| c.local_id.clone());
                match keep {
                    Some(id) => self.open(&id, window, cx),
                    None => self.tutorial_open(steps::DRAFT, window, cx),
                }
            }
            Setup::PublishSheet => {
                if !self.sheet.is::<crate::app::PublishSheet>() {
                    self.tutorial_tidy(window, cx);
                    if self.current.is_none() {
                        self.tutorial_open(steps::DRAFT, window, cx);
                    }
                    self.publish(window, cx);
                }
            }
            Setup::StudioSample => {
                self.tutorial_tidy(window, cx);
                self.studio_set_view(ViewMode::Write, cx);
                let md = crate::fake::studio_sample();
                if let Ok(id) = self.backend.create_draft(Kind::Thread, &md) {
                    self.set_query_text("", window, cx);
                    self.current = None;
                    self.open(&id, window, cx);
                }
            }
            Setup::FullEditor => {
                self.tutorial_setup(Setup::StudioSample, window, cx);
                self.studio_set_view(ViewMode::Studio, cx);
            }
            Setup::EchoedQuote => {
                self.tutorial_tidy(window, cx);
                let md = crate::fake::echoed_quote_sample();
                if let Ok(id) = self.backend.create_draft(Kind::Thread, &md) {
                    self.set_query_text("", window, cx);
                    self.current = None;
                    self.open(&id, window, cx);
                }
                self.studio_set_view(ViewMode::Studio, cx);
            }
            Setup::Tk(instruction) => {
                self.tutorial_tidy(window, cx);
                self.studio_set_view(ViewMode::Write, cx);
                self.tutorial_open(steps::DRAFT, window, cx);
                let old = self.editor.read(cx).value().to_string();
                let base = match old.find(" [TK]") {
                    Some(i) => old[..i].to_string(),
                    None => old.clone(),
                };
                let new = format!("{base} [TK]{instruction}[/TK]");
                let caret = new.len() - "[/TK]".len();
                self.splice_editor(&old, &new, Some(caret), window, cx);
            }
            Setup::Long(sentence) => {
                self.tutorial_tidy(window, cx);
                self.studio_set_view(ViewMode::Write, cx);
                self.tutorial_open(steps::DRAFT, window, cx);
                let old = self.editor.read(cx).value().to_string();
                let mut new = old.clone();
                while blyg_core::published_len(&new) <= 1100 {
                    new.push(' ');
                    new.push_str(sentence.trim());
                }
                let end = new.len();
                self.splice_editor(&old, &new, Some(end), window, cx);
            }
            Setup::Versioned => {
                self.tutorial_tidy(window, cx);
                self.tutorial_open(steps::VERSIONED, window, cx);
            }
            Setup::Edited(sentence) => {
                self.tutorial_tidy(window, cx);
                self.studio_set_view(ViewMode::Write, cx);
                self.tutorial_open(steps::VERSIONED, window, cx);
                let old = self.editor.read(cx).value().to_string();
                if !old.contains(sentence) {
                    let new = format!("{} {sentence}", old.trim_end());
                    let end = new.len();
                    self.splice_editor(&old, &new, Some(end), window, cx);
                }
            }
            Setup::Conflict => {
                self.tutorial_tidy(window, cx);
                self.studio_set_view(ViewMode::Write, cx);
                self.tutorial_open(steps::CONFLICTED, window, cx);
                // Its sheet opens through the Conflict event, as a real one.
                if let Some(f) = &self.fake {
                    f.trigger_conflict(&LocalId(steps::CONFLICTED.into()));
                }
            }
            Setup::Posts => {
                self.tutorial_tidy(window, cx);
                self.back_to_search(window, cx);
            }
            Setup::Thread => {
                self.tutorial_tidy(window, cx);
                self.tutorial_open(steps::THREAD, window, cx);
            }
            Setup::Mentions(text) => {
                self.tutorial_tidy(window, cx);
                self.studio_set_view(ViewMode::Write, cx);
                self.tutorial_open(steps::DRAFT, window, cx);
                let old = self.editor.read(cx).value().to_string();
                let base = match old.find(text) {
                    Some(i) => old[..i].trim_end().to_string(),
                    None => old.trim_end().to_string(),
                };
                let new = format!("{base}\n\n{text}");
                let end = new.len();
                self.splice_editor(&old, &new, Some(end), window, cx);
            }
            Setup::Stream => {
                self.tutorial_reading(ReadMode::Stream, window, cx);
                // The newest, whatever an earlier step left selected.
                self.stream_select(0, window, cx);
            }
            Setup::StreamLead => {
                self.tutorial_reading(ReadMode::Stream, window, cx);
                let ix = self
                    .reading
                    .shown_rows()
                    .position(|r| r.remote_id == steps::REVISED);
                match ix {
                    Some(ix) => self.stream_select(ix, window, cx),
                    None => self.stream_move(1, window, cx),
                }
            }
            Setup::StreamQuote => {
                self.tutorial_reading(ReadMode::Stream, window, cx);
                let ix = self
                    .reading
                    .shown_rows()
                    .position(|r| r.remote_id == steps::QUOTING);
                match ix {
                    Some(ix) => self.stream_select(ix, window, cx),
                    None => self.stream_move(1, window, cx),
                }
            }
            Setup::StreamGenerated => {
                self.tutorial_reading(ReadMode::Stream, window, cx);
                let ix = self
                    .reading
                    .shown_rows()
                    .position(|r| r.remote_id == steps::GENERATED);
                match ix {
                    Some(ix) => self.stream_select(ix, window, cx),
                    None => self.stream_move(1, window, cx),
                }
            }
            Setup::Lineage => {
                self.tutorial_setup(Setup::StreamQuote, window, cx);
                let at = self
                    .reading
                    .rows
                    .iter()
                    .find(|r| r.remote_id == steps::QUOTING)
                    .map(|r| r.origin.clone());
                if let Some(origin) = at {
                    self.open_lineage(origin, steps::QUOTING.into(), window, cx);
                }
            }
            // --- catch up ---
            Setup::StreamCatchUp => {
                self.tutorial_reading(ReadMode::Stream, window, cx);
                let ix = self
                    .reading
                    .shown_rows()
                    .position(|r| r.remote_id == steps::CATCH_UP);
                match ix {
                    Some(ix) => self.stream_select(ix, window, cx),
                    None => self.stream_move(1, window, cx),
                }
            }
            Setup::Reader => {
                self.tutorial_reading(ReadMode::Reader, window, cx);
                if let Some(key) = self.tutorial_reading_key(steps::QUOTED) {
                    self.open_reading(key, window, cx);
                }
            }
            Setup::Thicket => {
                self.tutorial_reading(ReadMode::Reader, window, cx);
                if let Some(key) = self.tutorial_reading_key(steps::QUOTING) {
                    self.open_reading(key, window, cx);
                }
            }
            // --- hoppers ---
            Setup::Hoppers => {
                self.tutorial_reading(ReadMode::Reader, window, cx);
                self.select_source(
                    crate::app::reading::sources_vm::Source::Hopper(
                        crate::fake::reading_seed::HOPPER_SLOW.into(),
                    ),
                    cx,
                );
                let first = self
                    .reading
                    .shown_rows()
                    .next()
                    .map(crate::app::reading::vm::key);
                if let Some(key) = first {
                    self.open_reading(key, window, cx);
                }
            }
            Setup::HopperSeveral => {
                self.tutorial_reading(ReadMode::Reader, window, cx);
                let two: Vec<_> = self
                    .reading
                    .shown_rows()
                    .take(2)
                    .map(crate::app::reading::vm::key)
                    .collect();
                if let [first, second] = two.as_slice() {
                    self.open_reading(first.clone(), window, cx);
                    self.reading.picked.toggle(second, Some(first));
                    cx.notify();
                }
            }
            Setup::Walked => {
                self.tutorial_setup(Setup::Thicket, window, cx);
                let origin = self
                    .reading
                    .rows
                    .iter()
                    .find(|r| r.remote_id == steps::QUOTED)
                    .map(|r| r.origin.clone());
                if let Some(origin) = origin {
                    self.browse_follow(
                        blyg_core::browse::BrowseVia::Quote,
                        origin,
                        steps::QUOTED.into(),
                        None,
                        window,
                        cx,
                    );
                }
            }
            Setup::Stub => {
                self.tutorial_reading(ReadMode::Reader, window, cx);
                let item = self
                    .reading
                    .rows
                    .iter()
                    .find(|r| r.remote_id == steps::STUBBED)
                    .cloned();
                if let Some(item) = item {
                    self.item_action(item, "Reply", window, cx);
                }
                self.stub_choose_passage(window, cx);
            }
            Setup::Browser => {
                self.tutorial_setup(Setup::Reader, window, cx);
                self.browser_tour_open(window, cx);
            }
            Setup::NotesLibrary => {
                self.tutorial_setup(Setup::Reader, window, cx);
                self.ext_lib_choose(None, window, cx);
                if self.ext_library().is_some() || self.ext_notes_on() {
                    self.ext_lib_show(window, cx);
                } else {
                    self.open_notes(window, cx);
                }
            }
            Setup::CrossPost => {
                self.tutorial_setup(Setup::Browser, window, cx);
                self.browser.automation.tour_sample(true);
            }
            Setup::Palette => {
                self.tutorial_setup(Setup::Posts, window, cx);
                self.ext_toggle_palette(window, cx);
            }
            Setup::AutoCrossPost => {
                self.tutorial_setup(Setup::Posts, window, cx);
                self.tutorial_open(steps::VERSIONED, window, cx);
                self.ext_tour_auto_sample(cx);
            }
            Setup::Consent => {
                self.tutorial_setup(Setup::Posts, window, cx);
                self.ext_tour_consent(window, cx);
            }
            Setup::Subscriptions => {
                self.tutorial_tidy(window, cx);
                self.show_view(View::Subscriptions, window, cx);
            }
            // --- 0.33.0 --- a sample source in the trash, put there again
            // on Back or a second walk (Restore took it out).
            Setup::Trash => {
                self.tutorial_tidy(window, cx);
                let empty = self
                    .backend
                    .subscription_trash()
                    .is_some_and(|t| t.entries.is_empty());
                if empty {
                    let _ = self.backend.unsubscribe(&steps::TRASHED.into());
                }
                self.show_view(View::Subscriptions, window, cx);
            }
            // --- 0.24.0 --- each starts from the sample's own state, so Back
            // and a second walk find the key working again.
            Setup::Background => {
                self.tutorial_reading(ReadMode::Reader, window, cx);
                if let Some(key) = self.tutorial_reading_key(steps::BACKGROUND) {
                    let _ = self.backend.set_reading_placement(&key, false, None);
                    self.reading_changed(cx);
                    self.open_reading(key, window, cx);
                }
            }
            Setup::ShelfAdd | Setup::ShelfLens => {
                self.tutorial_reading(ReadMode::Reader, window, cx);
                if let Some(key) = self.tutorial_reading_key(steps::SHELVED) {
                    let entry = blyg_core::shelf::Entry::new(key.0.clone(), key.1.clone());
                    let on = setup == Setup::ShelfLens;
                    let _ = self.backend.set_entry_on_shelf(&entry, on);
                    self.reload_reading_shelf();
                    self.reading.refilter();
                    if !on {
                        self.open_reading(key, window, cx);
                    }
                }
                cx.notify();
            }
            Setup::MentionsFeed => {
                if let Some(f) = &self.fake {
                    f.add_mentions_sample();
                }
                self.tutorial_reading(ReadMode::Reader, window, cx);
                cx.notify();
            }
            // --- 0.28.0 --- Reader on the Feed, pace-layered again (so a
            // second walk finds the click working).
            Setup::FeedOrder => {
                self.tutorial_reading(ReadMode::Reader, window, cx);
                self.set_reader_order(blyg_core::order::ReaderOrder::PaceLayered, cx);
                cx.notify();
            }
            // --- 0.31.0 --- The tour's own sample blyg (never yours) hands
            // its Agentic feed to the built-in digest, so ⇧⌘E has a writer.
            Setup::AgenticDigest => {
                self.tutorial_setup(Setup::FeedOrder, window, cx);
                if let Ok(mut s) = self.backend.server_ai_settings() {
                    s.agentic_driver = Some(blyg_core::agentic::Driver::Resident);
                    if self.backend.save_server_ai_settings(&s).is_ok() {
                        self.reading.agentic.driver = s.agentic_driver;
                    }
                }
                cx.notify();
            }
            // --- 0.26.0 --- Settings over the published post, at the row.
            Setup::QuietWriting => {
                self.tutorial_setup(Setup::Versioned, window, cx);
                self.quiet.row.set(None);
                if !self.sheet.is::<crate::app::SettingsSheet>() {
                    self.open_settings(&crate::app::OpenSettings, window, cx);
                }
                // --- ux 0.29 --- the row is below the fold: bring it up.
                self.quiet.reveal.set(true);
            }
            // --- 0.27.0 --- a fresh draft each time, so a step done
            // before (the sample published, its spans rewritten) starts over.
            Setup::Tangle => {
                self.tutorial_tidy(window, cx);
                let md = crate::fake::tangle_seed::SAMPLE;
                if let Ok(id) = self.backend.create_draft(Kind::Thread, md) {
                    self.set_query_text("", window, cx);
                    self.current = None;
                    self.open(&id, window, cx);
                }
                self.studio_set_view(ViewMode::Split, cx);
            }
            Setup::Parts => {
                self.tutorial_reading(ReadMode::Stream, window, cx);
                let thread = crate::fake::background_seed::thread_key();
                match self.reading.shown_pos(&thread) {
                    Some(ix) => self.stream_select(ix, window, cx),
                    None => self.stream_move(1, window, cx),
                }
            }
            Setup::Maths(tex) => {
                self.tutorial_tidy(window, cx);
                let md = format!(
                    "The area of a circle: {tex}, near enough.\n\nBasel's sum:\n\n\
                     $$\\sum_{{n=1}}^{{\\infty}} \\frac{{1}}{{n^2}} = \\frac{{\\pi^2}}{{6}}$$\n\n\
                     The print run cost $5 and $10.\n"
                );
                if let Ok(id) = self.backend.create_draft(Kind::Fragment, &md) {
                    self.set_query_text("", window, cx);
                    self.current = None;
                    self.open(&id, window, cx);
                }
                self.studio_set_view(ViewMode::Split, cx);
                if let Some(at) = md.find(tex) {
                    self.editor.update(cx, |s, cx| {
                        s.focus(window, cx);
                        s.set_selected_range(at..at + tex.len(), cx);
                    });
                }
            }
        }
    }

    /// Whether the step's setup ran before what it needs was there: the
    /// reading screen with nothing listed yet, or the extensions palette
    /// before the tour's sample extensions said what they offer.
    fn tutorial_setup_waits(&self, setup: Setup, window: &Window, cx: &App) -> bool {
        match setup {
            Setup::Palette => {
                self.ext_tour_on()
                    && self.ext.host.as_ref().is_some_and(|h| {
                        h.palette(self.ext_screen(window, cx), self.current.is_some())
                            .is_empty()
                    })
            }
            _ => self.reading.view == View::Reading && self.reading.shown_rows().next().is_none(),
        }
    }

    /// `BLYGGER_DEMO=tut-<id>+`: what the step's key does, the way a click
    /// or a key would (screenshots of the step after its key).
    pub(super) fn tutorial_demo_act(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(t) = self.onboarding.tutorial.as_mut() {
            t.hold = true;
        }
        match id {
            "stream" | "generated" => self.stream_open_selected(window, cx),
            "echoed-quote" => self.publish(window, cx),
            "original" => {
                let origin = self
                    .reading
                    .rows
                    .iter()
                    .find(|r| r.remote_id == steps::QUOTED)
                    .map(|r| r.origin.clone());
                if let Some(origin) = origin {
                    self.open_original(origin, steps::QUOTED.into(), Some(1), window, cx);
                }
            }
            "reader" => self.set_read_mode(ReadMode::Reader, window, cx),
            // --- 0.14.0 ---
            "switcher" => {
                window.dispatch_action(Box::new(crate::app::switcher::ShowBlygSwitcher), cx)
            }
            "compose" => {
                self.focus_compose(window, cx);
                if let Some(e) = self.reading.compose.editor.clone() {
                    e.update(cx, |s, cx| {
                        s.set_value("Tide tables, read aloud, are nearly a poem.", window, cx)
                    });
                }
            }
            "thicket" => {
                self.tutorial_setup(Setup::Walked, window, cx);
            }
            "history" => self.toggle_browse_history(cx),
            // --- hoppers --- (several: on the two posts the step picked)
            "hoppers" | "hopper-several" => self.open_hopper_picker(window, cx),
            "stub-passage" => self.studio_demo_select_passage(),
            "notes" => self.open_notes(window, cx),
            "browser" | "browser-windows" => self.close_browser(window, cx),
            "mentions" => self.demo_type("@", window, cx),
            "quotes" => self.open_quote_picker(window, cx),
            "discard" => window.dispatch_action(Box::new(crate::app::discard::DiscardChanges), cx),
            "own-post" => self.post_action("Reply", window, cx),
            "lineage" => self.toggle_lineage(window, cx),
            "ring" => self.lineage_open_ring(cx),
            "catch-up" => self.catch_up_key(window, cx), // --- catch up ---
            // --- 0.24.0 ---
            "background" => self.background_key(cx),
            "shelf-add" => {
                if let Some(key) = self.tutorial_reading_key(steps::SHELVED) {
                    self.toggle_reading_shelf(key, cx);
                }
            }
            "shelf-lens" => self.select_source(
                crate::app::reading::sources_vm::Source::Smart(
                    crate::app::reading::sources_vm::Smart::Shelf,
                ),
                cx,
            ),
            "mentions-feed" => {
                self.select_source(crate::app::reading::sources_vm::Source::Mentions, cx)
            }
            // --- 0.28.0 ---
            "feed-order" => self.set_reader_order(blyg_core::order::ReaderOrder::Newest, cx),
            "raw-tab" => self.select_source(
                crate::app::reading::sources_vm::Source::Smart(
                    crate::app::reading::sources_vm::Smart::Raw,
                ),
                cx,
            ),
            "count-read" => {
                let k = self.reading.sel.clone();
                if let Some(k) = k {
                    self.stream_read_more(k, window, cx);
                }
            }
            "agentic-edition" => self.select_source(
                crate::app::reading::sources_vm::Source::Smart(
                    crate::app::reading::sources_vm::Smart::Agentic,
                ),
                cx,
            ),
            "discover" => self.open_discover(window, cx),
            "quiet-writing" => {
                self.set_quiet_writing(true, cx);
            } // --- 0.26.0 ---
            "interface-size" => self.open_settings(&crate::app::OpenSettings, window, cx), // --- 0.35.0 ---
            "more-menu" => self.tutorial_open_more(cx),
            // --- 0.27.0 --- the publish sheet, then its ⏎: the confirm step.
            "tangle" => {
                self.publish(window, cx);
                self.do_publish(String::new(), window, cx);
            }
            "maths" => window.dispatch_action(Box::new(crate::app::format::InsertFormula), cx),
            "format-row" => {
                window.dispatch_action(Box::new(crate::app::format::row::ToggleFormatRow), cx)
            }
            "new" => self.start_new_post(window, cx),
            "opml" => self.opml_pick(window, cx),
            "trash" => self.trash_restore_clicked(steps::TRASHED.into(), window, cx),
            "clip" => self.browser_clip(window, cx),
            "cross-post" => self.close_browser(window, cx),
            // --- ux 0.28 --- ⌃⌘P, the auto cross-post step's key; the Post
            // menu's Extensions palette for the extensions step.
            "auto-crosspost" => self.toggle_palette(window, cx),
            "extensions" => self.ext_toggle_palette(window, cx),
            // --- flow ---
            "palette" => self.toggle_palette(window, cx),
            "focus" => self.enter_focus(window, cx),
            "serendipity" => self.start_new_post(window, cx),
            "manage" => {
                self.ext.overlay = None;
                self.ext_open_manage(window, cx);
            }
            "slots" => {
                let item = self.reading.sel.as_ref().and_then(|k| {
                    self.reading
                        .rows
                        .iter()
                        .find(|r| r.subscription_id == k.0 && r.remote_id == k.1)
                        .cloned()
                });
                if let Some(item) = item {
                    self.slots_open(item, window, cx);
                    self.slots_choose(0, cx);
                }
            }
            "notes-library" => {
                let garden = self
                    .ext_libraries()
                    .into_iter()
                    .find(|l| l.library.title == "Garden");
                if let Some(l) = garden {
                    self.ext_lib_choose(Some(l.library.id), window, cx);
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ drawing

    /// Where a region is on screen: (x, y, w, h), from the same layout rules
    /// `render` uses.
    pub(super) fn tutorial_region(&self, region: Region, window: &Window) -> Option<Rect> {
        let vp = window.viewport_size();
        let (full, h) = (f32::from(vp.width), f32::from(vp.height));
        // --- side --- the screens fit left of the docked drawers and tabs.
        let w = self.tutorial_content_w(full);
        let top = self.titlebar_h();
        let body_top = top + self.omni_h();
        let body_h = (h - self.status_h() - body_top).max(0.);
        let view = self.studio.view;
        let (show_list, show_preview) = (view.list_visible(), view.preview_visible());
        let stacked = self.prefs.layout == crate::prefs::LayoutPref::Stacked;
        let list_w = (w * if show_preview { 0.24 } else { 0.38 }).round();
        let rest = if stacked || !show_list {
            w
        } else {
            w - list_w - 1.
        };
        let pane_w = if show_preview {
            (rest * self.side_preview_share(px(rest))).floor()
        } else {
            rest
        };
        let list = if !show_list {
            None
        } else if stacked {
            Some((0., body_top, w, (h * 0.34).round()))
        } else {
            Some((0., body_top, list_w, body_h))
        };
        let editor = match (show_list, stacked, list) {
            (true, true, Some((_, _, _, lh))) => (0., body_top + lh, pane_w, body_h - lh),
            (true, false, _) => (list_w + 1., body_top, pane_w, body_h),
            _ => (0., body_top, pane_w, body_h),
        };
        Some(match region {
            Region::Whole => return None,
            Region::Omnibar => (0., top, w, self.omni_h()),
            Region::Search => match list {
                Some((_, _, lw, lh)) if !stacked => (0., top, lw, self.omni_h() + lh),
                Some((_, _, _, lh)) => (0., top, w, self.omni_h() + lh),
                None => (0., top, w, self.omni_h()),
            },
            Region::List => list?,
            Region::Editor => editor,
            Region::Counter => (
                0.,
                h - self.status_h(),
                230. * self.prefs.ui_scale.get(),
                self.status_h(),
            ),
            // Where the open sheet rests (it slides in from above).
            Region::Sheet => {
                if !self.sheet.is_open() {
                    return None;
                }
                let b = self.onboarding.sheet_at.get()?;
                (
                    f32::from(b.left()),
                    top,
                    f32::from(b.size.width),
                    f32::from(b.size.height),
                )
            }
            Region::NotesDrawer => {
                if !self.notes.drawn() {
                    return None;
                }
                let nw = self.notes.dock_w;
                (
                    w + self.nearby.dock_w,
                    top,
                    nw.min(full),
                    h - top - self.status_h(),
                )
            }
            Region::ScreenHeader => {
                if self.reading.view == View::Posts {
                    return None;
                }
                (0., top, w, self.omni_h())
            }
            Region::MacroRun => {
                if let Some([_, chrome]) = self.browser_rects(full, h) {
                    chrome
                } else if self.browser.automation.folded_run(self.browser.open) {
                    (0., h - self.status_h(), full, self.status_h())
                } else {
                    return None;
                }
            }
            Region::Stream
            | Region::StreamPost
            | Region::Reader
            | Region::ReaderPost
            | Region::Compose => return self.tutorial_reading_region(region, w, h),
            Region::BrowserChrome => return self.browser_rects(full, h).map(|[_, c]| c),
            // --- 0.26.0 --- where the reading pane drew ⋯ More, a little
            // larger than the chip.
            Region::MoreChip => {
                if self.reading.view != View::Reading || self.reading.opened.is_none() {
                    return None;
                }
                let b = self.onboarding.more_chip.get()?;
                let r = (
                    f32::from(b.left()) - 6.,
                    f32::from(b.top()) - 6.,
                    f32::from(b.size.width) + 12.,
                    f32::from(b.size.height) + 12.,
                );
                if r.2 < 20. || r.3 < 20. {
                    return None;
                }
                r
            }
            // --- 0.26.0 --- where Settings drew the row.
            Region::QuietSetting => {
                if !self.sheet.is::<crate::app::SettingsSheet>() {
                    return None;
                }
                let b = self.quiet.row.get()?;
                let r = (
                    f32::from(b.left()),
                    f32::from(b.top()),
                    f32::from(b.size.width),
                    f32::from(b.size.height),
                );
                if r.2 < 8. || r.3 < 8. {
                    return None;
                }
                r
            }
        })
    }

    /// --- 0.26.0 --- The open post's ⋯ More chip, with a marker that
    /// records where it's drawn (the tour's ring). The reading pane wraps
    /// its chip in this.
    pub(crate) fn tour_marked_more(&self, chip: AnyElement) -> AnyElement {
        let at = self.onboarding.more_chip.clone();
        div()
            .relative()
            .child(chip)
            .child(
                canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .into_any_element()
    }

    /// Notes where something was drawn in `at`, and while the tour is up
    /// draws again when that changed, so the step's ring is round it.
    pub(crate) fn tour_mark(
        &self,
        at: &super::Mark,
        cx: &Context<Self>,
    ) -> impl Fn(Bounds<Pixels>, &mut App) + 'static {
        let at = at.clone();
        let view = (self.onboarding.tutorial.is_some()).then(|| cx.entity().downgrade());
        move |b, cx| {
            if at.replace(Some(b)) != Some(b)
                && let Some(view) = view.clone()
            {
                cx.defer(move |cx| {
                    view.update(cx, |_, cx| cx.notify()).ok();
                });
            }
        }
    }

    /// The Stream | Reader toggle, marked for the tour's ring.
    pub(crate) fn tour_marked_toggle(&self, toggle: AnyElement, cx: &Context<Self>) -> AnyElement {
        let mark = self.tour_mark(&self.onboarding.mode_toggle, cx);
        div()
            .relative()
            .child(toggle)
            .child(
                canvas(move |b, _, cx| mark(b, cx), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .into_any_element()
    }

    /// `BLYGGER_DEMO=tut-more-menu+`: ⋯ More's menu, as a click on the
    /// chip opens it (below the chip, or at the pane's corner before it's
    /// drawn).
    fn tutorial_open_more(&mut self, cx: &mut Context<Self>) {
        let at = self
            .onboarding
            .more_chip
            .get()
            .map_or(point(px(400.), px(400.)), |b| b.bottom_left());
        self.open_source_menu(
            crate::app::reading::sources::MenuTarget::PostMore,
            at,
            false,
            cx,
        );
    }

    /// --- side --- The width the screens get in a window `full` wide: left
    /// of the docked drawers and the tab bar.
    fn tutorial_content_w(&self, full: f32) -> f32 {
        (full - f32::from(self.side_room())).max(0.)
    }

    /// The reading screen's regions (the same layout rules as
    /// `render_reading_screen`, `render_stream_body` and the three panes).
    fn tutorial_reading_region(&self, region: Region, w: f32, h: f32) -> Option<Rect> {
        if self.reading.view != View::Reading || !self.reading.available {
            return None;
        }
        // Below the screen header, above the compose box.
        let top = self.titlebar_h() + self.omni_h();
        let body_h = (h - self.status_h() - top - self.tutorial_compose_h()).max(0.);
        let stream = self.reading.mode == ReadMode::Stream;
        let sources_w = if self.reading.sources_open {
            self.reading.sources_w
        } else {
            0.
        };
        match region {
            Region::Stream if stream => {
                let pane = self
                    .reading
                    .opened
                    .as_ref()
                    .map_or(0., |_| stream_pane_w(w));
                Some((0., top, w - pane, body_h))
            }
            Region::StreamPost if stream => {
                let list = &self.reading.stream.list;
                let ix = self
                    .reading
                    .sel
                    .as_ref()
                    .and_then(|k| self.reading.shown_pos(k))?;
                let b = list.bounds_for_item(ix)?;
                let vp = list.viewport_bounds();
                let y0 = f32::from(b.top().max(vp.top()));
                let y1 = f32::from(b.bottom().min(vp.bottom()));
                (y1 - y0 > 8.).then(|| (f32::from(b.left()), y0, f32::from(b.size.width), y1 - y0))
            }
            // The Stream | Reader toggle, where the header drew it.
            Region::Reader if stream || !self.reading.sources_open => {
                let b = self.onboarding.mode_toggle.get()?;
                Some((
                    f32::from(b.left()) - 4.,
                    f32::from(b.top()) - 4.,
                    f32::from(b.size.width) + 8.,
                    f32::from(b.size.height) + 8.,
                ))
            }
            Region::Reader => Some((0., top, sources_w, body_h)),
            Region::ReaderPost if !stream => {
                let list_w = w * if self.reading.sources_open { 0.3 } else { 0.38 };
                let x = (sources_w + list_w + 1.).round();
                Some((x, top, (w - x).max(0.), body_h))
            }
            Region::Compose => {
                let b = self.reading.compose.bounds.get()?;
                let r = (
                    f32::from(b.left()),
                    f32::from(b.top()),
                    f32::from(b.size.width),
                    f32::from(b.size.height),
                );
                (r.2 > 8. && r.3 > 8.).then_some(r)
            }
            _ => None,
        }
    }

    /// The reading screen's compose box's height (0 off the reading
    /// screen, or before it's drawn).
    fn tutorial_compose_h(&self) -> f32 {
        if self.reading.view != View::Reading {
            return 0.;
        }
        self.reading
            .compose
            .bounds
            .get()
            .map_or(0., |b| f32::from(b.size.height))
    }

    /// --- blyg switcher --- The tour runs on sample data: switching,
    /// adding or signing out of a blyg waits until it ends (true: refused,
    /// and said so).
    pub(in crate::app) fn tutorial_keeps_blyg(&mut self, cx: &mut Context<Self>) -> bool {
        if self.onboarding.tutorial.is_none() {
            return false;
        }
        self.show_toast(
            "The tour stays on its sample blyg",
            Some("Switch blygs once it ends".into()),
            cx,
        );
        true
    }

    /// Whether the tour hides the reading pane's WebView. A native view
    /// draws over everything GPUI draws, so it stays hidden unless the post
    /// it shows is clear of the tour card (bottom left): the stream's side
    /// pane or the Reader's post pane on the Reading screen, in a window
    /// wide enough. Never under the what's-new card or beside the lineage
    /// sheet (the card moves right for it).
    /// Where the reader's web view is while the tour lets it show: from
    /// its left edge to the window's right, the whole height (None while
    /// it's hidden).
    fn tutorial_reader_rect(&self, window: &Window) -> Option<Rect> {
        if self.tutorial_hides_reader(window) {
            return None;
        }
        let vp = window.viewport_size();
        let (full, h) = (f32::from(vp.width), f32::from(vp.height));
        let w = self.tutorial_content_w(full);
        let left = match self.reading.mode {
            ReadMode::Stream => w - stream_pane_w(w),
            ReadMode::Reader => self.tutorial_reading_region(Region::ReaderPost, w, h)?.0,
        };
        Some((left, 0., full - left, h))
    }

    pub(crate) fn tutorial_hides_reader(&self, window: &Window) -> bool {
        let Some(t) = self.onboarding.tutorial.as_ref() else {
            return false;
        };
        if t.on_card() || self.lineage_open() || self.reading.view != View::Reading {
            return true;
        }
        self.tutorial_reader_left(window)
            .is_none_or(|x| x < CARD_LEFT + self.tutorial_card_w(window) + 8.)
    }

    /// The left edge of the reading pane's web view, hidden or not.
    fn tutorial_reader_left(&self, window: &Window) -> Option<f32> {
        let vp = window.viewport_size();
        let (w, h) = (
            self.tutorial_content_w(f32::from(vp.width)),
            f32::from(vp.height),
        );
        match self.reading.mode {
            ReadMode::Stream => Some(w - stream_pane_w(w)),
            ReadMode::Reader => self
                .tutorial_reading_region(Region::ReaderPost, w, h)
                .map(|r| r.0),
        }
    }

    /// The card's width: [`CARD_W`], larger with the interface's text as far
    /// as the window has room. A web view draws over the card, so it stops
    /// short of one that left room for the card at 100%; a reading sheet is
    /// beside it and keeps its own room (`tutorial_card_inset`).
    fn tutorial_card_w(&self, window: &Window) -> f32 {
        let vp = window.viewport_size();
        let (w, h) = (f32::from(vp.width), f32::from(vp.height));
        let least = CARD_W.min(w * 0.9);
        if self.reading.sheet.is_some() {
            return least;
        }
        let wide = (CARD_W * self.prefs.ui_scale.get()).min(w * 0.9);
        let pane = self.browser_rects(w, h).map(|[pane, _]| pane.0);
        let reader = (self.reading.view == View::Reading && !self.lineage_open())
            .then(|| self.tutorial_reader_left(window))
            .flatten();
        pane.into_iter()
            .chain(reader)
            .map(|left| left - CARD_LEFT - 8.)
            .filter(|room| *room >= least)
            .fold(wide, f32::min)
    }

    /// What covers the panes right now: the browser pane, the notes drawer
    /// and the stream's side pane (a ring around a pane under one of them
    /// would draw over it).
    fn tutorial_overlays(&self, region: Region, full: f32, h: f32) -> Vec<Rect> {
        let mut v = Vec::new();
        if !matches!(region, Region::BrowserChrome | Region::MacroRun)
            && let Some([pane, _]) = self.browser_rects(full, h)
        {
            v.push(pane);
        }
        // --- side --- the notes pane is docked: nothing under it, but the
        // stream's side pane sits left of it.
        let w = self.tutorial_content_w(full);
        if self.reading.view == View::Reading
            && self.reading.mode == ReadMode::Stream
            && self.reading.opened.is_some()
        {
            let pw = stream_pane_w(w);
            v.push((
                w - pw,
                self.titlebar_h() + self.omni_h(),
                pw,
                (h - self.status_h()
                    - self.titlebar_h()
                    - self.omni_h()
                    - self.tutorial_compose_h())
                .max(0.),
            ));
        }
        v
    }

    /// Where the step's ring goes, if anywhere. A sheet or picker the step
    /// opened sits on top of the panes: a ring around a pane would draw over
    /// it (only a Sheet step rings the sheet). So do the browser pane, the
    /// notes drawer and the stream's side pane wherever they cover the
    /// region (only the browser step rings the browser pane).
    pub(super) fn tutorial_ring(
        &self,
        region: Region,
        window: &Window,
        cx: &App,
    ) -> Option<(f32, f32, f32, f32)> {
        let assist = self.assist.read(cx);
        let covered = self.sheet.is_open()
            || self.reading.sheet.is_some()
            || self.ai.has_overlay()
            || self.ext.has_overlay() // --- extensions --- its sheets
            || self.profile_sheet_open()
            // The editor's @-mention popup and spelling menu.
            || assist.mention_open()
            || assist.menu_open();
        // --- 0.26.0 --- the Quiet writing row is on the Settings page.
        if covered && region != Region::Sheet && region != Region::QuietSetting {
            return None;
        }
        let rect = self.tutorial_region(region, window)?;
        // The browser pane, the notes drawer and the stream's side pane
        // sit over the panes too (only the browser step rings its pane).
        let vp = window.viewport_size();
        let (w, h) = (f32::from(vp.width), f32::from(vp.height));
        if self
            .tutorial_overlays(region, w, h)
            .iter()
            .any(|o| overlaps(rect, *o))
        {
            return None;
        }
        Some(rect)
    }

    pub(super) fn render_tutorial(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let t = self.onboarding.tutorial.as_ref()?;
        if !t.news.is_empty() {
            return Some(self.render_whats_new(cx));
        }
        if t.chooser {
            return Some(self.render_tour_chooser(cx));
        }
        let p = self.palette;
        let step = t.current();
        let (pos, count, pick, done) = (t.pos, t.run.len(), t.pick, t.done);
        let last = pos + 1 == count;
        let end_card = step.keys.is_empty();
        // The end card says which tour it ends.
        let title = match (end_card, pick) {
            (true, Pick::Feature(n)) => format!("That's {}", TOURS[n].title),
            (true, Pick::News) => "That's what's new".to_string(),
            _ => step.title.get().to_string(),
        };
        let tour_name = match pick {
            Pick::News => "WHAT'S NEW".to_string(),
            _ => pick
                .tour()
                .map_or("TOUR".into(), |t| t.title.to_uppercase()),
        };
        let buttons = super::show_buttons(cx);
        let hotkey = crate::prefs::hotkey_glyphs(&self.prefs.hotkey);
        let caption = step.caption.get().replace("{hotkey}", &hotkey);
        // --- ux 0.29 --- a chord in the caption never breaks across lines
        // ("⌥" at a line's end, "⌘U" on the next).
        let caption = keep_chords_together(&caption);
        let scale = self.prefs.ui_scale.get();
        let card_w = self.tutorial_card_w(window);
        let compose_h = match step.region {
            Region::Compose => self.tutorial_compose_h(),
            _ => 0.,
        };
        // The card's corner, and the height it may have there.
        let (corner, room, foot) = {
            // Bottom right too over Settings, whose rows start at the left.
            let lineage = self.lineage_open() || self.sheet.is::<crate::app::SettingsSheet>();
            let vp = window.viewport_size();
            let (w, h) = (f32::from(vp.width), f32::from(vp.height));
            // A web view (the reader, the browser pane, the preview) draws
            // over the card wherever they meet: the card goes only where
            // none is (the reader stays clear of the bottom left,
            // tutorial_hides_reader). The preview's place isn't known here:
            // while it's up the card stays bottom left.
            let preview = self.reading.view != View::Reading && self.studio.view.preview_visible();
            let web: Vec<Rect> = self
                .tutorial_reader_rect(window)
                .into_iter()
                .chain(self.browser_rects(w, h).map(|[pane, _]| pane))
                .collect();
            let ring = self
                .tutorial_ring(step.region, window, cx)
                .filter(|_| !preview);
            let bars = (self.titlebar_h(), self.status_h());
            let room_over = |foot: f32| (h - bars.0 - CARD_TOP - foot - compose_h).max(0.);
            // In a window too low for a few of its words it lies over the
            // status bar.
            let (bars, foot) = match room_over(bars.1 + CARD_FOOT) < CARD_LEAST_H * scale {
                true => ((bars.0, CARD_TOP - CARD_FOOT), CARD_TOP),
                false => (bars, bars.1 + CARD_FOOT),
            };
            let room = room_over(foot);
            let card_h = card_h_for(caption.chars().count(), card_w, scale).min(room);
            let under = ring.map_or(0., |r| h - bars.1 - CARD_FOOT - r.1 - r.3 - 8.);
            let (corner, room) = match clear_corner(ring, &web, (w, h), bars, (card_w, card_h)) {
                Some(Corner::BottomLeft) if lineage => (Corner::BottomRight, room),
                Some(c @ (Corner::TopLeft | Corner::TopRight)) => (c, room - CARD_GAP + CARD_TOP),
                Some(c) => {
                    // `card_h` is a guess: under its ring, a card that turns
                    // out taller scrolls its words and doesn't cover it.
                    let left = match c {
                        Corner::BottomAt(x) => x,
                        Corner::BottomRight => w - CARD_LEFT - card_w,
                        _ => CARD_LEFT,
                    };
                    let below = under >= CARD_LEAST_H * scale
                        && ring.is_some_and(|r| left < r.0 + r.2 && r.0 < left + card_w);
                    (c, if below { under.min(room) } else { room })
                }
                None => {
                    // Nowhere is clear: under the ring, lower, if that still
                    // leaves the card room for some of its words.
                    let corner = match lineage {
                        true => Corner::BottomRight,
                        false => Corner::BottomLeft,
                    };
                    match under >= CARD_LEAST_H * scale {
                        true => (corner, under.min(room)),
                        false => (corner, room),
                    }
                }
            };
            (corner, room, foot)
        };
        // Too low for all of it: the words scroll, and "Show this tutorial…"
        // with them, so the title, the step's key and the buttons stay.
        let low = room < CARD_H * scale;
        // In a low window Back and Next don't name their keys, at any text
        // size: where those are long ("Ctrl+Alt+→") larger text gave the
        // buttons a second line, and the words had none.
        let short = f32::from(window.viewport_size().height) < CARD_KEYS_H;
        let named = |keyed: SharedString, plain: &'static str| match short {
            true => plain.to_string(),
            false => keyed.to_string(),
        };

        let ring = |(x, y, w, h): (f32, f32, f32, f32), id: &'static str, strong: bool| {
            let el = div()
                .debug_selector(move || id.into())
                .absolute()
                .left(px(x + 2.))
                .top(px(y + 2.))
                .w(px((w - 4.).max(8.)))
                .h(px((h - 4.).max(8.)))
                .rounded(px(8.))
                .border_2()
                .border_color(p.accent.opacity(if strong { 1.0 } else { 0.55 }))
                .bg(p.accent.opacity(0.035));
            match crate::app::delight::motion("tutorial-ring") {
                // Under Reduce Motion the ring holds still.
                crate::app::delight::Motion::Still => el.into_any_element(),
                crate::app::delight::Motion::Moving => el
                    .with_animation(
                        id,
                        Animation::new(Duration::from_millis(1600)).repeat(),
                        |d, t| d.opacity(1.0 - 0.45 * (1.0 - (2.0 * t - 1.0).abs())),
                    )
                    .into_any_element(),
            }
        };
        // --- ux 0.29 --- a chord never splits across lines ("⇧" then "⌘D").
        let kbd = |k: String| {
            div()
                .flex_none()
                .whitespace_nowrap()
                .px(px(7.))
                .py(px(1.))
                .min_w(px(22.))
                .flex()
                .justify_center()
                .rounded(px(5.))
                .border_1()
                .border_b_2()
                .border_color(p.edge())
                .text_color(p.ink)
                .font_weight(FontWeight::MEDIUM)
                .ui_text(TextSize::Callout)
                .child(k)
        };
        let link = |id: &'static str, name: &'static str, label: String| {
            crate::a11y::button(id, name)
                .flex()
                .items_center()
                .gap(px(5.))
                .px(px(9.))
                .py(px(3.))
                .rounded_full()
                .border_1()
                .border_color(p.edge())
                .cursor_pointer()
                .hover(|s| s.border_color(p.accent).text_color(p.ink))
                .child(label)
        };

        let key_row = if done {
            div()
                .flex()
                .when(self.prefs.ui_scale.is_large(), |d| d.flex_wrap())
                .items_center()
                .gap(px(6.))
                .text_color(p.green_text())
                .font_weight(FontWeight::MEDIUM)
                .child("✓ That's it")
                .when(step.stay, |d| {
                    d.child(
                        div()
                            .text_color(p.muted)
                            .font_weight(FontWeight::NORMAL)
                            .child("Look around, then Next ›"),
                    )
                })
                .into_any_element()
        } else if step.keys.is_empty() {
            div().into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .text_color(p.muted)
                // "Press ⌃⌘T", but "Your turn: click" for what isn't a key.
                .child(if matches!(step.key_label.get(), "type" | "click") {
                    "Your turn:"
                } else {
                    "Press"
                })
                .child(kbd(step.key_label.get().to_string()))
                .into_any_element()
        };

        let on_launch = self.render_tutorial_checkbox("tutorial.on-launch", cx);
        let (in_body, at_foot) = match low {
            true => (Some(on_launch), None),
            false => (None, Some(on_launch)),
        };
        // Not modal: the tour is walked in the window around it. Live: a
        // new step is announced as the card changes.
        let card = crate::a11y::group("tutorial.card", crate::a11y::spoken(title.clone()))
            .ax(crate::a11y::Ax::default().live(gpui_kit::accesskit::Live::Polite))
            .debug_selector(|| "tutorial-card".into())
            .occlude()
            .absolute()
            // --- ux 0.29 --- clear of the step's ring; at the right for
            // the lineage sheet's responses row and Settings' chips.
            .map(|d| match corner {
                Corner::BottomLeft | Corner::TopLeft => d.left(px(CARD_LEFT)),
                Corner::BottomRight | Corner::TopRight => d.right(px(CARD_LEFT)),
                Corner::BottomAt(x) => d.left(px(x)),
            })
            .map(|d| match corner {
                Corner::TopLeft | Corner::TopRight => d.top(px(self.titlebar_h() + CARD_GAP)),
                // Above the compose box when the step is about it.
                Corner::BottomLeft | Corner::BottomRight | Corner::BottomAt(_) => {
                    d.bottom(px(foot + compose_h))
                }
            })
            .w(px(card_w))
            .max_h(px(room))
            .flex()
            .flex_col()
            // --- themes --- the theme's card.
            .map(|d| crate::theme_ext::card(d, &self.theme))
            .px(px(16.))
            .py(px(13.))
            .font_family(SharedString::from(self.prefs.ui().family))
            .ui_text(TextSize::CalloutLarge)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .ui_text(TextSize::CaptionLarge)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child(div().min_w_0().flex_1().truncate().child(format!(
                        "{tour_name} · {}{} · SAMPLE DATA",
                        steps::place(&t.run, pos),
                        // What this version added says so.
                        if step.since == super::whats_new::running_version() {
                            format!(" · NEW IN {}", step.since)
                        } else {
                            String::new()
                        }
                    )))
                    .child(
                        crate::a11y::button("tutorial.end", "End tour")
                            .flex_none()
                            .whitespace_nowrap()
                            .cursor_pointer()
                            .hit_tall(17.)
                            .hover(|s| s.text_color(p.ink))
                            .child("End tour ✕")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.finish_tutorial(window, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "tutorial-title".into())
                    .flex_none()
                    .mt(px(5.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .ui_text(TextSize::Title3)
                    .child(title),
            )
            .child(
                // A step's own, so the next starts at its top.
                div()
                    .id(crate::a11y::keyed("tutorial-body", step.id))
                    .debug_selector(|| "tutorial-body".into())
                    .mt(px(4.))
                    .min_h_0()
                    .scrolls_y()
                    .child(
                        div()
                            .text_color(p.ink.opacity(0.8))
                            .line_height(relative(1.45))
                            .child(caption),
                    )
                    // The quick tour's end card lists the feature tours.
                    .when(end_card && pick == Pick::Quick, |d| {
                        d.child(self.render_tour_list(true, cx).mt(px(8.)))
                    })
                    .children(in_body.map(|c| div().mt(px(9.)).child(c))),
            )
            .child(div().flex_none().mt(px(9.)).child(key_row))
            .when_some(step.button.filter(|_| buttons), |d, b| {
                d.child(
                    div()
                        .flex_none()
                        .mt(px(5.))
                        .ui_text(TextSize::Label)
                        .text_color(p.muted)
                        .child(format!("or click “{b}” in the toolbar ↑")),
                )
            })
            .child(
                div()
                    .flex_none()
                    .mt(px(12.))
                    .pt(px(9.))
                    .rule_t(&p)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(at_foot)
                    .child(
                        div()
                            .flex()
                            .when(self.prefs.ui_scale.is_large(), |d| d.flex_wrap())
                            .items_center()
                            .justify_end()
                            .gap(px(6.))
                            .ui_text(TextSize::Label)
                            .text_color(p.muted)
                            .when(pos > 0 && !end_card, |d| {
                                d.child(
                                    link(
                                        "tutorial.back",
                                        "Back",
                                        named(crate::keymap::hint("‹ Back  ⌥⌘←").into(), "‹ Back"),
                                    )
                                    .on_click(cx.listener(
                                        |this, _, window, cx| this.tutorial_back(window, cx),
                                    )),
                                )
                            })
                            // An end card: another tour, or done.
                            .when(end_card, |d| {
                                d.child(
                                    link(
                                        "tutorial.tours",
                                        "Back to the tours",
                                        "‹ Back to the tours".into(),
                                    )
                                    .debug_selector(|| "tutorial-tours".into())
                                    .on_click(cx.listener(
                                        |this, _, window, cx| this.tour_chooser(window, cx),
                                    )),
                                )
                            })
                            .child(
                                link(
                                    "tutorial.next",
                                    if last { "Done" } else { "Next" },
                                    if last {
                                        named(crate::keymap::hint("Done  ⌥⌘→").into(), "Done")
                                    } else {
                                        named(crate::keymap::hint("Next ›  ⌥⌘→").into(), "Next ›")
                                    },
                                )
                                .when(last || (done && step.stay), |d| {
                                    d.border_color(p.accent).text_color(p.accent_text())
                                })
                                .on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.tutorial_next(window, cx)
                                    }),
                                ),
                            ),
                    ),
            );

        // --- ux 0.29 --- a setup that ran before the reading list filled
        // runs again now it's there (Catch up found no post to select).
        if self
            .onboarding
            .tutorial
            .as_ref()
            .is_some_and(|t| t.setup_waits)
            && !self.tutorial_setup_waits(step.setup, window, cx)
        {
            if let Some(t) = self.onboarding.tutorial.as_mut() {
                t.setup_waits = false;
            }
            self.tutorial_setup(step.setup, window, cx);
            let seen = self.tutorial_observed(window, cx);
            if let Some(t) = self.onboarding.tutorial.as_mut() {
                t.seen = seen;
            }
        }
        let rect = self.tutorial_ring(step.region, window, cx);
        // A step entered before the Stream's list filled (the window just
        // opened) selected nothing: select the newest card once it's there,
        // so the ring has a card to go round.
        if rect.is_none()
            && step.region == Region::StreamPost
            && step.setup == Setup::Stream
            && self.reading.sel.is_none()
            && self.reading.shown_rows().next().is_some()
        {
            self.stream_select(0, window, cx);
        }
        // The stream's post has bounds only once the list has laid it out:
        // ask for a few more frames.
        if rect.is_none()
            && step.region == Region::StreamPost
            && let Some(t) = self.onboarding.tutorial.as_mut()
            && t.retries < 30
        {
            t.retries += 1;
            window.request_animation_frame();
        }
        // The matching toolbar button, a little larger than the button.
        let toolbar = step
            .button
            .filter(|_| buttons)
            .and_then(|b| self.toolbar_button_rect(b, window, cx))
            .map(|(x, y, w, h)| (x - 4., y - 4., w + 8., h + 8.));
        Some(
            div()
                .absolute()
                .inset_0()
                .children(rect.map(|r| ring(r, "tutorial-ring", true)))
                .children(toolbar.map(|r| ring(r, "tutorial-toolbar", false)))
                .child(card)
                .into_any_element(),
        )
    }
}

impl MainView {
    /// The what's-new card, centred: what changed, then the choices.
    fn render_whats_new(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette;
        let Some(t) = self.onboarding.tutorial.as_ref() else {
            return div().into_any_element();
        };
        let version = t.news.first().map_or("", |r| r.version);
        // The notes for the release this launch is (newer than the card's
        // newest entry, for a patch release), on the docs site.
        let notes = crate::update::release_notes_url(&super::whats_new::running_version());
        let has_new_step = t.news.iter().any(|r| r.first_step.is_some());
        let button = |id: &'static str, name: &'static str, label: &'static str, strong: bool| {
            crate::a11y::button(id, name)
                .px(px(11.))
                .py(px(5.))
                .rounded_full()
                .border_1()
                .border_color(if strong { p.accent } else { p.edge() })
                .text_color(if strong { p.accent_text() } else { p.ink })
                .cursor_pointer()
                .hover(|s| s.border_color(p.accent))
                .child(label)
        };
        let card = crate::a11y::dialog("whats.new", format!("What's new in Burrow {version}"))
            .track_focus(&self.onboarding.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                match ev.keystroke.key.as_str() {
                    "escape" => this.finish_tutorial(window, cx),
                    "enter" => this.whats_new_go(true, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .debug_selector(|| "whats-new".into())
            .occlude()
            .w(len(480.))
            .max_w(relative(0.92))
            .max_h_full()
            .flex()
            .flex_col()
            .map(|d| crate::theme_ext::card(d, &self.theme))
            .px(px(20.))
            .py(px(16.))
            .font_family(SharedString::from(self.prefs.ui().family))
            .ui_text(TextSize::Body)
            .child(
                div()
                    .ui_text(TextSize::CaptionLarge)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .flex_none()
                    .child("UPDATED"),
            )
            .child(
                div()
                    .debug_selector(|| "whats-new-title".into())
                    .flex_none()
                    .mt(px(4.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .ui_text(TextSize::Title2)
                    .child(format!("What's new in Burrow {version}")),
            )
            .child(
                div()
                    .id("whats-new-body")
                    .debug_selector(|| "whats-new-body".into())
                    .min_h_0()
                    .scrolls_y()
                    .child(
                        div()
                            .mt(px(8.))
                            .line_height(relative(1.45))
                            .text_color(p.ink.opacity(0.85))
                            .child(if has_new_step {
                                "The release notes say what changed. The tour shows you the \
                                 new parts."
                            } else {
                                "The release notes say what changed."
                            }),
                    )
                    .child(
                        crate::a11y::link("whats.new-notes", "Read the release notes")
                            .mt(px(8.))
                            .cursor_pointer()
                            .text_color(p.accent_text())
                            .hover(|s| s.underline())
                            .child("Read the release notes ↗")
                            .on_click(move |_, _, cx| cx.open_url(&notes)),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .mt(px(14.))
                    .pt(px(10.))
                    .rule_t(&p)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .ui_text(TextSize::Callout)
                    .child(
                        button(
                            "whats.new-skip",
                            "Skip tutorial",
                            "Skip tutorial  esc",
                            false,
                        )
                        .on_click(
                            cx.listener(|this, _, window, cx| this.finish_tutorial(window, cx)),
                        ),
                    )
                    .child(div().flex_1())
                    .child(
                        button("whats.new-tour", "Choose a tour…", "Choose a tour…", false)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.whats_new_go(false, window, cx)
                            })),
                    )
                    .when(has_new_step, |d| {
                        d.child(
                            button(
                                "whats.new-start",
                                "Show me what's new",
                                crate::keymap::hint("Show me what's new  ⏎"),
                                true,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| this.whats_new_go(true, window, cx),
                            )),
                        )
                    }),
            );
        div()
            .absolute()
            .inset_0()
            // In the middle of what the title bar leaves.
            .pt(px(self.titlebar_h() + CARD_TOP))
            .pb(px(CARD_TOP))
            .flex()
            .items_center()
            .justify_center()
            .bg(p.veil(p.shadow.opacity(0.25)))
            .child(card)
            .into_any_element()
    }
}

// ================================================================ tours

/// The feature tours walked to their end card (`state.json`).
pub(super) fn finished_tours(cx: &App) -> Vec<String> {
    super::data_dir(cx)
        .map(|d| blyg_core::state::AppState::load(&d).tours_done)
        .unwrap_or_default()
}

impl MainView {
    /// Feature tour `id` reached its end card: tick it in the chooser.
    fn tour_finished(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if self.onboarding.finished_tours.iter().any(|t| t == id) {
            return;
        }
        self.onboarding.finished_tours.push(id.into());
        if let Some(dir) = super::data_dir(cx) {
            let _ = blyg_core::state::AppState::update(&dir, |s| {
                if !s.tours_done.iter().any(|t| t == id) {
                    s.tours_done.push(id.into());
                }
            });
        }
    }

    /// The chooser's keys (its card and the onboarding's last step): ⏎
    /// the quick tour, 1–9 a feature tour. True when one was picked.
    pub(super) fn tour_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let m = &ev.keystroke.modifiers;
        if m.platform || m.control || m.alt || m.shift {
            return false;
        }
        let pick = match ev.keystroke.key.as_str() {
            "enter" => Pick::Quick,
            k => match k.parse::<usize>() {
                Ok(n) if (1..=TOURS.len()).contains(&n) => Pick::Feature(n - 1),
                _ => return false,
            },
        };
        self.tour_pick(pick, window, cx);
        true
    }

    /// The tours, one row each: the quick tour (⏎) and the feature tours
    /// (1–9), with what each covers, its length, and ✓ once walked.
    /// `compact` (the quick tour's end card): the feature tours' names only.
    pub(super) fn render_tour_list(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let large = self.prefs.ui_scale.is_large();
        let row = |id: String,
                   key: Option<String>,
                   tour: &'static steps::Tour,
                   ticked: bool,
                   primary: bool| {
            let count = steps::step_count(&steps::run(tour));
            crate::a11y::button(SharedString::from(id.replacen('-', ".", 1)), tour.title)
                .debug_selector(move || id)
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(10.))
                .py(px(if compact { 3. } else { 4. }))
                .rounded(px(7.))
                .border_1()
                .border_color(if primary { p.accent } else { p.edge() })
                .cursor_pointer()
                .hover(|s| s.border_color(p.accent))
                .children(key.map(|k| {
                    div()
                        .px(px(6.))
                        .min_w(len(22.))
                        .flex()
                        .flex_none()
                        .justify_center()
                        .rounded(px(5.))
                        .border_1()
                        .border_b_2()
                        .border_color(p.edge())
                        .text_color(p.ink)
                        .font_weight(FontWeight::MEDIUM)
                        .ui_text(TextSize::Label)
                        .child(k)
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        // The name, then its length (✓ once walked).
                        .child(
                            div()
                                .flex()
                                .when(large, |d| d.flex_wrap())
                                .items_baseline()
                                .gap(px(7.))
                                .child(
                                    div()
                                        .when(large, |d| d.max_w_full())
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if primary { p.accent_text() } else { p.ink })
                                        .child(tour.title),
                                )
                                .child(
                                    div()
                                        .ui_text(TextSize::Small)
                                        .text_color(if ticked { p.green_text() } else { p.muted })
                                        .child(if ticked {
                                            format!("✓ {count} steps")
                                        } else {
                                            format!("{count} steps")
                                        }),
                                ),
                        )
                        .when(!compact, |d| {
                            d.child(
                                div()
                                    .ui_text(TextSize::Label)
                                    .text_color(p.muted)
                                    .truncate()
                                    .child(tour.blurb),
                            )
                        }),
                )
        };
        let finished = &self.onboarding.finished_tours;
        div()
            .flex()
            .flex_col()
            .gap(px(if compact { 3. } else { 5. }))
            .when(!compact, |d| {
                d.child(
                    row(
                        "tour-quick".into(),
                        Some("⏎".into()),
                        &steps::QUICK,
                        false,
                        true,
                    )
                    .on_click(
                        cx.listener(|this, _, window, cx| this.tour_pick(Pick::Quick, window, cx)),
                    ),
                )
            })
            // The feature tours: one column on a tour card, two (1–5, 6–9)
            // on the chooser, so it fits a small window.
            .child({
                let mut rows = TOURS.iter().enumerate().map(|(n, tour)| {
                    let ticked = finished.iter().any(|t| t == tour.id);
                    let key = (!compact).then(|| (n + 1).to_string());
                    row(format!("tour-{}", tour.id), key, tour, ticked, false).on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.tour_pick(Pick::Feature(n), window, cx)
                        }),
                    )
                });
                let gap = px(if compact { 3. } else { 5. });
                let column = |d: Div| d.flex_1().min_w_0().flex().flex_col().gap(gap);
                if compact {
                    column(div()).children(rows)
                } else {
                    let left: Vec<_> = rows.by_ref().take(TOURS.len().div_ceil(2)).collect();
                    div()
                        .flex()
                        .gap(gap)
                        .child(column(div()).children(left))
                        .child(column(div()).children(rows))
                }
            })
    }

    /// The tutorial's chooser, centred: the first tour screen when the tour
    /// is started from Settings › Help, the Help menu, the what's-new card
    /// or an end card's "Back to the tours".
    fn render_tour_chooser(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette;
        let card = crate::a11y::dialog("tour.chooser", "Take a tour")
            .debug_selector(|| "tour-chooser".into())
            .track_focus(&self.onboarding.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    this.finish_tutorial(window, cx);
                } else if !this.tour_key(ev, window, cx) {
                    return;
                }
                cx.stop_propagation();
            }))
            .occlude()
            .w(len(660.))
            .max_w(relative(0.92))
            .max_h_full()
            .flex()
            .flex_col()
            .map(|d| crate::theme_ext::card(d, &self.theme))
            .px(px(20.))
            .py(px(16.))
            .font_family(SharedString::from(self.prefs.ui().family))
            .ui_text(TextSize::Body)
            .child(
                div()
                    .ui_text(TextSize::CaptionLarge)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .flex_none()
                    .child("TOURS · SAMPLE DATA"),
            )
            .child(
                div()
                    .debug_selector(|| "tour-chooser-title".into())
                    .flex_none()
                    .mt(px(4.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .ui_text(TextSize::Title2)
                    .child("Take a tour"),
            )
            .child(
                div()
                    .id("tour-chooser-body")
                    .debug_selector(|| "tour-chooser-body".into())
                    .min_h_0()
                    .scrolls_y()
                    .child(
                        div()
                            .mt(px(6.))
                            .mb(px(10.))
                            .line_height(relative(1.45))
                            .text_color(p.ink.opacity(0.85))
                            .child(
                                "A walk through the real window: you press the keys, it \
                                 shows what they do. It runs on sample data, so your blyg \
                                 isn't touched.",
                            ),
                    )
                    .child(self.render_tour_list(false, cx)),
            )
            .child(
                div()
                    .flex_none()
                    .mt(px(12.))
                    .pt(px(10.))
                    .rule_t(&p)
                    .flex()
                    .items_center()
                    .ui_text(TextSize::Callout)
                    .child(
                        crate::a11y::button("tour.skip", "Skip")
                            .px(px(11.))
                            .py(px(5.))
                            .rounded_full()
                            .border_1()
                            .border_color(p.edge())
                            .cursor_pointer()
                            .hover(|s| s.border_color(p.accent))
                            .child("Skip  esc")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.finish_tutorial(window, cx)),
                            ),
                    ),
            );
        div()
            .absolute()
            .inset_0()
            // In the middle of what the title bar leaves.
            .pt(px(self.titlebar_h() + CARD_TOP))
            .pb(px(CARD_TOP))
            .flex()
            .items_center()
            .justify_center()
            .bg(p.veil(p.shadow.opacity(0.25)))
            .child(card)
            .into_any_element()
    }
}

/// (x, y, w, h) in window pixels.
type Rect = (f32, f32, f32, f32);

/// The tour card's margin from the window's left edge, and its width.
const CARD_LEFT: f32 = 14.;
const CARD_W: f32 = 380.;
/// Its gaps to the title bar, at the most, and to the status bar.
const CARD_TOP: f32 = 8.;
const CARD_FOOT: f32 = 14.;
/// The height the longest card wants at 100%, and the least that shows a
/// few of its words between its title and its buttons.
const CARD_H: f32 = 340.;
const CARD_LEAST_H: f32 = 215.;
/// The least window, in height, whose card names the keys of its buttons.
const CARD_KEYS_H: f32 = 480.;

/// The steps whose `tut-<id>+` scene does the step's key: each has an arm
/// in `tutorial_demo_act` (`every_after_key_scene_does_its_steps_key`
/// checks), and `Scene::all` lists a `+` scene for these only.
pub(crate) const DEMO_ACTS: &[&str] = &[
    "stream",
    "generated",
    "echoed-quote",
    "original",
    "reader",
    "switcher",
    "compose",
    "thicket",
    "history",
    "hoppers",
    "hopper-several",
    "stub-passage",
    "notes",
    "browser",
    "browser-windows",
    "mentions",
    "quotes",
    "discard",
    "own-post",
    "lineage",
    "ring",
    "catch-up",
    "background",
    "shelf-add",
    "shelf-lens",
    "mentions-feed",
    "feed-order",
    "raw-tab",
    "count-read",
    "agentic-edition",
    "discover",
    "quiet-writing",
    "interface-size", // --- 0.35.0 ---
    "more-menu",
    "tangle",
    "maths",
    "format-row", // --- 0.33.0 ---
    "new",
    "opml",
    "trash", // --- 0.33.0 ---
    "clip",
    "cross-post",
    "auto-crosspost",
    "extensions",
    "palette",
    "focus",
    "serendipity",
    "manage",
    "slots",
    "notes-library",
];

/// Where the tour card sits in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Corner {
    BottomLeft,
    BottomRight,
    TopRight,
    TopLeft,
    /// --- ux 0.30 --- At the bottom, its left edge at this x: just right
    /// of a ring down the window's left side (the sources), where a web
    /// view on the right leaves no corner.
    BottomAt(f32),
}

/// The card's gap below the title bar, at the top corners.
const CARD_GAP: f32 = 40.;

/// The place for a card `card_h` tall in a `w` × `h` window, clear of the
/// step's ring and of every web view in `web` (one draws over the card):
/// bottom left as ever, else bottom right, top right, top left (ux 0.29:
/// the card covered what about ten steps point at), else just right of the
/// ring at the bottom (ux 0.30: with the reader up, a ring down the left
/// side left no corner). Nowhere clear: bottom left, which the reader
/// keeps clear of.
#[cfg(test)]
pub(crate) fn card_corner(
    ring: Option<Rect>,
    web: &[Rect],
    (w, h): (f32, f32),
    bars: (f32, f32),
    card_h: f32,
) -> Corner {
    clear_corner(ring, web, (w, h), bars, (CARD_W.min(w * 0.9), card_h))
        .unwrap_or(Corner::BottomLeft)
}

/// [`card_corner`] for a card of `(card_w, card_h)`; `None`: nowhere is clear.
fn clear_corner(
    ring: Option<Rect>,
    web: &[Rect],
    (w, h): (f32, f32),
    (titlebar, status): (f32, f32),
    (card_w, card_h): (f32, f32),
) -> Option<Corner> {
    let Some(ring) = ring else {
        return Some(Corner::BottomLeft);
    };
    let top = titlebar + CARD_GAP;
    let bottom = h - status - CARD_FOOT - card_h;
    let at = |c: Corner| match c {
        Corner::BottomLeft => (CARD_LEFT, bottom, card_w, card_h),
        Corner::BottomRight => (w - CARD_LEFT - card_w, bottom, card_w, card_h),
        Corner::TopRight => (w - CARD_LEFT - card_w, top, card_w, card_h),
        Corner::TopLeft => (CARD_LEFT, top, card_w, card_h),
        Corner::BottomAt(x) => (x, bottom, card_w, card_h),
    };
    let beside = ring.0 + ring.2 + CARD_LEFT;
    [
        Corner::BottomLeft,
        Corner::BottomRight,
        Corner::TopRight,
        Corner::TopLeft,
    ]
    .into_iter()
    .chain((beside + card_w + CARD_LEFT <= w).then_some(Corner::BottomAt(beside)))
    .find(|c| {
        let r = at(*c);
        !overlaps(ring, r) && !web.iter().any(|v| overlaps(*v, r))
    })
}

/// `text` with a word joiner after each modifier glyph that has a key after
/// it, so a line never breaks inside a chord (the line breaker may break
/// between symbols such as ⌥ and ⌘).
pub(crate) fn keep_chords_together(text: &str) -> String {
    const MODS: [char; 4] = ['⌃', '⌥', '⇧', '⌘'];
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if MODS.contains(&c) && chars.peek().is_some_and(|n| !n.is_whitespace()) {
            out.push('\u{2060}');
        }
    }
    out
}

/// About how tall a card `w` wide draws for a caption of `chars` characters
/// (its header, title, key row and footer, and the caption's lines).
fn card_h_for(chars: usize, w: f32, scale: f32) -> f32 {
    let line = 54. * w / (CARD_W * scale);
    (170. + (chars as f32 / line).ceil() * 19.) * scale
}

/// The stream's side pane: 54% of the window (`render_stream_body`).
fn stream_pane_w(w: f32) -> f32 {
    w * 0.54
}

/// The two rects share more than an edge.
fn overlaps(a: Rect, b: Rect) -> bool {
    let (ax1, ay1) = (a.0 + a.2, a.1 + a.3);
    let (bx1, by1) = (b.0 + b.2, b.1 + b.3);
    ax1.min(bx1) - a.0.max(b.0) > 1. && ay1.min(by1) - a.1.max(b.1) > 1.
}

// ================================================================ canned AI

/// The tutorial's stand-in for an AI provider: fixed words, no network,
/// no CLI.
struct CannedAi;

impl Provider for CannedAi {
    fn kind(&self) -> ProviderKind {
        ProviderKind::LocalCodex
    }

    fn generate(
        &self,
        req: GenRequest,
        on_delta: &mut dyn FnMut(&str),
    ) -> blyg_ai::Result<GenResult> {
        crate::fake::simulate_latency(Duration::from_millis(500));
        req.cancel.check()?;
        // --- agentic writer --- the tour's edition: the first two posts.
        if req.system.contains("personal newspaper") {
            let text = r#"{"title": "Your tour edition", "lede": "Two posts to start with.",
                "sections": [{"title": "The lead", "kind": "lead", "entries": [
                    {"ref": 1, "headline": "Start here", "reason": "The newest post you hold"},
                    {"ref": 2, "reason": "From a blyg you follow"}]}]}"#;
            on_delta(text);
            return Ok(GenResult {
                content_md: None,
                text: text.to_string(),
                model: "tutorial-demo".into(),
            });
        }
        let text = if req.user.contains("shorten to fit") || req.system.contains("shorten to fit") {
            "A lighthouse keeper's log is mostly weather, and that is the point: wind, swell and \
             visibility, hour after hour, in the same hand."
        } else {
            "Fog rolls in the way a good sentence does: slowly, then all at once."
        };
        on_delta(text);
        Ok(GenResult {
            content_md: None,
            text: text.to_string(),
            model: "tutorial-demo".into(),
        })
    }
}

// ================================================================ snapshots

/// `BLYGGER_SNAPSHOT=<file.png>`: once the demo has played, render the
/// window's last frame to a PNG and quit (same as the reading demos; only
/// in a `--cfg blygger_snap` build with `gpui-kit/test-support`).
pub(super) fn snapshot_later(window: &mut Window, cx: &mut Context<MainView>) {
    let Some(path) = crate::dev_flags::get().snapshot.path.clone() else {
        return;
    };
    cx.spawn_in(window, async move |_, cx| {
        cx.background_executor()
            .timer(Duration::from_millis(900))
            .await;
        for _ in 0..2 {
            let _ = cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
        }
        let _ = cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            snap::save_frame(window, &path);
            cx.quit();
        });
    })
    .detach();
}

mod snap {
    use gpui_kit::Window;

    #[cfg(blygger_snap)]
    pub fn save_frame(window: &mut Window, path: &str) {
        match window.render_to_image() {
            Ok(img) => match img.save(path) {
                Ok(()) => println!("snapshot {path}"),
                Err(e) => eprintln!("snapshot failed: {e}"),
            },
            Err(e) => eprintln!("snapshot failed: {e}"),
        }
    }

    #[cfg(not(blygger_snap))]
    pub fn save_frame(_: &mut Window, path: &str) {
        eprintln!("BLYGGER_SNAPSHOT={path}: this build can't render snapshots");
    }
}
