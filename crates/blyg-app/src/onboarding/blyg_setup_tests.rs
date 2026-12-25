//! --- parity WP11 --- Blyg › Set Up Your Blyg…: the studio's setup
//! walk-through and what's-new walk, for the blyg's own settings
//! (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/setup.tsx:40-480`). Each step sets the real setting through
//! `save_settings`, as Site Settings does; finishing or skipping marks
//! `setup: done` and moves `setupSeenVersion` on, as the studio does.

use std::sync::Arc;

use blyg_core::setup_walk::{self, Offer};
use blyg_core::{Backend, Settings, SetupState, Visibility};
use gpui_kit::{Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext};

use super::blyg_setup::{BlygSetupSheet, SetUpBlyg, Stage};
use crate::app::MainView;
use crate::app::trails_tests::setup;
use crate::fake::FakeBackend;
use crate::hig_menu_structure_tests::{actions, tree};
use crate::menu_bar::{self, MenuState};
use crate::platform_text::Platform;
use crate::test_wait::settle_drawn as settle;

/// Blyg › Set Up Your Blyg…, after Site Settings…, on both platforms.
#[test]
fn blyg_has_set_up_your_blyg_after_site_settings() {
    for p in [Platform::Mac, Platform::Windows] {
        let bar = actions(&tree(menu_bar::bar(p, &MenuState::default())));
        let at = |action: &str| bar.iter().position(|(_, a)| a == action);
        let item = at("SetUpBlyg").unwrap_or_else(|| panic!("{p:?}: no Set Up Your Blyg…"));
        assert_eq!(bar[item].0, "Blyg › Set Up Your Blyg…");
        assert_eq!(at("SiteSettings").map(|i| i + 1), Some(item), "{p:?}");
    }
}

/// The blyg's settings, with `setup` and `setupSeenVersion` as given.
fn blyg(fake: &Arc<FakeBackend>, state: SetupState, seen: Option<&str>) -> Settings {
    let s = Settings {
        setup: Some(state),
        setup_seen_version: seen.map(str::to_string),
        ..fake.saved_settings()
    };
    fake.save_settings(&s).expect("seed the settings");
    s
}

fn open(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    cx.dispatch_action(SetUpBlyg);
    settle(cx);
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.sheet.is::<BlygSetupSheet>()));
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let b = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"));
    cx.simulate_click(b.center(), Modifiers::none());
    settle(cx);
    settle(cx);
}

/// The whole walk on a blyg never set up: the studio's seven steps and
/// Review; a choice and a typed title are written once, at the end, with
/// `setup: done` and the new seen version; then the Read step offers
/// Discover.
#[gpui_kit::test]
fn the_whole_walk_writes_its_changes_once_at_the_end(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let before = blyg(&fake, SetupState::Pending, None);
    open(&view, cx);
    for i in 0..=7 {
        assert!(
            cx.debug_bounds(Box::leak(format!("blyg-setup-step-{i}").into_boxed_str()))
                .is_some(),
            "step {i} is listed"
        );
    }
    // You: the title, typed.
    view.update_in(cx, |v, window, cx| {
        let s = v.sheet.get::<BlygSetupSheet>().expect("open");
        s.fields
            .title
            .update(cx, |st, cx| st.set_value("A harbour notebook", window, cx));
    });
    click(cx, "blyg-setup-next");
    // Mode: Notebook mode.
    click(cx, "blyg-setup-mode-private");
    assert_eq!(
        fake.saved_settings().default_visibility,
        before.default_visibility,
        "nothing is written before Review"
    );
    click(cx, "blyg-setup-step-7");
    assert!(cx.debug_bounds("blyg-setup-change-0").is_some());
    assert!(cx.debug_bounds("blyg-setup-change-1").is_some());
    click(cx, "blyg-setup-finish");
    let saved = fake.saved_settings();
    assert_eq!(saved.site_title.as_deref(), Some("A harbour notebook"));
    assert_eq!(saved.default_visibility, Some(Visibility::Private));
    assert_eq!(saved.setup, Some(SetupState::Done));
    let latest = setup_walk::whats_new("", fake.studio_version().as_deref()).latest;
    assert_eq!(saved.setup_seen_version.as_deref(), Some(latest.as_str()));
    assert!(view.read_with(cx, |v, _| matches!(
        v.sheet.get::<BlygSetupSheet>().map(|s| &s.stage),
        Some(Stage::Done)
    )));
    assert!(cx.debug_bounds("blyg-setup-discover").is_some());
}

