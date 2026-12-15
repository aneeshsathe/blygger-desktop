//! What a screen reader's press does on a post's links (HIG 01 R6): the
//! same as a click. (A test window can't send an accessibility action, so
//! these run what the nodes' handlers run.) And when the Reader's page is
//! asked where its blocks are: only with a screen reader on.

#![cfg(debug_assertions)]

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext};

use super::stream::Target;
use super::stream_vm::ReadMode;
use crate::a11y_support_tests::*;
use crate::app::MainView;
use crate::app::studio::webview::{FactoryGlobal, PreviewSurface, SurfaceEvent};
use crate::fake::reading_seed::*;
use crate::fake::{FakeBackend, Timing};
use crate::post_ax::{MIRRORED, Node};
use crate::test_wait::settle;

/// A web view that keeps the scripts it's given.
struct Scripts(Rc<RefCell<Vec<String>>>);
impl PreviewSurface for Scripts {
    fn set_frame(&mut self, _: Bounds<Pixels>) {}
    fn set_visible(&mut self, _: bool) {}
    fn load(&mut self, _: &str) {}
    fn eval(&mut self, js: &str) {
        self.0.borrow_mut().push(js.to_string());
    }
    fn focus_parent(&mut self) {}
    fn set_dark(&mut self, _: bool) {}
}

type Evals = Rc<RefCell<Vec<String>>>;

fn setup(
    cx: &mut TestAppContext,
    mode: ReadMode,
) -> (Entity<MainView>, Evals, &mut VisualTestContext) {
    let evals = Evals::default();
    let kept = evals.clone();
    cx.update(|cx| {
        cx.set_global(FactoryGlobal(Rc::new(move |_, _| {
            Ok(Box::new(Scripts(kept.clone())) as Box<dyn PreviewSurface>)
        })))
    });
    let fake = FakeBackend::with_timing(Timing::instant()).chronological();
    let (view, cx) = ax_main_window_with(cx, fake);
    view.update_in(cx, |v, window, cx| v.set_read_mode(mode, window, cx));
    settle(cx);
    (view, evals, cx)
}

fn open(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) {
    let key = view.read_with(cx, |v, _| {
        v.reading
            .shown_rows()
            .find(|r| r.remote_id == id)
            .map(super::vm::key)
            .expect("the post is shown")
    });
    view.update_in(cx, |v, window, cx| v.open_reading(key, window, cx));
    settle(cx);
}

fn opened(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| {
        v.reading
            .opened
            .as_ref()
            .map(|o| o.item.remote_id.to_string())
    })
}

/// The Reader's "open original" opens the quoted post, as a step of the
/// walk, like a click in the page.
#[gpui_kit::test]
fn a_press_in_the_reader_goes_where_a_click_does(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx, ReadMode::Reader);
    open(&view, ADA_REPLY, cx);
    if !MIRRORED {
        return; // WebView2 takes the press itself.
    }
    let to = view.read_with(cx, |v, _| {
        v.studio
            .reader
            .ax
            .article
            .said
            .iter()
            .find_map(|s| match &s.node {
                Node::Link(_, to @ SurfaceEvent::OpenQuote { .. }) => Some(to.clone()),
                _ => None,
            })
            .expect("the quote's link")
    });
    view.update_in(cx, |v, window, cx| v.reader_event(to, window, cx));
    settle(cx);
    assert_eq!(opened(&view, cx).as_deref(), Some(LIN_BENCH));
    assert_eq!(
        view.read_with(cx, |v, _| v.reading.browse.trail.crumbs().len()),
        2,
        "a step of the walk"
    );
}

/// A press on a card's link to a post opens it.
#[gpui_kit::test]
fn a_press_in_the_stream_opens_the_post_it_links(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx, ReadMode::Stream);
    view.update_in(cx, |v, window, cx| {
        v.stream_follow(
            Target::Post(ADA.into(), ADA_TIDES.into()),
            false,
            window,
            cx,
        )
    });
    settle(cx);
    assert_eq!(opened(&view, cx).as_deref(), Some(ADA_TIDES));
}

/// The box around a quote isn't the link itself now: a click on the quoted
/// words still opens the original, and not only selects the card.
#[gpui_kit::test]
fn a_click_on_quoted_words_still_opens_the_original(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx, ReadMode::Stream);
    view.update_in(cx, |v, window, cx| {
        let ix = v
            .reading
            .shown_rows()
            .position(|r| r.remote_id == ADA_REPLY)
            .expect("the reply is shown");
        v.stream_select(ix, window, cx)
    });
    settle(cx);
    // A paragraph, then the quote: the second thing numbered in its card.
    let b = crate::test_wait::still(cx, "stream-quote-01k2ada0rep1y0000000000001-2");
    let at = gpui_kit::point(
        b.origin.x + gpui_kit::px(30.),
        b.origin.y + gpui_kit::px(14.),
    );
    cx.simulate_click(at, gpui_kit::Modifiers::none());
    settle(cx);
    assert_eq!(opened(&view, cx).as_deref(), Some(LIN_BENCH));
}

/// Without a screen reader the page is never asked and nothing is added to
/// the window; with one, each page is asked once, and its answer is kept
/// until the next page.
#[gpui_kit::test]
fn the_page_is_asked_for_its_places_only_with_a_screen_reader(cx: &mut TestAppContext) {
    let (view, evals, cx) = setup(cx, ReadMode::Reader);
    open(&view, RUE_TRUST, cx);
    let asked = || {
        evals
            .borrow()
            .iter()
            .filter(|js| js.contains("\"places:\""))
            .count()
    };
    let ready = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            v.reader_event(SurfaceEvent::Ready, window, cx)
        });
        settle(cx);
    };
    ready(cx);
    assert_eq!(asked(), 0, "no screen reader");
    let _ = ax_tree(cx);
    let once = usize::from(MIRRORED);
    assert_eq!(asked(), once, "asked when one comes on");
    let _ = ax_tree(cx);
    assert_eq!(asked(), once, "not on every frame");
    open(&view, ADA_REPLY, cx);
    assert_eq!(asked(), once, "the next page isn't there yet");
    ready(cx);
    assert_eq!(asked(), 2 * once, "asked again");
}
