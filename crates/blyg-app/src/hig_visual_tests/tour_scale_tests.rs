//! The tour as the interface's text grows (HIG `01:A17`), and the browser
//! pane's bar: the tour's card and its chooser are wholly in the window,
//! with their title and buttons in view; a ring is where the thing it
//! points at is drawn, and the card leaves that thing's buttons free where
//! there is room.
//!
//! `text_scale_tests` plays the tour's scenes too, but a card that floats
//! meets other controls by design, and one that runs off the top or the
//! foot of the window may scroll there for all it knows.
//!
//! It reads the accessibility tree, so debug builds only.

#![cfg(debug_assertions)]

use gpui_kit::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, px, size};

use super::hit_walk_tests::{CONNECTED, demo, drawn, init, window};
use crate::app::MainView;
use crate::test_wait::settle;
use crate::type_scale::UiScale;
use crate::window_frame::MIN_SIZE;

const SCALES: [u16; 3] = [100, 150, 200];

/// The default window, and the least.
const FIRST: (f32, f32) = (1100., 720.);

fn play<'a>(
    scene: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(FIRST.0), px(FIRST.1)));
    demo(&view, scene, cx);
    (view, cx)
}

fn lay_out(view: &Entity<MainView>, (w, h): (f32, f32), percent: u16, cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(w), px(h)));
    let scale = UiScale::from_percent(percent.into());
    view.update_in(cx, |v, window, cx| v.set_ui_scale(scale, window, cx));
    settle(cx);
    // What is drawn this frame is pointed at in the next.
    cx.update(|window, _| window.refresh());
    settle(cx);
}

fn inside(a: &Bounds<Pixels>, b: &Bounds<Pixels>) -> bool {
    let e = px(0.6);
    a.left() >= b.left() - e
        && a.top() >= b.top() - e
        && a.right() <= b.right() + e
        && a.bottom() <= b.bottom() + e
}

/// The card of each scene, its title, and the buttons it must show.
const CARDS: &[(&str, &str, &str, &[&str])] = &[
    (
        "tut-quick-done",
        "tutorial-card",
        "tutorial-title",
        &["tutorial.end", "tutorial.tours", "tutorial.next"],
    ),
    (
        "tut-reader",
        "tutorial-card",
        "tutorial-title",
        &["tutorial.end", "tutorial.back", "tutorial.next"],
    ),
    (
        "tut-browser",
        "tutorial-card",
        "tutorial-title",
        &["tutorial.end", "tutorial.back", "tutorial.next"],
    ),
    (
        "tut-publish-note",
        "tutorial-card",
        "tutorial-title",
        &["tutorial.end", "tutorial.back", "tutorial.next"],
    ),
    (
        "tut-tours",
        "tour-chooser",
        "tour-chooser-title",
        &["tour.skip"],
    ),
    (
        "ob-news",
        "whats-new",
        "whats-new-title",
        &["whats.new-skip", "whats.new-tour"],
    ),
];

#[gpui_kit::test]
fn the_tours_cards_stay_in_the_window(cx: &mut TestAppContext) {
    cards_stay_in_the_window(cx);
}

/// Keys have longer names on Windows ("Ctrl+Alt+→"): in the least window at
/// 200% the buttons took a line more, and the words had none.
#[gpui_kit::test]
fn the_tours_cards_stay_in_the_window_in_windows_words(cx: &mut TestAppContext) {
    let windows = crate::platform_text::Platform::Windows;
    crate::platform_text::spelled_as(windows, || cards_stay_in_the_window(cx));
}

