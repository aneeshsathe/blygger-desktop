//! --- parity WP6 --- An Agentic edition the blyg also composed as a
//! private draft thread offers "Open as a Thread", which opens that draft in
//! the editor (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/agentic.tsx:301-306`, `edition.draft`).

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};

use super::agentic::{OPEN_AS_THREAD, OPEN_AS_THREAD_HINT};
use super::sources_vm::{Smart, Source};
use crate::app::MainView;
use crate::app::reading::View;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle_drawn as settle;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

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
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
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

/// The Agentic tab, its edition read, with `draft` as the edition's draft.
fn show_edition_with_draft(
    view: &Entity<MainView>,
    draft: Option<String>,
    cx: &mut VisualTestContext,
) {
    view.update_in(cx, |v, window, cx| {
        v.show_view(View::Reading, window, cx);
        v.reading.mode = super::stream_vm::ReadMode::Reader;
        v.select_source(Source::Smart(Smart::Agentic), cx);
    });
    crate::test_wait::until(cx, "the edition", |cx| {
        view.read_with(cx, |v, _| v.reading.agentic.edition().is_some())
    });
    settle(cx);
    view.update(cx, |v, cx| {
        let mut e = v.reading.agentic.edition().cloned().unwrap();
        e.draft = draft;
        v.reading.agentic.set_edition(Some(e));
        cx.notify();
    });
    settle(cx);
}

#[test]
fn the_link_says_what_the_studio_says() {
    assert_eq!(OPEN_AS_THREAD, "Open as a Thread");
    assert_eq!(OPEN_AS_THREAD_HINT, "a private draft until you publish it");
}

/// A click opens the edition's draft thread in Posts, in the editor.
#[gpui_kit::test]
fn open_as_a_thread_opens_the_editions_draft(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let own = Backend::items(&*fake)
        .into_iter()
        .find(|i| i.server_id.is_some())
        .expect("a post of yours the blyg knows");
    let sid = own.server_id.clone().unwrap().0;
    show_edition_with_draft(&view, Some(sid), cx);
    let b = cx
        .debug_bounds("agentic-open-thread")
        .expect("Open as a Thread is drawn");
    cx.simulate_click(b.center(), Modifiers::none());
    settle(cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.reading.view, View::Posts);
        assert_eq!(
            v.current.as_ref().map(|c| c.local_id.clone()),
            Some(own.local_id.clone())
        );
    });
}

/// No draft: no link.
#[gpui_kit::test]
fn no_draft_no_link(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    show_edition_with_draft(&view, None, cx);
    assert!(cx.debug_bounds("agentic-edition").is_some());
    assert!(cx.debug_bounds("agentic-open-thread").is_none());
}
