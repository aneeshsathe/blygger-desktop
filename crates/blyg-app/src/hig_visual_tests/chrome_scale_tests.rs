//! The main window's chrome as the interface's text grows (HIG `01:A17`):
//! the title row gives way in order (labels, then icons, then "»") and its
//! parts never meet, at any width and size; what hangs under a bar starts
//! at its foot. `text_scale_tests` holds the scenes; this holds the widths
//! between, and the menu.
//!
//! It reads the accessibility tree, so debug builds only.

#![cfg(debug_assertions)]

use gpui_kit::{
    Bounds, Entity, Modifiers, Pixels, Role, TestAppContext, VisualTestContext, px, size,
};

use super::hit_walk_tests::{CONNECTED, Target, demo, drawn, init, window};
use crate::a11y_support_tests::{ax_tree, ax_with_role};
use crate::app::MainView;
use crate::test_wait::{settle, still};
use crate::type_scale::UiScale;
use crate::window_frame::MIN_SIZE;

fn main(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    main_with(CONNECTED, cx)
}

/// The main window, in front (its menus close when it isn't).
fn main_with<'a>(
    config: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    let (fake, prefs) = init(config, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    cx.update(|window, _| window.activate_window());
    settle(cx);
    (view, cx)
}

/// No toolbar: what the row has then is the views, and the title.
const NO_BUTTONS: &str = "blyg-url = https://blyg.example.com\nshow-buttons = false\n";

/// Where the title row's own controls start: past the traffic lights (the
/// Menu button on Windows).
const ROW_LEFT: f32 = 78.;

/// The text size at which the narrowest window has "»" on both platforms.
/// At 150% it has on a Mac, but on Windows the Menu button has grown too,
/// and the views have folded already, which makes room for every tool.
const MORE_AT: u16 = 125;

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
    assert_eq!(title_row_faults(&view, true, cx), "");
}

#[gpui_kit::test]
fn the_title_rows_parts_never_meet_without_a_toolbar(cx: &mut TestAppContext) {
    let (view, cx) = main_with(NO_BUTTONS, cx);
    assert_eq!(title_row_faults(&view, false, cx), "");
}

