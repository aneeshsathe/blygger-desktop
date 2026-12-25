//! A screen reader gets from a list's first row to its last, and back (HIG
//! 01 R6). It walks only what is in the tree, and a list draws only the
//! rows in view: all it can send is "scroll this row into view", so that
//! has to bring the next one in as well. (A test window can't send the
//! action, so these run what the rows' handlers run, and only for a row
//! that is in the tree and offers it.)

#![cfg(debug_assertions)]

use gpui_kit::accesskit::Action;
use gpui_kit::{ElementId, Entity, Pixels, TestAppContext, VisualTestContext, px, size};
use serde_json::Value;

use super::ax_sent;
use super::stream_vm::ReadMode;
use crate::a11y_support_tests::*;
use crate::app::MainView;
use crate::fake::reading_seed::*;
use crate::fake::{FakeBackend, Timing};
use crate::test_wait::settle;

/// How far into a row the walk goes.
#[derive(Clone, Copy, PartialEq)]
enum Steps {
    /// Row to row, as VoiceOver goes until it's told to enter one.
    Rows,
    /// Every node, in reading order.
    Words,
}

/// The stops under the node `key`, in the order a screen reader has them.
fn stops(t: &Value, key: &str, deep: bool, out: &mut Vec<String>) {
    for c in t["nodes"][key]["children"].as_array().into_iter().flatten() {
        let c = c.as_str().expect("a child key");
        out.push(ax_element_id(t, c));
        if deep {
            stops(t, c, deep, out);
        }
    }
}

/// How far a list is scrolled: its first row in view, and how much of it
/// is above the view.
type Scrolled = fn(&mut MainView) -> (usize, Pixels);

fn scrolled(list: &gpui_kit::ListState) -> (usize, Pixels) {
    let top = list.logical_scroll_top();
    (top.item_ix, top.offset_in_item)
}

/// Walks the list `ids` are the rows of, from the first row to the end and
/// back, and sends "scroll into view" `sends` times at each stop that
/// takes it. The stops are only what the tree holds: a step on finds the
/// next in it, or the walk is over. Asking again must change nothing.
/// Returns the stops there were on the way down.
fn walk(
    view: &Entity<MainView>,
    cx: &mut VisualTestContext,
    ids: &[ElementId],
    at_now: Scrolled,
    how: Steps,
    sends: usize,
) -> Vec<String> {
    let ids: Vec<String> = ids.iter().map(|id| format!("{id:?}")).collect();
    assert!(ids.len() > 2, "{}", ids.len());
    let order = |t: &Value| {
        let (list, _) = t["nodes"]
            .as_object()
            .expect("nodes")
            .iter()
            .find(|(_, n)| {
                n["children"].as_array().is_some_and(|c| {
                    c.iter().any(|c| {
                        let id = ax_element_id(t, c.as_str().expect("a key"));
                        ids.contains(&id)
                    })
                })
            })
            .expect("the rows' list");
        let mut out = Vec::new();
        stops(t, list, how == Steps::Words, &mut out);
        out.retain(|id| !id.is_empty());
        out
    };
    let t = ax_tree(cx);
    assert!(order(&t).contains(&ids[0]), "the first row is there");
    let hidden = ids.iter().filter(|id| !order(&t).contains(id)).count();
    assert!(hidden > 0 || ids.len() < 8, "longer than its view");
    let (mut at, mut down) = (ids[0].clone(), Vec::new());
    for step in [1isize, -1] {
        loop {
            let mut first = None;
            for _ in 0..sends {
                let Some(send) = ax_sent::find(&at, Action::ScrollIntoView) else {
                    break;
                };
                cx.update(|window, cx| send(window, cx));
                cx.run_until_parked();
                let now = view.update(cx, |v, _| at_now(v));
                assert_eq!(*first.get_or_insert(now), now, "asked again: {at}");
            }
            if step > 0 {
                down.push(at.clone());
            }
            let order = order(&ax_tree(cx));
            let here = order.iter().position(|id| *id == at);
            let here = here.unwrap_or_else(|| panic!("{at} went away"));
            match here.checked_add_signed(step).and_then(|i| order.get(i)) {
                Some(next) => at = next.clone(),
                None => break,
            }
            assert!(down.len() < 5000, "going round at {at}");
        }
        if step > 0 {
            let missed: Vec<_> = ids.iter().filter(|id| !down.contains(id)).collect();
            assert!(missed.is_empty(), "stuck at {at}, before {missed:?}");
        }
    }
    assert_eq!(at, ids[0], "back at the first row");
    down
}

/// Every way to walk them.
fn walks(view: &Entity<MainView>, cx: &mut VisualTestContext, ids: &[ElementId], at_now: Scrolled) {
    for how in [Steps::Rows, Steps::Words] {
        for sends in [1, 2] {
            walk(view, cx, ids, at_now, how, sends);
        }
    }
}

