//! The main window's chrome as the interface's text grows (HIG `01:A17`):
//! the title row gives way in order (labels, then icons, then "»") and its
//! parts never meet, at any width and size; what hangs under a bar starts
//! at its foot. `text_scale_tests` holds the scenes; this holds the widths
//! between, and the menu.

use gpui_kit::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, px, size};

use super::hit_walk_tests::{CONNECTED, Target, demo, drawn, init, window};
use crate::app::MainView;
use crate::test_wait::{settle, still};
use crate::type_scale::UiScale;
use crate::window_frame::MIN_SIZE;

fn main(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    let (fake, prefs) = init(CONNECTED, cx);
    window(fake.clone(), Some(fake), prefs, cx)
}

fn lay_out(view: &Entity<MainView>, width: f32, percent: u16, cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(width), px(800.)));
    let scale = UiScale::from_percent(percent.into());
    view.update_in(cx, |v, window, cx| v.set_ui_scale(scale, window, cx));
    settle(cx);
}

/// The title row's controls, by the first part of their ids.
fn title_row(cx: &mut VisualTestContext) -> Vec<Target> {
    let areas = ["toolbar", "view", "titlebar"];
    let mut out = drawn(cx);
    out.retain(|t| {
        t.id.split_once('.')
            .is_some_and(|(a, _)| areas.contains(&a))
    });
    out
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("no {selector}"))
}

/// The toolbar's actions in its order, and those of them drawn in the row.
fn tools(view: &Entity<MainView>, cx: &mut VisualTestContext) -> (Vec<String>, Vec<String>) {
    let all: Vec<String> = view.read_with(cx, |v, cx| {
        let b = v.toolbar_buttons(cx).into_iter();
        b.map(|b| b.action.to_string()).collect()
    });
    let row = title_row(cx);
    let in_row = all.iter().filter(|a| {
        row.iter()
            .any(|t| t.id.strip_prefix("toolbar.") == Some(a.as_str()))
    });
    let in_row = in_row.cloned().collect();
    (all, in_row)
}

