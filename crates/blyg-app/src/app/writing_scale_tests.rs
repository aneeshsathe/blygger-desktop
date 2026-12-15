//! The writing text keeps its own size (⌘=) when the interface's grows
//! (HIG `01:A17`): gpui-kit's input, which draws the editor, resolves its
//! text against the window's rem, so this holds that nothing else in it
//! follows.

use gpui_kit::{Pixels, TestAppContext, px};

use crate::hig_visual_tests::hit_walk_tests::{init, window};
use crate::test_wait::settle;
use crate::type_scale::{UiScale, apply};

const TEXT: &str = "Two doors\n\nEvery burrow has two doors, and the tide came in early. \
                    The harbour log says the same, and says it at greater length than the \
                    harbour master would like, so the line wraps.\nThe end";

/// The editor as laid out: its line height, its wrap rows, and each row of
/// text as (top from the first, left, height, width of its first words).
type Laid = (Pixels, usize, Vec<(Pixels, Pixels, Pixels, Pixels)>);

#[gpui_kit::test]
fn the_writing_text_holds_its_size_at_every_interface_size(cx: &mut TestAppContext) {
    let (fake, prefs) = init("blyg-url = https://blyg.example.com\n", cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    view.update_in(cx, |v, window, cx| {
        v.editor
            .update(cx, |e, cx| e.set_value(TEXT.to_string(), window, cx))
    });
    settle(cx);

    let mut laid = |percent: f32| -> Laid {
        cx.update(|window, _| apply(UiScale::from_percent(percent), window));
        settle(cx);
        let rem = cx.update(|window, _| window.rem_size());
        assert_eq!(rem, px(16. * percent / 100.));
        view.read_with(cx, |v, cx| {
            let e = v.editor.read(cx);
            let top = e.row_bounds(0).expect("the first row").top();
            let rows = TEXT.split('\n').enumerate().map(|(n, line)| {
                let at = e.row_bounds(n).expect("the row is drawn");
                let start: usize = TEXT.split('\n').take(n).map(|l| l.len() + 1).sum();
                let words = start..start + line.len().min(9);
                let words = e.range_to_bounds(&words).expect("its words are drawn");
                (
                    at.top() - top,
                    words.left() - at.left(),
                    at.size.height,
                    words.size.width,
                )
            });
            let rows: Vec<_> = rows.collect();
            let height = e.line_height().expect("laid out");
            let wrapped = (rows[2].2 / height).round() as usize;
            (height, wrapped, rows)
        })
    };

    let at_100 = laid(100.);
    // 19 pt at 1.6, rounded; the long line wraps, so a wider gutter or inset
    // would show in it.
    assert_eq!(at_100.0, px(30.));
    assert!(at_100.1 > 1, "{at_100:?}");
    assert_eq!(laid(150.), at_100);
    assert_eq!(laid(200.), at_100);
    assert_eq!(laid(100.), at_100);
}
