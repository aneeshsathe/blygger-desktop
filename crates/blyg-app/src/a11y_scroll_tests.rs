//! A screen reader's "scroll this into view" and its press, for a control
//! out of view in a scroller. GPUI does nothing about the first, and for a
//! press clicks the middle of where the control is laid out, so on
//! whatever is drawn there.

#![cfg(debug_assertions)]

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::accesskit::Action;
use gpui_kit::prelude::*;
use gpui_kit::{Bounds, Context, Pixels, TestAppContext, VisualTestContext, Window, div, px, size};

use crate::a11y::Scrolls as _;
use crate::a11y_support_tests::*;
use crate::app::reading::ax_sent;
use crate::hig_visual_tests::hit_walk_tests::{CONNECTED, WALK, demo, init, window};
use crate::test_wait::settle;

// ------------------------------------------------------- a page of its own

thread_local! {
    static PRESSED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn press(what: &'static str) {
    PRESSED.with_borrow_mut(|p| p.push(what));
}

fn pressed() -> Vec<&'static str> {
    PRESSED.take()
}

/// 400×800: a page 200 high that scrolls. On it, from the top: "t.top"; at
/// 300, a list 100 high that scrolls too, with "t.deep" 400 down it; and
/// under the list, "t.last". Under the page, all that is left is
/// "t.under". With `sheet`, a sheet with "t.sheet" covers it all.
#[derive(Default)]
struct Page {
    sheet: bool,
}

fn key(id: &'static str) -> gpui_kit::Stateful<gpui_kit::Div> {
    crate::a11y::button(id, id)
        .h(px(20.))
        .flex_none()
        .debug_selector(move || id.into())
        .on_click(move |_, _, cx| {
            press(id);
            cx.stop_propagation();
        })
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::a11y::frame(window);
        let gap = |h: f32| div().h(px(h)).flex_none();
        let list = div()
            .id("list")
            .h(px(100.))
            .flex_none()
            .flex()
            .flex_col()
            .scrolls_y()
            .child(gap(400.))
            .child(key("t.deep"))
            .child(gap(200.));
        let page = div()
            .id("page")
            .h(px(200.))
            .flex()
            .flex_col()
            .scrolls_y()
            .child(key("t.top"))
            .child(gap(280.))
            .child(list)
            .child(key("t.last"))
            .child(gap(60.));
        let sheet = self.sheet.then(|| {
            let sheet = div().absolute().inset_0().occlude();
            sheet.child(key("t.sheet").size_full())
        });
        div()
            .size_full()
            .child(page)
            .child(key("t.under").h(px(600.)))
            .children(sheet)
    }
}

fn page(sheet: bool, cx: &mut TestAppContext) -> &mut VisualTestContext {
    cx.update(gpui_kit::init);
    let (_, cx) = cx.add_window_view(|_, _| Page { sheet });
    cx.simulate_resize(size(px(400.), px(800.)));
    settle(cx);
    pressed();
    cx
}

fn at(id: &'static str, cx: &mut VisualTestContext) -> (Pixels, Pixels) {
    let b = cx.debug_bounds(id).unwrap_or_else(|| panic!("no {id}"));
    (b.top(), b.bottom())
}

/// "t.last" is laid out at 400–420 and "t.deep" at 700–720, both past the
/// page's foot: what is drawn there is "t.under".
#[gpui_kit::test]
fn a_press_on_a_hidden_control_never_lands_on_what_is_drawn_there(cx: &mut TestAppContext) {
    let cx = page(false, cx);
    ax_send(cx, "t.last", Action::Click);
    assert_eq!(pressed(), ["t.last"]);
    ax_send(cx, "t.deep", Action::Click);
    assert_eq!(pressed(), ["t.deep"]);
}

