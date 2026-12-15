//! A post's words reach a screen reader (HIG plan 01 R6): read off the tree
//! a screen reader is sent, in the order it walks it. The Stream's cards
//! say their body (headings, text, list items, quotes, pictures, links),
//! no link sits inside another, and on macOS the Reader's post, which is
//! a web view AccessKit leaves out of the window, is in the tree beside
//! its controls and follows the post on screen.
//!
//! The tree names a node's element only in debug builds, so the module is
//! left out of a `--release` run (as `a11y_reading_tests` is).

#![cfg(debug_assertions)]

use std::rc::Rc;

use gpui_kit::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext};
use serde_json::Value;

use super::stream_vm::ReadMode;
use crate::a11y_support_tests::*;
use crate::app::MainView;
use crate::app::studio::webview::{FactoryGlobal, PreviewSurface};
use crate::fake::reading_seed::*;
use crate::fake::{FakeBackend, Timing};
use crate::test_wait::settle;

const HARBOUR: &str = "01k2harb0vr0000000000000001";
const BODY: &str = "# Harbour notes\n\nLow water is at [the tide table](https://tides.example.org/harbour), so bring boots.\n\n- Rope\n- A torch\n\n> The sea never signed.\n\n![A chart of the bay](https://ada.blyg.example.com/media/bay.png)";

/// A web view that shows nothing.
struct Blank;
impl PreviewSurface for Blank {
    fn set_frame(&mut self, _: Bounds<Pixels>) {}
    fn set_visible(&mut self, _: bool) {}
    fn load(&mut self, _: &str) {}
    fn eval(&mut self, _: &str) {}
    fn focus_parent(&mut self) {}
    fn set_dark(&mut self, _: bool) {}
}

/// The main window in `mode`, the harbour post on top of the sample.
fn setup(cx: &mut TestAppContext, mode: ReadMode) -> (Entity<MainView>, &mut VisualTestContext) {
    setup_body(cx, mode, BODY)
}

fn setup_body<'a>(
    cx: &'a mut TestAppContext,
    mode: ReadMode,
    body: &str,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    setup_post(cx, mode, blyg_core::Kind::Fragment, body)
}

fn setup_post<'a>(
    cx: &'a mut TestAppContext,
    mode: ReadMode,
    kind: blyg_core::Kind,
    body: &str,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(FactoryGlobal(Rc::new(|_, _| {
            Ok(Box::new(Blank) as Box<dyn PreviewSurface>)
        })))
    });
    let fake = FakeBackend::with_timing(Timing::instant()).chronological();
    fake.with_reading(|rows| {
        let mut r = rows
            .iter()
            .find(|r| r.origin == ADA)
            .expect("a post of Ada's")
            .clone();
        r.remote_id = HARBOUR.into();
        r.kind = kind;
        r.content_md = body.into();
        r.content_html = blyg_render::render_markdown(body);
        rows.insert(0, r);
    });
    let (view, cx) = ax_main_window_with(cx, fake);
    view.update_in(cx, |v, window, cx| v.set_read_mode(mode, window, cx));
    settle(cx);
    (view, cx)
}

fn key_of(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) -> super::vm::Key {
    view.read_with(cx, |v, _| {
        v.reading
            .shown_rows()
            .find(|r| r.remote_id == id)
            .map(super::vm::key)
            .expect("the post is shown")
    })
}

fn open(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) {
    let key = key_of(view, id, cx);
    view.update_in(cx, |v, window, cx| v.open_reading(key, window, cx));
    settle(cx);
}

/// What a screen reader says under `key`, in order: (role, name).
fn said(t: &Value, key: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for c in t["nodes"][key]["children"].as_array().into_iter().flatten() {
        let c = c.as_str().expect("a child key");
        let a = &t["nodes"][c]["aria"];
        let name = a["label"].as_str().or(a["value"].as_str()).unwrap_or("");
        out.push((
            a["role"].as_str().unwrap_or("").to_string(),
            name.to_string(),
        ));
        out.extend(said(t, c));
    }
    out
}

/// macOS gets the one role AccessKit publishes as `AXHeading`.
const HEADING: &str = if cfg!(target_os = "macos") {
    "DocSubtitle"
} else {
    "Heading"
};

fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

