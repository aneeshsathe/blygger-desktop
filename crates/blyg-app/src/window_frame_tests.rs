//! The main window's frame across launches (HIG plan `02:T9`, the frame
//! half): what `state.json` keeps, where a saved frame reopens when the
//! displays changed, and how often a drag writes. The whole relaunch is
//! the restoration oracle's (`app/hig_restoration_tests.rs`).

use blyg_core::state::{AppState, WindowFrame};
use gpui_kit::{
    AppContext, Bounds, Context, DisplayId, IntoElement, Pixels, Render, TestAppContext,
    VisualTestContext, Window, WindowBounds, div, point, px, size,
};

use crate::window_frame::{self, Coords, Opening, Screen};

fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(x), px(y)),
        size: size(px(w), px(h)),
    }
}

const MAIN: u64 = 1;
const RIGHT: u64 = 2;

/// A 1920×1080 display with the menu bar's 25 points taken off the top.
fn main_screen() -> Screen {
    Screen {
        id: DisplayId::new(MAIN),
        uuid: Some("main".into()),
        visible: rect(0., 25., 1920., 1055.),
    }
}

/// Windows: a second display to the right of the main one, in the virtual
/// desktop's coordinates every display shares.
fn right_screen() -> Screen {
    Screen {
        id: DisplayId::new(RIGHT),
        uuid: Some("right".into()),
        visible: rect(1920., 0., 1920., 1080.),
    }
}

/// macOS: a second, bigger display. GPUI gives each display its own
/// coordinates, so its visible area starts near (0, 0) too.
fn second_mac_screen() -> Screen {
    Screen {
        id: DisplayId::new(RIGHT),
        uuid: Some("right".into()),
        visible: rect(0., 25., 2560., 1415.),
    }
}

fn frame(x: f32, y: f32, width: f32, height: f32, display: &str) -> WindowFrame {
    WindowFrame {
        x,
        y,
        width,
        height,
        display: Some(display.into()),
        maximized: false,
    }
}

fn windowed(on: u64, bounds: Bounds<Pixels>) -> Option<Opening> {
    Some(Opening {
        bounds: WindowBounds::Windowed(bounds),
        display: Some(DisplayId::new(on)),
    })
}

#[test]
fn a_frame_round_trips_through_state_json() {
    let dir = tempfile::tempdir().expect("a data folder");
    // Windows at 125% scaling: logical points can be fractional.
    let bounds = rect(410.4, 180., 900.8, 640.);
    let saved = window_frame::frame_of(WindowBounds::Windowed(bounds), Some("main".into()))
        .expect("a finite frame");
    assert_eq!(saved, frame(410.4, 180., 900.8, 640., "main"));
    AppState::update(dir.path(), |s| s.window_frame = Some(saved.clone())).expect("saved");

    let back = AppState::load(dir.path()).window_frame;
    assert_eq!(back.as_ref(), Some(&saved));
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen(), right_screen()], Coords::Global),
        windowed(MAIN, bounds),
        "a frame on a display that's still there reopens where it was"
    );
}

#[test]
fn a_frame_saved_as_whole_points_still_loads() {
    let dir = tempfile::tempdir().expect("a data folder");
    std::fs::write(
        AppState::path(dir.path()),
        r#"{"window_frame": {"x": 410, "y": 180, "width": 900, "height": 640}}"#,
    )
    .expect("written");
    assert_eq!(
        AppState::load(dir.path()).window_frame,
        Some(WindowFrame {
            display: None,
            ..frame(410., 180., 900., 640., "")
        })
    );
}

#[test]
fn a_frame_on_the_second_display_reopens_on_it() {
    let saved = frame(2100., 200., 900., 640., "right");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen(), right_screen()], Coords::Global),
        windowed(RIGHT, rect(2100., 200., 900., 640.)),
    );
    // macOS: the frame is in the second display's own coordinates, which
    // overlap the main display's; its id picks the display.
    let saved = frame(1500., 800., 900., 640., "right");
    assert_eq!(
        window_frame::restore_bounds(
            &saved,
            &[main_screen(), second_mac_screen()],
            Coords::PerDisplay
        ),
        windowed(RIGHT, rect(1500., 800., 900., 640.)),
    );
}

#[test]
fn a_frame_on_a_disconnected_display_reopens_centred_on_the_main_one() {
    // It was on a third display, now unplugged, at the far right.
    let saved = frame(4200., 100., 900., 640., "gone");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen()], Coords::Global),
        windowed(MAIN, rect(510., 232.5, 900., 640.)),
    );
}

