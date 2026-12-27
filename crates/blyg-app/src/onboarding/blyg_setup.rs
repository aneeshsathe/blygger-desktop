//! --- parity WP11 --- Blyg › Set Up Your Blyg…: the studio's setup
//! walk-through and its what's-new walk, for the blyg's own settings
//! (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/setup.tsx:40-480`; the steps and their data are
//! `blyg_core::setup_walk`). Burrow's tour (the rest of `onboarding/`)
//! teaches Burrow; this walk teaches the blyg.
//!
//! - **Offered** after a sync (`offer_blyg_setup`): a blyg whose setup was
//!   never done gets "Welcome…"; one with settings newer than the owner's
//!   `setupSeenVersion` gets "…new settings to review". The offer is a
//!   message naming this menu item, as the studio's banner names its link.
//!   Like the studio's banner, which stays until it's used or dismissed, it
//!   is offered again at each sync until the walk is opened or the message
//!   dismissed this launch: another message taking its place doesn't end it
//!   (user test 0.38.0, I5). It never takes the place of a message already
//!   showing (the switcher's "Switched to …"); a later sync offers it.
//! - **The walk** is the studio's steps, one at a time, then Review; each
//!   setting shows what it is now, and "was …" with Keep it once changed.
//!   Settings Burrow doesn't carry are named under their step as the
//!   studio's. Nothing is written until Review.
//! - **Finish or skip** writes once: `setup: done`, the new
//!   `setupSeenVersion` and, on a finish, the settings the walk changed,
//!   nothing else (`setup_walk::finished`), so what changed on the blyg
//!   while the walk was open stays; through `save_settings`, the call Site
//!   Settings makes.
//! - **Keys** (user test 0.38.0): ⇥ reaches every control in the order it
//!   reads (`sheet::stops`; a radio group is one stop, its arrows choose),
//!   space presses, ⏎ is Next (Finish on Review), and ⇥ leaves the links
//!   field. esc closes, but asks first when the walk changed anything. A
//!   step's change puts the keys on the new step's first control. A save
//!   that fails is said at once, and links that don't read take the walk
//!   back to their field.

use super::*;
use crate::a11y::GrowHit as _;
use blyg_core::Settings;
use blyg_core::setup_walk::{self, Offer, Step, WhatsNew};
use gpui_kit::base::input::{InputState, TextareaState};

use crate::app::reading::site_settings::{MODE_QUESTION, MODES, PICKER_TYPING};
use crate::app::reading::vm;
use crate::app::sheet::stops::{Keys, Stops, edge, radio_stop, round, stop};

gpui_kit::actions!(
    blygger,
    [
        /// Blyg › Set Up Your Blyg…
        SetUpBlyg
    ]
);

/// The walk's offer this launch.
#[derive(Default)]
pub(crate) struct Offered {
    /// The blygs (by address) whose offer was taken up or dismissed: not
    /// offered again this launch.
    done: std::collections::HashSet<String>,
    /// The offer last shown: its blyg, and its message's id.
    shown: Option<(String, usize)>,
}

impl Global for Offered {}

/// Where the sheet stands.
pub(crate) enum Stage {
    Loading,
    Failed(String),
    /// Walking: `step` is an index into the walk's steps, or their count
    /// for Review.
    Walking {
        step: usize,
    },
    /// Saved; the studio's Read step, which offers Discover.
    Done,
}

/// The text fields of the You step.
pub(crate) struct Fields {
    pub(crate) title: Entity<InputState>,
    pub(crate) name: Entity<InputState>,
    pub(crate) bio: Entity<InputState>,
    pub(crate) url: Entity<InputState>,
    pub(crate) timezone: Entity<InputState>,
    pub(crate) links: Entity<TextareaState>,
}

/// The sheet.
pub(crate) struct BlygSetupSheet {
    focus: FocusHandle,
    pub(crate) stage: Stage,
    /// The blyg's settings as read, and the walk's draft of them.
    pub(crate) initial: Option<Settings>,
    pub(crate) draft: Option<Settings>,
    /// The what's-new walk: only the steps with new settings.
    pub(crate) news: Option<WhatsNew>,
    /// What `setupSeenVersion` becomes.
    latest: String,
    pub(crate) fields: Fields,
    busy: bool,
    pub(crate) error: Option<String>,
    /// esc with changes: the walk asks before it throws them away.
    pub(crate) leaving: bool,
    /// Its controls, as ⇥ stops.
    stops: Stops,
    /// ⏎ in a one-line field.
    _subs: Vec<Subscription>,
}

impl crate::app::sheet::SheetView for BlygSetupSheet {
    fn render(
        &self,
        v: &MainView,
        kit: &crate::app::sheet::Kit,
        cx: &mut Context<MainView>,
    ) -> crate::app::sheet::Shown {
        v.render_blyg_setup(self, kit, cx).into()
    }
}

