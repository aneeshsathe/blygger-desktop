//! Where the open post's web view is put. A native view draws over everything
//! GPUI draws, so it stays inside its pane, and is hidden when it has no
//! room; and the post keeps room to be read, whatever stands over and under
//! it.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{Bounds, Pixels, TestAppContext, VisualTestContext, px, size};

use super::webview::{FactoryGlobal, PreviewSurface};
use crate::hig_visual_tests::hit_walk_tests::{CONNECTED, demo, init, window};
use crate::test_wait::settle_drawn as settle;
use crate::type_scale::UiScale;

/// What the reader's web view was last told.
#[derive(Default)]
struct Put {
    frame: Option<Bounds<Pixels>>,
    visible: bool,
}

impl Put {
    fn shown(&self) -> Option<Bounds<Pixels>> {
        self.frame.filter(|_| self.visible)
    }
}

struct Stub(Rc<RefCell<Put>>);

impl PreviewSurface for Stub {
    fn set_frame(&mut self, b: Bounds<Pixels>) {
        self.0.borrow_mut().frame = Some(b);
    }
    fn set_visible(&mut self, v: bool) {
        self.0.borrow_mut().visible = v;
    }
    fn load(&mut self, _: &str) {}
    fn eval(&mut self, _: &str) {}
    fn focus_parent(&mut self) {}
    fn set_dark(&mut self, _: bool) {}
}

type Puts = Rc<RefCell<Vec<Rc<RefCell<Put>>>>>;
type View = gpui_kit::Entity<crate::app::MainView>;

/// `scene`, and every web view it made for a post (the preview's, the
/// reader's: never on screen together).
fn play<'a>(scene: &str, cx: &'a mut TestAppContext) -> (View, Puts, &'a mut VisualTestContext) {
    let (fake, prefs) = init(CONNECTED, cx);
    let puts: Puts = Rc::default();
    let made = puts.clone();
    cx.update(|cx| {
        cx.set_global(FactoryGlobal(Rc::new(move |_, _| {
            let put: Rc<RefCell<Put>> = Rc::default();
            made.borrow_mut().push(put.clone());
            Ok(Box::new(Stub(put)) as Box<dyn PreviewSurface>)
        })));
    });
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    demo(&view, scene, cx);
    if scene == "rd-own-post" {
        cx.simulate_keystrokes(&crate::keymap::keys("cmd-y"));
        settle(cx);
    }
    (view, puts, cx)
}

fn shown(puts: &Puts) -> Vec<Bounds<Pixels>> {
    (puts.borrow().iter())
        .filter_map(|p| p.borrow().shown())
        .collect()
}

fn resize(view: &View, (w, h, percent): (f32, f32, f32), cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(w), px(h)));
    let scale = UiScale::from_percent(percent);
    view.update_in(cx, |v, window, cx| v.set_ui_scale(scale, window, cx));
    settle(cx);
}

/// The scenes with a post open: in the Reader (an edited post, and one of
/// yours), in the stream's side pane (with responses), and beside its
/// versions (⌘Y on your post).
const OPEN: &[&str] = &[
    "rd-three-pane",
    "rd-own",
    "rd-stream-responses",
    "rd-own-post",
];

/// About five lines of the post at the default writing size.
const READABLE: Pixels = px(120.);

