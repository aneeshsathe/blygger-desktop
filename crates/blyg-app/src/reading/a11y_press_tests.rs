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
use crate::post_ax::{MIRRORED, Node, Places};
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
    setup_rows(cx, mode, |_| {})
}

/// [`setup`] with the sample's posts changed first.
fn setup_rows(
    cx: &mut TestAppContext,
    mode: ReadMode,
    change: impl FnOnce(&mut Vec<blyg_core::ReadingItem>),
) -> (Entity<MainView>, Evals, &mut VisualTestContext) {
    let evals = Evals::default();
    let kept = evals.clone();
    cx.update(|cx| {
        cx.set_global(FactoryGlobal(Rc::new(move |_, _| {
            Ok(Box::new(Scripts(kept.clone())) as Box<dyn PreviewSurface>)
        })))
    });
    let fake = FakeBackend::with_timing(Timing::instant()).chronological();
    fake.with_reading(change);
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

/// Selects a card of the Stream, which brings it on screen.
fn select(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| {
        let ix = v.reading.shown_rows().position(|r| r.remote_id == id);
        v.stream_select(ix.expect("the post is shown"), window, cx)
    });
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
    let _ = ax_tree(cx);
    let to = view.read_with(cx, |v, _| {
        v.studio
            .reader
            .ax
            .article
            .as_ref()
            .expect("read once a screen reader is on")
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
    select(&view, ADA_REPLY, cx);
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
            .filter(|js| js.contains("places:"))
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

/// The ids of what the Reader says, in order.
fn part_ids(cx: &mut VisualTestContext) -> Vec<String> {
    let t = ax_tree(cx);
    let Some(article) = ax_key(&t, "reading.article") else {
        return Vec::new();
    };
    ax_descendants(&t, &article)
        .iter()
        .map(|k| ax_element_id(&t, k))
        .collect()
}

/// A changelog that lands or another theme loads the page again: a screen
/// reader keeps its place. The next post is another place.
#[gpui_kit::test]
fn the_readers_nodes_outlive_a_reload(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx, ReadMode::Reader);
    if !MIRRORED {
        return;
    }
    open(&view, RUE_TRUST, cx);
    let before = part_ids(cx);
    assert!(!before.is_empty());
    let pages = view.read_with(cx, |v, _| v.studio.reader.ax.page);
    view.update_in(cx, |v, window, cx| {
        v.prefs.theme = "dark".into();
        v.apply_prefs_live(window, cx);
    });
    settle(cx);
    assert!(
        view.read_with(cx, |v, _| v.studio.reader.ax.page) > pages,
        "reloaded"
    );
    assert_eq!(part_ids(cx), before);
    open(&view, ADA_REPLY, cx);
    let next = part_ids(cx);
    assert!(!next.is_empty() && next.iter().all(|id| !before.contains(id)));
}

/// Where the page says its blocks are is taken only from the page that's
/// on screen, and only while somebody listens; and a menu over the post
/// takes its words out of the window, as it does the web view.
#[gpui_kit::test]
fn the_readers_places_are_this_pages(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx, ReadMode::Reader);
    open(&view, RUE_TRUST, cx);
    let say = |page: usize, cx: &mut VisualTestContext| {
        let places = Places {
            page,
            ..Default::default()
        };
        view.update_in(cx, |v, window, cx| {
            v.reader_event(SurfaceEvent::Places(places), window, cx)
        });
        settle(cx);
        view.read_with(cx, |v, _| v.studio.reader.ax.places.is_some())
    };
    let now = view.read_with(cx, |v, _| v.studio.reader.ax.page);
    assert!(!say(now, cx), "nobody listens");
    assert!(view.read_with(cx, |v, _| v.studio.reader.ax.article.is_none()));
    let _ = ax_tree(cx);
    assert!(!say(now - 1, cx), "the last page's");
    assert!(say(now, cx));
    if !MIRRORED {
        return;
    }
    assert!(!part_ids(cx).is_empty());
    view.update_in(cx, |v, _, cx| {
        v.reading.opened.as_mut().expect("open").dropdown = true;
        cx.notify();
    });
    settle(cx);
    assert!(part_ids(cx).is_empty(), "under the versions menu");
}

/// The page says no more than so many `<details>` (`PLACES_JS`): those it
/// leaves out are as they were, and no reason to read it all again on
/// every frame it scrolls.
#[gpui_kit::test]
fn details_the_page_leaves_out_dont_read_it_again(cx: &mut TestAppContext) {
    let (view, _, cx) = setup_rows(cx, ReadMode::Reader, |rows| {
        let mut r = ada(rows);
        r.remote_id = QUOTED.into();
        r.content_html = "<details><summary>More</summary><p>Words</p></details>".repeat(3);
        rows.insert(0, r);
    });
    if !MIRRORED {
        return;
    }
    open(&view, QUOTED, cx);
    let _ = ax_tree(cx);
    let article = |cx: &mut VisualTestContext| {
        let a = view.read_with(cx, |v, _| v.studio.reader.ax.article.clone());
        a.expect("read")
    };
    let say = |open: &[bool], y: i32, cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            let places = Places {
                page: v.studio.reader.ax.page,
                blocks: 3,
                open: open.to_vec(),
                at: vec![[0, y, 400, 80]; 3],
            };
            v.reader_event(SurfaceEvent::Places(places), window, cx)
        });
        settle(cx);
    };
    let before = article(cx);
    say(&[false, false], 0, cx);
    say(&[false, false], -40, cx);
    assert!(Rc::ptr_eq(&before, &article(cx)), "scrolled: read once");
    say(&[false, true], -40, cx);
    assert_eq!(article(cx).open, [false, true, false]);
}

