//! --- list width --- The posts list's draggable edge (HIG plan 03:L-F,
//! M11): its range, its place in `state.json`, and the divider in a window
//! (a drag, a double-click, the arrow keys, a screen reader's adjustments).

use super::Side;
use super::list_width::{MAX_SHARE, MIN_PT, default_width, range, width};

#[test]
fn without_a_drag_the_list_keeps_its_proportional_width() {
    assert_eq!(default_width(1000., false), 380.);
    assert_eq!(default_width(1000., true), 240.);
    assert_eq!(width(None, 1000., false, 320., 1.), 380.);
    assert_eq!(width(None, 1000., true, 580., 1.), 240.);
}

#[test]
fn a_dragged_width_keeps_its_range() {
    // In range: as dragged, with or without the preview.
    assert_eq!(width(Some(300.), 1400., false, 320., 1.), 300.);
    assert_eq!(width(Some(300.), 1400., true, 580., 1.), 300.);
    // Never narrower than the minimum...
    assert_eq!(width(Some(20.), 1400., false, 320., 1.), MIN_PT);
    // ...nor wider than its share of the row...
    assert_eq!(
        width(Some(5000.), 1400., false, 320., 1.),
        (1400. * MAX_SHARE).round()
    );
    // ...nor so wide that the pane beside it loses its minimum.
    let (_, max) = range(800., 580., 1.);
    assert_eq!(max, 800. - 580. - 1.);
    assert_eq!(width(Some(400.), 800., true, 580., 1.), max);
    // A row too narrow for both: the minimum (and the list makes way,
    // `side::list_fits`).
    assert_eq!(range(500., 580., 1.), (MIN_PT, MIN_PT));
}

/// The list's narrowest grows with the interface's text (100% to 200%),
/// so its titles aren't cut to a few letters at a larger size.
#[test]
fn the_minimum_grows_with_the_text() {
    assert_eq!(range(1600., 320., 1.).0, MIN_PT);
    assert_eq!(range(1600., 320., 1.5).0, MIN_PT * 1.5);
    assert_eq!(range(1600., 320., 2.).0, MIN_PT * 2.);
    assert_eq!(width(Some(MIN_PT), 1600., false, 320., 2.), MIN_PT * 2.);
}

#[test]
fn the_width_round_trips_through_state_json() {
    let dir = tempfile::tempdir().unwrap();
    blyg_core::state::AppState::update(dir.path(), |s| s.list_width = Some(300)).unwrap();
    assert_eq!(Side::new(Some(dir.path().to_path_buf())).list_w, Some(300.));
    let mut side = Side::new(Some(dir.path().to_path_buf()));
    side.list_w = Some(412.4);
    side.save();
    assert_eq!(
        blyg_core::state::AppState::load(dir.path()).list_width,
        Some(412)
    );
    // A reset forgets it.
    side.list_w = None;
    side.save();
    assert_eq!(
        blyg_core::state::AppState::load(dir.path()).list_width,
        None
    );
    let text = std::fs::read_to_string(blyg_core::state::AppState::path(dir.path())).unwrap();
    assert!(
        !text.contains("list_width"),
        "the default isn't written: {text}"
    );
}

/// A `state.json` written before the list could be resized loads, with the
/// proportional width.
#[test]
fn an_older_state_json_loads() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        blyg_core::state::AppState::path(dir.path()),
        r#"{"launched_before": true, "preview_left": 620}"#,
    )
    .unwrap();
    let s = blyg_core::state::AppState::load(dir.path());
    assert!(s.launched_before);
    assert_eq!(s.list_width, None);
    let side = Side::new(Some(dir.path().to_path_buf()));
    assert_eq!(side.list_w, None);
    assert_eq!(side.preview_left, 0.62);
}

// ------------------------------------------------------------ in a window

mod ui {
    use blyg_core::LocalId;
    #[cfg(debug_assertions)]
    use gpui_kit::accesskit::Action;
    use gpui_kit::{
        Bounds, Entity, Focusable as _, Modifiers, MouseButton, Pixels, TestAppContext,
        VisualTestContext, point, px, size,
    };

    use super::super::list_width::MIN_PT;
    use super::super::list_width::STEP_PT;
    #[cfg(debug_assertions)]
    use crate::a11y_support_tests::{ax, ax_send, ax_tree};
    use crate::app::MainView;
    use crate::app::trails_tests::{settle, setup};
    use crate::type_scale::UiScale;

    const DIVIDER: &str = "list-divider";
    /// A step at 100% text.
    const STEP: f32 = STEP_PT;
    #[cfg(debug_assertions)]
    const AX_ID: &str = "posts.list-divider";

    fn open(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
        let (view, _fake, cx) = setup(cx);
        cx.simulate_resize(size(px(1400.), px(900.)));
        view.update_in(cx, |v, window, cx| {
            v.open(&LocalId("01J9QK3".into()), window, cx)
        });
        settle(cx);
        (view, cx)
    }

    fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
        cx.debug_bounds(selector)
            .unwrap_or_else(|| panic!("no {selector}"))
    }

    fn list_w(cx: &mut VisualTestContext) -> f32 {
        f32::from(bounds(cx, "posts-pane").size.width)
    }

    fn drag(cx: &mut VisualTestContext, to_x: Pixels) {
        let from = bounds(cx, DIVIDER).center();
        let to = point(to_x, from.y);
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        // The first move starts the drag; the next one moves it.
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        settle(cx);
    }

    fn double_click(cx: &mut VisualTestContext) {
        let at = bounds(cx, DIVIDER).center();
        cx.simulate_event(gpui_kit::MouseDownEvent {
            position: at,
            button: MouseButton::Left,
            modifiers: Modifiers::none(),
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_event(gpui_kit::MouseUpEvent {
            position: at,
            button: MouseButton::Left,
            modifiers: Modifiers::none(),
            click_count: 2,
        });
        settle(cx);
    }

    /// The divider on the list's right edge drags it wider or narrower
    /// (never under its minimum), and a double-click puts the proportional
    /// width back.
    #[gpui_kit::test]
    fn the_list_divider_drags_and_resets(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let start = list_w(cx);
        let left = bounds(cx, "posts-pane").left();
        let handle = bounds(cx, DIVIDER);
        assert!(
            (f32::from(handle.right()) - f32::from(left) - start).abs() < 1.5,
            "the divider is on the list's right edge: {handle:?}, list {start}"
        );
        // Dragged: the width the pointer asks for.
        drag(cx, left + px(300.));
        assert!((list_w(cx) - 300.).abs() < 1.5, "{}", list_w(cx));
        let kept = view.read_with(cx, |v, _| v.side.list_w).expect("a width");
        assert!((kept - 300.).abs() < 1.5, "{kept}");
        // The editor takes the rest.
        let editor = bounds(cx, "editor-pane");
        assert!(editor.left() >= left + px(299.), "{editor:?}");
        // Dragged hard left: its minimum.
        drag(cx, left + px(10.));
        assert!((list_w(cx) - MIN_PT).abs() < 1.5, "{}", list_w(cx));
        // A double-click: the width it had before any drag.
        double_click(cx);
        assert_eq!(view.read_with(cx, |v, _| v.side.list_w), None);
        assert!(
            (list_w(cx) - start).abs() < 1.5,
            "{} vs {start}",
            list_w(cx)
        );
    }

    /// At 200% text the list's narrowest is twice the 100% one.
    #[gpui_kit::test]
    fn the_lists_minimum_grows_with_the_text(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_resize(size(px(1600.), px(900.)));
        let scale = UiScale::from_percent(200.);
        view.update_in(cx, |v, window, cx| v.set_ui_scale(scale, window, cx));
        settle(cx);
        let left = bounds(cx, "posts-pane").left();
        drag(cx, left + px(10.));
        assert!(
            (list_w(cx) - MIN_PT * 2.).abs() < 1.5,
            "{} at 200%",
            list_w(cx)
        );
    }

    /// A screen reader sees a vertical splitter named for what it resizes,
    /// with its width and range; it can focus it, adjust it, and press it
    /// (a double-click's reset). With the keys on it, ← and → move it.
    /// (The tree names elements in debug builds only.)
    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn the_list_divider_is_a_splitter_the_keys_move(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let start = list_w(cx);
        let t = ax_tree(cx);
        let node = ax(&t, AX_ID);
        assert_eq!(node["role"], "Splitter", "{node}");
        assert_eq!(node["label"], "Resize the posts list", "{node}");
        assert_eq!(node["orientation"], "Vertical", "{node}");
        let value = node["numeric_value"].as_f64().expect("a value");
        assert!((value as f32 - start).abs() < 1.5, "{node}");
        assert_eq!(node["min_numeric_value"].as_f64(), Some(MIN_PT as f64));
        assert!(node["max_numeric_value"].as_f64().is_some(), "{node}");
        let offers = |a: &str| {
            node["on_action"]
                .as_array()
                .is_some_and(|v| v.iter().any(|x| x == a))
        };
        for a in ["Focus", "Increment", "Decrement", "Click"] {
            assert!(offers(a), "offers {a}: {node}");
        }

        // A screen reader's adjustments.
        ax_send(cx, AX_ID, Action::Increment);
        settle(cx);
        assert!(
            (list_w(cx) - (start + STEP_PT)).abs() < 1.5,
            "{}",
            list_w(cx)
        );
        ax_send(cx, AX_ID, Action::Decrement);
        ax_send(cx, AX_ID, Action::Decrement);
        settle(cx);
        assert!(
            (list_w(cx) - (start - STEP_PT)).abs() < 1.5,
            "{}",
            list_w(cx)
        );
        // Its press: the reset.
        ax_send(cx, AX_ID, Action::Click);
        settle(cx);
        assert_eq!(view.read_with(cx, |v, _| v.side.list_w), None);

        // A click on it leaves the keys where they were...
        let divider = view.read_with(cx, |v, _| v.side.list_focus.clone());
        let at = bounds(cx, DIVIDER).center();
        cx.simulate_click(at, Modifiers::none());
        settle(cx);
        let focused = cx.update(|window, _| divider.as_ref().is_some_and(|h| h.is_focused(window)));
        assert!(!focused, "a click doesn't take the keys");
        // ...and with the keys on it (a screen reader's focus), → widens
        // the list and ← narrows it.
        view.update_in(cx, |v, window, cx| {
            let h = v.side.list_focus.clone().expect("a focus handle");
            window.focus(&h, cx);
        });
        settle(cx);
        cx.simulate_keystrokes("right right");
        settle(cx);
        assert!(
            (list_w(cx) - (start + 2. * STEP_PT)).abs() < 1.5,
            "{}",
            list_w(cx)
        );
        cx.simulate_keystrokes("left");
        settle(cx);
        assert!(
            (list_w(cx) - (start + STEP_PT)).abs() < 1.5,
            "{}",
            list_w(cx)
        );
    }

    /// Run a keymap action by its name, as the menu does.
    fn run(cx: &mut VisualTestContext, action: &str) {
        let make = crate::keymap::table()
            .into_iter()
            .find(|k| k.action == action)
            .and_then(|k| k.new_action)
            .unwrap_or_else(|| panic!("no action {action}"));
        cx.update(|window, cx| window.dispatch_action(make(), cx));
        settle(cx);
    }

    /// View › Wider List and Narrower List move the divider a step, so a
    /// keyboard can size the list without a screen reader (0.37's user
    /// test: only a screen reader could focus the divider). Neither has a
    /// key: the menu and the palette reach them.
    #[gpui_kit::test]
    fn the_view_menu_widens_and_narrows_the_list(cx: &mut TestAppContext) {
        let (_view, cx) = open(cx);
        for (action, menu) in [
            ("WiderList", "View › Wider List"),
            ("NarrowerList", "View › Narrower List"),
        ] {
            let rows: Vec<_> = crate::keymap::mac_table()
                .into_iter()
                .filter(|k| k.action == action)
                .collect();
            assert!(
                rows.iter().any(|k| k.menu == Some(menu)),
                "{action} is {menu}: {:?}",
                rows.iter().map(|k| k.menu).collect::<Vec<_>>()
            );
            assert!(rows.iter().all(|k| k.key.is_empty()), "{action} has no key");
        }
        let start = list_w(cx);
        run(cx, "WiderList");
        run(cx, "WiderList");
        assert!(
            (list_w(cx) - (start + 2. * STEP)).abs() < 1.5,
            "{} from {start}",
            list_w(cx)
        );
        run(cx, "NarrowerList");
        assert!(
            (list_w(cx) - (start + STEP)).abs() < 1.5,
            "{} from {start}",
            list_w(cx)
        );
    }

    /// Esc on the focused divider gives the keys back to where they were
    /// (0.37's user test: it kept them, and Tab then went on from it).
    #[gpui_kit::test]
    fn esc_on_the_divider_gives_the_keys_back(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        view.update_in(cx, |v, window, cx| {
            let h = v.editor.read(cx).focus_handle(cx);
            window.focus(&h, cx);
        });
        settle(cx);
        // A screen reader moves to the divider.
        view.update_in(cx, |v, window, cx| {
            let h = v.side.list_focus.clone().expect("a focus handle");
            window.focus(&h, cx);
        });
        settle(cx);
        cx.simulate_keystrokes("escape");
        settle(cx);
        let (editor, divider) = view.update_in(cx, |v, window, cx| {
            (
                v.editor.read(cx).focus_handle(cx).is_focused(window),
                v.side
                    .list_focus
                    .as_ref()
                    .is_some_and(|h| h.is_focused(window)),
            )
        });
        assert!(!divider, "esc left the keys on the divider");
        assert!(editor, "esc gives the keys back to the editor");
    }

    /// A screen reader hears the width as words ("593 points") and hears
    /// its press put the usual width back (0.37's user test: the press
    /// reset it without a word).
    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn the_divider_says_its_width_and_its_reset(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let heard = cx.update(|_, cx| crate::a11y::announce_tests::Recorder::install(cx));
        ax_send(cx, AX_ID, Action::Increment);
        settle(cx);
        let t = ax_tree(cx);
        let node = ax(&t, AX_ID);
        let w = node["numeric_value"].as_f64().expect("a value");
        assert_eq!(node["value"], format!("{} points", w.round()), "{node}");
        ax_send(cx, AX_ID, Action::Click);
        settle(cx);
        assert_eq!(view.read_with(cx, |v, _| v.side.list_w), None);
        assert!(
            heard.texts().iter().any(|t| t == "Width reset"),
            "{:?}",
            heard.texts()
        );
    }
}