/// Text, links beside it, and code taller than a small view.
const TALL: &str = "Long.\n\nSee [one](https://one.example.org/) and \
                    [two](https://two.example.org/).\n\n```\n1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n```\n\n";

fn window(cx: &mut TestAppContext, mode: ReadMode) -> (Entity<MainView>, &mut VisualTestContext) {
    let fake = FakeBackend::with_timing(Timing::instant()).chronological();
    fake.with_reading(|rows| {
        // One card taller than the view, in the middle.
        let long = rows.iter_mut().find(|r| r.remote_id == ADA_REPLY);
        let long = long.expect("a post in the middle");
        long.kind = blyg_core::Kind::Fragment;
        long.content_md = TALL.repeat(4);
        // And one in the conversation Catch up opens.
        let talk = rows.iter_mut().find(|r| r.remote_id == TALK_C);
        let talk = talk.expect("a post of the conversation");
        talk.content_md = format!("{}\n\n{TALL}", talk.content_md).repeat(2);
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
    walks(&view, cx, &ids, |v| scrolled(&v.reading.stream.list));
    // In the tall one each word is a stop.
    let down = walk(
        &view,
        cx,
        &ids,
        |v| scrolled(&v.reading.stream.list),
        Steps::Words,
        1,
    );
    let in_it = |id: &&String| id.contains("reading.text") && id.contains(ADA_REPLY);
    let words = down.iter().filter(in_it).count();
    assert_eq!(words, 4 * 6 + 1, "its texts and links, and its end");
}

#[gpui_kit::test]
fn the_reading_list_is_walked_to_its_end_and_back(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, ReadMode::Reader);
    let ids = posts(&view, "reading.row", cx);
    walks(&view, cx, &ids, |v| {
        (0, v.reading.list_scroll.0.borrow().base_handle.offset().y)
    });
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
    walks(&view, cx, &ids, |v| {
        (0, v.list_scroll.0.borrow().base_handle.offset().y)
    });
}

/// In a tall post each text brings itself into view, so what is read is
/// what is on screen.
#[gpui_kit::test]
fn a_tall_posts_words_scroll_themselves_into_view(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, ReadMode::Stream);
    let ids = posts(&view, "stream.post", cx);
    let at_now: Scrolled = |v| scrolled(&v.reading.stream.list);
    let down = walk(&view, cx, &ids, at_now, Steps::Words, 1);
    let (ix, post) = view.read_with(cx, |v, _| {
        let mut rows = v.reading.shown_rows().enumerate();
        let long = rows.find(|(_, r)| r.remote_id == ADA_REPLY);
        let (ix, r) = long.expect("the tall post");
        (ix, format!("stream-{}-{}-", r.origin, r.remote_id))
    });
    let words: Vec<_> = down
        .iter()
        .filter(|id| id.contains("reading.text") && id.contains(&post) && !id.contains("-end\""))
        .collect();
    assert!(words.len() > 8, "{words:?}");
    view.update(cx, |v, cx| {
        v.reading.stream.list.scroll_to_reveal_item(ix);
        cx.notify();
    });
    cx.run_until_parked();
    let _ = ax_tree(cx);
    let mut go = |id: &str| {
        let send = ax_sent::find(id, Action::ScrollIntoView).expect("it takes it");
        cx.update(|window, cx| send(window, cx));
        cx.run_until_parked();
        view.update(cx, |v, _| at_now(v))
    };
    let (first, last) = (go(words[0]), go(words[words.len() - 1]));
    assert!(last.0 == ix && last.1 > px(300.), "{first:?} {last:?}");
    let back = go(words[0]);
    assert!(back.0 < ix || back.1 < px(100.), "{back:?}");
}

/// One paragraph can be taller than the view by itself.
#[gpui_kit::test]
fn a_text_taller_than_the_view_is_walked_past(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, ReadMode::Stream);
    // The stream as high as it was in a 240 pt window under the old 34 pt
    // title bar (the bar is 52 now, HIG 03:L-B).
    let bar_grew = crate::app::bars::TITLEBAR_H - 34.;
    cx.simulate_resize(size(px(1000.), px(240. + bar_grew)));
    settle(cx);
    let ids = posts(&view, "stream.post", cx);
    walks(&view, cx, &ids, |v| scrolled(&v.reading.stream.list));
}

/// The stops of the last frame drawn: nothing here draws another.
fn last_drawn(cx: &mut VisualTestContext) -> String {
    let t = cx.update(|window, _| window.debug_a11y_tree_json());
    t.expect("accessibility is on")
}

