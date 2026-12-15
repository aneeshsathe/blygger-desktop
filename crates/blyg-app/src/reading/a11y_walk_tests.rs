//! A screen reader gets from a list's first row to its last, and back (HIG
//! 01 R6). It walks only what is in the tree, and a list draws only the
//! rows in view: all it can send is "scroll this row into view", so that
//! has to bring the next one in as well. (A test window can't send the
//! action, so these run what the rows' handlers run, and only for a row
//! that is in the tree and offers it.)

#![cfg(debug_assertions)]

use gpui_kit::{ElementId, Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::Value;

use super::stream_vm::ReadMode;
use crate::a11y_support_tests::*;
use crate::app::MainView;
use crate::fake::reading_seed::*;
use crate::fake::{FakeBackend, Timing};
use crate::test_wait::settle;

/// Walks `ids` down and back up. Reaching the next row may take two sends:
/// a row taller than the view shows one end at a time.
fn walk(
    view: &Entity<MainView>,
    ids: &[ElementId],
    cx: &mut VisualTestContext,
    reveal: impl Fn(&mut MainView, usize, &mut gpui_kit::Context<MainView>),
) {
    let row = |t: &Value, ix: usize| {
        let a = &t["nodes"][ax_key(t, ids[ix].clone())?]["aria"];
        assert!(
            a["on_action"]
                .as_array()
                .is_some_and(|l| l.iter().any(|x| x == "ScrollIntoView")),
            "row {ix} can be asked for: {a}"
        );
        Some(())
    };
    assert!(ids.len() > 2, "{}", ids.len());
    let t = ax_tree(cx);
    assert!(row(&t, 0).is_some(), "the first row is there");
    let down = (0..ids.len()).zip(1..ids.len());
    let up = (1..ids.len()).rev().map(|i| (i, i - 1));
    let mut hidden = 0;
    for (at, next) in down.chain(up) {
        let mut t = ax_tree(cx);
        hidden += usize::from(row(&t, next).is_none());
        for _ in 0..2 {
            assert!(row(&t, at).is_some(), "row {at} is still there");
            view.update(cx, |v, cx| reveal(v, at, cx));
            settle(cx);
            t = ax_tree(cx);
            if row(&t, next).is_some() {
                break;
            }
        }
        assert!(row(&t, next).is_some(), "from row {at} to row {next}");
    }
    assert!(
        hidden > 0 || ids.len() < 8,
        "the list is longer than its view"
    );
}

fn window(cx: &mut TestAppContext, mode: ReadMode) -> (Entity<MainView>, &mut VisualTestContext) {
    let fake = FakeBackend::with_timing(Timing::instant()).chronological();
    fake.with_reading(|rows| {
        // One card taller than the view, in the middle.
        let mid = rows.len() / 2;
        rows[mid].kind = blyg_core::Kind::Fragment;
        rows[mid].state = "current".into();
        rows[mid].content_md = "Long.\n\n".repeat(60);
    });
    let (view, cx) = ax_main_window_with(cx, fake);
    cx.simulate_resize(size(px(1000.), px(520.)));
    view.update_in(cx, |v, window, cx| v.set_read_mode(mode, window, cx));
    settle(cx);
    (view, cx)
}

fn posts(
    view: &Entity<MainView>,
    name: &'static str,
    cx: &mut VisualTestContext,
) -> Vec<ElementId> {
    view.read_with(cx, |v, _| {
        let rows = v.reading.shown_rows();
        rows.map(|r| super::ax_post(name, &super::vm::key(r)))
            .collect()
    })
}

#[gpui_kit::test]
fn the_stream_is_walked_to_its_end_and_back(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, ReadMode::Stream);
    let ids = posts(&view, "stream.post", cx);
    walk(&view, &ids, cx, MainView::reveal_stream_post);
}

#[gpui_kit::test]
fn the_reading_list_is_walked_to_its_end_and_back(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, ReadMode::Reader);
    let ids = posts(&view, "reading.row", cx);
    walk(&view, &ids, cx, MainView::reveal_reading_row);
}

#[gpui_kit::test]
fn the_posts_list_is_walked_to_its_end_and_back(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, ReadMode::Reader);
    view.update_in(cx, |v, window, cx| {
        v.show_view(super::View::Posts, window, cx)
    });
    cx.simulate_resize(size(px(1000.), px(240.)));
    settle(cx);
    let ids: Vec<ElementId> = view.read_with(cx, |v, _| {
        let items = v.list.results().iter();
        items
            .map(|i| crate::a11y::keyed("posts.row", i.local_id.0.clone()))
            .collect()
    });
    walk(&view, &ids, cx, MainView::reveal_posts_row);
}

/// The catch-up sheet: its entries can be walked, hold their words and
/// links (a list box's option is static text to AppKit), and while it's
/// open the window behind is not what a screen reader is in.
#[gpui_kit::test]
fn a_catch_up_is_walked_and_holds_its_words(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, ReadMode::Stream);
    view.update_in(cx, |v, window, cx| {
        v.open_catch_up(RUE.into(), TALK_D.into(), window, cx)
    });
    settle(cx);
    let ids: Vec<ElementId> = view.update(cx, |v, _| {
        let s = v.catch_up_mut().expect("open");
        s.convo
            .entries
            .iter()
            .map(super::catchup::entry_id)
            .collect()
    });
    let t = ax_tree(cx);
    let sheet = ax_key(&t, "reading.sheet").expect("the sheet");
    // (`a11y::dialog` is modal: `a11y_tests`.)
    assert_eq!(t["nodes"][&sheet]["aria"]["role"], "Dialog");
    let first = ax_key(&t, ids[0].clone()).expect("an entry");
    assert_eq!(t["nodes"][&first]["aria"]["role"], "ListItem");
    let inside = ax_descendants(&t, &first);
    assert!(
        inside
            .iter()
            .any(|k| ax_element_id(&t, k).contains("catchup-0-")),
        "its words: {inside:?}"
    );
    let mut all = ax_element_ids(&t);
    all.retain(|id| !id.contains("input-state")); // a text field's own part
    all.sort();
    let twice: Vec<_> = all.windows(2).filter(|w| w[0] == w[1]).collect();
    assert!(twice.is_empty(), "also behind the sheet: {twice:#?}");
    walk(&view, &ids, cx, MainView::reveal_catch_up_entry);
}

/// An Agentic card opens its post and holds other links: they are beside
/// each other, and each goes its own way.
#[gpui_kit::test]
fn no_link_in_an_agentic_card_holds_another(cx: &mut TestAppContext) {
    use super::sources_vm::{Smart, Source};
    let (view, cx) = window(cx, ReadMode::Reader);
    cx.simulate_resize(size(px(1600.), px(2400.)));
    view.update(cx, |v, cx| {
        v.select_source(Source::Smart(Smart::Agentic), cx)
    });
    settle(cx);
    let t = ax_tree(cx);
    let links = ax_with_role(&t, "Link");
    let is = |k: &str, name: &str| ax_element_id(&t, k).contains(name);
    assert!(links.iter().any(|(k, _)| is(k, "agentic.your-post")));
    assert!(links.iter().any(|(k, _)| is(k, "agentic.card")));
    for (k, a) in links {
        let inside = ax_descendants(&t, k);
        let pressable = inside
            .iter()
            .find(|c| ax_pressable(&t["nodes"][*c]["aria"]));
        assert!(pressable.is_none(), "{a} holds {pressable:?}");
    }
}