/// Each scroller around it moves, and no further than it takes: the list
/// shows the control at its foot, then the page the list at its own. (A
/// point further each, for a border.)
#[gpui_kit::test]
fn a_control_is_shown_through_every_scroller_around_it(cx: &mut TestAppContext) {
    let cx = page(false, cx);
    assert_eq!(at("t.deep", cx), (px(700.), px(720.)));
    ax_send(cx, "t.deep", Action::ScrollIntoView);
    assert_eq!(at("t.deep", cx), (px(179.), px(199.)));
    assert_eq!(at("t.last", cx), (px(200.), px(220.)), "the list's foot");
    // Asked again, and for what shows already: nothing moves.
    ax_send(cx, "t.deep", Action::ScrollIntoView);
    assert_eq!(at("t.deep", cx), (px(179.), px(199.)));
    // Back up: the page alone.
    ax_send(cx, "t.top", Action::ScrollIntoView);
    assert_eq!(at("t.top", cx), (px(0.), px(20.)));
    assert_eq!(at("t.deep", cx), (px(379.), px(399.)));
    assert_eq!(pressed(), [""; 0]);
}

#[gpui_kit::test]
fn a_control_in_view_is_pressed_where_it_is(cx: &mut TestAppContext) {
    let cx = page(false, cx);
    for id in ["t.top", "t.under"] {
        let before = at("t.last", cx);
        ax_send(cx, id, Action::ScrollIntoView);
        ax_send(cx, id, Action::Click);
        assert_eq!(pressed(), [id]);
        assert_eq!(at("t.last", cx), before);
    }
}

/// What a sheet covers isn't pressed through it, nor is the sheet.
#[gpui_kit::test]
fn a_press_under_a_sheet_does_nothing(cx: &mut TestAppContext) {
    let cx = page(true, cx);
    for id in ["t.top", "t.deep", "t.under"] {
        ax_send(cx, id, Action::Click);
        assert_eq!(pressed(), [""; 0], "{id}");
    }
    ax_send(cx, "t.sheet", Action::Click);
    assert_eq!(pressed(), ["t.sheet"]);
}

/// 400×100 each: "row" with "in.row" over its middle, "post" with "in.post"
/// all over it but for a hair, and "behind", which "scrim" covers.
struct Nested;

impl Render for Nested {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::a11y::frame(window);
        let inner = |id: &'static str| key(id).absolute();
        let own = crate::a11y::Answers::default().press(|_, _| press("post's own"));
        let full = |d: gpui_kit::Stateful<gpui_kit::Div>| d.relative().w_full().h(px(100.));
        div()
            .size_full()
            .child(
                full(key("t.row")).child(inner("in.row").left(px(60.)).right(px(60.)).h(px(80.))),
            )
            .child(
                full(crate::a11y::link_answering("t.post", "post", own))
                    .on_click(|_, _, _| press("post's click"))
                    .child(inner("in.post").inset(px(1.)).h(px(98.))),
            )
            .child(full(key("t.behind")))
            .child(inner("t.scrim").left_0().top(px(200.)).w_full().h(px(100.)))
    }
}

/// A press is the control's, not one's that lies over it: at a free part
/// of it, or its own when there may be none. Covered whole, it isn't
/// pressed.
#[gpui_kit::test]
fn a_press_never_lands_on_a_control_over_it(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (_, cx) = cx.add_window_view(|_, _| Nested);
    cx.simulate_resize(size(px(400.), px(300.)));
    settle(cx);
    for (id, does) in [
        ("t.row", &["t.row"][..]),
        ("in.row", &["in.row"]),
        ("t.post", &["post's own"]),
        ("in.post", &["in.post"]),
        ("t.behind", &[]),
        ("t.scrim", &["t.scrim"]),
    ] {
        ax_send(cx, id, Action::Click);
        assert_eq!(pressed(), does, "{id}");
    }
}

/// Two buttons with one id, each in a box of its own: the first shows, the
/// second is down a list.
struct Twins;

impl Render for Twins {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::a11y::frame(window);
        let twin = |of: &'static str| {
            div().id(of).flex_none().child(
                crate::a11y::button("t.twin", of)
                    .h(px(20.))
                    .on_click(move |_, _, _| press(of)),
            )
        };
        div()
            .id("list")
            .h(px(100.))
            .flex()
            .flex_col()
            .scrolls_y()
            .child(twin("first"))
            .child(div().h(px(75.)).flex_none())
            .child(twin("second"))
    }
}