/// A row can become taller than the view with nothing else to draw the
/// list again: the window is made smaller, or a press selects the post and
/// its actions appear under it. Its last stop is there all the same.
#[gpui_kit::test]
fn a_post_that_outgrows_the_view_gets_its_end_at_once(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, ReadMode::Stream);
    let (ix, end) = view.read_with(cx, |v, _| {
        let mut rows = v.reading.shown_rows().enumerate();
        let long = rows.find(|(_, r)| r.remote_id == ADA_REPLY);
        let (ix, r) = long.expect("the tall post");
        (ix, format!("stream-{}-{}-end", r.origin, r.remote_id))
    });
    let show = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| v.reveal_stream_post(ix, cx));
        cx.run_until_parked();
    };
    let sizes = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let list = &v.reading.stream.list;
            let row = list.bounds_for_item(ix).expect("in view").size.height;
            (row, list.viewport_bounds().size.height)
        })
    };
    cx.simulate_resize(size(px(1000.), px(3000.)));
    let _ = ax_tree(cx);
    show(&view, cx);
    assert!(!last_drawn(cx).contains(&end), "it fits");

    cx.simulate_resize(size(px(1000.), px(520.)));
    cx.run_until_parked();
    show(&view, cx);
    assert!(last_drawn(cx).contains(&end), "the window is smaller");

    // As high as the post and a little: less than its actions are.
    let (row, height) = sizes(&view, cx);
    let fits = px(520.) + row + px(12.) - height;
    cx.simulate_resize(size(px(1000.), fits));
    let _ = ax_tree(cx);
    show(&view, cx);
    assert!(!last_drawn(cx).contains(&end), "{:?}", sizes(&view, cx));
    view.update_in(cx, |v, window, cx| v.stream_select(ix, window, cx));
    cx.run_until_parked();
    let (row, height) = sizes(&view, cx);
    assert!(row > height, "{row} {height}");
    assert!(last_drawn(cx).contains(&end), "its actions appeared");
}

/// Stacked, the Posts list is a third of the window, and large type makes
/// a row as high as that: there is still a way down.
#[gpui_kit::test]
fn a_list_no_higher_than_a_row_is_walked_down(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, ReadMode::Reader);
    view.update_in(cx, |v, window, cx| {
        v.show_view(super::View::Posts, window, cx)
    });
    let ids: Vec<ElementId> = view.read_with(cx, |v, _| {
        let items = v.list.results().iter();
        items
            .map(|i| crate::a11y::keyed("posts.row", i.local_id.0.clone()))
            .collect()
    });
    let mut short = 0;
    for height in (120..360).rev().step_by(6) {
        cx.simulate_resize(size(px(1000.), px(height as f32)));
        cx.run_until_parked();
        let (row, list) = view.read_with(cx, |v, _| {
            let sizes = v.list_scroll.0.borrow().last_item_size.expect("drawn");
            (sizes.contents.height / ids.len() as f32, sizes.item.height)
        });
        if list > row + px(8.) || list < px(30.) {
            continue;
        }
        short += 1;
        for ix in 0..ids.len() - 1 {
            view.update(cx, |v, cx| v.reveal_posts_row(ix, cx));
            cx.run_until_parked();
            let t = ax_tree(cx);
            let there = |ix: usize| ax_key(&t, ids[ix].clone()).is_some();
            assert!(there(ix), "row {ix} itself: {row} in {list}");
            assert!(there(ix + 1), "after row {ix}: {row} in {list}");
            if ix > 0 && list > row + px(1.) {
                assert!(there(ix - 1), "before row {ix}: {row} in {list}");
            }
        }
    }
    assert!(short > 2, "{short} heights were short");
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
    walks(&view, cx, &ids, |v| {
        scrolled(&v.catch_up_mut().expect("open").list)
    });
}

/// A press on a catch-up entry selects it, as a click does; one on the
/// selected entry opens it, as ⏎ does.
#[gpui_kit::test]
fn a_press_on_a_catch_up_entry_selects_before_it_opens(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, ReadMode::Stream);
    view.update_in(cx, |v, window, cx| {
        v.open_catch_up(RUE.into(), TALK_D.into(), window, cx)
    });
    settle(cx);
    let (ix, id) = view.update(cx, |v, _| {
        let s = v.catch_up_mut().expect("open");
        let ix = usize::from(s.sel == 0);
        (ix, super::catchup::entry_id(&s.convo.entries[ix]))
    });
    ax_send(cx, id.clone(), Action::Click);
    let sel = view.update(cx, |v, _| v.catch_up_mut().map(|s| s.sel));
    assert_eq!(sel, Some(ix), "selected, and the sheet still open");
    ax_send(cx, id, Action::Click);
    let open = view.update(cx, |v, _| v.catch_up_mut().is_some());
    assert!(!open, "the entry is open in the reader");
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
