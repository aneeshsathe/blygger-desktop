//! What the panes draw as the interface's text grows (HIG `01:A17`), where
//! it isn't a control and so `text_scale_tests` has no bounds for it: the
//! Posts pane's loose-ends line, and the marks beside the sources.

use gpui_kit::{Entity, Pixels, TestAppContext, VisualTestContext, px, size};

use super::hit_walk_tests::{CONNECTED, drawn, init, window};
use crate::app::MainView;
use crate::test_wait::settle;
use crate::type_scale::UiScale;

fn main(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    cx.update(|window, _| window.activate_window());
    settle(cx);
    (view, cx)
}

fn lay_out(view: &Entity<MainView>, width: f32, percent: u16, cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(width), px(800.)));
    let scale = UiScale::from_percent(percent.into());
    view.update_in(cx, |v, window, cx| v.set_ui_scale(scale, window, cx));
    settle(cx);
}

/// The "·" between two loose ends is never a line of its own: each one is
/// on the line of the one before, or on the next.
#[gpui_kit::test]
fn the_loose_ends_dots_stay_with_their_words(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    let mut alone = Vec::new();
    for percent in [110, 125, 150, 175, 200] {
        for width in [640., 660., 760., 900., 1100., 1600.] {
            lay_out(&view, width, percent, cx);
            let mut ends = drawn(cx);
            ends.retain(|t| t.id.starts_with("loose."));
            assert!(ends.len() > 1, "the sample has loose ends");
            for two in ends.windows(2) {
                // Their targets reach 1 pt past their lines, so a line apart
                // leaves less than half a line between them.
                let gap = two[1].at.top() - two[0].at.bottom();
                if gap > two[0].at.size.height * 0.4 {
                    alone.push(format!("{width} at {percent}%: before {}", two[1].id));
                }
            }
        }
    }
    assert_eq!(alone, Vec::<String>::new());
}

/// A source's avatar is as big beside its name at every size.
#[gpui_kit::test]
fn the_sources_avatars_grow_with_their_names(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    settle(cx);
    let mut sizes: Vec<Pixels> = Vec::new();
    for percent in [100, 150, 200] {
        lay_out(&view, 1600., percent, cx);
        let at = cx.debug_bounds("src-avatar").expect("an avatar");
        assert_eq!(at.size.width, at.size.height);
        sizes.push(at.size.width);
    }
    assert_eq!(sizes, [px(16.), px(24.), px(32.)]);
}