impl BlygSetupSheet {
    pub(crate) fn steps(&self) -> Vec<&'static Step> {
        setup_walk::steps_for(self.news.as_ref())
    }

    /// Whether anything was changed: a setting, or links typed that don't
    /// read yet.
    fn changed_any(&self, cx: &App) -> bool {
        let (Some(initial), Some(typed)) = (self.initial.as_ref(), self.typed(cx)) else {
            return false;
        };
        let links = vm::format_links(initial.author_links.as_deref().unwrap_or_default());
        !setup_walk::changed(initial, &typed).is_empty()
            || self.fields.links.read(cx).value().trim() != links.trim()
    }

    /// The index of the step that holds `key`'s field, if the walk shows it.
    fn step_of(&self, key: &str) -> Option<usize> {
        self.steps().iter().position(|s| s.keys.contains(&key))
    }

    /// Whether one of the text fields has the keys.
    fn field_focused(&self, window: &Window, cx: &App) -> bool {
        let f = &self.fields;
        [&f.title, &f.name, &f.bio, &f.url, &f.timezone]
            .iter()
            .any(|e| e.read(cx).focus_handle(cx).is_focused(window))
            || f.links.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Give the keys to `step`'s first control: its first field, its
    /// group's chosen radio, its first checkbox, else Next; Finish on
    /// Review.
    fn focus_start(&self, step: usize, window: &mut Window, cx: &mut App) {
        let steps = self.steps();
        let (Some(initial), Some(draft)) = (self.initial.as_ref(), self.draft.as_ref()) else {
            return window.focus(&self.focus, cx);
        };
        let Some(st) = steps.get(step) else {
            return self.stops.focus("blyg-setup.finish", window, cx);
        };
        let f = &self.fields;
        let first = st.keys.iter().find(|k| setup_walk::settable(k, initial));
        let field = |e: &Entity<InputState>, window: &mut Window, cx: &mut App| {
            e.update(cx, |st, cx| st.focus(window, cx))
        };
        match first.copied() {
            Some("siteTitle") => field(&f.title, window, cx),
            Some("authorName") => field(&f.name, window, cx),
            Some("authorBio") => field(&f.bio, window, cx),
            Some("siteUrl") => field(&f.url, window, cx),
            Some("timezone") => field(&f.timezone, window, cx),
            Some("defaultVisibility") => {
                let v = draft.default_visibility.unwrap_or(MODES[0].0);
                self.stops
                    .focus(format!("blyg-setup.mode-{}", v.as_str()), window, cx)
            }
            Some("pickerTyping") => {
                let t = draft.picker_typing.unwrap_or(PICKER_TYPING[0].0);
                self.stops
                    .focus(format!("blyg-setup.picker-{}", t.as_str()), window, cx)
            }
            Some(key) => self
                .stops
                .focus(format!("blyg-setup.check-{key}"), window, cx),
            None => self.stops.focus("blyg-setup.next", window, cx),
        }
    }

    /// The draft with the You step's fields as typed.
    fn typed(&self, cx: &App) -> Option<Settings> {
        let (initial, draft) = (self.initial.as_ref()?, self.draft.as_ref()?);
        let f = &self.fields;
        let text = |e: &Entity<InputState>, was: &Option<String>| {
            let t = e.read(cx).value().trim().to_string();
            if t.is_empty() && was.is_none() {
                None
            } else {
                Some(t)
            }
        };
        let mut d = draft.clone();
        d.site_title = text(&f.title, &initial.site_title);
        d.author_name = text(&f.name, &initial.author_name);
        d.author_bio = text(&f.bio, &initial.author_bio);
        d.site_url = text(&f.url, &initial.site_url);
        if initial.timezone.is_some() {
            d.timezone = Some(f.timezone.read(cx).value().trim().to_string());
        }
        if let Ok(links) = vm::parse_links(&f.links.read(cx).value()) {
            d.author_links = Some(links);
        }
        Some(d)
    }
}

