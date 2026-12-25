//! User test 0.38.0: the setup walk from the keyboard and to a screen
//! reader. ⇥ reaches every control in the order it reads (a radio group is
//! one stop, its arrows choose), space presses, ⏎ is Next (Finish on
//! Review), and ⇥ leaves the links field. The current step is said as
//! selected, a radio's hint is its description, and Mode's group asks the
//! question Site Settings asks.
//!
//! Red before: ⇥ reached the text fields only (the radios, checkboxes and
//! buttons had no focus), ⏎ did nothing, ⇥ in the links field typed spaces,
//! the step list didn't say which step was current, and a hint was read as
//! a second line of the name.
//!
//! The focus is read as a screen reader reads it (`gpui_focus`), so this is
//! left out of a `--release` run.
#![cfg(debug_assertions)]

use blyg_core::{Backend, SetupState, Visibility};
use gpui_kit::{
    ElementId, Entity, Focusable as _, SharedString, TestAppContext, VisualTestContext,
};

use super::blyg_setup::{BlygSetupSheet, SetUpBlyg, Stage};
use crate::a11y::keyed;
use crate::a11y_support_tests::*;
use crate::app::MainView;
use crate::app::reading::site_settings::{MODE_QUESTION, MODES};
use crate::app::trails_tests::setup;
use crate::test_wait::settle_drawn as settle;

fn open(
    cx: &mut TestAppContext,
    state: SetupState,
) -> (
    Entity<MainView>,
    std::sync::Arc<crate::fake::FakeBackend>,
    &mut VisualTestContext,
) {
    let (view, fake, cx) = setup(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1600.), gpui_kit::px(1200.)));
    fake.save_settings(&blyg_core::Settings {
        setup: Some(state),
        ..fake.saved_settings()
    })
    .expect("seed");
    cx.dispatch_action(SetUpBlyg);
    settle(cx);
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.sheet.is::<BlygSetupSheet>()));
    (view, fake, cx)
}

/// To `step` as a click on the step list does (the keys go to its first
/// control).
fn go(view: &Entity<MainView>, cx: &mut VisualTestContext, step: usize) {
    view.update_in(cx, |v, window, cx| v.blyg_setup_to(step, window, cx));
    settle(cx);
}

fn id(e: impl Into<ElementId>) -> String {
    format!("{:?}", e.into())
}

/// The element id of what has the keys, as the tree says it.
fn focused(cx: &mut VisualTestContext) -> String {
    let t = ax_tree(cx);
    t["gpui_focus"]
        .as_str()
        .map(|k| ax_element_id(&t, k))
        .unwrap_or_default()
}

/// What ⇥ reaches, `n` presses, in order, each once.
fn tab_round(cx: &mut VisualTestContext, n: usize) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..n {
        cx.simulate_keystrokes("tab");
        settle(cx);
        let f = focused(cx);
        if !seen.contains(&f) {
            seen.push(f);
        }
    }
    seen
}