#[test]
fn a_display_with_a_new_id_is_found_by_where_the_frame_is_on_windows_only() {
    // Display ids can change across reboots. On Windows the frame still lies
    // on the right-hand display, so it stays there.
    let saved = frame(2100., 200., 900., 640., "renamed");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen(), right_screen()], Coords::Global),
        windowed(RIGHT, rect(2100., 200., 900., 640.)),
    );
    // On macOS every display's coordinates start at (0, 0), so where the
    // frame is says nothing about which display: it goes on the main one,
    // fitted to it.
    let saved = frame(1500., 800., 900., 640., "renamed");
    assert_eq!(
        window_frame::restore_bounds(
            &saved,
            &[main_screen(), second_mac_screen()],
            Coords::PerDisplay
        ),
        windowed(MAIN, rect(1020., 440., 900., 640.)),
    );
}

#[test]
fn a_frame_hanging_off_its_display_is_pulled_back_on() {
    // Its display shrank (a lower resolution): the frame would hang off the
    // right and bottom edges.
    let saved = frame(1500., 800., 900., 640., "main");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen()], Coords::Global),
        windowed(MAIN, rect(1020., 440., 900., 640.)),
    );
    // Above the menu bar: moved down under it.
    let saved = frame(100., 0., 900., 640., "main");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen()], Coords::PerDisplay),
        windowed(MAIN, rect(100., 25., 900., 640.)),
    );
}

#[test]
fn a_frame_bigger_than_its_display_shrinks_to_fit() {
    let saved = frame(-50., -50., 3000., 2000., "main");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen()], Coords::Global),
        windowed(MAIN, rect(0., 25., 1920., 1055.)),
    );
}

#[test]
fn a_frame_smaller_than_the_window_minimum_grows_to_it() {
    let saved = frame(100., 100., 300., 200., "main");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen()], Coords::Global),
        windowed(MAIN, rect(100., 100., 640., 360.)),
    );
    // A display smaller than the minimum still holds the whole window.
    let tiny = Screen {
        visible: rect(0., 0., 500., 300.),
        ..main_screen()
    };
    assert_eq!(
        window_frame::restore_bounds(&saved, &[tiny], Coords::Global),
        windowed(MAIN, rect(0., 0., 500., 300.)),
    );
}

#[test]
fn a_display_with_no_area_is_passed_over() {
    let broken = |w: f32| Screen {
        id: DisplayId::new(9),
        uuid: Some("broken".into()),
        visible: rect(0., 0., w, 1080.),
    };
    let saved = frame(100., 100., 900., 640., "broken");
    for coords in [Coords::Global, Coords::PerDisplay] {
        for w in [0., -10., f32::NAN] {
            let got = window_frame::restore_bounds(&saved, &[broken(w), main_screen()], coords);
            assert_eq!(
                got.and_then(|o| o.display),
                Some(DisplayId::new(MAIN)),
                "a display {w} wide is no place for the window ({coords:?})"
            );
        }
    }
}

#[test]
fn a_maximized_window_reopens_maximized() {
    let saved = WindowFrame {
        maximized: true,
        ..frame(300., 200., 900., 640., "main")
    };
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen()], Coords::Global),
        Some(Opening {
            bounds: WindowBounds::Maximized(rect(300., 200., 900., 640.)),
            display: Some(DisplayId::new(MAIN)),
        }),
    );
    let bounds = rect(300., 200., 900., 640.);
    assert_eq!(
        window_frame::frame_of(WindowBounds::Maximized(bounds), Some("main".into())),
        Some(saved)
    );
}

#[test]
fn an_empty_frame_or_no_display_falls_back() {
    assert_eq!(
        window_frame::restore_bounds(
            &frame(0., 0., 0., 640., "main"),
            &[main_screen()],
            Coords::Global
        ),
        None,
        "an empty frame (a damaged state.json) opens centred, as a first launch does"
    );
    let saved = frame(100., 100., 900., 640., "main");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[], Coords::PerDisplay),
        Some(Opening {
            bounds: WindowBounds::Windowed(rect(100., 100., 900., 640.)),
            display: None,
        }),
        "with no display known, the saved frame is all there is"
    );
}

/// The display the restore chose reaches the window: without it macOS
/// places the frame on the main display, and Windows drops a frame whose
/// centre is off the main monitor.
#[test]
fn the_main_windows_options_carry_the_display() {
    let opening = Opening {
        bounds: WindowBounds::Windowed(rect(1500., 800., 900., 640.)),
        display: Some(DisplayId::new(RIGHT)),
    };
    let opts = crate::main_window_options(opening.clone(), "Burrow".into(), true);
    assert_eq!(opts.display_id, opening.display);
    assert_eq!(opts.window_bounds, Some(opening.bounds));
}

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn saved_frame(dir: &std::path::Path) -> Option<WindowFrame> {
    AppState::load(dir).window_frame
}