impl MainView {
    /// Hook (`menu_actions`): this file's action.
    pub(crate) fn blyg_setup_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(
            cx.listener(|this, _: &SetUpBlyg, window, cx| this.open_blyg_setup(false, window, cx)),
        )
    }

    /// After a sync: read the blyg's settings and, if a walk is due and
    /// hasn't been offered this launch, say so (`SetupBanner`), unless a
    /// message is showing: then a later sync says it.
    pub(crate) fn offer_blyg_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(base) = self.backend.base_url() else {
            return;
        };
        let showing = |o: &Offered| {
            o.shown.as_ref().is_some_and(|(b, id)| {
                *b == base && self.toast.as_ref().is_some_and(|t| t.id == *id)
            })
        };
        if cx
            .try_global::<Offered>()
            .is_some_and(|o| o.done.contains(&base) || showing(o))
        {
            return;
        }
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move {
            let s = backend.settings().ok()?;
            setup_walk::offer(&s, backend.studio_version().as_deref())
        });
        cx.spawn_in(window, async move |this, cx| {
            let Some(offer) = task.await else {
                return;
            };
            let _ = this.update_in(cx, |v, _, cx| {
                // A message on screen (the switcher's "Switched to …", an
                // error) stays: the offer waits for a later sync.
                if v.toast.as_ref().is_some_and(|t| !t.leaving) {
                    return;
                }
                let how = match offer {
                    Offer::WhatsNew(_) => "Blyg › Set Up Your Blyg… shows them, each marked new",
                    Offer::Setup { .. } => {
                        "Blyg › Set Up Your Blyg… walks through them, each with what it is now"
                    }
                };
                v.show_toast_with(
                    offer.line(),
                    Some(crate::keymap::hint(how).into()),
                    true,
                    crate::a11y::Priority::Polite,
                    cx,
                );
                let id = v.toast.as_ref().map(|t| t.id);
                cx.default_global::<Offered>().shown = id.map(|id| (base, id));
            });
        })
        .detach();
    }

    /// The message `id` was dismissed: if it was the walk's offer, it isn't
    /// made again this launch (`chrome.rs`, where a message is dismissed).
    pub(crate) fn blyg_setup_offer_dismissed(&mut self, id: usize, cx: &mut Context<Self>) {
        let o = cx.default_global::<Offered>();
        if let Some((base, _)) = o.shown.take_if(|(_, shown)| *shown == id) {
            o.done.insert(base);
        }
    }

    /// Open the walk: what's new when the blyg has new settings (unless
    /// `everything`), else every step.
    pub(crate) fn open_blyg_setup(
        &mut self,
        everything: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.sheet.is::<BlygSetupSheet>() && !everything {
            return self.close_sheet(window, cx);
        }
        // Taken up: not offered again this launch.
        if let Some(base) = self.backend.base_url() {
            cx.default_global::<Offered>().done.insert(base);
        }
        let input = |id: &'static str,
                     caption: &'static str,
                     window: &mut Window,
                     cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut s = InputState::new(window, cx);
                crate::a11y::text_field(&mut s, id, caption);
                s
            })
        };
        let fields = Fields {
            title: input(
                "blyg-setup.site-title",
                setup_walk::label("siteTitle"),
                window,
                cx,
            ),
            name: input(
                "blyg-setup.author-name",
                setup_walk::label("authorName"),
                window,
                cx,
            ),
            bio: input(
                "blyg-setup.author-bio",
                setup_walk::label("authorBio"),
                window,
                cx,
            ),
            url: input(
                "blyg-setup.site-url",
                setup_walk::label("siteUrl"),
                window,
                cx,
            ),
            timezone: input(
                "blyg-setup.timezone",
                setup_walk::label("timezone"),
                window,
                cx,
            ),
            links: cx.new(|cx| {
                let mut s = crate::app::reading::site_settings::links_field(window, cx);
                crate::a11y::text_field(&mut s, "blyg-setup.links", LINKS);
                s
            }),
        };
        // ⏎ in a one-line field is Next (Finish on Review).
        let subs = [
            &fields.title,
            &fields.name,
            &fields.bio,
            &fields.url,
            &fields.timezone,
        ]
        .into_iter()
        .map(|e| {
            cx.subscribe_in(e, window, |this, _, ev, window, cx| {
                if let gpui_kit::base::input::InputEvent::PressEnter { .. } = ev {
                    this.blyg_setup_enter(window, cx);
                }
            })
        })
        .collect();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.sheet.open(BlygSetupSheet {
            focus,
            stage: Stage::Loading,
            initial: None,
            draft: None,
            news: None,
            latest: String::new(),
            fields,
            busy: false,
            error: None,
            leaving: false,
            stops: Stops::default(),
            _subs: subs,
        });
        cx.notify();
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move {
            backend.settings().map(|s| (s, backend.studio_version()))
        });
        cx.spawn_in(window, async move |this, cx| {
            let r = task.await;
            let _ = this.update_in(cx, |v, window, cx| {
                let Some(sheet) = v.sheet.get_mut::<BlygSetupSheet>() else {
                    return;
                };
                match r {
                    Ok((s, running)) => {
                        let seen = s.setup_seen_version.clone().unwrap_or_default();
                        let news = setup_walk::whats_new(&seen, running.as_deref());
                        sheet.latest = news.latest.clone();
                        sheet.news = match setup_walk::offer(&s, running.as_deref()) {
                            Some(Offer::WhatsNew(n)) if !everything => Some(n),
                            _ => None,
                        };
                        let f = &sheet.fields;
                        let set = |e: &Entity<InputState>,
                                   t: &Option<String>,
                                   window: &mut Window,
                                   cx: &mut App| {
                            e.update(cx, |st, cx| {
                                st.set_value(t.clone().unwrap_or_default(), window, cx)
                            })
                        };
                        set(&f.title, &s.site_title, window, cx);
                        set(&f.name, &s.author_name, window, cx);
                        set(&f.bio, &s.author_bio, window, cx);
                        set(&f.url, &s.site_url, window, cx);
                        set(&f.timezone, &s.timezone, window, cx);
                        f.links.update(cx, |st, cx| {
                            st.set_value(
                                vm::format_links(s.author_links.as_deref().unwrap_or_default()),
                                window,
                                cx,
                            )
                        });
                        sheet.draft = Some(s.clone());
                        sheet.initial = Some(s);
                        sheet.stage = Stage::Walking { step: 0 };
                    }
                    Err(e) => {
                        sheet.stage =
                            Stage::Failed(format!("Couldn't read your blyg's settings: {e}"))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// `BLYGGER_DEMO=blyg-setup-walk` (fake mode): Blyg › Set Up Your Blyg…
    /// on a sample blyg never set up, the walk at its first step;
    /// `blyg-whats-new-walk` (`whats_new`): on one set up as of studio
    /// 0.75.0 whose studio has new settings since, the what's-new walk.
    /// The sample blyg is told its state first; a real blyg is left alone.
    pub(crate) fn blyg_setup_demo(
        &mut self,
        whats_new: bool,
        n: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(fake) = self.fake.clone() else {
            return;
        };
        if n != 0 {
            return;
        }
        let (setup, seen) = match whats_new {
            false => (blyg_core::SetupState::Pending, None),
            true => (blyg_core::SetupState::Done, Some("0.75.0".to_string())),
        };
        // A write names only its keys (the blyg's `PATCH`): the rest stay.
        let seed = Settings {
            setup: Some(setup),
            setup_seen_version: seen,
            ..Settings::default()
        };
        let seeded =
            cx.background_spawn(async move { blyg_core::Backend::save_settings(&*fake, &seed) });
        cx.spawn_in(window, async move |this, cx| {
            let seeded = seeded.await;
            let _ = this.update_in(cx, |v, window, cx| match seeded {
                // What the menu item sends (`SetUpBlyg`).
                Ok(()) => v.open_blyg_setup(false, window, cx),
                Err(e) => v.show_toast(format!("Couldn't set up the sample blyg: {e}"), None, cx),
            });
        })
        .detach();
    }

    /// Go to step `to` (the steps' count is Review), keeping what was typed.
    pub(crate) fn blyg_setup_go(&mut self, to: usize, cx: &mut Context<Self>) {
        let Some(sheet) = self.sheet.get_mut::<BlygSetupSheet>() else {
            return;
        };
        let typed = sheet.typed(cx);
        if let Some(d) = typed {
            sheet.draft = Some(d);
        }
        if let Stage::Walking { step } = &mut sheet.stage {
            *step = to.min(sheet.news.as_ref().map_or(setup_walk::STEPS.len(), |n| {
                setup_walk::steps_for(Some(n)).len()
            }));
        }
        cx.notify();
    }

    /// Go to step `to` from a control (a step, Back, Next, ⏎): the keys go
    /// to its first control, unless they are on the list of steps, which
    /// stays.
    pub(crate) fn blyg_setup_to(&mut self, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.blyg_setup_go(to, cx);
        let Some(sheet) = self.sheet.get::<BlygSetupSheet>() else {
            return;
        };
        let on_steps = sheet
            .stops
            .focused(window)
            .is_some_and(|n| n.starts_with("blyg-setup.step-"));
        if let Stage::Walking { step } = sheet.stage
            && !on_steps
        {
            sheet.focus_start(step, window, cx);
        }
    }

    /// ⏎: Next, Finish on Review; on the question, discard.
    fn blyg_setup_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.sheet.get::<BlygSetupSheet>() else {
            return;
        };
        if sheet.leaving {
            return self.close_sheet(window, cx);
        }
        let Stage::Walking { step } = sheet.stage else {
            return;
        };
        if step >= sheet.steps().len() {
            self.finish_blyg_setup(true, window, cx);
        } else {
            self.blyg_setup_to(step + 1, window, cx);
        }
    }

    /// esc: close, but with changes ask first (I3); on the question, back
    /// to the walk.
    fn blyg_setup_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.sheet.get_mut::<BlygSetupSheet>() else {
            return;
        };
        if sheet.leaving {
            sheet.leaving = false;
            if let Stage::Walking { step } = sheet.stage {
                sheet.focus_start(step, window, cx);
            }
            return cx.notify();
        }
        let walking = matches!(sheet.stage, Stage::Walking { .. });
        if walking && !sheet.busy && sheet.changed_any(cx) {
            sheet.leaving = true;
            window.focus(&sheet.focus, cx);
            return cx.notify();
        }
        self.close_sheet(window, cx);
    }

    /// "Walk through everything": every step, with what was chosen and
    /// typed so far (I2).
    fn blyg_setup_everything(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.sheet.get_mut::<BlygSetupSheet>() else {
            return;
        };
        if let Some(d) = sheet.typed(cx) {
            sheet.draft = Some(d);
        }
        sheet.news = None;
        sheet.stage = Stage::Walking { step: 0 };
        sheet.focus_start(0, window, cx);
        cx.notify();
    }

    /// An arrow in a radio group: the next or previous choice, and the
    /// keys go with it.
    fn blyg_setup_radio_step(
        &mut self,
        key: &'static str,
        from: usize,
        by: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = match key {
            "defaultVisibility" => {
                let (v, ..) = MODES[round(from, by, MODES.len())];
                self.blyg_setup_change(|d| d.default_visibility = Some(v), cx);
                format!("blyg-setup.mode-{}", v.as_str())
            }
            _ => {
                let (t, ..) = PICKER_TYPING[round(from, by, PICKER_TYPING.len())];
                self.blyg_setup_change(|d| d.picker_typing = Some(t), cx);
                format!("blyg-setup.picker-{}", t.as_str())
            }
        };
        if let Some(sheet) = self.sheet.get::<BlygSetupSheet>() {
            sheet.stops.focus(name, window, cx);
        }
    }

    /// Change the draft (a check or a choice).
    fn blyg_setup_change(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        if let Some(BlygSetupSheet {
            draft: Some(d),
            busy: false,
            ..
        }) = self.sheet.get_mut::<BlygSetupSheet>()
        {
            change(d);
            cx.notify();
        }
    }

    /// Put `key` back as the blyg had it ("keep it").
    fn blyg_setup_keep(&mut self, key: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.sheet.get_mut::<BlygSetupSheet>() else {
            return;
        };
        let (Some(initial), Some(draft)) = (sheet.initial.clone(), sheet.draft.as_mut()) else {
            return;
        };
        let f = &sheet.fields;
        let reset =
            |e: &Entity<InputState>, t: &Option<String>, window: &mut Window, cx: &mut App| {
                e.update(cx, |st, cx| {
                    st.set_value(t.clone().unwrap_or_default(), window, cx)
                })
            };
        match key {
            "siteTitle" => reset(&f.title, &initial.site_title, window, cx),
            "authorName" => reset(&f.name, &initial.author_name, window, cx),
            "authorBio" => reset(&f.bio, &initial.author_bio, window, cx),
            "siteUrl" => reset(&f.url, &initial.site_url, window, cx),
            "timezone" => reset(&f.timezone, &initial.timezone, window, cx),
            "authorLinks" => f.links.update(cx, |st, cx| {
                st.set_value(
                    vm::format_links(initial.author_links.as_deref().unwrap_or_default()),
                    window,
                    cx,
                )
            }),
            "defaultVisibility" => draft.default_visibility = initial.default_visibility,
            "pickerTyping" => draft.picker_typing = initial.picker_typing,
            "highlightGeneratedDefault" => {
                draft.highlight_generated_default = initial.highlight_generated_default
            }
            "acceptMentions" => draft.accept_mentions = initial.accept_mentions,
            "showResponsesDefault" => draft.show_responses_default = initial.show_responses_default,
            _ => {}
        }
        // Keep it goes once the setting is as it was: its keys go to the
        // step's first control rather than nowhere.
        let kept_by_key = sheet
            .stops
            .focused(window)
            .is_some_and(|n| n.starts_with("blyg-setup.keep-"));
        if kept_by_key && let Stage::Walking { step } = sheet.stage {
            sheet.focus_start(step, window, cx);
        }
        cx.notify();
    }

    /// Finish (`save`) or skip: one write, then the Read step or close.
    pub(crate) fn finish_blyg_setup(
        &mut self,
        save: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(sheet) = self.sheet.get_mut::<BlygSetupSheet>() else {
            return;
        };
        if sheet.busy {
            return;
        }
        let Some(initial) = sheet.initial.clone() else {
            return;
        };
        let typed = sheet.typed(cx);
        if save && let Err(e) = vm::parse_links(&sheet.fields.links.read(cx).value()) {
            // Said at once, as a failed message is, and shown where it is:
            // the step with the links field, which gets the keys (B4).
            crate::a11y::announce(
                format!("{LINKS_NAME}: {e}"),
                crate::a11y::Priority::Assertive,
                cx,
            );
            if let Some(step) = sheet.step_of("authorBio") {
                sheet.stage = Stage::Walking { step };
                let links = sheet.fields.links.clone();
                links.update(cx, |st, cx| st.focus(window, cx));
            }
            sheet.error = Some(e);
            cx.notify();
            return;
        }
        let draft = if save { typed } else { None };
        let settings = setup_walk::finished(&initial, draft.as_ref(), &sheet.latest);
        let read_step = sheet
            .news
            .as_ref()
            .is_none_or(|n| n.keys.contains(&setup_walk::READ));
        sheet.busy = true;
        sheet.error = None;
        cx.notify();
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.save_settings(&settings) });
        cx.spawn_in(window, async move |this, cx| {
            let r = task.await;
            let _ = this.update_in(cx, |v, window, cx| {
                let Some(sheet) = v.sheet.get_mut::<BlygSetupSheet>() else {
                    return;
                };
                sheet.busy = false;
                match r {
                    Ok(()) if save && read_step => {
                        sheet.stage = Stage::Done;
                        sheet.stops.focus("blyg-setup.discover", window, cx);
                        cx.notify();
                    }
                    Ok(()) => {
                        v.close_sheet(window, cx);
                        v.show_toast(
                            if save {
                                "Your blyg's settings are saved"
                            } else {
                                "Your blyg's settings stay as they are"
                            },
                            Some("Blyg › Set Up Your Blyg… walks through them again".into()),
                            cx,
                        );
                    }
                    Err(e) => {
                        let e = format!("Couldn't save: {e}");
                        crate::a11y::announce(e.clone(), crate::a11y::Priority::Assertive, cx);
                        sheet.error = Some(e);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// The Read step's Discover Blygs.
    fn blyg_setup_discover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_sheet(window, cx);
        window.dispatch_action(Box::new(crate::app::reading::discover::ShowDiscover), cx);
    }

    fn render_blyg_setup(
        &self,
        s: &BlygSetupSheet,
        kit: &crate::app::sheet::Kit,
        cx: &mut Context<Self>,
    ) -> (f32, AnyElement) {
        let p = kit.p;
        let muted = |t: String| {
            div()
                .ui_text(TextSize::Callout)
                .text_color(p.muted)
                .child(t)
        };
        let button = |d: Stateful<Div>, name: SharedString, primary: bool, selector: String| {
            d.map(|d| crate::theme_ext::chip(d, kit.theme, primary))
                .debug_selector(move || selector.clone())
                .px(px(10.))
                .py(px(3.))
                .ui_text(TextSize::Callout)
                .cursor_pointer()
                .child(name)
        };
        let stops = &s.stops;
        // The ring: on a plain ground, and on a primary chip's accent edge.
        let ring = crate::a11y::ring_colour(&p);
        let chip_ring = crate::a11y::ring_colour_on(&p, &[p.accent]);
        let heading = match (&s.stage, &s.news) {
            (_, _) if s.leaving => "Discard your changes?".to_string(),
            (Stage::Done, _) => "Your blyg is set up".to_string(),
            (_, Some(n)) => format!("What’s new in {}", n.latest),
            _ => "Set up your blyg".to_string(),
        };
        let mut body = crate::a11y::sheet_body("blyg-setup.sheet")
            .track_focus(&s.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                match ev.keystroke.key.as_str() {
                    "escape" => this.blyg_setup_escape(window, cx),
                    // A field's ⏎ is its own (a one-line field's is Next,
                    // through its subscription; the links field's a line).
                    "enter"
                        if !this
                            .sheet
                            .get::<BlygSetupSheet>()
                            .is_some_and(|s| s.field_focused(window, cx)) =>
                    {
                        this.blyg_setup_enter(window, cx)
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .capture_action(
                cx.listener(|this, _: &gpui_kit::base::input::Escape, window, cx| {
                    cx.stop_propagation();
                    this.blyg_setup_escape(window, cx);
                }),
            )
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(kit.heading(heading));
        if s.leaving {
            // As Burrow's confirm sheets ask (`discard.rs`): ⏎ does it, esc
            // goes back.
            body = body
                .child(muted(
                    "What you changed in this walk isn’t saved. Discard it, or go back to the \
                     walk and finish it to save."
                        .into(),
                ))
                .child(
                    kit.keys_row(vec![])
                        .child(
                            crate::a11y::button("blyg-setup.discard", "Discard changes")
                                .map(|d| kit.key_button(d, "⏎", "discard changes"))
                                .debug_selector(|| "blyg-setup-discard".into())
                                .text_color(p.over_text())
                                .map(edge)
                                .map(|d| {
                                    let h = stops.handle("blyg-setup.discard", cx);
                                    stop(
                                        d,
                                        &h,
                                        ring,
                                        Keys::SpaceAndEnter,
                                        cx,
                                        |this, window, cx| this.close_sheet(window, cx),
                                    )
                                })
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.close_sheet(window, cx)),
                                ),
                        )
                        .child(
                            crate::a11y::button("blyg-setup.keep-editing", "Keep editing")
                                .map(|d| kit.key_button(d, "esc", "keep editing"))
                                .debug_selector(|| "blyg-setup-keep-editing".into())
                                .map(edge)
                                .map(|d| {
                                    let h = stops.handle("blyg-setup.keep-editing", cx);
                                    stop(
                                        d,
                                        &h,
                                        ring,
                                        Keys::SpaceAndEnter,
                                        cx,
                                        |this, window, cx| this.blyg_setup_escape(window, cx),
                                    )
                                })
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.blyg_setup_escape(window, cx)
                                })),
                        ),
                );
            return (520., body.into_any_element());
        }
        let (initial, draft) = match (&s.stage, &s.initial, &s.draft) {
            (Stage::Loading, ..) => {
                body = body.child(muted("Reading your blyg’s settings…".into()));
                return (520., body.into_any_element());
            }
            (Stage::Failed(e), ..) => {
                body = body
                    .child(div().text_color(p.over_text()).child(e.clone()))
                    .child(kit.keys_row(vec![kit.key_hint("esc", "close")]));
                return (520., body.into_any_element());
            }
            (Stage::Done, ..) => {
                body = body
                    .child(muted(
                        "Your settings are saved. Now find a few blygs to read: Discover lists \
                         the ones that have asked to be found, with who writes each and how \
                         active it is. Every choice can be changed in Site Settings, and this \
                         walk-through can be run again from Blyg › Set Up Your Blyg…."
                            .into(),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(
                                crate::a11y::button("blyg-setup.discover", "Discover Blygs")
                                    .map(|d| {
                                        button(
                                            d,
                                            "Discover Blygs".into(),
                                            true,
                                            "blyg-setup-discover".into(),
                                        )
                                    })
                                    .map(|d| {
                                        let h = stops.handle("blyg-setup.discover", cx);
                                        stop(
                                            d,
                                            &h,
                                            chip_ring,
                                            Keys::SpaceAndEnter,
                                            cx,
                                            |this, window, cx| this.blyg_setup_discover(window, cx),
                                        )
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.blyg_setup_discover(window, cx)
                                    })),
                            )
                            .child(
                                crate::a11y::button("blyg-setup.start-writing", "Start writing")
                                    .map(|d| {
                                        button(
                                            d,
                                            "Start writing".into(),
                                            false,
                                            "blyg-setup-close".into(),
                                        )
                                    })
                                    .map(|d| {
                                        let h = stops.handle("blyg-setup.start-writing", cx);
                                        stop(
                                            d,
                                            &h,
                                            ring,
                                            Keys::SpaceAndEnter,
                                            cx,
                                            |this, window, cx| this.close_sheet(window, cx),
                                        )
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.close_sheet(window, cx)
                                    })),
                            ),
                    )
                    .child(kit.keys_row(vec![kit.key_hint("esc", "close")]));
                return (520., body.into_any_element());
            }
            (Stage::Walking { .. }, Some(i), Some(d)) => (i, d),
            _ => return (520., body.into_any_element()),
        };
        let Stage::Walking { step } = s.stage else {
            return (520., body.into_any_element());
        };
        let steps = s.steps();
        let review = step >= steps.len();
        let typed = s.typed(cx).unwrap_or_else(|| draft.clone());
        let fresh = |key: &str| s.news.as_ref().is_some_and(|n| n.keys.contains(&key));
        if s.news.is_some() {
            body = body
                .child(muted(
                    "Only the steps with new settings are here, each marked new.".into(),
                ))
                .child(
                    crate::a11y::link("blyg-setup.everything", "Walk through everything")
                        .cursor_pointer()
                        .text_color(p.accent_text())
                        .hover(|d| d.underline())
                        .debug_selector(|| "blyg-setup-everything".into())
                        .hit_tall(16.)
                        .child("Walk through everything")
                        .map(edge)
                        .map(|d| {
                            let h = stops.handle("blyg-setup.everything", cx);
                            stop(d, &h, ring, Keys::SpaceAndEnter, cx, |this, window, cx| {
                                this.blyg_setup_everything(window, cx)
                            })
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.blyg_setup_everything(window, cx)
                        })),
                );
        }
        // The steps, then Review: each one a way back to it.
        let mut list = crate::a11y::list("blyg-setup.steps", "Steps")
            .flex()
            .flex_wrap()
            .gap(px(6.));
        let titles: Vec<&'static str> = steps.iter().map(|s| s.title).chain(["Review"]).collect();
        for (i, title) in titles.into_iter().enumerate() {
            let name = format!("{}. {title}", i + 1);
            list = list.child(
                crate::a11y::button(
                    crate::a11y::keyed("blyg-setup.step", i),
                    format!("Step {name}"),
                )
                // The current step is said as selected (I4).
                .aria_selected(i == step)
                .debug_selector(move || format!("blyg-setup-step-{i}"))
                .cursor_pointer()
                .px(px(4.))
                .hit_tall(16.)
                .ui_text(TextSize::Callout)
                .text_color(if i == step { p.ink } else { p.accent_text() })
                .when(i == step, |d| d.font_weight(FontWeight::SEMIBOLD))
                .child(name)
                .map(edge)
                .map(|d| {
                    let h = stops.handle(format!("blyg-setup.step-{i}"), cx);
                    stop(
                        d,
                        &h,
                        ring,
                        Keys::SpaceAndEnter,
                        cx,
                        move |this, window, cx| this.blyg_setup_to(i, window, cx),
                    )
                })
                .on_click(
                    cx.listener(move |this, _, window, cx| this.blyg_setup_to(i, window, cx)),
                ),
            );
        }
        body = body.child(list);

        let nav = |back: bool, forward: AnyElement| {
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .when(back, |d| {
                    d.child(
                        crate::a11y::button("blyg-setup.back", "Back")
                            .map(|d| button(d, "Back".into(), false, "blyg-setup-back".into()))
                            .map(|d| {
                                let h = stops.handle("blyg-setup.back", cx);
                                stop(
                                    d,
                                    &h,
                                    ring,
                                    Keys::SpaceAndEnter,
                                    cx,
                                    move |this, window, cx| {
                                        this.blyg_setup_to(step.saturating_sub(1), window, cx)
                                    },
                                )
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.blyg_setup_to(step.saturating_sub(1), window, cx)
                            })),
                    )
                })
                .child(forward)
        };

        if review {
            let changes = setup_walk::changed(initial, &typed);
            let card = div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Review"));
            let card = if changes.is_empty() {
                card.child(muted(
                    "Nothing changed: your settings stay as they are.".into(),
                ))
            } else {
                card.children(changes.iter().enumerate().map(|(i, k)| {
                    div()
                        .debug_selector(move || format!("blyg-setup-change-{i}"))
                        .child(format!(
                            "{}: {} → {}",
                            setup_walk::label(k),
                            setup_walk::shown(k, initial),
                            setup_walk::shown(k, &typed)
                        ))
                }))
            };
            let finish = if changes.is_empty() {
                "Finish"
            } else {
                "Save and finish"
            };
            body = body.child(card).child(nav(
                true,
                crate::a11y::button("blyg-setup.finish", finish)
                    .map(|d| button(d, finish.into(), true, "blyg-setup-finish".into()))
                    .map(|d| {
                        let h = stops.handle("blyg-setup.finish", cx);
                        stop(
                            d,
                            &h,
                            chip_ring,
                            Keys::SpaceAndEnter,
                            cx,
                            |this, window, cx| this.finish_blyg_setup(true, window, cx),
                        )
                    })
                    .on_click(
                        cx.listener(|this, _, window, cx| this.finish_blyg_setup(true, window, cx)),
                    )
                    .into_any_element(),
            ));
        } else {
            let st = steps[step];
            let mut card = div()
                .id("blyg-setup.fields")
                .debug_selector(|| "blyg-setup-fields".into())
                // No fold of its own: the sheet scrolls as one when the
                // step is taller than the window (0.39: a 380 pt box hid
                // the You step's links field and what follows it under
                // "Links about you", with nothing to say there was more).
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(st.title))
                .child(muted(st.intro.into()));
            let caption = |key: &'static str| {
                div()
                    .debug_selector(move || format!("blyg-setup-label-{key}"))
                    .mt(px(6.))
                    .flex()
                    .gap(px(6.))
                    .ui_text(TextSize::Callout)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(setup_walk::label(key))
                    .when(fresh(key), |d| {
                        d.child(div().text_color(p.accent_text()).child("new"))
                    })
            };
            // "was …" and Keep it once changed, else "current".
            let meta = |key: &'static str| {
                let was = setup_walk::shown(key, initial);
                let changed = if key == "authorLinks" {
                    initial.author_links != typed.author_links
                } else {
                    was != setup_walk::shown(key, &typed)
                };
                let row = div()
                    .debug_selector(move || format!("blyg-setup-meta-{key}"))
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .ui_text(TextSize::Label)
                    .text_color(p.muted);
                if changed {
                    let name = format!("Keep {} as it was", setup_walk::label(key));
                    row.child(format!("was {was}")).child(
                        crate::a11y::link(crate::a11y::keyed("blyg-setup.keep", key), name)
                            .cursor_pointer()
                            .text_color(p.accent_text())
                            .hover(|d| d.underline())
                            .debug_selector(move || format!("blyg-setup-keep-{key}"))
                            .hit_tall(14.)
                            .child("Keep it")
                            .map(edge)
                            .map(|d| {
                                let h = stops.handle(format!("blyg-setup.keep-{key}"), cx);
                                stop(
                                    d,
                                    &h,
                                    ring,
                                    Keys::SpaceAndEnter,
                                    cx,
                                    move |this, window, cx| this.blyg_setup_keep(key, window, cx),
                                )
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.blyg_setup_keep(key, window, cx)
                            })),
                    )
                } else {
                    row.child("current")
                }
            };
            let check = |key: &'static str, on: bool, flip: fn(&mut Settings)| {
                crate::a11y::checkbox(
                    crate::a11y::keyed("blyg-setup.check", key),
                    setup_walk::label(key),
                    on,
                )
                .debug_selector(move || format!("blyg-setup-{key}"))
                .hit_tall(18.)
                .flex()
                .gap(px(8.))
                .cursor_pointer()
                .child(if on { "☑" } else { "☐" })
                .child(if on { "on" } else { "off" })
                .map(edge)
                .map(|d| {
                    let h = stops.handle(format!("blyg-setup.check-{key}"), cx);
                    stop(d, &h, ring, Keys::Space, cx, move |this, _, cx| {
                        this.blyg_setup_change(flip, cx)
                    })
                })
                .on_click(cx.listener(move |this, _, _, cx| this.blyg_setup_change(flip, cx)))
            };
            let mut elsewhere: Vec<String> = Vec::new();
            for &key in st.keys {
                if !setup_walk::settable(key, initial) {
                    let mut name = setup_walk::label(key).to_string();
                    if fresh(key) {
                        name.push_str(" (new)");
                    }
                    elsewhere.push(name);
                    continue;
                }
                let f = &s.fields;
                let text_field = |e: &Entity<InputState>| {
                    div()
                        .debug_selector(move || format!("blyg-setup-field-{key}"))
                        .child(kit.input_box(crate::theme_ext::input(e, &p).into_any_element()))
                };
                card = match key {
                    "siteTitle" => card.child(caption(key)).child(text_field(&f.title)),
                    "authorName" => card.child(caption(key)).child(text_field(&f.name)),
                    "authorBio" => card
                        .child(caption(key))
                        .child(text_field(&f.bio))
                        .child(meta(key))
                        .child(caption("authorLinks"))
                        .child(
                            crate::theme_ext::field_box(div(), kit.theme)
                                .debug_selector(|| "blyg-setup-field-authorLinks".into())
                                .h(len(84.))
                                .px(px(10.))
                                .py(px(7.))
                                .when(s.error.is_some(), |d| d.border_color(p.over))
                                .ui_text(TextSize::Body)
                                .child(crate::theme_ext::area(&f.links, &p)),
                        )
                        .child(meta("authorLinks")),
                    "siteUrl" => card.child(caption(key)).child(text_field(&f.url)),
                    "timezone" => card.child(caption(key)).child(text_field(&f.timezone)),
                    "defaultVisibility" => {
                        let now = draft.default_visibility;
                        card.child(caption(key)).child(
                            // Named by the question Site Settings asks (I4).
                            crate::a11y::radio_group("blyg-setup.mode", MODE_QUESTION)
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .children(MODES.into_iter().enumerate().map(
                                    |(i, (v, name, hint))| {
                                        let id = v.as_str();
                                        let first = now.is_none() && i == 0;
                                        choice(
                                            &p,
                                            SharedString::from(format!("blyg-setup.mode-{id}")),
                                            name,
                                            hint,
                                            now == Some(v),
                                        )
                                        .debug_selector(move || format!("blyg-setup-mode-{id}"))
                                        .map(|d| {
                                            radio_stop(
                                                d,
                                                stops.handle(format!("blyg-setup.mode-{id}"), cx),
                                                now == Some(v) || first,
                                                ring,
                                                cx,
                                                move |this, _, cx| {
                                                    this.blyg_setup_change(
                                                        |d| d.default_visibility = Some(v),
                                                        cx,
                                                    )
                                                },
                                                move |this, by, window, cx| {
                                                    this.blyg_setup_radio_step(
                                                        "defaultVisibility",
                                                        i,
                                                        by,
                                                        window,
                                                        cx,
                                                    )
                                                },
                                            )
                                        })
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.blyg_setup_change(
                                                    |d| d.default_visibility = Some(v),
                                                    cx,
                                                )
                                            }),
                                        )
                                    },
                                )),
                        )
                    }
                    "pickerTyping" => {
                        let now = draft.picker_typing;
                        card.child(caption(key)).child(
                            crate::a11y::radio_group("blyg-setup.picker", setup_walk::label(key))
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .children(PICKER_TYPING.into_iter().enumerate().map(
                                    |(i, (t, name, hint))| {
                                        let id = t.as_str();
                                        let first = now.is_none() && i == 0;
                                        choice(
                                            &p,
                                            SharedString::from(format!("blyg-setup.picker-{id}")),
                                            name,
                                            hint,
                                            now == Some(t),
                                        )
                                        .debug_selector(move || format!("blyg-setup-picker-{id}"))
                                        .map(|d| {
                                            radio_stop(
                                                d,
                                                stops.handle(format!("blyg-setup.picker-{id}"), cx),
                                                now == Some(t) || first,
                                                ring,
                                                cx,
                                                move |this, _, cx| {
                                                    this.blyg_setup_change(
                                                        |d| d.picker_typing = Some(t),
                                                        cx,
                                                    )
                                                },
                                                move |this, by, window, cx| {
                                                    this.blyg_setup_radio_step(
                                                        "pickerTyping",
                                                        i,
                                                        by,
                                                        window,
                                                        cx,
                                                    )
                                                },
                                            )
                                        })
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.blyg_setup_change(
                                                    |d| d.picker_typing = Some(t),
                                                    cx,
                                                )
                                            }),
                                        )
                                    },
                                )),
                        )
                    }
                    // Named over the box, as every row is, its hint under it
                    // (0.39: the Others step showed a bare "☑ on").
                    "highlightGeneratedDefault" => card
                        .child(caption(key))
                        .child(check(
                            key,
                            draft.highlight_generated_default == Some(true),
                            |d| {
                                d.highlight_generated_default =
                                    d.highlight_generated_default.map(|b| !b)
                            },
                        ))
                        .child(muted(check_hint(key).into())),
                    "acceptMentions" => card
                        .child(caption(key))
                        .child(check(key, draft.accept_mentions == Some(true), |d| {
                            d.accept_mentions = d.accept_mentions.map(|b| !b)
                        }))
                        .child(muted(check_hint(key).into())),
                    "showResponsesDefault" => card
                        .child(caption(key))
                        .child(check(
                            key,
                            draft.show_responses_default == Some(true),
                            |d| d.show_responses_default = d.show_responses_default.map(|b| !b),
                        ))
                        .child(muted(check_hint(key).into())),
                    _ => card,
                };
                // The bio's line is drawn under the bio, above the links
                // that share its arm (0.39: it stood under the links).
                if key != "authorBio" {
                    card = card.child(meta(key));
                }
            }
            if !elsewhere.is_empty() {
                card = card.child(
                    muted(format!(
                        "Set in your studio’s Settings, not here: {}.",
                        elsewhere.join(", ")
                    ))
                    .debug_selector(|| "blyg-setup-elsewhere".into()),
                );
            }
            body = body.child(card).child(nav(
                step > 0,
                crate::a11y::button("blyg-setup.next", "Next")
                    .map(|d| button(d, "Next".into(), true, "blyg-setup-next".into()))
                    .map(|d| {
                        let h = stops.handle("blyg-setup.next", cx);
                        stop(
                            d,
                            &h,
                            chip_ring,
                            Keys::SpaceAndEnter,
                            cx,
                            move |this, window, cx| this.blyg_setup_to(step + 1, window, cx),
                        )
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.blyg_setup_to(step + 1, window, cx)
                    }))
                    .into_any_element(),
            ));
        }
        let skip = if s.news.is_some() {
            "Skip, and keep everything as it is"
        } else {
            "Skip setup and keep everything as it is"
        };
        body = body
            .when_some(s.error.clone(), |d, e| {
                d.child(div().text_color(p.over_text()).child(e))
            })
            .when(s.busy, |d| d.child(muted("Saving…".into())))
            .child(
                crate::a11y::link("blyg-setup.skip", skip)
                    .cursor_pointer()
                    .text_color(p.accent_text())
                    .hover(|d| d.underline())
                    .ui_text(TextSize::Callout)
                    .debug_selector(|| "blyg-setup-skip".into())
                    .hit_tall(16.)
                    .child(skip)
                    .map(edge)
                    .map(|d| {
                        let h = stops.handle("blyg-setup.skip", cx);
                        stop(d, &h, ring, Keys::SpaceAndEnter, cx, |this, window, cx| {
                            this.finish_blyg_setup(false, window, cx)
                        })
                    })
                    .on_click(
                        cx.listener(|this, _, window, cx| {
                            this.finish_blyg_setup(false, window, cx)
                        }),
                    ),
            )
            .child(kit.keys_row(vec![
                kit.key_hint("⏎", if review { "finish" } else { "next" }),
                kit.key_hint("esc", "close"),
            ]));
        (560., body.into_any_element())
    }
}