fn step(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Option<usize> {
    view.read_with(cx, |v, _| match v.sheet.get::<BlygSetupSheet>()?.stage {
        Stage::Walking { step } => Some(step),
        _ => None,
    })
}

fn mode(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Option<Visibility> {
    view.read_with(cx, |v, _| {
        v.sheet
            .get::<BlygSetupSheet>()?
            .draft
            .as_ref()?
            .default_visibility
    })
}

/// B2: on Mode, ⇥ goes round the steps, the chosen radio (its group's one
/// stop), Back, Next and Skip, in the order they read, and stays in the
/// sheet.
#[gpui_kit::test]
fn tab_reaches_the_walks_controls_in_the_order_they_read(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, SetupState::Pending);
    go(&view, cx, 1);
    let mut seen = tab_round(cx, 24);
    // ⇥ goes round: read the round from the first step on.
    if let Some(first) = seen
        .iter()
        .position(|s| *s == id(keyed("blyg-setup.step", 0)))
    {
        seen.rotate_left(first);
    }
    let order = [
        id(keyed("blyg-setup.step", 0)),
        id(keyed("blyg-setup.step", 7)),
        id("blyg-setup.mode-public"),
        id("blyg-setup.back"),
        id("blyg-setup.next"),
        id("blyg-setup.skip"),
    ];
    let at: Vec<Option<usize>> = order
        .iter()
        .map(|o| seen.iter().position(|s| s == o))
        .collect();
    assert!(at.iter().all(Option::is_some), "reached: {seen:?}");
    assert!(at.windows(2).all(|w| w[0] < w[1]), "in order: {seen:?}");
    assert!(
        !seen.contains(&id("blyg-setup.mode-private")),
        "the group is one stop: {seen:?}"
    );
}

/// B2: the arrows choose within the group and the keys go with the
/// choice; space presses a checkbox.
#[gpui_kit::test]
fn the_arrows_choose_a_radio_and_space_ticks_a_box(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, SetupState::Pending);
    go(&view, cx, 1);
    for _ in 0..24 {
        if focused(cx) == id("blyg-setup.mode-public") {
            break;
        }
        cx.simulate_keystrokes("tab");
        settle(cx);
    }
    assert_eq!(focused(cx), id("blyg-setup.mode-public"));
    cx.simulate_keystrokes("down");
    settle(cx);
    assert_eq!(mode(&view, cx), Some(Visibility::Private));
    assert_eq!(focused(cx), id("blyg-setup.mode-private"));
    cx.simulate_keystrokes("up");
    settle(cx);
    assert_eq!(mode(&view, cx), Some(Visibility::Public));

    // Others: the checkboxes are stops, and space ticks one.
    go(&view, cx, 6);
    let check = id(keyed("blyg-setup.check", "acceptMentions"));
    let seen = tab_round(cx, 24);
    assert!(seen.contains(&check), "{seen:?}");
    for _ in 0..24 {
        if focused(cx) == check {
            break;
        }
        cx.simulate_keystrokes("tab");
        settle(cx);
    }
    let was = view.read_with(cx, |v, _| {
        v.sheet
            .get::<BlygSetupSheet>()?
            .draft
            .as_ref()?
            .accept_mentions
    });
    cx.simulate_keystrokes("space");
    settle(cx);
    let now = view.read_with(cx, |v, _| {
        v.sheet
            .get::<BlygSetupSheet>()?
            .draft
            .as_ref()?
            .accept_mentions
    });
    assert_eq!(now, was.map(|b| !b));
}

/// B2: ⏎ is Next, from a field or from the sheet, and Finish on Review.
#[gpui_kit::test]
fn return_is_next_and_on_review_finish(cx: &mut TestAppContext) {
    let (view, fake, cx) = open(cx, SetupState::Pending);
    view.update_in(cx, |v, window, cx| {
        let s = v.sheet.get::<BlygSetupSheet>().expect("open");
        s.fields.title.update(cx, |st, cx| st.focus(window, cx));
    });
    settle(cx);
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(step(&view, cx), Some(1), "from the title field");
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(step(&view, cx), Some(2), "from the step");
    for _ in 0..8 {
        if step(&view, cx) == Some(7) {
            break;
        }
        cx.simulate_keystrokes("enter");
        settle(cx);
    }
    assert_eq!(step(&view, cx), Some(7), "Review, by ⏎ alone");
    cx.simulate_keystrokes("enter");
    settle(cx);
    settle(cx);
    assert_eq!(fake.saved_settings().setup, Some(SetupState::Done));
}

/// I1: ⇥ leaves the links field, typing nothing.
#[gpui_kit::test]
fn tab_leaves_the_links_field(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, SetupState::Pending);
    let text = "Home | https://blyg.example.com";
    view.update_in(cx, |v, window, cx| {
        let s = v.sheet.get::<BlygSetupSheet>().expect("open");
        s.fields.links.update(cx, |st, cx| {
            st.set_value(text, window, cx);
            st.focus(window, cx);
        });
    });
    settle(cx);
    cx.simulate_keystrokes("tab");
    settle(cx);
    let (value, still) = view.update_in(cx, |v, window, cx| {
        let s = v.sheet.get::<BlygSetupSheet>().expect("open");
        let l = s.fields.links.read(cx);
        (l.value().to_string(), l.focus_handle(cx).is_focused(window))
    });
    assert_eq!(value, text, "nothing typed");
    assert!(!still, "the keys moved on");
}

/// I4: the current step is said as selected; a radio's hint is its
/// description; Mode's group asks Site Settings' question.
#[gpui_kit::test]
fn the_current_step_is_selected_and_hints_are_descriptions(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx, SetupState::Pending);
    go(&view, cx, 1);
    let t = ax_tree(cx);
    assert_eq!(ax(&t, keyed("blyg-setup.step", 1))["selected"], true);
    assert_ne!(ax(&t, keyed("blyg-setup.step", 0))["selected"], true);
    assert_eq!(ax(&t, "blyg-setup.mode")["label"], MODE_QUESTION);
    for (v, _, hint) in MODES {
        let a = ax(
            &t,
            SharedString::from(format!("blyg-setup.mode-{}", v.as_str())),
        );
        assert_eq!(a["description"], hint, "{a}");
    }
}
