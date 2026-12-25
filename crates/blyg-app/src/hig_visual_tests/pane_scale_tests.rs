//! What the panes draw as the interface's text grows (HIG `01:A17`), where
//! it isn't a control and so `text_scale_tests` has no bounds for it: the
//! Posts pane's loose-ends line, and the marks beside the sources.

use gpui_kit::{Entity, Pixels, TestAppContext, VisualTestContext, px, size};

use super::hit_walk_tests::{CONNECTED, demo, drawn, init, window};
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

/// The "·" between two loose ends shows only where they share a line: each
/// one's dot comes before it, and at the start of a line it lies outside the
/// row, which clips it.
#[gpui_kit::test]
fn the_loose_ends_dots_stay_between_words(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    let mut wrong = Vec::new();
    let (mut shared, mut apart) = (0, 0);
    for percent in [110, 125, 150, 175, 200] {
        for width in [640., 660., 760., 900., 1100., 1600.] {
            lay_out(&view, width, percent, cx);
            let mut ends = drawn(cx);
            ends.retain(|t| t.id.starts_with("loose."));
            assert!(ends.len() > 1, "the sample has loose ends");
            let words = cx.debug_bounds("loose-ends-words").expect("their row");
            let mut line = None;
            for end in &ends {
                let selector = end.id.replace("loose.", "loose-dot-");
                let dot = cx.debug_bounds(selector.leak()).expect("its dot");
                assert!(
                    dot.right() <= end.at.left() + px(0.5),
                    "the dot is before it"
                );
                let shows = dot.right() > words.left() + px(0.5);
                let follows = line.is_some_and(|y: Pixels| (y - end.at.top()).abs() < px(1.));
                if shows != follows {
                    wrong.push(format!("{width} at {percent}%: {}", end.id));
                }
                line = Some(end.at.top());
                if follows { shared += 1 } else { apart += 1 }
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
    assert!(
        shared > 0 && apart > 30,
        "both are drawn: {shared}, {apart}"
    );
}

/// The unread dot of a post in the stream stays clear of its author's name.
#[gpui_kit::test]
fn the_streams_unread_dot_is_clear_of_the_name(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    demo(&view, "rd-stream", cx);
    for percent in [100, 150, 200] {
        lay_out(&view, 1200., percent, cx);
        let dot = cx.debug_bounds("stream-unread").expect("an unread post");
        let posts = drawn(cx);
        let name = (posts.iter().find(|t| t.id.starts_with("stream.author"))).expect("a name");
        // The box the mark is in the middle of, and the name's target, which
        // reaches 3 pt past it.
        assert!(
            dot.right() + px(4.) <= name.at.left(),
            "{percent}%: {dot:?}"
        );
        assert!(dot.left() >= px(0.), "{percent}%: {dot:?}");
    }
}

/// A source's avatar is as big beside its name at every size.
#[gpui_kit::test]
fn the_sources_avatars_grow_with_their_names(cx: &mut TestAppContext) {
    let (view, cx) = main(cx);
    demo(&view, "rd-gen-read", cx); // the Reader, its sources open
    let mut sizes: Vec<Pixels> = Vec::new();
    for percent in [100, 150, 200] {
        lay_out(&view, 1600., percent, cx);
        let at = cx.debug_bounds("src-avatar").expect("an avatar");
        assert_eq!(at.size.width, at.size.height);
        sizes.push(at.size.width);
    }
    assert_eq!(sizes, [px(16.), px(24.), px(32.)]);
}

/// A post's title has at least about half of its row in the reading list,
/// beside why it is in Background ("published with ‘A morning on the…’").
#[gpui_kit::test]
fn a_background_posts_title_keeps_half_its_row(cx: &mut TestAppContext) {
    let mut short = Vec::new();
    for source in [
        crate::app::reading::sources_vm::Smart::Background,
        crate::app::reading::sources_vm::Smart::Raw,
    ] {
        let (view, cx) = main(cx);
        demo(&view, "rd-background", cx);
        view.update_in(cx, |v, _, cx| {
            let source = crate::app::reading::sources_vm::Source::Smart(source);
            v.select_source(source, cx)
        });
        for percent in [100, 110, 150, 200] {
            let mut seen = 0;
            // (In a narrower window an open post hides the list.)
            for width in [1000., 1100., 1600.] {
                lay_out(&view, width, percent, cx);
                for i in 0..40 {
                    let row = cx.debug_bounds(format!("reading-row-{i}").leak());
                    let title = cx.debug_bounds(format!("reading-row-title-{i}").leak());
                    let (Some(row), Some(title)) = (row, title) else {
                        continue;
                    };
                    seen += 1;
                    if title.size.width < (row.size.width - px(28.)) * 0.48 {
                        short.push(format!(
                            "{source:?}, {width} at {percent}%, row {i}: {:?} of {:?}",
                            title.size.width, row.size.width
                        ));
                    }
                }
            }
            assert!(seen > 0, "{source:?} at {percent}%: no rows");
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

/// The window's close, minimise and zoom buttons don't grow (macOS draws
/// them), so they keep to the middle of the taller title bar.
#[test]
fn the_traffic_lights_stay_in_the_middle_of_the_title_bar() {
    use crate::app::bars::{titlebar_h, traffic_lights};
    let gap = |percent: f32| {
        let scale = UiScale::from_percent(percent);
        let at = traffic_lights(scale);
        assert_eq!(at.x, px(19.));
        f32::from(at.y) - titlebar_h(scale) / 2.
    };
    // Spike L0: the unified toolbar's close button at (19, 19).
    assert_eq!(traffic_lights(UiScale::DEFAULT).y, px(19.));
    for percent in [125., 150., 200.] {
        assert_eq!(gap(percent), gap(100.), "{percent}%");
    }
}