/// What's new walks only the steps with settings added since the owner's
/// `setupSeenVersion` (0.75.0: quote refresh, in Others), names the ones
/// set in the studio, and a skip keeps everything but marks them seen.
#[gpui_kit::test]
fn whats_new_walks_only_the_new_and_a_skip_marks_it_seen(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let before = blyg(&fake, SetupState::Done, Some("0.75.0"));
    open(&view, cx);
    let steps: Vec<&str> = view.read_with(cx, |v, _| {
        v.sheet
            .get::<BlygSetupSheet>()
            .expect("open")
            .steps()
            .iter()
            .map(|s| s.title)
            .collect()
    });
    assert_eq!(steps, ["Others"]);
    assert!(cx.debug_bounds("blyg-setup-step-1").is_some(), "Review");
    assert!(cx.debug_bounds("blyg-setup-step-2").is_none());
    assert!(cx.debug_bounds("blyg-setup-elsewhere").is_some());
    assert!(cx.debug_bounds("blyg-setup-everything").is_some());
    click(cx, "blyg-setup-acceptMentions");
    click(cx, "blyg-setup-skip");
    let saved = fake.saved_settings();
    assert_eq!(
        saved.accept_mentions, before.accept_mentions,
        "a skip keeps it"
    );
    assert_eq!(saved.setup, Some(SetupState::Done));
    let latest = setup_walk::whats_new("0.75.0", fake.studio_version().as_deref()).latest;
    assert_eq!(saved.setup_seen_version.as_deref(), Some(latest.as_str()));
    assert!(!view.read_with(cx, |v, _| v.sheet.is::<BlygSetupSheet>()));
}

/// "Walk through everything" turns a what's-new walk into the whole one.
#[gpui_kit::test]
fn walk_through_everything_shows_every_step(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    blyg(&fake, SetupState::Done, Some("0.75.0"));
    open(&view, cx);
    click(cx, "blyg-setup-everything");
    let n = view.read_with(cx, |v, _| {
        v.sheet.get::<BlygSetupSheet>().expect("open").steps().len()
    });
    assert_eq!(n, 7);
}

fn toast(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| v.toast.as_ref().map(|t| t.text.to_string()))
}

/// After a sync, a blyg never set up is offered the walk once a launch,
/// in the studio's words; one set up with nothing new isn't.
#[gpui_kit::test]
fn a_blyg_never_set_up_is_offered_the_walk_once(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    blyg(&fake, SetupState::Pending, None);
    view.update_in(cx, |v, window, cx| v.offer_blyg_setup(window, cx));
    settle(cx);
    settle(cx);
    assert_eq!(
        toast(&view, cx).as_deref(),
        Some(Offer::Setup { fresh: true }.line())
    );
    cx.dispatch_action(crate::app::chrome::DismissToast);
    settle(cx);
    assert_eq!(toast(&view, cx), None, "dismissed");
    view.update_in(cx, |v, window, cx| v.offer_blyg_setup(window, cx));
    settle(cx);
    settle(cx);
    assert_eq!(
        toast(&view, cx),
        None,
        "once dismissed, not again this launch"
    );
}

/// The offer doesn't take the place of a message already showing (the
/// switcher's "Switched to …", which the e2e against a fresh studio lost to
/// it): it waits, and a later sync offers it.
#[gpui_kit::test]
fn the_offer_waits_for_a_message_on_screen(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    blyg(&fake, SetupState::Pending, None);
    view.update(cx, |v, cx| v.show_toast("Switched to localhost", None, cx));
    view.update_in(cx, |v, window, cx| v.offer_blyg_setup(window, cx));
    settle(cx);
    settle(cx);
    assert_eq!(toast(&view, cx).as_deref(), Some("Switched to localhost"));
    view.update(cx, |v, cx| {
        v.toast = None;
        cx.notify();
    });
    view.update_in(cx, |v, window, cx| v.offer_blyg_setup(window, cx));
    settle(cx);
    settle(cx);
    assert_eq!(
        toast(&view, cx).as_deref(),
        Some(Offer::Setup { fresh: true }.line()),
        "offered once the message has gone"
    );
}

#[gpui_kit::test]
fn a_blyg_with_nothing_new_is_not_offered_it(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    blyg(&fake, SetupState::Done, Some(setup_walk::HORIZON));
    view.update_in(cx, |v, window, cx| v.offer_blyg_setup(window, cx));
    settle(cx);
    settle(cx);
    assert_eq!(toast(&view, cx), None);
}

// ---------------------------------------------------------------- user test 0.38.0