/// Every word of a card's body is in its row, in reading order.
#[gpui_kit::test]
fn a_stream_post_says_its_body(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Stream);
    let key = key_of(&view, HARBOUR, cx);
    let t = ax_tree(cx);
    let row = ax_key(&t, super::ax_post("stream.post", &key)).expect("the post's row");
    assert_eq!(
        t["nodes"][&row]["aria"]["role"], "ListItem",
        "a container, not static text: what's in it can be walked"
    );
    let name = t["nodes"][&row]["aria"]["label"].as_str().expect("a name");
    assert!(name.ends_with("Harbour notes"), "{name}");
    let all = said(&t, &row);
    let from = all
        .iter()
        .position(|(r, _)| r == HEADING)
        .unwrap_or_else(|| panic!("no heading: {all:?}"));
    let want = pairs(&[
        (HEADING, "Harbour notes"),
        ("Label", "Low water is at"),
        ("Link", "the tide table"),
        ("Label", ", so bring boots."),
        ("Label", "• Rope"),
        ("Label", "• A torch"),
        ("Label", "Quote: The sea never signed."),
        ("Image", "A chart of the bay"),
    ]);
    let got: Vec<_> = all[from..].iter().take(want.len()).cloned().collect();
    assert_eq!(got, want);
}

/// Without a screen reader a card's words are only drawn.
#[gpui_kit::test]
fn a_card_works_nothing_out_for_nobody(cx: &mut TestAppContext) {
    use crate::post_ax::{LEAD_WORK, RUNS_READ};
    LEAD_WORK.set(0);
    RUNS_READ.set(0);
    // A paragraph, a list and a quote, and code, which is said another way.
    let (_view, cx) = setup_body(cx, ReadMode::Stream, &format!("{BODY}\n\n```\ntide\n```"));
    assert_eq!(LEAD_WORK.get(), 0, "its list and its quote are on screen");
    assert_eq!(RUNS_READ.get(), 0, "and its words");
    let _ = ax_tree(cx);
    assert!(LEAD_WORK.get() > 0, "and are what is counted");
    assert!(RUNS_READ.get() > 0, "so are the words");
}

/// Someone else decides how long a fragment is, and a card draws it whole.
#[gpui_kit::test]
fn a_huge_fragments_card_stops_and_says_so(cx: &mut TestAppContext) {
    use crate::post_ax::{MAX_SAID, REST};
    let body = "gull\n\n".repeat(MAX_SAID + 50);
    let (view, cx) = setup_body(cx, ReadMode::Stream, &body);
    let key = key_of(&view, HARBOUR, cx);
    let t = ax_tree(cx);
    let row = ax_key(&t, super::ax_post("stream.post", &key)).expect("the post's row");
    let all = said(&t, &row);
    let gulls = all.iter().filter(|(_, n)| n == "gull").count();
    assert_eq!(gulls, MAX_SAID - 1);
    assert_eq!(all.iter().filter(|(_, n)| n == REST).count(), 1);
}

/// A thread's card starts with its title as a heading, and a quote in it
/// is the link to the original, the quoted words, their links, and the
/// link to who wrote them.
#[gpui_kit::test]
fn a_stream_thread_says_its_title_and_its_quote(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Stream);
    let key = key_of(&view, ADA_REPLY, cx);
    view.update_in(cx, |v, window, cx| {
        let ix = v
            .reading
            .shown_rows()
            .position(|r| super::vm::key(r) == key);
        v.stream_select(ix.expect("shown"), window, cx);
    });
    settle(cx);
    let t = ax_tree(cx);
    let row = ax_key(&t, super::ax_post("stream.post", &key)).expect("the post's row");
    let all = said(&t, &row);
    let from = all
        .iter()
        .position(|(r, _)| r == HEADING)
        .unwrap_or_else(|| panic!("no heading: {all:?}"));
    let want = pairs(&[
        (HEADING, "On turning beds over"),
        (
            "Label",
            "Lin's bench note made me think about how often I tear a post down to the studs.",
        ),
        (
            "Link",
            "Quoted from Lin: open “Three things on the bench this week: seed…”",
        ),
        (
            "Label",
            "Three things on the bench this week: seed trays, a borrowed dibber, and twine that refuses to stay wound. Notes at",
        ),
        ("Link", "https://lin.blyg.example.com/notes"),
        ("Link", "Lin"),
    ]);
    let got: Vec<_> = all[from..].iter().take(want.len()).cloned().collect();
    assert_eq!(got, want);
}

