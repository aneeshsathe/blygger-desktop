//! --- reader view --- "Open posts on the author's site" in the reading
//! layout, on a stub web view: the setting, the per-view toggle, the
//! subscription's override, j/k, the no-page fallback, and read marks.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext};

use super::site_view::Shows;
use crate::app::MainView;
use crate::app::browser::surface::{BrowserSurface, FactoryGlobal, PageState};
use crate::fake::reading_seed::*;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

#[derive(Default)]
struct Log {
    loads: Vec<String>,
    created: usize,
    frames: Vec<Bounds<Pixels>>,
    backs: usize,
}

struct Stub(Rc<RefCell<Log>>);

impl BrowserSurface for Stub {
    fn set_frame(&mut self, b: Bounds<Pixels>) {
        self.0.borrow_mut().frames.push(b);
    }
    fn set_visible(&mut self, _: bool) {}
    fn load_url(&mut self, url: &str) {
        self.0.borrow_mut().loads.push(url.to_string());
    }
    fn back(&mut self) {
        self.0.borrow_mut().backs += 1;
    }
    fn forward(&mut self) {}
    fn reload(&mut self) {}
    fn stop(&mut self) {}
    fn state(&self) -> PageState {
        PageState::default()
    }
    fn refresh_blocking(&mut self) {}
    fn focus_parent(&mut self) {}
}

fn setup<'a>(
    cx: &'a mut TestAppContext,
    config: &str,
) -> (
    Entity<MainView>,
    Arc<FakeBackend>,
    &'a mut VisualTestContext,
    Rc<RefCell<Log>>,
) {
    let config = format!("blyg-url = https://blyg.example.com\n{config}");
    let prefs = Prefs::from_config(ConfigStore::in_memory(&config).config());
    let log = Rc::new(RefCell::new(Log::default()));
    let l = log.clone();
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(&config),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
        cx.set_global(FactoryGlobal(Rc::new(move |_, _, _, _| {
            l.borrow_mut().created += 1;
            Ok(Box::new(Stub(l.clone())) as Box<dyn BrowserSurface>)
        })));
    });
    let fake = Arc::new(
        FakeBackend::with_timing(Timing::instant())
            .chronological() // the list these tests read is newest first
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
    view.update(cx, |v, _| {
        v.reading.mode = super::stream_vm::ReadMode::Reader
    });
    (view, fake, cx, log)
}

use crate::test_wait::settle;

fn open_row(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) {
    let key = view.read_with(cx, |v, _| {
        v.reading_rows()
            .iter()
            .find(|r| r.remote_id == id)
            .map(super::vm::key)
            .expect("row shown")
    });
    view.update_in(cx, |v, window, cx| v.open_reading(key, window, cx));
    settle(cx);
}

fn page_of(origin: &str, kind: &str, id: &str) -> String {
    format!("{origin}{kind}/{id}")
}

#[gpui_kit::test]
fn off_by_default_the_reader_shows_posts(cx: &mut TestAppContext) {
    let (view, _, cx, log) = setup(cx, "");
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    open_row(&view, RUE_TRUST, cx);
    view.read_with(cx, |v, _| {
        assert!(!v.prefs.author_site);
        assert!(!v.site_view_shown());
        assert!(v.reader_doc().is_some(), "Burrow's reader, as before");
    });
    assert_eq!(log.borrow().created, 0, "no web view made");
}

/// The page takes the reading pane: the browser pane's chrome (with the
/// toggle) along its top, the web view filling the pane below it, not the
/// slide-over, and no Burrow header over it.
#[gpui_kit::test]
fn the_page_takes_the_reading_pane_with_the_browser_chrome(cx: &mut TestAppContext) {
    let (view, _, cx, log) = setup(cx, "open-posts-on-site = true\n");
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    settle(cx);
    view.read_with(cx, |v, _| {
        assert!(v.site_view_shown());
        assert!(!v.browser.open, "not the slide-over");
    });
    for id in [
        "site-author",
        "site-back",
        "site-forward",
        "site-reload",
        "site-address",
        "site-shield",
        "site-open-browser",
    ] {
        assert!(cx.debug_bounds(id).is_some(), "{id} in the docked chrome");
    }
    let chrome = cx.debug_bounds("site-address").unwrap();
    let body = cx.debug_bounds("site-body").expect("the docked pane");
    let frame = *log.borrow().frames.last().expect("placed");
    assert_eq!(frame.size.width, body.size.width, "as wide as the pane");
    assert_eq!(frame.origin.x, body.origin.x);
    assert!(frame.origin.y > chrome.bottom(), "below the chrome");
    assert!(
        (body.bottom() - frame.bottom()).abs() < gpui_kit::px(1.),
        "down to the pane's foot"
    );
    // The chrome's ← goes back in the page's own history.
    let back = crate::test_wait::still(cx, "site-back");
    cx.simulate_click(back.center(), gpui_kit::Modifiers::none());
    settle(cx);
    assert_eq!(log.borrow().backs, 0, "nothing to go back to yet: disabled");
    view.update(cx, |v, cx| {
        v.reading.site.page.can_back = true;
        cx.notify()
    });
    let back = crate::test_wait::still(cx, "site-back");
    cx.simulate_click(back.center(), gpui_kit::Modifiers::none());
    settle(cx);
    assert_eq!(log.borrow().backs, 1);
}