#[gpui_kit::test]
fn the_title_rows_parts_never_meet(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    let mut faults = Vec::new();
    for percent in [100, 110, 125, 150, 175, 200] {
        for width in [MIN_SIZE.0, 760., 900., 1100., 1300., 1600.] {
            lay_out(&view, width, percent, cx);
            let bar = bounds(cx, "titlebar");
            let row = title_row(cx);
            let (all, in_row) = tools(&view, cx);
            let more = row.iter().any(|t| t.id == "toolbar.more");
            let mut fault = |what: String| faults.push(format!("{width} at {percent}%: {what}"));
            if more == (all == in_row) {
                fault(format!("» is {more}, the row has {in_row:?}"));
            }
            if all[..in_row.len()] != in_row[..] {
                fault(format!("the row isn't the first of the tools: {in_row:?}"));
            }
            for (n, a) in row.iter().enumerate() {
                let (at, id) = (a.at, &a.id);
                if at.left() < px(0.) || at.right() > px(width) || at.bottom() > bar.bottom() {
                    fault(format!("{id} runs out of the bar: {at:?}"));
                }
                for b in &row[..n] {
                    let both = at.intersect(&b.at).size;
                    if both.width > px(1.) && both.height > px(1.) {
                        fault(format!("{id} meets {}", b.id));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The narrowest window at large text: every tool the row has no room for is
/// in "»", in order, and works from there.
#[gpui_kit::test]
fn what_the_row_has_no_room_for_is_in_its_menu(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    lay_out(&view, MIN_SIZE.0, 150, cx);
    let (all, in_row) = tools(&view, cx);
    let items = |cx: &mut VisualTestContext| -> Vec<String> {
        let ids = drawn(cx).into_iter().map(|t| t.id);
        let items = ids.filter_map(|id| Some(id.strip_prefix("more-tools.")?.to_string()));
        items.filter(|i| i != "menu").collect()
    };
    let press = |selector, cx: &mut VisualTestContext| {
        let at = bounds(cx, selector).center();
        cx.simulate_click(at, Modifiers::none());
        settle(cx);
    };
    assert_eq!(items(cx), Vec::<String>::new());
    press("tb-more", cx);
    let hidden = items(cx);
    assert_eq!([in_row, hidden.clone()].concat(), all);
    assert!(hidden.contains(&"ViewStudio".to_string()), "{hidden:?}");
    let first = bounds(cx, format!("more-tools.{}", hidden[0]).leak());
    assert!(first.top() >= bounds(cx, "titlebar").bottom(), "{first:?}");
    assert!(first.left() >= px(0.) && first.right() <= px(MIN_SIZE.0));

    // Esc closes it and nothing else; so does its button.
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(items(cx), Vec::<String>::new());
    press("tb-more", cx);
    assert_eq!(items(cx), hidden);
    press("tb-more", cx);
    assert_eq!(items(cx), Vec::<String>::new());

    // One that can't be used stays, and does nothing; one that can, runs.
    press("tb-more", cx);
    press("more-tools.ShowVersions", cx);
    assert_eq!(items(cx), hidden);
    press("more-tools.ViewStudio", cx);
    assert_eq!(items(cx), Vec::<String>::new());
    let on = view.read_with(cx, |v, cx| {
        let mut b = v.toolbar_buttons(cx).into_iter();
        b.any(|b| b.action == "ViewStudio" && b.active)
    });
    assert!(on, "Full Editor shows");
}

/// At the largest text the narrowest window has no room for the four views
/// either: one button, named for the view that shows, has them in its menu.
#[gpui_kit::test]
fn the_views_fold_into_one_button_last(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    let ids = |start: &str, cx: &mut VisualTestContext| -> Vec<String> {
        let all = drawn(cx).into_iter().map(|t| t.id);
        all.filter(|id| id.starts_with(start)).collect()
    };
    let press = |selector, cx: &mut VisualTestContext| {
        let at = bounds(cx, selector).center();
        cx.simulate_click(at, Modifiers::none());
        settle(cx);
    };
    for (width, percent) in [(MIN_SIZE.0, 100), (1100., 200)] {
        lay_out(&view, width, percent, cx);
        assert!(ids("view.menu", cx).is_empty(), "{width} at {percent}%");
        assert!(ids("view.posts", cx).len() == 1);
    }
    lay_out(&view, MIN_SIZE.0, 200, cx);
    assert_eq!(ids("view.", cx), ["view.menu"]);
    press("view-menu", cx);
    let items: Vec<_> = ids("views.", cx);
    for v in ["posts", "reading", "responses", "subscriptions"] {
        assert!(items.contains(&format!("views.{v}")), "{items:?}");
    }
    assert!(bounds(cx, "view-menu").right() <= px(MIN_SIZE.0));
    press("views.reading", cx);
    assert!(ids("views.", cx).is_empty());
    press("view-menu", cx);
    let items = drawn(cx);
    let reading = items.iter().find(|t| t.id == "views.reading");
    assert!(reading.is_some(), "the menu opens again");
    assert!(cx.debug_bounds("screen-header").is_some(), "Reading shows");
}

/// A button the tour points at is ringed where it is drawn, in the row or,
/// when it isn't there, at "»".
#[gpui_kit::test]
fn a_tools_place_is_where_it_is_drawn(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    for (width, percent) in [(1600., 100), (1600., 150), (1100., 200), (MIN_SIZE.0, 200)] {
        lay_out(&view, width, percent, cx);
        let (_, in_row) = tools(&view, cx);
        for b in view.read_with(cx, |v, cx| v.toolbar_buttons(cx)) {
            let said = view.update_in(cx, |v, window, cx| {
                v.toolbar_button_rect(b.label, window, cx)
            });
            let (x, y, w, h) = said.expect("the toolbar is drawn");
            let drawn = match in_row.iter().any(|a| a == b.action) {
                true => bounds(cx, format!("tb-{}", b.action).leak()),
                false => bounds(cx, "tb-more"),
            };
            // A label is drawn to the next whole point, so the places drift
            // by up to one a button.
            let near = |a: f32, b: Pixels| (a - f32::from(b)).abs() < 1. + in_row.len() as f32;
            assert!(
                near(x, drawn.left())
                    && near(y, drawn.top())
                    && near(w, drawn.size.width)
                    && near(h, drawn.size.height),
                "{} in {width} at {percent}%: {said:?}, drawn at {drawn:?}",
                b.action
            );
        }
    }
}

/// Sheets and pages hang from the title bar's foot and stop over the status
/// bar, and the browser's page (a native view, over all GPUI draws) starts
/// under its own bar.
#[gpui_kit::test]
fn what_hangs_under_a_bar_starts_at_its_foot(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    for (scene, hung) in [
        ("settings", "settings-page"),
        ("rd-site", "reading-sheet"),
        ("notes-over-browser", "chrome-bar"),
    ] {
        demo(&view, scene, cx);
        for percent in [100, 150, 200] {
            lay_out(&view, 1100., percent, cx);
            // (A sheet drops in; `still` waits for it.)
            let (bar, at) = (bounds(cx, "titlebar"), still(cx, hung));
            assert_eq!(at.top(), bar.bottom(), "{hung} at {percent}%");
            if scene == "rd-site" {
                let status = bounds(cx, "status");
                assert!(at.bottom() < status.top(), "{at:?} {status:?}");
            }
            if scene == "notes-over-browser" {
                let [pane, chrome] = view
                    .read_with(cx, |v, _| v.browser_rects(1100., 800.))
                    .expect("the pane is open");
                assert_eq!(px(pane.1), bar.bottom(), "{percent}%");
                assert_eq!(px(chrome.3), at.size.height, "{percent}%");
            }
        }
    }
}