fn cards_stay_in_the_window(cx: &mut TestAppContext) {
    let mut out = Vec::new();
    for (scene, card, title, buttons) in CARDS {
        let (view, cx) = play(scene, cx);
        for size in [
            (1600., 1000.),
            FIRST,
            (900., 600.),
            (640., 480.),
            (640., 479.),
            MIN_SIZE,
        ] {
            for percent in SCALES {
                lay_out(&view, size, percent, cx);
                let mut miss =
                    |what: String| out.push(format!("{scene} at {size:?}, {percent}%: {what}"));
                let window =
                    Bounds::new(Default::default(), gpui_kit::size(px(size.0), px(size.1)));
                let Some(at) = cx.debug_bounds(card) else {
                    miss("no card".into());
                    continue;
                };
                if !inside(&at, &window) {
                    miss(format!("the card is out of the window: {at:?}"));
                }
                match cx.debug_bounds(title) {
                    Some(t) if inside(&t, &at.intersect(&window)) => {}
                    t => miss(format!("its title isn't in view: {t:?} in {at:?}")),
                }
                // Some of its words, to read and to scroll.
                if *card == "tutorial-card" {
                    let body = cx.debug_bounds("tutorial-body").expect("its words");
                    if body.size.height < px(0.2 * f32::from(percent)) {
                        miss(format!("no room for a line of its words: {body:?}"));
                    }
                }
                let controls = drawn(cx);
                for id in *buttons {
                    let b = controls.iter().find(|t| t.id == *id);
                    let b = b.map(|t| (t.at, t.place.clip.intersect(&at).intersect(&window)));
                    if !b.is_some_and(|(b, clip)| inside(&b, &clip)) {
                        miss(format!("{id} isn't in view: {b:?}"));
                    }
                }
            }
        }
        drop(view);
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
    }
    assert!(out.is_empty(), "{} misses:\n{}", out.len(), out.join("\n"));
}

/// Larger text gets a wider card, where the window has the width.
#[gpui_kit::test]
fn the_tours_card_grows_with_its_words(cx: &mut TestAppContext) {
    let (view, cx) = play("tut-quick-done", cx);
    let mut widths = Vec::new();
    for percent in SCALES {
        lay_out(&view, (1600., 1000.), percent, cx);
        let card = cx.debug_bounds("tutorial-card").expect("the card");
        widths.push(card.size.width);
    }
    assert_eq!(widths, [px(380.), px(570.), px(760.)]);
}

/// A ring and what it goes round, to a few points.
fn fits(ring: &Bounds<Pixels>, around: &Bounds<Pixels>) -> bool {
    let slack = px(8.);
    let out = |a: Pixels, b: Pixels| (a - b).abs() <= slack;
    out(ring.left(), around.left())
        && out(ring.right(), around.right())
        && out(ring.top(), around.top())
        && out(ring.bottom(), around.bottom())
}

#[gpui_kit::test]
fn the_tours_rings_are_round_what_is_drawn(cx: &mut TestAppContext) {
    let mut out = Vec::new();
    for (scene, what) in [
        ("tut-publish-note", "sheet"),
        ("tut-conflict", "sheet"),
        ("tut-reader", "mode-toggle"),
    ] {
        let (view, cx) = play(scene, cx);
        for size in [(1600., 1000.), FIRST, (900., 700.)] {
            for percent in SCALES {
                lay_out(&view, size, percent, cx);
                let around = cx.debug_bounds(what).unwrap_or_else(|| panic!("no {what}"));
                match cx.debug_bounds("tutorial-ring") {
                    Some(ring) if fits(&ring, &around) => {}
                    ring => out.push(format!(
                        "{scene} at {size:?}, {percent}%: the ring is {ring:?}, {what} {around:?}"
                    )),
                }
            }
        }
        drop(view);
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
    }
    assert!(out.is_empty(), "{} misses:\n{}", out.len(), out.join("\n"));
}

/// The step that asks for the publish sheet's key leaves the sheet's keys
/// free, in a window with room for both.
#[gpui_kit::test]
fn the_tours_card_is_clear_of_the_sheets_keys(cx: &mut TestAppContext) {
    let (view, cx) = play("tut-publish-note", cx);
    for (size, percent) in [
        ((1600., 1000.), 100),
        ((1600., 1000.), 150),
        ((1600., 1000.), 200),
        (FIRST, 100),
        (FIRST, 150),
    ] {
        lay_out(&view, size, percent, cx);
        let card = cx.debug_bounds("tutorial-card").expect("the card");
        let keys = cx.debug_bounds("publish-keys").expect("the sheet's keys");
        assert!(
            !card.intersects(&keys),
            "{size:?} at {percent}%: the card {card:?} covers the keys {keys:?}"
        );
    }
}

