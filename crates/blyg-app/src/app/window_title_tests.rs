//! The native window's title (HIG plan `03:M-I`): what a Mac document app
//! shows, never the app's name alone. The pure function for every state,
//! the Windows spelling, and the title a real window is given as you open
//! a post and go to Reading.
//!
//! GPUI's test window doesn't keep a title (`window_title()` is empty on
//! the test platform), so the window tests read the value `render` passed
//! to `set_window_title`.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, LocalId};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::{blyg_name, opening, spelled, window_title};
use crate::app::MainView;
use crate::app::reading::View;
use crate::fake::{FakeBackend, Timing};
use crate::platform_text::Platform;
use crate::prefs::Prefs;
use crate::test_wait::settle;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";
const DRAFT: &str = "01J9QK3"; // a draft fragment in the sample data

// ------------------------------------------------------------ the pure title

#[test]
fn a_post_open_in_the_editor_is_the_title() {
    assert_eq!(
        window_title(View::Posts, Some("Harbour notes"), Some("Tide Tables")),
        "Harbour notes"
    );
    assert_eq!(
        window_title(View::Posts, Some("Harbour notes"), None),
        "Harbour notes"
    );
}

#[test]
fn an_empty_post_is_untitled() {
    assert_eq!(
        window_title(View::Posts, Some(""), Some("Tide Tables")),
        "Untitled"
    );
    assert_eq!(window_title(View::Posts, Some("   "), None), "Untitled");
}

#[test]
fn with_no_post_open_the_title_is_the_blyg() {
    assert_eq!(
        window_title(View::Posts, None, Some("Tide Tables")),
        "Tide Tables"
    );
    assert_eq!(
        window_title(View::Posts, None, Some("blyg.example.com")),
        "blyg.example.com"
    );
}

#[test]
fn unconnected_with_no_post_the_title_is_the_screen() {
    assert_eq!(window_title(View::Posts, None, None), "Posts");
    assert_eq!(window_title(View::Reading, None, None), "Reading");
}

#[test]
fn reading_is_the_post_being_read_or_reading() {
    assert_eq!(
        window_title(
            View::Reading,
            Some("A walk to the lighthouse"),
            Some("Tide Tables")
        ),
        "A walk to the lighthouse"
    );
    assert_eq!(
        window_title(View::Reading, None, Some("Tide Tables")),
        "Reading"
    );
    // A post with no words of its own (the list shows `…`).
    assert_eq!(window_title(View::Reading, Some("…"), None), "Untitled");
}

#[test]
fn the_other_screens_say_their_name() {
    assert_eq!(
        window_title(View::Mentions, None, Some("Tide Tables")),
        "Responses"
    );
    assert_eq!(
        window_title(View::Subscriptions, None, Some("Tide Tables")),
        "Subscriptions"
    );
}

#[test]
fn a_long_title_is_cut_short() {
    let long = "word ".repeat(60);
    let t = window_title(View::Posts, Some(&long), None);
    assert!(t.chars().count() <= 80, "{} chars", t.chars().count());
    assert!(t.starts_with("word word"), "{t}");
}

#[test]
fn the_title_is_never_burrow_alone() {
    for screen in View::ALL {
        for blyg in [None, Some("Tide Tables")] {
            for post in [None, Some(""), Some("…")] {
                let t = window_title(screen, post, blyg);
                assert_ne!(t, "Burrow", "{screen:?} {post:?} {blyg:?}");
                assert!(!t.contains("Burrow"), "{t}");
            }
        }
    }
}

#[test]
fn the_blyg_is_its_title_else_its_host() {
    assert_eq!(
        blyg_name(Some("https://blyg.example.com/"), Some("Tide Tables")).as_deref(),
        Some("Tide Tables")
    );
    assert_eq!(
        blyg_name(Some("https://blyg.example.com:8443/sub/"), None).as_deref(),
        Some("blyg.example.com")
    );
    assert_eq!(
        blyg_name(Some("https://blyg.example.com"), Some("  ")).as_deref(),
        Some("blyg.example.com")
    );
    assert_eq!(blyg_name(None, None), None);
    assert_eq!(blyg_name(Some("not a url"), None), None);
}

// ------------------------------------------------------------ each platform

#[test]
fn macos_shows_the_title_alone() {
    assert_eq!(spelled("Harbour notes", Platform::Mac), "Harbour notes");
}

#[test]
fn windows_adds_the_app_name() {
    assert_eq!(
        spelled("Harbour notes", Platform::Windows),
        "Harbour notes - Burrow"
    );
}

#[test]
fn the_opening_title_is_the_blyg_as_this_platform_spells_it() {
    let here = Platform::spelling();
    assert_eq!(
        opening(Some("https://blyg.example.com")),
        spelled("blyg.example.com", here)
    );
    assert_eq!(opening(None), spelled("Posts", here));
}

// ------------------------------------------------------------ a real window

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
    settle(cx);
    (view, cx)
}

/// Draw a frame, then read the title `render` gave the window.
fn shown(view: &Entity<MainView>, cx: &mut VisualTestContext) -> String {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    view.read_with(cx, |v, _| v.native_window_title().to_string())
}

#[gpui_kit::test]
fn the_window_is_titled_by_the_open_post_then_by_reading(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    let here = Platform::spelling();

    view.update_in(cx, |v, window, cx| {
        v.open(&LocalId(DRAFT.into()), window, cx)
    });
    settle(cx);
    let post = view.read_with(cx, |v, _| {
        crate::vm::item_title(v.current.as_ref().expect("the draft is open"))
    });
    let post = window_title(View::Posts, Some(&post), None);
    assert_eq!(
        shown(&view, cx),
        spelled(&post, here),
        "a post open in the editor"
    );

    view.update_in(cx, |v, window, cx| {
        v.reading.mode = crate::app::reading::stream_vm::ReadMode::Reader;
        v.show_view(View::Reading, window, cx);
        v.reading.opened = None;
    });
    settle(cx);
    assert_eq!(
        shown(&view, cx),
        spelled("Reading", here),
        "Reading, nothing open"
    );

    let (key, read) = view.read_with(cx, |v, _| {
        let r = v.reading_rows().first().expect("a reading row").clone();
        (
            crate::app::reading::vm::key(&r),
            crate::app::reading::vm::row_title(&r),
        )
    });
    // Cut short as the pure title cuts it (a sample's first line is long).
    let read = window_title(View::Reading, Some(&read), None);
    view.update_in(cx, |v, window, cx| v.open_reading(key, window, cx));
    settle(cx);
    assert_eq!(
        shown(&view, cx),
        spelled(&read, here),
        "the post being read"
    );

    view.update_in(cx, |v, window, cx| v.show_view(View::Reading, window, cx));
    settle(cx);
    assert_eq!(shown(&view, cx), spelled(&post, here), "back on Posts");
}

#[gpui_kit::test]
fn with_nothing_open_the_window_is_titled_by_the_blyg(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx);
    view.update(cx, |v, cx| {
        v.current = None;
        v.new_post = None;
        cx.notify();
    });
    // The sample blyg's own title when its profile is cached, else its host.
    let site = view.read_with(cx, |v, _| {
        v.backend
            .cached_profile("https://blyg.example.com")
            .and_then(|p| p.title)
    });
    let blyg = blyg_name(Some("https://blyg.example.com"), site.as_deref()).expect("a blyg");
    let t = shown(&view, cx);
    assert_eq!(t, spelled(&blyg, Platform::spelling()));
    assert!(!t.starts_with("Burrow"), "{t}");
}