#[gpui_kit::test]
fn the_open_post_keeps_room_to_be_read(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for scene in OPEN {
        let (view, puts, cx) = play(scene, cx);
        for at in [
            (1280., 800., 100.),
            (900., 450., 100.),
            (1280., 800., 200.),
            (900., 700., 200.),
        ] {
            resize(&view, at, cx);
            match shown(&puts)[..] {
                [f] if f.size.height >= READABLE => {}
                ref other => wrong.push(format!("{scene} at {at:?}: {other:?}")),
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[gpui_kit::test]
fn the_posts_web_view_stays_inside_its_pane(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for scene in OPEN {
        let (view, puts, cx) = play(scene, cx);
        for at in [
            (1280., 800., 100.),
            (900., 450., 100.),
            (900., 700., 200.),
            (640., 360., 100.),
            (640., 360., 150.),
            (640., 360., 200.),
        ] {
            resize(&view, at, cx);
            let top = cx.debug_bounds("screen-header").map(|b| b.bottom());
            let under = (["reading-compose", "status"].into_iter())
                .filter_map(|s| cx.debug_bounds(s).map(|b| b.top()))
                .reduce(Pixels::min)
                .expect("the status bar");
            for f in shown(&puts) {
                let inside = top.is_none_or(|t| f.top() >= t - px(0.5))
                    && f.bottom() <= under + px(0.5)
                    && f.right() <= px(at.0) + px(0.5);
                // Less than a line of it is no room: hidden.
                if !inside || f.size.height < px(24.) {
                    wrong.push(format!(
                        "{scene} at {at:?}: {f:?}, between {top:?} and {under:?}"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The tour's browser step shows a sample page that GPUI draws: the post
/// open under the pane kept its whole web view, over it.
#[gpui_kit::test]
fn the_tours_browser_pane_is_over_the_open_post(cx: &mut TestAppContext) {
    let (view, puts, cx) = play("tut-browser", cx);
    let (pane, open) = view.update_in(cx, |v, window, _| {
        let vp = window.viewport_size();
        let pane = v.browser_rects(vp.width.into(), vp.height.into());
        (pane, v.studio.reader.active())
    });
    let [pane, _] = pane.expect("the pane is open");
    assert!(open, "a post is open under it");
    for f in shown(&puts) {
        assert!(
            f.right() <= px(pane.0 + 0.5),
            "the post's web view {f:?} is over the pane at {}",
            pane.0
        );
    }
}

/// Each post starts at its top, however far what stands by the last one was
/// scrolled.
#[gpui_kit::test]
fn the_next_post_starts_at_its_top(cx: &mut TestAppContext) {
    let (view, _, cx) = play("rd-three-pane", cx);
    resize(&view, (900., 450., 200.), cx);
    let link = "pf-origin-link";
    let key = |cx: &mut VisualTestContext, k: &str| {
        cx.simulate_keystrokes(k);
        settle(cx);
    };
    let id = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.reading.opened.as_ref().map(|o| o.key.clone()))
    };
    let first = id(cx);
    key(cx, "down");
    let second = id(cx);
    assert_ne!(first, second, "another post");
    let fresh = cx.debug_bounds(link).expect("its header").top();
    key(cx, "up");
    let at = cx.debug_bounds(link).expect("its header").center();
    for _ in 0..4 {
        cx.simulate_event(gpui_kit::ScrollEvent {
            position: at,
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-60.))),
            ..Default::default()
        });
        settle(cx);
    }
    let scrolled = cx.debug_bounds(link).expect("its header").top();
    assert!(scrolled < at.y - px(20.), "it scrolls: {scrolled:?}");
    key(cx, "down");
    assert_eq!(id(cx), second);
    assert_eq!(cx.debug_bounds(link).expect("its header").top(), fresh);
}

/// Reply, Quote and the rest stay in reach, not under what stands by the
/// post, where the pane has room for them, the post, and a little of that.
#[gpui_kit::test]
fn the_posts_actions_stay_in_view_where_there_is_room(cx: &mut TestAppContext) {
    let (mut wrong, mut held) = (Vec::new(), 0);
    for scene in ["rd-three-pane", "rd-stream-responses", "rd-burst"] {
        let (view, _, cx) = play(scene, cx);
        for at in [
            (900., 520., 100.),
            (900., 640., 150.),
            (900., 900., 150.),
            (1280., 580., 150.),
            (1280., 900., 200.),
        ] {
            resize(&view, at, cx);
            let pane = cx.debug_bounds("reading-post-pane").expect("the pane");
            let row = cx.debug_bounds("reading-actions").expect("the actions");
            let post = match at.2 {
                100. => px(6.5 * 19.),
                _ => pane.size.height * 0.4,
            };
            let beside = px((48. + 40.) * at.2 / 100.);
            if row.size.height + post + beside > pane.size.height {
                continue;
            }
            held += 1;
            if row.bottom() > pane.bottom() + px(0.5) {
                wrong.push(format!("{scene} at {at:?}: {row:?} in {pane:?}"));
            }
        }
    }
    assert!(held >= 8, "only {held} have room");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
