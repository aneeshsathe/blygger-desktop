//! The main window takes the interface's text size from the prefs as it opens
//! and when they change (HIG `01:A17`), and the writing text keeps its own
//! size (⌘=) in each of its editors: gpui-kit's input, which draws them,
//! resolves its text against the window's rem, so this holds that nothing
//! else in it follows.

use std::sync::Arc;

use gpui_kit::{Entity, Pixels, TestAppContext, VisualTestContext, px};

use crate::app::MainView;
use crate::app::split::Beside;
use crate::fake::FakeBackend;
use crate::hig_visual_tests::hit_walk_tests::{CONNECTED, demo, init, window};
use crate::hig_visual_tests::text_scale_tests::writing_holds;
use crate::test_wait::settle;
use crate::type_scale::UiScale;

fn rem(cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, _| window.rem_size())
}

fn rescale(view: &Entity<MainView>) -> impl FnMut(UiScale, &mut VisualTestContext) + use<> {
    let view = view.clone();
    move |scale, cx| view.update_in(cx, |v, window, cx| v.set_ui_scale(scale, window, cx))
}

fn main(cx: &mut TestAppContext) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake.clone()), prefs, cx);
    (view, fake, cx)
}

#[gpui_kit::test]
fn the_window_opens_at_the_prefs_text_size(cx: &mut TestAppContext) {
    let (fake, mut prefs) = init(CONNECTED, cx);
    prefs.ui_scale = UiScale::from_percent(150.);
    let (_view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    assert_eq!(rem(cx), px(24.));
}

/// The file says nothing of the size yet, so a reload is back to 100%.
#[gpui_kit::test]
fn a_reload_takes_the_files_text_size(cx: &mut TestAppContext) {
    let (view, _, cx) = main(cx);
    rescale(&view)(UiScale::from_percent(200.), cx);
    assert_eq!(rem(cx), px(32.));
    view.update_in(cx, |v, window, cx| v.reload_config_now(window, cx));
    settle(cx);
    assert_eq!(rem(cx), px(16.));
}

/// The stream keeps its rows' heights, so it must measure them again: at
/// 200% the second post starts lower than at 100%, and is back after.
#[gpui_kit::test]
fn the_streams_rows_are_measured_at_the_new_size(cx: &mut TestAppContext) {
    let (view, _, cx) = main(cx);
    demo(&view, "rd-stream-fetch", cx);
    let mut second = |percent: f32| {
        rescale(&view)(UiScale::from_percent(percent), cx);
        settle(cx);
        view.read_with(cx, |v, _| {
            let list = &v.reading.stream.list;
            let first = list.logical_scroll_top().item_ix;
            let at = list.bounds_for_item(first).expect("the first row shown");
            (list.item_count(), at.size.height)
        })
    };
    let at_100 = second(100.);
    assert!(at_100.0 > 2, "{at_100:?}");
    let at_200 = second(200.);
    assert!(at_200.1 > at_100.1, "{at_200:?} against {at_100:?}");
    assert_eq!(second(100.), at_100);
}

#[gpui_kit::test]
fn the_posts_text_holds_its_size(cx: &mut TestAppContext) {
    let (view, _, cx) = main(cx);
    let editor = view.read_with(cx, |v, _| v.editor.clone());
    // 19 pt at 1.6, rounded.
    writing_holds(&editor, 30., rescale(&view), cx);
}

#[gpui_kit::test]
fn the_text_beside_it_holds_its_size(cx: &mut TestAppContext) {
    let (view, _, cx) = main(cx);
    for post in ["01J9QK3", "01J9PX1"] {
        view.update_in(cx, |v, window, cx| {
            v.open(&blyg_core::LocalId(post.into()), window, cx)
        });
        settle(cx);
    }
    cx.simulate_keystrokes(&crate::keymap::keys("alt-cmd-enter"));
    settle(cx);
    let editor = view.read_with(cx, |v, _| match &v.split.beside {
        Some(Beside::Own { editor, .. }) => editor.clone(),
        _ => panic!("no post of yours beside"),
    });
    writing_holds(&editor, 30., rescale(&view), cx);
}

#[gpui_kit::test]
fn the_notes_text_holds_its_size(cx: &mut TestAppContext) {
    let (view, _, cx) = main(cx);
    demo(&view, "notes-open", cx);
    let editor = view.read_with(cx, |v, _| v.notes.editor.clone().expect("the notes"));
    // 17 pt at 1.5, rounded.
    writing_holds(&editor, 26., rescale(&view), cx);
}
