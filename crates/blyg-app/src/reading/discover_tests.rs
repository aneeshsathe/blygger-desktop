//! --- discover --- The Discover sheet's "by … · client …" line (studio
//! 0.75, `src/ui/discover.tsx`, other repo: blygger-studio): each row says
//! who writes the blyg and which client publishes it, and each name the
//! directory gave a link for opens in the browser by a click or a key the
//! sheet shows. On the fake's sample directory (`fake/discover_seed.rs`).

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};

use super::RSheet;
use super::discover::{Phase, ShowDiscover};
use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::{settle_drawn, until};

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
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
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(
            backend,
            Some(fake),
            prefs,
            std::time::Instant::now(),
            window,
            cx,
        )
    });
    cx.run_until_parked();
    (view, cx)
}

/// The sheet, open on the sample directory: Tide Pool Diary (by Ada
/// Lantern, with her page) first, then Lantern Hours (by Kit Morrow, no
/// link).
fn open(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    cx.dispatch_action(ShowDiscover);
    until(cx, "the directory is read", |cx| {
        view.read_with(cx, |v, _| {
            matches!(&v.reading.sheet, Some(RSheet::Discover(s)) if matches!(s.phase, Phase::Ready(_)))
        })
    });
    settle_drawn(cx);
}

fn titles(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |v, _| match &v.reading.sheet {
        Some(RSheet::Discover(s)) => s.shown().iter().map(|b| b.title.clone()).collect(),
        _ => panic!("Discover isn't open"),
    })
}

#[gpui_kit::test]
fn a_row_says_who_writes_it_and_its_links_open_by_key_or_click(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    open(&view, cx);
    assert_eq!(titles(&view, cx)[..2], ["Tide Pool Diary", "Lantern Hours"]);
    // Every sample row names its client; the first two their authors.
    for sel in [
        "discover-about-0",
        "discover-author-0",
        "discover-client-0",
        "discover-author-1",
        "discover-client-1",
        "discover-about-2",
    ] {
        assert!(cx.debug_bounds(sel).is_some(), "{sel} isn't drawn");
    }
    assert!(cx.debug_bounds("discover-author-2").is_none(), "no author");

    // The first row has both links: the keys row offers both.
    assert!(cx.debug_bounds("discover-key-author").is_some());
    assert!(cx.debug_bounds("discover-key-client").is_some());
    cx.simulate_keystrokes("a");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://tidepool.blyg.example.com/about")
    );
    cx.simulate_keystrokes("c");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://studio.example.com/")
    );

    // Kit Morrow gave no link: no key for it, and a click on the name
    // opens nothing.
    cx.simulate_keystrokes("j");
    settle_drawn(cx);
    assert!(cx.debug_bounds("discover-key-author").is_none());
    assert!(cx.debug_bounds("discover-key-client").is_some());
    let kit = cx.debug_bounds("discover-author-1").unwrap();
    cx.simulate_click(kit.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://studio.example.com/"),
        "nothing new opened"
    );

    // A click on Ada's name opens her page.
    let ada = cx.debug_bounds("discover-author-0").unwrap();
    cx.simulate_click(ada.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://tidepool.blyg.example.com/about")
    );
}