/// The step about the interface's size opens Settings, a window of its own
/// beside the tour's card (HIG 02:T10), where the two rows it names are in
/// view or scrolled to, at every size.
#[gpui_kit::test]
fn the_tours_card_is_clear_of_the_two_sizes(cx: &mut TestAppContext) {
    let (view, cx) = play("tut-interface-size+", cx);
    let mut out = Vec::new();
    for (size, percent) in [
        ((1600., 1000.), 100),
        ((1600., 1000.), 150),
        ((1600., 1000.), 200),
        (FIRST, 100),
    ] {
        lay_out(&view, size, percent, cx);
        assert!(cx.debug_bounds("tutorial-card").is_some(), "the card");
        let scx = &mut crate::app::settings_window::test_cx(cx);
        let page = scx.debug_bounds("settings-scroll").expect("Settings");
        for (chip, node) in [
            ("sz-value", "settings.sz-"), // the step beside it
            ("usz-100", "settings.usz-100"),
            ("usz-150", "settings.usz-150"),
            ("usz-200", "settings.usz-200"),
        ] {
            let to = gpui_kit::accesskit::Action::ScrollIntoView;
            crate::a11y_support_tests::ax_send(scx, node, to);
            settle(scx);
            let at = scx.debug_bounds(chip);
            let at = at.unwrap_or_else(|| panic!("no {chip}"));
            if !inside(&at, &page) {
                out.push(format!(
                    "{size:?} at {percent}%: {chip} {at:?}, the page {page:?}"
                ));
            }
        }
    }
    assert!(out.is_empty(), "{} misses:\n{}", out.len(), out.join("\n"));
}

/// The conflict step's card leaves the sheet's three answers free.
#[gpui_kit::test]
fn the_tours_card_is_clear_of_the_conflicts_answers(cx: &mut TestAppContext) {
    let (view, cx) = play("tut-conflict", cx);
    let mut out = Vec::new();
    for (size, percent) in [
        ((1600., 1000.), 100),
        ((1600., 1000.), 150),
        ((1600., 1000.), 200),
        (FIRST, 100),
    ] {
        lay_out(&view, size, percent, cx);
        let card = cx.debug_bounds("tutorial-card").expect("the card");
        let controls = drawn(cx);
        for id in ["keep-mine", "take-server", "keep-both"] {
            let id = format!("conflict.{id}");
            let b = controls.iter().find(|t| t.id == id).map(|t| t.at);
            let b = b.unwrap_or_else(|| panic!("no {id}"));
            if card.intersects(&b) {
                out.push(format!(
                    "{size:?} at {percent}%: {card:?} covers {id} {b:?}"
                ));
            }
        }
    }
    assert!(out.is_empty(), "{} misses:\n{}", out.len(), out.join("\n"));
}

/// The browser pane's × is at the end of its bar, whatever lines the rest
/// of the bar takes.
#[gpui_kit::test]
fn the_browsers_close_stays_at_the_end_of_its_bar(cx: &mut TestAppContext) {
    let (view, cx) = play("tut-browser", cx);
    let mut out = Vec::new();
    for size in [(1600., 1000.), FIRST, (900., 700.), MIN_SIZE] {
        for percent in SCALES {
            lay_out(&view, size, percent, cx);
            let bar = cx.debug_bounds("chrome-bar").expect("the bar");
            let close = cx.debug_bounds("browser-close").expect("its ×");
            let others = drawn(cx);
            let others = others.iter().filter(|t| {
                t.id.starts_with("browser.") && t.id != "browser.close" && {
                    let met = t.at.intersect(&t.place.clip).intersect(&close).size;
                    met.width > px(1.) && met.height > px(1.)
                }
            });
            let met: Vec<_> = others.map(|t| t.id.clone()).collect();
            if !inside(&close, &bar) || bar.right() - close.right() > px(12.) || !met.is_empty() {
                out.push(format!(
                    "{size:?} at {percent}%: × {close:?}, the bar {bar:?}, over {met:?}"
                ));
            }
        }
    }
    assert!(out.is_empty(), "{} misses:\n{}", out.len(), out.join("\n"));
}