/// Elsewhere (another device, Site Settings) while the walk is open: the
/// title and the bio.
fn change_elsewhere(fake: &Arc<FakeBackend>) {
    fake.save_settings(&Settings {
        site_title: Some("Changed on the phone".into()),
        author_bio: Some("Bio from the phone".into()),
        ..Settings::default()
    })
    .expect("a change elsewhere");
}

/// B1: a skip writes `setup` and `setupSeenVersion`, nothing else, so a
/// change made elsewhere while the walk was open survives it. Red: the
/// skip wrote back every setting as the walk read them.
#[gpui_kit::test]
fn a_skip_keeps_what_changed_elsewhere_meanwhile(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    blyg(&fake, SetupState::Pending, None);
    open(&view, cx);
    change_elsewhere(&fake);
    view.update_in(cx, |v, window, cx| v.finish_blyg_setup(false, window, cx));
    settle(cx);
    settle(cx);
    let s = fake.saved_settings();
    assert_eq!(s.site_title.as_deref(), Some("Changed on the phone"));
    assert_eq!(s.author_bio.as_deref(), Some("Bio from the phone"));
    assert_eq!(s.setup, Some(SetupState::Done));
}

/// B1: a finish writes what the walk changed, and leaves what it didn't
/// as the blyg has it now.
#[gpui_kit::test]
fn a_finish_keeps_what_changed_elsewhere_meanwhile(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    blyg(&fake, SetupState::Pending, None);
    open(&view, cx);
    fake.save_settings(&Settings {
        author_bio: Some("Bio from the phone".into()),
        accept_mentions: Some(false),
        ..Settings::default()
    })
    .expect("a change elsewhere");
    view.update_in(cx, |v, window, cx| {
        let s = v.sheet.get::<BlygSetupSheet>().expect("open");
        s.fields
            .title
            .update(cx, |st, cx| st.set_value("A harbour notebook", window, cx));
    });
    view.update(cx, |v, cx| v.blyg_setup_go(7, cx));
    settle(cx);
    view.update_in(cx, |v, window, cx| v.finish_blyg_setup(true, window, cx));
    settle(cx);
    settle(cx);
    let s = fake.saved_settings();
    assert_eq!(s.site_title.as_deref(), Some("A harbour notebook"));
    assert_eq!(s.author_bio.as_deref(), Some("Bio from the phone"));
    assert_eq!(s.accept_mentions, Some(false));
    assert_eq!(s.setup, Some(SetupState::Done));
}

/// B4: links that don't read, at Review: the error is said at once
/// (assertive, as a failed toast is), and the walk goes back to the step
/// with the field, which has the keys. Red: it stayed on Review, unsaid.
#[gpui_kit::test]
fn a_bad_link_at_review_is_said_and_shown_where_it_is(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let said = cx.update(|_, cx| crate::a11y::announce_tests::Recorder::install(cx));
    blyg(&fake, SetupState::Pending, None);
    open(&view, cx);
    view.update_in(cx, |v, window, cx| {
        let s = v.sheet.get::<BlygSetupSheet>().expect("open");
        s.fields
            .links
            .update(cx, |st, cx| st.set_value("just a label", window, cx));
    });
    view.update(cx, |v, cx| v.blyg_setup_go(7, cx));
    settle(cx);
    said.clear();
    view.update_in(cx, |v, window, cx| v.finish_blyg_setup(true, window, cx));
    settle(cx);
    let (stage, error, links_focused) = view.update_in(cx, |v, window, cx| {
        let s = v.sheet.get::<BlygSetupSheet>().expect("still open");
        let step = match s.stage {
            Stage::Walking { step } => Some(step),
            _ => None,
        };
        let focused = s.fields.links.read(cx).focus_handle(cx).is_focused(window);
        (step, s.error.clone(), focused)
    });
    assert_eq!(stage, Some(0), "the You step, which has the links");
    let error = error.expect("the error");
    assert!(links_focused, "the links field has the keys");
    let said = said.said();
    assert!(
        said.iter()
            .any(|s| s.priority == crate::a11y::Priority::Assertive
                && s.text.contains(error.as_str())),
        "said assertively: {said:?}"
    );
    assert_eq!(
        fake.saved_settings().setup,
        Some(SetupState::Pending),
        "nothing written"
    );
}