/// What a checkbox of the walk does, in the studio's words (`setup.tsx`,
/// its `check(key, hint)` rows).
fn check_hint(key: &str) -> &'static str {
    match key {
        "highlightGeneratedDefault" => {
            "Text written by [TK] generation shows in a tinted box on your public pages. A post \
             can override it."
        }
        "acceptMentions" => {
            "When another blyg quotes, stubs or forks your post, it tells yours. Verified \
             mentions show as responses."
        }
        "showResponsesDefault" => "Each post can override this in its editor.",
        _ => "",
    }
}

/// The You step's links field (`setup.tsx:333`).
const LINKS: &str = "Links about you, one per line as label | url";

/// What the links field is called where its error is said.
const LINKS_NAME: &str = "Links about you";

/// One radio: its name, then the studio's hint under it.
fn choice(
    p: &crate::theme::Palette,
    id: SharedString,
    name: &'static str,
    hint: &'static str,
    on: bool,
) -> Stateful<Div> {
    crate::a11y::radio(id, name, on)
        // The hint is said as its description, not as more of its name (I4).
        .aria_description(hint)
        .map(edge)
        .flex()
        .gap(px(6.))
        .cursor_pointer()
        .child(if on { "◉" } else { "○" })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(name)
                .child(div().text_color(p.muted).child(hint)),
        )
}
