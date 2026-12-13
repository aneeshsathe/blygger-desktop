//! --- in response to --- A reply in Reading says what it answers (studio
//! 0.79): "↩ in response to …" on its card and in its full view, with the
//! target's opening when the reply quotes none of it. Each card asks the
//! backend once, and only the cards drawn ask: scrolling past N replies
//! costs the ones on screen, counted where the backend answers
//! (`FakeBackend::in_response_to_calls`).

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, LocalId, ReadingItem, RemoteId, StubOf};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::View;
use crate::app::MainView;
use crate::fake::reading_seed::*;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle_drawn as settle;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";
/// The sample's fragment of your own with three versions.
const FRICTION: &str = "01J9M2A";

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(CONNECTED),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
    });
    let fake = Arc::new(
        FakeBackend::with_timing(Timing::instant())
            .chronological()
            .without_reader_mark_read()
            .without_media_cache(),
    );
    let backend: Arc<dyn Backend> = fake.clone();
    let f2 = fake.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(
            backend,
            Some(f2),
            prefs,
            std::time::Instant::now(),
            window,
            cx,
        )
    });
    cx.run_until_parked();
    (view, fake, cx)
}

fn sel(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// A one-line reply (quoting nothing) to your own fragment, newest of all.
fn reply_to_friction(fake: &FakeBackend, remote: &str) -> ReadingItem {
    let target = fake
        .item(&LocalId(FRICTION.into()))
        .and_then(|i| i.server_id)
        .expect("the fragment is published");
    let mut r = fake
        .reading()
        .into_iter()
        .find(|r| r.remote_id == RUE_TRUST)
        .expect("a sample row");
    r.remote_id = RemoteId::from(remote);
    r.kind = blyg_core::Kind::Fragment;
    r.content_md = "Yes, and the slow part is the point.".into();
    r.content_html = "<p>Yes, and the slow part is the point.</p>".into();
    r.transclusions = Vec::new();
    let now = chrono::Utc::now().to_rfc3339();
    r.created = Some(now.clone());
    r.updated = Some(now.clone());
    r.observed_at = now;
    r.stub_of = Some(StubOf {
        origin: Some(crate::fake::ORIGIN.into()),
        id: Some(target.0.clone()),
        version: Some(1),
        url: None,
        cited: None,
    });
    r
}

fn open_reading(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    settle(cx);
}

/// The card leads with what it answers, and, since the reply quotes none
/// of it, the target's opening; the same shows in the full view.
#[gpui_kit::test]
fn a_reply_says_what_it_answers(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    const REPLY: &str = "01k2rue0rep1y0000000000001";
    let r = reply_to_friction(&fake, REPLY);
    fake.with_reading(|rows| rows.push(r));
    open_reading(cx);
    assert_eq!(view.read_with(cx, |v, _| v.reading.view), View::Reading);
    assert!(
        cx.debug_bounds(sel(format!("irt-{REPLY}"))).is_some(),
        "↩ in response to … on the card"
    );
    assert!(
        cx.debug_bounds(sel(format!("irt-excerpt-{REPLY}")))
            .is_some(),
        "the target's opening, since the reply quotes nothing"
    );
    let line = view.read_with(cx, |v, _| {
        let row = v
            .reading
            .rows
            .iter()
            .find(|r| r.remote_id == REPLY)
            .cloned()
            .unwrap();
        v.in_response_line(&row)
    });
    let line = line.expect("a line");
    assert!(line.starts_with("↩ in response to "), "{line}");
    assert!(line.ends_with(" · your blyg"), "{line}");
    // The full view leads with it too.
    let key = view.read_with(cx, |v, _| {
        v.reading
            .rows
            .iter()
            .find(|r| r.remote_id == REPLY)
            .map(super::vm::key)
            .unwrap()
    });
    view.update_in(cx, |v, window, cx| v.open_reading(key, window, cx));
    settle(cx);
    assert!(cx.debug_bounds(sel(format!("irt-full-{REPLY}"))).is_some());
}

/// A reply that quotes its target keeps just the link: no excerpt.
#[gpui_kit::test]
fn a_reply_that_quotes_keeps_just_the_link(cx: &mut TestAppContext) {
    let (_view, fake, cx) = setup(cx);
    const REPLY: &str = "01k2rue0rep1y0000000000002";
    let mut r = reply_to_friction(&fake, REPLY);
    r.content_html = "<blockquote><p>The slow part</p></blockquote><p>Yes.</p>".into();
    fake.with_reading(|rows| rows.push(r));
    open_reading(cx);
    assert!(cx.debug_bounds(sel(format!("irt-{REPLY}"))).is_some());
    assert!(
        cx.debug_bounds(sel(format!("irt-excerpt-{REPLY}")))
            .is_none()
    );
}

/// Work: a card asks the backend when it is first drawn and never again;
/// with 120 replies held, a screen of them costs a screen of asks, and
/// scrolling costs the cards that come into view, not the list.
#[gpui_kit::test]
fn only_the_cards_drawn_ask_what_they_answer(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    const N: usize = 120;
    let replies: Vec<ReadingItem> = (0..N)
        .map(|i| reply_to_friction(&fake, &format!("01k2rue0rep1y0000000{i:06}")))
        .collect();
    fake.with_reading(|rows| rows.extend(replies));
    open_reading(cx);
    let first = fake.in_response_to_calls();
    assert!(first > 0, "the cards on screen asked");
    assert!(
        (first as usize) < N / 4,
        "a screen of cards asked, not the {N} held: {first}"
    );
    // Drawn again with nothing changed: no new asks.
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(fake.in_response_to_calls(), first, "each card asked once");
    // Scroll a screen down: the new cards ask, about a screen's worth.
    view.update(cx, |v, cx| {
        let to = (first as usize) * 2;
        v.reading.stream.list.scroll_to_reveal_item(to);
        cx.notify();
    });
    settle(cx);
    let after = fake.in_response_to_calls();
    assert!(after > first, "the new cards asked");
    assert!(
        ((after - first) as usize) < N / 4,
        "scrolling costs the cards that came into view: {}",
        after - first
    );
}