/// I2: "Walk through everything" keeps what was chosen and typed. Red: it
/// read the settings again and dropped both.
#[gpui_kit::test]
fn walk_through_everything_keeps_the_choices_made(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let before = blyg(&fake, SetupState::Done, Some("0.75.0"));
    open(&view, cx);
    click(cx, "blyg-setup-acceptMentions");
    view.update_in(cx, |v, window, cx| {
        let s = v.sheet.get::<BlygSetupSheet>().expect("open");
        s.fields
            .title
            .update(cx, |st, cx| st.set_value("Typed before", window, cx));
    });
    click(cx, "blyg-setup-everything");
    let (accept, title, steps) = view.read_with(cx, |v, cx| {
        let s = v.sheet.get::<BlygSetupSheet>().expect("open");
        (
            s.draft.as_ref().and_then(|d| d.accept_mentions),
            s.fields.title.read(cx).value().to_string(),
            s.steps().len(),
        )
    });
    assert_eq!(steps, 7);
    assert_eq!(
        accept,
        before.accept_mentions.map(|b| !b),
        "the choice kept"
    );
    assert_eq!(title, "Typed before", "the typing kept");
}

fn open_now(view: &Entity<MainView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |v, _| v.sheet.is::<BlygSetupSheet>())
}

/// I3: esc with nothing changed closes the walk; with a change it asks
/// first, as Burrow's confirm sheets do (⏎ discards, esc goes back to the
/// walk with the change kept). Red: esc closed it and the change was lost.
#[gpui_kit::test]
fn esc_asks_before_it_throws_changes_away(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    blyg(&fake, SetupState::Pending, None);
    open(&view, cx);
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(!open_now(&view, cx), "nothing changed: closed");

    open(&view, cx);
    view.update(cx, |v, cx| v.blyg_setup_go(1, cx));
    settle(cx);
    click(cx, "blyg-setup-mode-private");
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(open_now(&view, cx), "a change: it asks");
    assert!(
        cx.debug_bounds("blyg-setup-discard").is_some(),
        "the question"
    );
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(open_now(&view, cx));
    assert!(
        cx.debug_bounds("blyg-setup-discard").is_none(),
        "back to the walk"
    );
    let kept = view.read_with(cx, |v, _| {
        v.sheet
            .get::<BlygSetupSheet>()
            .and_then(|s| s.draft.as_ref().and_then(|d| d.default_visibility))
    });
    assert_eq!(kept, Some(Visibility::Private), "the change kept");
    cx.simulate_keystrokes("escape");
    settle(cx);
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert!(!open_now(&view, cx), "⏎ discards");
    assert_eq!(
        fake.saved_settings().default_visibility,
        Some(Visibility::Public),
        "nothing written"
    );
}

/// I5: an offer another message took the place of is offered again at a
/// later sync, until the walk is opened or the offer dismissed. Red: it
/// was offered once a launch, so a message that came after hid it.
#[gpui_kit::test]
fn an_offer_a_message_replaced_is_offered_again(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    blyg(&fake, SetupState::Pending, None);
    let offered = Some(Offer::Setup { fresh: true }.line());
    let sync = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| v.offer_blyg_setup(window, cx));
        settle(cx);
        settle(cx);
    };
    sync(cx);
    assert_eq!(toast(&view, cx).as_deref(), offered);
    view.update(cx, |v, cx| v.show_toast("Saved", None, cx));
    view.update(cx, |v, cx| {
        v.toast = None;
        cx.notify();
    });
    sync(cx);
    assert_eq!(toast(&view, cx).as_deref(), offered, "offered again");
    // Opened: not again.
    open(&view, cx);
    view.update_in(cx, |v, window, cx| v.close_sheet(window, cx));
    view.update(cx, |v, cx| {
        v.toast = None;
        cx.notify();
    });
    sync(cx);
    assert_eq!(toast(&view, cx), None, "the walk was opened");
}

/// I5: a time zone typed in the walk is written when the blyg has none
/// set (it reports `""`).
#[gpui_kit::test]
fn a_time_zone_typed_on_a_blyg_with_none_is_written(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.save_settings(&Settings {
        setup: Some(SetupState::Pending),
        timezone: Some(String::new()),
        ..fake.saved_settings()
    })
    .expect("seed");
    open(&view, cx);
    view.update_in(cx, |v, window, cx| {
        let s = v.sheet.get::<BlygSetupSheet>().expect("open");
        s.fields
            .timezone
            .update(cx, |st, cx| st.set_value("Europe/Paris", window, cx));
    });
    view.update(cx, |v, cx| v.blyg_setup_go(7, cx));
    settle(cx);
    view.update_in(cx, |v, window, cx| v.finish_blyg_setup(true, window, cx));
    settle(cx);
    settle(cx);
    assert_eq!(
        fake.saved_settings().timezone.as_deref(),
        Some("Europe/Paris")
    );
}