/// A press that waits for its control to show isn't another's that has the
/// same id somewhere else.
#[gpui_kit::test]
fn a_press_that_waits_is_its_own_controls(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (_, cx) = cx.add_window_view(|_, _| Twins);
    cx.simulate_resize(size(px(400.), px(100.)));
    settle(cx);
    ax_tree(cx);
    let presses = ax_sent::each("Name(\"t.twin\")", Action::Click);
    assert_eq!(presses.len(), 2);
    cx.update(|window, cx| presses[1](window, cx));
    drop(presses);
    settle(cx);
    assert_eq!(pressed(), ["second"]);
}

/// Nothing is kept for a screen reader that isn't there.
#[gpui_kit::test]
fn with_no_screen_reader_no_place_is_noted(cx: &mut TestAppContext) {
    let cx = page(false, cx);
    let noted = |cx: &mut VisualTestContext| {
        let before = crate::a11y::noted();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        crate::a11y::noted() - before
    };
    assert_eq!(noted(cx), 0);
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    assert!(noted(cx) >= 4);
}

// ----------------------------------------------------------- Burrow's own

fn shows(id: &'static str, inside: &'static str, cx: &mut VisualTestContext) -> bool {
    let b = ax_at(cx, id);
    let view: Bounds<Pixels> = cx.debug_bounds(inside).expect("the scroller");
    b.top() >= view.top() && b.bottom() <= view.bottom()
}

/// As found on screen: at 640×600 the interface's sizes are under the fold.
#[gpui_kit::test]
fn a_setting_under_the_fold_is_shown_and_pressed(cx: &mut TestAppContext) {
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    cx.simulate_resize(size(px(640.), px(600.)));
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
    settle(cx);
    // Settings is a window of its own (HIG 02:T10), as low as it is made.
    let scx = &mut crate::app::settings_window::test_cx(cx);
    scx.simulate_resize(size(px(640.), px(600.)));
    settle(scx);
    assert!(!shows("settings.usz-200", "settings-scroll", scx));
    ax_send(scx, "settings.usz-200", Action::ScrollIntoView);
    assert!(shows("settings.usz-200", "settings-scroll", scx));
    assert_eq!(view.read_with(cx, |v, _| v.prefs.ui_scale.percent()), 100);
    // Back at the page's top (it reopens where it was left), and pressed
    // from out of view.
    view.update(cx, |v, _| {
        if let Some(s) = v.settings_scroll() {
            s.set_offset(gpui_kit::point(px(0.), px(0.)));
        }
    });
    settle(scx);
    assert!(!shows("settings.usz-200", "settings-scroll", scx));
    ax_send(scx, "settings.usz-200", Action::Click);
    assert_eq!(view.read_with(cx, |v, _| v.prefs.ui_scale.percent()), 200);
}

/// The post's actions scroll with what stands under it in a low pane.
#[gpui_kit::test]
fn the_readers_strips_show_their_controls(cx: &mut TestAppContext) {
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    demo(&view, "rd-burst", cx);
    cx.simulate_resize(size(px(900.), px(450.)));
    settle(cx);
    let scroller = "reading-post-pane";
    let id = "reading.act-more";
    assert!(!shows(id, scroller, cx));
    ax_send(cx, id, Action::ScrollIntoView);
    assert!(shows(id, scroller, cx));
}

/// In the least window the tour's card and its list of tours scroll.
#[gpui_kit::test]
fn the_tours_cards_show_their_controls(cx: &mut TestAppContext) {
    for (scene, scroller, id) in [
        ("tut-reader", "tutorial-body", "tutorial.on-launch"),
        ("tut-tours", "tour-chooser-body", "tour.workspace"),
    ] {
        let (fake, prefs) = init(CONNECTED, cx);
        let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
        demo(&view, scene, cx);
        cx.simulate_resize(size(px(640.), px(360.)));
        settle(cx);
        assert!(!shows(id, scroller, cx), "{id} is in view already");
        ax_send(cx, id, Action::ScrollIntoView);
        assert!(shows(id, scroller, cx), "{id} isn't shown");
        drop(view);
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
    }
}