fn title_row_faults(view: &Entity<MainView>, tools_on: bool, cx: &mut VisualTestContext) -> String {
    let mut faults = Vec::new();
    for percent in [100, 110, 125, 150, 175, 200] {
        for width in [MIN_SIZE.0, 760., 900., 1100., 1300., 1600.] {
            lay_out(view, width, percent, cx);
            let bar = bounds(cx, "titlebar");
            let row = title_row(cx);
            let (all, in_row) = tools(view, cx);
            let more = row.iter().any(|t| t.id == "toolbar.more");
            let mut fault = |what: String| faults.push(format!("{width} at {percent}%: {what}"));
            if !tools_on {
                if more || !in_row.is_empty() {
                    fault(format!("a toolbar: {in_row:?}"));
                }
            } else if in_row.is_empty() {
                fault("no tool in the row".into());
            } else if more == (all == in_row) {
                fault(format!("» is {more}, the row has {in_row:?}"));
            }
            if kept(&all, in_row.len()) != in_row {
                fault(format!(
                    "the row isn't Publish and the first tools: {in_row:?}"
                ));
            }
            for (n, a) in row.iter().enumerate() {
                let (at, id) = (a.at, &a.id);
                if at.left() < px(ROW_LEFT) || at.right() > px(width) || at.bottom() > bar.bottom()
                {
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
    faults.join("\n")
}

/// The tools the row keeps when it has room for `n`: the one prominent
/// action, Publish, folds last (HIG `toolbars § Actions`), so it and the
/// first `n - 1` of the others, in the toolbar's order.
fn kept(all: &[String], n: usize) -> Vec<String> {
    if n == 0 {
        return Vec::new();
    }
    let prominent = crate::app::toolbar::PROMINENT;
    let has = all.iter().any(|a| a == prominent);
    let others = n - usize::from(has);
    let mut seen = 0;
    all.iter()
        .filter(|a| {
            if *a == prominent {
                return true;
            }
            seen += 1;
            seen <= others
        })
        .cloned()
        .collect()
}

/// "»" is never alone: the views fold first, which makes room for tools;
/// and the last tool in the row is the prominent one, Publish.
#[gpui_kit::test]
fn the_views_fold_before_the_last_tool_goes(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    let mut alone = Vec::new();
    let mut publish_gone = Vec::new();
    for percent in [150, 175, 200] {
        for width in (640..=1000).rev().step_by(20) {
            lay_out(&view, width as f32, percent, cx);
            let (all, in_row) = tools(&view, cx);
            assert!(all.iter().any(|a| a == "Publish"), "{all:?}");
            if in_row.is_empty() {
                alone.push((percent, width));
            } else if !in_row.iter().any(|a| a == "Publish") {
                publish_gone.push((percent, width, in_row));
            }
        }
    }
    assert_eq!(alone, []);
    assert_eq!(publish_gone, []);
}

/// Clicks what `selector` names.
fn press(selector: &'static str, cx: &mut VisualTestContext) {
    let at = bounds(cx, selector).center();
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

/// A menu of the title row is open, for the web views and the keys too.
fn menu_open(cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| crate::platform::menu_open(cx))
}

type Act = fn(&Entity<MainView>, &mut VisualTestContext);

/// Opens the menu of `button` in the narrowest window at `percent`, does
/// each act, and wants it closed for good: nothing drawn, and nothing that
/// asks whether a menu is open told that one is.
fn closes_on(percent: u16, button: &'static str, acts: &[(&str, Act)], cx: &mut TestAppContext) {
    for (what, act) in acts {
        let (view, cx) = main(cx);
        lay_out(&view, MIN_SIZE.0, percent, cx);
        press(button, cx);
        assert!(menu_open(cx), "{what}: {button} opens its menu");
        act(&view, cx);
        settle(cx);
        assert!(!menu_open(cx), "{what}: {button}'s menu is still open");
        // Back as it was, it doesn't come back.
        lay_out(&view, MIN_SIZE.0, percent, cx);
        assert!(!menu_open(cx), "{what}: {button}'s menu comes back");
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
    }
}

fn keys(chord: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(&crate::keymap::keys(chord));
    settle(cx);
}

const WIDEN: (&str, Act) = ("a wider window", |_, cx| {
    cx.simulate_resize(size(px(1600.), px(1000.)))
});
const CHANGES_VIEW: (&str, Act) = ("another view by its key", |_, cx| keys("cmd-r", cx));
const OPENS_A_SHEET: (&str, Act) = ("a sheet", |_, cx| {
    cx.dispatch_action(crate::app::switcher::ManageBlygs)
});
const DEACTIVATES: (&str, Act) = ("another app in front", |_, cx| cx.deactivate_window());

/// A menu goes when its button does, or when what it belongs to is no
/// longer what the user is at.
#[gpui_kit::test]
fn the_tools_menu_closes_with_its_button(cx: &mut TestAppContext) {
    let acts: &[(&str, Act)] = &[
        WIDEN,
        ("focus mode", |view, cx| {
            view.update_in(cx, |v, window, cx| v.enter_focus(window, cx))
        }),
        ("show-buttons = false", |_, cx| {
            cx.update(|_, cx| {
                let off = blyg_core::config::Change::Set("false".into());
                crate::settings::write(&[("show-buttons", off)], cx).expect("a config");
            });
            keys("cmd-shift-,", cx)
        }),
        CHANGES_VIEW,
        OPENS_A_SHEET,
        DEACTIVATES,
    ];
    closes_on(MORE_AT, "tb-more", acts, cx);
}

#[gpui_kit::test]
fn the_views_menu_closes_with_its_button(cx: &mut TestAppContext) {
    let acts = [WIDEN, CHANGES_VIEW, OPENS_A_SHEET, DEACTIVATES];
    closes_on(200, "view-menu", &acts, cx);
}

/// The menu's window closed with it open: nothing is left of it.
#[gpui_kit::test]
fn a_closed_window_leaves_no_menu_open(cx: &mut TestAppContext) {
    let app = cx.clone();
    let (view, cx) = main(cx);
    lay_out(&view, MIN_SIZE.0, MORE_AT, cx);
    press("tb-more", cx);
    assert!(menu_open(cx));
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert!(!app.read(crate::platform::menu_open));
}

/// Esc closes it in its own window and with no modifier held; any other
/// Esc is not its to take.
#[gpui_kit::test]
fn only_its_own_windows_bare_esc_closes_a_title_menu(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    lay_out(&view, MIN_SIZE.0, MORE_AT, cx);
    press("tb-more", cx);
    cx.simulate_keystrokes("shift-escape");
    settle(cx);
    assert!(menu_open(cx), "shift-esc leaves it");
    let main = cx.update(|window, _| window.window_handle());
    cx.update(|_, cx| crate::about::open(cx));
    cx.run_until_parked();
    let windows = cx.update(|_, cx| cx.windows());
    let about = windows.into_iter().find(|w| *w != main).expect("About");
    let mut in_about = VisualTestContext::from_window(about, cx);
    in_about.simulate_keystrokes("escape");
    cx.run_until_parked();
    let left = cx.update(|_, cx| cx.windows());
    assert_eq!(left, [main], "Esc closes About");
}

/// The narrowest window at large text: every tool the row has no room for is
/// in "»", in order, and works from there.
#[gpui_kit::test]
fn what_the_row_has_no_room_for_is_in_its_menu(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    lay_out(&view, MIN_SIZE.0, MORE_AT, cx);
    let (all, in_row) = tools(&view, cx);
    let items = |cx: &mut VisualTestContext| -> Vec<String> {
        let ids = drawn(cx).into_iter().map(|t| t.id);
        let items = ids.filter_map(|id| Some(id.strip_prefix("more-tools.")?.to_string()));
        items.filter(|i| i != "menu" && i != "blyg").collect()
    };
    assert_eq!(items(cx), Vec::<String>::new());
    press("tb-more", cx);
    let hidden = items(cx);
    // Publish stays in the row; "»" has the rest, in the toolbar's order.
    assert!(in_row.iter().any(|a| a == "Publish"), "{in_row:?}");
    assert_eq!(in_row, kept(&all, in_row.len()));
    let rest: Vec<String> = all
        .iter()
        .filter(|a| !in_row.contains(a))
        .cloned()
        .collect();
    assert_eq!(hidden, rest);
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

/// What an open menu of the title row says, from the top: each item's id,
/// role and name.
fn menu_says(start: &str, cx: &mut VisualTestContext) -> Vec<(String, Role)> {
    let items = drawn(cx).into_iter().filter(|t| {
        matches!(t.role, Role::MenuItem | Role::MenuItemRadio) && t.id.starts_with(start)
    });
    let mut items: Vec<_> = items.collect();
    items.sort_by_key(|t| f32::from(t.at.top()) as i32);
    items.into_iter().map(|t| (t.id, t.role)).collect()
}

/// The title names the active blyg and switches it. Where there is no room
/// for it, the first of the row's menus that shows does, at its top.
#[gpui_kit::test]
fn the_hidden_titles_blyg_is_in_the_rows_menu(cx: &mut TestAppContext) {
    let menus = [("tb-more", "more-tools."), ("view-menu", "views.")];
    let cases = [(CONNECTED, MORE_AT), (CONNECTED, 200), (NO_BUTTONS, 200)];
    for (config, percent) in cases {
        let (view, cx) = main_with(config, cx);
        lay_out(&view, MIN_SIZE.0, percent, cx);
        assert!(cx.debug_bounds("blyg-switcher").is_none(), "{percent}%");
        let shows = |(button, _): &(&'static str, _)| cx.debug_bounds(button).is_some();
        let has = menus.iter().position(shows).expect("a menu");
        // With a toolbar, "»" shows: even with the views folded, the least
        // window has no room for every tool (on a Mac the groups' grounds
        // and the gap after the traffic lights take it, HIG 03:L-B; on
        // Windows the Menu button). Without one, the views' button.
        assert_eq!(has, usize::from(config == NO_BUTTONS), "{percent}%");
        for (n, (button, start)) in menus.into_iter().enumerate() {
            if cx.debug_bounds(button).is_none() {
                continue;
            }
            press(button, cx);
            let items = menu_says(start, cx);
            let blyg = (format!("{start}blyg"), Role::MenuItem);
            let found = items.iter().position(|i| *i == blyg);
            let want = (n == has).then_some(0);
            assert_eq!(found, want, "{percent}%, {button}: {items:?}");
            if want.is_none() {
                press(button, cx);
                continue;
            }
            let tree = ax_tree(cx);
            let names = ax_with_role(&tree, "MenuItem").into_iter();
            let mut names = names.filter_map(|(_, n)| n["label"].as_str().map(str::to_string));
            assert!(names.any(|l| l.contains("blyg.example.com")));
            let item = format!("{start}blyg").leak();
            let at = bounds(cx, item);
            assert!(at.left() >= px(0.) && at.right() <= px(MIN_SIZE.0));
            press(item, cx);
            assert!(!menu_open(cx));
            assert!(cx.debug_bounds("blyg-row-0").is_some(), "the switcher");
            cx.simulate_keystrokes("escape");
            settle(cx);
        }
    }
}

/// A long address is cut, and its key stays, in either platform's spelling.
#[gpui_kit::test]
fn a_long_address_keeps_the_rows_menu_in_the_window(cx: &mut TestAppContext) {
    use crate::platform_text::{Platform, spelled_as};
    let host = "a-very-long-name-for-a-blyg-that-goes-on-and-on-and-on.blyg.example.com";
    let menus = [
        (CONNECTED, MORE_AT, "tb-more", "more-tools.blyg"),
        (NO_BUTTONS, 200, "view-menu", "views.blyg"),
    ];
    for p in [Platform::Mac, Platform::Windows] {
        for (config, percent, button, item) in menus {
            let config = config.replace("blyg.example.com", host);
            let (view, cx) = main_with(&config, cx);
            spelled_as(p, || {
                lay_out(&view, MIN_SIZE.0, percent, cx);
                press(button, cx);
                let at = bounds(cx, item);
                let words = bounds(cx, "title-menu-words");
                let key = bounds(cx, "title-menu-key");
                assert!(
                    at.left() >= px(8.) && at.right() <= px(MIN_SIZE.0 - 8.),
                    "{p:?}, {item}: {at:?}"
                );
                assert!(
                    words.right() <= key.left() && key.right() <= at.right(),
                    "{p:?}, {item}: {words:?}, {key:?} in {at:?}"
                );
            });
        }
    }
}

/// The search's text is a point under the writing size, and the bar holds a
/// line of it at every size of both.
#[gpui_kit::test]
fn the_omnibar_holds_its_text_at_every_writing_size(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    for writing in [12., 19., 28., 32., 38.] {
        for percent in [100, 200] {
            view.update(cx, |v, _| v.prefs.font_size = writing);
            lay_out(&view, 1100., percent, cx);
            let bar = bounds(cx, "omnibar");
            let text = bounds(cx, "omnibar-text");
            assert!(
                text.top() >= bar.top() && text.bottom() <= bar.bottom(),
                "{writing} px at {percent}%: {text:?} in {bar:?}"
            );
            if percent == 100 && writing <= 28. {
                assert_eq!(bar.size.height, px(crate::app::bars::OMNI_H));
            }
        }
    }
}

/// No blyg, nothing to name.
#[gpui_kit::test]
fn with_no_blyg_the_rows_menu_has_only_its_tools(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    cx.update(|_, cx| {
        let none = blyg_core::config::Change::Remove;
        crate::settings::write(&[("blyg-url", none)], cx).expect("a config");
    });
    lay_out(&view, MIN_SIZE.0, MORE_AT, cx);
    press("tb-more", cx);
    let items = menu_says("more-tools.", cx);
    assert!(!items.is_empty());
    assert!(items.iter().all(|(id, _)| id != "more-tools.blyg"));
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
    assert_eq!(
        reading.expect("the menu opens again").role,
        Role::MenuItemRadio
    );
    assert!(cx.debug_bounds("screen-header").is_some(), "Reading shows");
}

/// The folded button says what its tabs would: a dot where a view has
/// something new, and "new" for a screen reader, on the view's own item.
#[gpui_kit::test]
fn the_folded_views_say_what_is_new(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    let new_in = |role: &str, cx: &mut VisualTestContext| -> Vec<String> {
        let tree = ax_tree(cx);
        let new = ax_with_role(&tree, role).into_iter();
        let new = new.filter(|(_, n)| n["description"] == "new");
        new.filter_map(|(_, n)| Some(n["label"].as_str()?.to_string()))
            .collect()
    };
    lay_out(&view, 1600., 100, cx);
    let tabs = new_in("Tab", cx);
    assert!(tabs.contains(&"Reading".to_string()), "{tabs:?}");
    lay_out(&view, MIN_SIZE.0, 200, cx);
    assert!(
        cx.debug_bounds("view-menu-new").is_some(),
        "the button's dot"
    );
    assert_eq!(new_in("Button", cx), ["View: Posts"]);
    press("view-menu", cx);
    assert_eq!(new_in("MenuItemRadio", cx), tabs);
    assert!(cx.debug_bounds("views.reading-new").is_some());
    assert!(cx.debug_bounds("views.posts-new").is_none());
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

/// Sheets hang from the title bar's foot and stop over the status bar, and
/// the browser's page (a native view, over all GPUI draws) starts under its
/// own bar. (Settings is a window of its own, HIG 02:T10: it hangs from
/// nothing.)
#[gpui_kit::test]
fn what_hangs_under_a_bar_starts_at_its_foot(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    for (scene, hung) in [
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