/// A drag resizes the window many times; the frame is written once the
/// drag has stopped for [`window_frame::SAVE_AFTER`], not once per step.
#[gpui_kit::test]
fn a_drag_writes_the_frame_once_it_stops(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a data folder");
    let window = cx.add_window(|_, _| Blank);
    let path = dir.path().to_path_buf();
    cx.update(|cx| window_frame::keep(window.into(), path, cx));
    let vcx = &mut VisualTestContext::from_window(window.into(), cx);
    for step in 0..30 {
        vcx.simulate_resize(size(px(700. + step as f32), px(500.)));
    }
    vcx.run_until_parked();
    assert_eq!(
        vcx.update(|_, cx| window_frame::writes(cx)),
        0,
        "nothing is written while the drag goes on"
    );
    assert_eq!(saved_frame(dir.path()), None);

    vcx.executor().advance_clock(window_frame::SAVE_AFTER);
    vcx.run_until_parked();
    assert_eq!(vcx.update(|_, cx| window_frame::writes(cx)), 1);
    let bounds = vcx.update(|window, _| window.bounds());
    assert_eq!(bounds.size, size(px(729.), px(500.)));
    assert_eq!(
        saved_frame(dir.path()).map(|f| (f.width, f.height)),
        Some((729., 500.))
    );

    // Nothing moved since the write: no second write follows.
    vcx.executor().advance_clock(window_frame::SAVE_AFTER);
    vcx.run_until_parked();
    assert_eq!(vcx.update(|_, cx| window_frame::writes(cx)), 1);
}

/// Quitting mid-drag, before the pause that would write it, still keeps
/// the last frame.
#[gpui_kit::test]
fn quitting_writes_the_frame_the_drag_left(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a data folder");
    let window = cx.add_window(|_, _| Blank);
    let path = dir.path().to_path_buf();
    cx.update(|cx| window_frame::keep(window.into(), path, cx));
    let vcx = &mut VisualTestContext::from_window(window.into(), cx);
    vcx.simulate_resize(size(px(810.), px(560.)));
    vcx.run_until_parked();
    assert_eq!(saved_frame(dir.path()), None);
    cx.quit();
    assert_eq!(
        saved_frame(dir.path()).map(|f| (f.width, f.height)),
        Some((810., 560.))
    );
}

/// A frame that isn't finite is never kept: `state.json` would hold a
/// `null` that doesn't load, and every other field of the state would be
/// lost with it.
#[test]
fn a_frame_that_isnt_finite_is_not_kept() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for bounds in [
            rect(bad, 0., 900., 640.),
            rect(0., bad, 900., 640.),
            rect(0., 0., bad, 640.),
            rect(0., 0., 900., bad),
        ] {
            assert_eq!(
                window_frame::frame_of(WindowBounds::Windowed(bounds), None),
                None,
                "{bounds:?}"
            );
        }
    }
}

/// Closing the window and opening it again from the Dock before the pause
/// is up: the old frame is written before the new window reads it, so the
/// new window opens where the old one was left, and quitting keeps it.
#[gpui_kit::test]
fn a_window_reopened_mid_pause_keeps_the_old_frame(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("a data folder");
    let first = cx.add_window(|_, _| Blank);
    let path = dir.path().to_path_buf();
    cx.update(|cx| window_frame::keep(first.into(), path.clone(), cx));
    {
        let vcx = &mut VisualTestContext::from_window(first.into(), cx);
        vcx.simulate_resize(size(px(820.), px(570.)));
        vcx.run_until_parked();
    }
    assert_eq!(saved_frame(dir.path()), None);

    // What open_main does: read where to open, open, keep.
    // (GPUI opens it on the next turn: wait for that.)
    let opened = std::rc::Rc::new(std::cell::RefCell::new(None));
    cx.update(|cx| {
        let opening = window_frame::opening_from(Some(&path), cx);
        let opts = crate::main_window_options(opening, "Burrow".into(), false);
        let task = cx.open_window(opts, |_, cx| cx.new(|_| Blank));
        let opened = opened.clone();
        cx.spawn(async move |_| *opened.borrow_mut() = Some(task.await))
            .detach();
    });
    cx.run_until_parked();
    let second = opened
        .take()
        .expect("the open finished")
        .expect("the window opens");
    cx.update(|cx| window_frame::keep(second.into(), path, cx));
    cx.run_until_parked();
    assert_eq!(
        saved_frame(dir.path()).map(|f| (f.width, f.height)),
        Some((820., 570.)),
        "the first window's last frame is written when the second takes over"
    );
    let reopened = second
        .update(cx, |_, window, _| window.bounds())
        .expect("the window is open");
    assert_eq!(reopened.size, size(px(820.), px(570.)), "it opens there");

    cx.quit();
    assert_eq!(
        saved_frame(dir.path()).map(|f| (f.width, f.height)),
        Some((820., 570.)),
        "quitting keeps it"
    );
}