#[gpui_kit::test]
fn on_a_post_opens_on_its_page_and_j_k_still_move(cx: &mut TestAppContext) {
    let (view, fake, cx, log) = setup(cx, "open-posts-on-site = true\n");
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    settle(cx);
    let first = view.read_with(cx, |v, _| {
        let o = v.reading.opened.as_ref().unwrap();
        assert!(v.site_view_shown());
        assert!(v.reader_doc().is_none(), "the reader's web view gives way");
        assert!(v.reading.site.visible());
        o.item.remote_id.clone()
    });
    assert_eq!(first, RUE_TRUST);
    assert_eq!(log.borrow().created, 1);
    assert_eq!(
        log.borrow().loads,
        vec![page_of(RUE, "f", RUE_TRUST)],
        "its own page"
    );
    // It still counts as read.
    let read = fake
        .reading()
        .into_iter()
        .find(|r| r.remote_id == RUE_TRUST)
        .unwrap()
        .read_version;
    assert_eq!(read, Some(5));
    // The next post: its page, in the same web view.
    cx.simulate_keystrokes("down");
    settle(cx);
    let second = view.read_with(cx, |v, _| v.reading.opened.as_ref().unwrap().item.clone());
    assert_ne!(second.remote_id, RUE_TRUST);
    assert_eq!(log.borrow().created, 1, "one web view");
    assert_eq!(
        log.borrow().loads.last(),
        super::site_view::page_url(&second).as_ref()
    );

    // The toggle: Burrow's reader for this one view…
    view.update(cx, |v, cx| v.set_site_for_view(false, cx));
    settle(cx);
    view.read_with(cx, |v, _| {
        assert!(!v.site_view_shown());
        assert!(v.reader_doc().is_some());
    });
    // …and the next post opens on its page again.
    cx.simulate_keystrokes("up");
    settle(cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.reading.opened.as_ref().unwrap().item.remote_id, RUE_TRUST);
        assert!(v.site_view_shown());
    });
}

#[gpui_kit::test]
fn a_subscription_can_say_never_and_no_page_falls_back(cx: &mut TestAppContext) {
    let (view, _, cx, _log) = setup(cx, "open-posts-on-site = true\n");
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    open_row(&view, RUE_TRUST, cx);
    let sub = view.read_with(cx, |v, _| {
        v.reading
            .opened
            .as_ref()
            .unwrap()
            .item
            .subscription_id
            .clone()
    });
    view.update(cx, |v, cx| v.set_site_for_sub(sub.clone(), Some(false), cx));
    settle(cx);
    view.read_with(cx, |v, _| {
        assert!(!v.site_view_shown(), "never, for this subscription");
        let o = v.reading.opened.as_ref().unwrap();
        assert_eq!(v.site_shows(o), Shows::Reader);
    });
    // A post with no page: Burrow's reader, quietly.
    view.update(cx, |v, cx| {
        v.set_site_for_sub(sub, None, cx);
        if let Some(o) = v.reading.opened.as_mut() {
            o.item.page = None;
        }
    });
    settle(cx);
    view.read_with(cx, |v, _| {
        let o = v.reading.opened.as_ref().unwrap();
        assert_eq!(v.site_shows(o), Shows::NoPage);
        assert!(!v.site_view_shown());
        assert!(v.reader_doc().is_some());
    });
}

/// The docked chrome in the tree (HIG 01:A2): a toolbar named for the
/// page, its glyph buttons named in words, the shield a toggle. (Back's
/// disabled flag isn't in the tree's JSON; that it offers no press is.)
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn the_docked_chrome_is_a_named_toolbar(cx: &mut TestAppContext) {
    use crate::a11y_support_tests::{ax, ax_pressable, ax_tree, ax_under};
    let (_view, _, cx, _log) = setup(cx, "open-posts-on-site = true\n");
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    settle(cx);
    let t = ax_tree(cx);
    let bar = ax(&t, "site-view.chrome");
    assert_eq!(
        (&bar["role"], &bar["label"]),
        (&"Toolbar".into(), &"The post's page".into())
    );
    let buttons = ax_under(&t, "site-view.chrome", "Button");
    let names: Vec<&str> = buttons
        .iter()
        .filter_map(|(_, b)| b["label"].as_str())
        .collect();
    // ↻ is Stop while the page loads.
    for name in ["Back", "Forward", "Reload|Stop", "Open in default browser"] {
        let (_, b) = buttons
            .iter()
            .find(|(_, b)| name.split('|').any(|n| b["label"] == n))
            .unwrap_or_else(|| panic!("{name}: {names:?}"));
        // Nowhere to go back or forward to yet, so those offer no press.
        let can = !matches!(name, "Back" | "Forward");
        assert_eq!(ax_pressable(b), can, "{name}");
    }
    let shield = ax(&t, "site-view.shield");
    assert_eq!(shield["label"], "Content blocking");
    assert!(shield["toggled"].is_string(), "a toggle: {shield}");
}