// ------------------------------------------------ every scene, every window

/// What offers `action` in the window of `cx`, by element.
fn offering(action: &str, cx: &mut VisualTestContext) -> BTreeSet<String> {
    let t = ax_tree(cx);
    let nodes = t["nodes"].as_object().expect("nodes").values();
    let offers = |n: &&serde_json::Value| {
        let does = n["aria"]["on_action"].as_array().into_iter().flatten();
        does.into_iter().any(|a| a == action)
    };
    nodes
        .filter(offers)
        .map(|n| n["element_id"].to_string())
        .collect()
}

/// The elements, in every window of the app, that have more than one
/// handler of an action: GPUI runs each, so one press does two things.
fn answered_twice(cx: &mut VisualTestContext) -> Vec<String> {
    let mut named: BTreeMap<String, usize> = BTreeMap::new();
    for w in cx.update(|_, cx| cx.windows()) {
        let t = ax_tree(&mut VisualTestContext::from_window(w, cx));
        for n in t["nodes"].as_object().expect("nodes").values() {
            let id = n["element_id"].as_str().unwrap_or_default();
            *named.entry(id.into()).or_default() += 1;
        }
    }
    let tally = ax_sent::tally().into_iter();
    tally
        .filter(|((id, _), n)| *n > named.get(id).copied().unwrap_or(1))
        .map(|((id, action), n)| format!("{id} answers {action} {n} times"))
        .collect()
}

/// Takes its press as the button goes down, which GPUI offers no press for.
const ON_THE_WAY_DOWN: &str = "publish.privately";

/// A control offers a press if a click on it does something, and only then;
/// and every window's controls can be scrolled to.
fn presses_are_the_clicks(scenes: &[&str], cx: &mut TestAppContext) {
    let mut wrong = BTreeSet::new();
    for scene in scenes {
        let (fake, prefs) = init(CONNECTED, cx);
        let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
        demo(&view, scene, cx);
        drop(view);
        for w in cx.update(|_, cx| cx.windows()) {
            let cx = &mut VisualTestContext::from_window(w, cx);
            let offered = offering("Click", cx);
            let clicked = crate::a11y::unanswered(|| offering("Click", cx));
            for id in offered.symmetric_difference(&clicked) {
                if id.contains(ON_THE_WAY_DOWN) && offered.contains(id) {
                    continue;
                }
                let what = match offered.contains(id) {
                    true => "offers a press it hasn't",
                    false => "doesn't offer its press",
                };
                wrong.insert(format!("{id} {what} ({scene})"));
            }
            for id in offered.difference(&offering("ScrollIntoView", cx)) {
                wrong.insert(format!("{id} can't be scrolled to ({scene})"));
            }
            for id in cx.update(|window, _| crate::a11y::stuck(window)) {
                wrong.insert(format!("nowhere to press {id} ({scene})"));
            }
        }
        for twice in answered_twice(cx) {
            wrong.insert(format!("{twice} ({scene})"));
        }
        let app: &mut TestAppContext = cx;
        app.update(|cx| {
            for w in cx.windows() {
                w.update(cx, |_, window, _| window.remove_window())
                    .expect("the window closes");
            }
        });
        cx.run_until_parked();
    }
    let wrong: Vec<_> = wrong.into_iter().collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[gpui_kit::test]
fn presses_are_the_clicks_writing(cx: &mut TestAppContext) {
    presses_are_the_clicks(WALK[0], cx);
}

#[gpui_kit::test]
fn presses_are_the_clicks_reading(cx: &mut TestAppContext) {
    presses_are_the_clicks(WALK[1], cx);
}

#[gpui_kit::test]
fn presses_are_the_clicks_blyg(cx: &mut TestAppContext) {
    presses_are_the_clicks(WALK[2], cx);
}

#[gpui_kit::test]
fn presses_are_the_clicks_tours(cx: &mut TestAppContext) {
    presses_are_the_clicks(WALK[3], cx);
}
