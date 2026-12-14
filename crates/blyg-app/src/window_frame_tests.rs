//! The main window's frame across launches (HIG plan `02:T9`, the frame
//! half): what `state.json` keeps, where a saved frame reopens when the
//! displays changed, and how often a drag writes. The whole relaunch is
//! the restoration oracle's (`app/hig_restoration_tests.rs`).

use blyg_core::state::{AppState, WindowFrame};
use gpui_kit::{
    AppContext, Bounds, Context, IntoElement, Pixels, Render, TestAppContext, VisualTestContext,
    Window, WindowBounds, div, point, px, size,
};

use crate::window_frame::{self, Screen};

fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(x), px(y)),
        size: size(px(w), px(h)),
    }
}

/// A 1920×1080 display with the menu bar's 25 points taken off the top.
fn main_screen() -> Screen {
    Screen {
        uuid: Some("main".into()),
        visible: rect(0., 25., 1920., 1055.),
    }
}

/// A second display to the right of the main one.
fn right_screen() -> Screen {
    Screen {
        uuid: Some("right".into()),
        visible: rect(1920., 0., 1920., 1080.),
    }
}

fn frame(x: i32, y: i32, width: i32, height: i32, display: &str) -> WindowFrame {
    WindowFrame {
        x,
        y,
        width,
        height,
        display: Some(display.into()),
        maximized: false,
    }
}

#[test]
fn a_frame_round_trips_through_state_json() {
    let dir = tempfile::tempdir().expect("a data folder");
    let bounds = rect(410., 180., 900., 640.);
    let saved = window_frame::frame_of(WindowBounds::Windowed(bounds), Some("main".into()));
    assert_eq!(saved, frame(410, 180, 900, 640, "main"));
    AppState::update(dir.path(), |s| s.window_frame = Some(saved.clone())).expect("saved");

    let back = AppState::load(dir.path()).window_frame;
    assert_eq!(back.as_ref(), Some(&saved));
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen(), right_screen()]),
        Some(WindowBounds::Windowed(bounds)),
        "a frame on a display that's still there reopens where it was"
    );
}

#[test]
fn a_frame_on_a_disconnected_display_reopens_centred_on_the_main_one() {
    // It was on a third display, now unplugged, at the far right.
    let saved = frame(4200, 100, 900, 640, "gone");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen()]),
        Some(WindowBounds::Windowed(rect(510., 232.5, 900., 640.))),
    );
}

#[test]
fn a_display_with_a_new_id_is_found_by_where_the_frame_is() {
    // Display ids can change across reboots; the frame still lies on the
    // right-hand display, so it stays there.
    let saved = frame(2100, 200, 900, 640, "renamed");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen(), right_screen()]),
        Some(WindowBounds::Windowed(rect(2100., 200., 900., 640.))),
    );
}

#[test]
fn a_frame_hanging_off_its_display_is_pulled_back_on() {
    // Its display shrank (a lower resolution): the frame would hang off the
    // right and bottom edges.
    let saved = frame(1500, 800, 900, 640, "main");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen()]),
        Some(WindowBounds::Windowed(rect(1020., 440., 900., 640.))),
    );
    // Above the menu bar: moved down under it.
    let saved = frame(100, 0, 900, 640, "main");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen()]),
        Some(WindowBounds::Windowed(rect(100., 25., 900., 640.))),
    );
}

#[test]
fn a_frame_bigger_than_its_display_shrinks_to_fit() {
    let saved = frame(-50, -50, 3000, 2000, "main");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen()]),
        Some(WindowBounds::Windowed(rect(0., 25., 1920., 1055.))),
    );
}

#[test]
fn a_maximized_window_reopens_maximized() {
    let saved = WindowFrame {
        maximized: true,
        ..frame(300, 200, 900, 640, "main")
    };
    assert_eq!(
        window_frame::restore_bounds(&saved, &[main_screen()]),
        Some(WindowBounds::Maximized(rect(300., 200., 900., 640.))),
    );
    let bounds = rect(300., 200., 900., 640.);
    assert_eq!(
        window_frame::frame_of(WindowBounds::Maximized(bounds), Some("main".into())),
        saved
    );
}

#[test]
fn an_empty_frame_or_no_display_falls_back() {
    assert_eq!(
        window_frame::restore_bounds(&frame(0, 0, 0, 640, "main"), &[main_screen()]),
        None,
        "an empty frame (a damaged state.json) opens centred, as a first launch does"
    );
    let saved = frame(100, 100, 900, 640, "main");
    assert_eq!(
        window_frame::restore_bounds(&saved, &[]),
        Some(WindowBounds::Windowed(rect(100., 100., 900., 640.))),
        "with no display known, the saved frame is all there is"
    );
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
        Some((729, 500))
    );

    // Nothing moved since: quitting has nothing new to write.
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
        Some((810, 560))
    );
}