/// Two quotes by one author are told apart by what they quote, whole or a
/// passage.
#[gpui_kit::test]
fn two_quotes_by_one_author_have_two_names(cx: &mut TestAppContext) {
    let body = format!("# Two quotes\n\n![[{LIN_BENCH}]]\n\n![[{LIN_BENCH}]]\n> seed trays");
    let (view, cx) = setup_post(cx, ReadMode::Stream, blyg_core::Kind::Thread, &body);
    let key = key_of(&view, HARBOUR, cx);
    let t = ax_tree(cx);
    let row = ax_key(&t, super::ax_post("stream.post", &key)).expect("the post's row");
    let mut all = said(&t, &row);
    all.retain(|(r, n)| r == "Link" && n.starts_with("Quoted from"));
    let want = pairs(&[
        (
            "Link",
            "Quoted from Lin: open “Three things on the bench this week: seed…”",
        ),
        ("Link", "Quoted from Lin: open “seed trays”"),
    ]);
    assert_eq!(all, want);
}

/// A quote box is no link: the links in it are beside each other.
#[gpui_kit::test]
fn no_link_in_the_stream_holds_another(cx: &mut TestAppContext) {
    let (_view, cx) = setup(cx, ReadMode::Stream);
    let t = ax_tree(cx);
    let links = ax_with_role(&t, "Link");
    assert!(
        links.iter().any(|(_, a)| a["label"]
            .as_str()
            .is_some_and(|l| l.starts_with("Quoted from"))),
        "a quote is on screen"
    );
    for (k, a) in links {
        assert!(ax_pressable(a), "{a}");
        let inside = said(&t, k);
        assert!(
            inside.iter().all(|(r, _)| r != "Link"),
            "{a} holds {inside:?}"
        );
    }
}

/// The Reader's post is in the tree on macOS, and follows the post that's
/// open. On Windows WebView2 puts the page there itself, so Burrow doesn't
/// say it twice.
#[gpui_kit::test]
fn the_readers_post_is_in_the_tree_and_in_step(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, ReadMode::Reader);
    open(&view, HARBOUR, cx);
    let t = ax_tree(cx);
    if !cfg!(target_os = "macos") {
        assert!(ax_key(&t, "reading.article").is_none(), "said twice");
        return;
    }
    let article = ax_key(&t, "reading.article").expect("the post's text");
    let pane = ax_key(&t, "reading.post-pane").expect("the post pane");
    assert!(ax_descendants(&t, &pane).contains(&article));
    let all = said(&t, &article);
    let want = pairs(&[
        (HEADING, "Harbour notes"),
        ("Label", "Low water is at"),
        ("Link", "the tide table"),
        ("Label", ", so bring boots."),
        ("Label", "• Rope"),
        ("Label", "• A torch"),
        ("Label", "Quote: The sea never signed."),
        ("Image", "A chart of the bay"),
    ]);
    let got: Vec<_> = all.iter().take(want.len()).cloned().collect();
    assert_eq!(got, want);

    open(&view, RUE_TRUST, cx);
    let t = ax_tree(cx);
    let article = ax_key(&t, "reading.article").expect("the next post's text");
    let all = said(&t, &article);
    assert!(
        all.iter()
            .any(|(_, n)| n.starts_with("A hyperlink is a small unit of trust")),
        "{all:?}"
    );
    assert!(
        !all.iter().any(|(_, n)| n == "Harbour notes"),
        "the last post's text is gone: {all:?}"
    );
}

/// A fragment's card is named by how it starts: its words come next.
#[gpui_kit::test]
fn a_fragments_card_isnt_named_by_all_of_it(cx: &mut TestAppContext) {
    let long = "One two three four five six seven eight nine ten eleven.";
    let (view, cx) = setup_body(cx, ReadMode::Stream, long);
    let key = key_of(&view, HARBOUR, cx);
    let t = ax_tree(cx);
    let name = ax(&t, super::ax_post("stream.post", &key))["label"].to_string();
    assert!(name.contains("seven eight…"), "{name}");
    assert!(!name.contains("nine"), "{name}");
}