/// A `<details>` opened in the page is read from then on.
#[gpui_kit::test]
fn an_opened_details_is_read(cx: &mut TestAppContext) {
    let (view, _, cx) = setup_rows(cx, ReadMode::Reader, |rows| {
        let mut r = ada(rows);
        r.remote_id = QUOTED.into();
        r.content_html = "<details><summary>More</summary><p>Hidden words</p></details>".into();
        rows.insert(0, r);
    });
    if !MIRRORED {
        return;
    }
    open(&view, QUOTED, cx);
    let says = |cx: &mut VisualTestContext| ax_tree(cx).to_string().contains("Hidden words");
    assert!(!says(cx));
    view.update_in(cx, |v, window, cx| {
        let places = Places {
            page: v.studio.reader.ax.page,
            blocks: 1,
            open: vec![true],
            at: vec![[0, 0, 400, 80]],
        };
        v.reader_event(SurfaceEvent::Places(places), window, cx)
    });
    settle(cx);
    assert!(says(cx));
}

const QUOTED: &str = "01k2qu0ted0000000000000001";
const QUOTER: &str = "01k2qu0ter0000000000000001";

fn ada(rows: &[blyg_core::ReadingItem]) -> blyg_core::ReadingItem {
    let r = rows.iter().find(|r| r.origin == ADA);
    r.expect("a post of Ada's").clone()
}

/// A post that quotes one whose whole text is a link.
fn a_quoted_link(rows: &mut Vec<blyg_core::ReadingItem>) {
    let mut quoted = ada(rows);
    quoted.remote_id = QUOTED.into();
    quoted.kind = blyg_core::Kind::Fragment;
    quoted.content_md = "[The tide table](https://tides.example.org/)".into();
    quoted.content_html.clear();
    let mut quoter = quoted.clone();
    quoter.remote_id = QUOTER.into();
    quoter.kind = blyg_core::Kind::Thread;
    quoter.content_md = format!("# Quoting\n\n![[{QUOTED}]]");
    rows.insert(0, quoted);
    rows.insert(0, quoter);
}

/// A link inside a quote box goes where it says; only the rest of the box
/// opens the quoted post. With a screen reader on, whose nodes lie over
/// the text, the mouse does the same.
#[gpui_kit::test]
fn a_click_on_a_link_in_a_quote_follows_only_the_link(cx: &mut TestAppContext) {
    let (view, _, cx) = setup_rows(cx, ReadMode::Stream, a_quoted_link);
    select(&view, QUOTER, cx);
    let _ = ax_tree(cx);
    let b = crate::test_wait::still(cx, "stream-text-01k2qu0ted0000000000000001-2");
    let at = gpui_kit::point(b.origin.x + gpui_kit::px(6.), b.center().y);
    cx.simulate_click(at, gpui_kit::Modifiers::none());
    settle(cx);
    // In the browser pane, or the default browser where there's none.
    let went = view.read_with(cx, |v, _| v.browser.page.url.clone());
    assert!(
        [Some(went.clone()), cx.opened_url()].contains(&Some("https://tides.example.org/".into())),
        "followed: {went:?} {:?}",
        cx.opened_url()
    );
    assert_eq!(opened(&view, cx), None, "the quoted post stays shut");
}

/// And the footer's name opens the blyg's profile, not the post.
#[gpui_kit::test]
fn a_click_on_a_quotes_author_opens_the_profile(cx: &mut TestAppContext) {
    let (view, _, cx) = setup_rows(cx, ReadMode::Stream, a_quoted_link);
    select(&view, QUOTER, cx);
    let _ = ax_tree(cx);
    let b = crate::test_wait::still(cx, "stream-quote-name-01k2qu0ter0000000000000001-1");
    cx.simulate_click(b.center(), gpui_kit::Modifiers::none());
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.profile_sheet_open()));
    assert_eq!(opened(&view, cx), None);
}

/// Two blygs may use one post id, a post may quote another twice, and the
/// pane beside the list may show a post the list shows: no two nodes have
/// one identifier.
#[gpui_kit::test]
fn every_words_identifier_is_its_own(cx: &mut TestAppContext) {
    let (view, _, cx) = setup_rows(cx, ReadMode::Stream, |rows| {
        a_quoted_link(rows);
        rows[0].content_md = format!("# Quoting\n\n![[{QUOTED}]]\n\nand\n\n![[{QUOTED}]]");
    });
    select(&view, QUOTER, cx);
    let t = ax_tree(cx);
    let mut ids: Vec<String> = ax_element_ids(&t)
        .into_iter()
        .filter(|id| id.contains("reading.text") || id.contains("stream.quote"))
        .collect();
    let all = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all, "an identifier is used twice");
    assert!(all > 0);
    // Each blyg's post, and each pane, starts its own.
    view.read_with(cx, |v, _| {
        let one = v.reading.shown_rows().next().expect("a row");
        let mut twin = one.clone();
        twin.origin = "https://twin.blyg.example.com/".into();
        let mut roots = vec![
            v.drawn("stream", one).root,
            v.drawn("stream", &twin).root,
            v.drawn("beside", one).root,
        ];
        roots.sort();
        roots.dedup();
        assert_eq!(roots.len(), 3);
    });
}
