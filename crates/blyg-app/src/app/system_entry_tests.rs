//! The main window's side of HIG plan 04's ways in, in a headless window:
//! a `blygger://` route opens a panel and writes nothing (04:T3), Share…
//! and Print… are offered only when they can act (04:T4, T6), their keys
//! and menu items, and Settings › Notifications (04:T5).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, LocalId, Status};
use gpui_kit::{Action, Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext};
use tempfile::TempDir;

use super::system_entry::{Print, Share};
use crate::app::MainView;
use crate::app::reading::View;
use crate::app::studio::webview::{FactoryGlobal, PreviewSurface};
use crate::connection::{Connection, SwitchBackend};
use crate::deeplink::Route;
use crate::fake::{FakeBackend, Timing};
use crate::platform_text::Platform;
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

/// A published sample post, and a draft (`trails_tests`' own).
const PUBLISHED: &str = "01J9M2A";
const DRAFT: &str = "01J9QK3";

/// A preview that only counts its prints.
struct Stub(Rc<RefCell<usize>>);

impl PreviewSurface for Stub {
    fn set_frame(&mut self, _: Bounds<Pixels>) {}
    fn set_visible(&mut self, _: bool) {}
    fn load(&mut self, _: &str) {}
    fn eval(&mut self, _: &str) {}
    fn focus_parent(&mut self) {}
    fn set_dark(&mut self, _: bool) {}
    fn print(&mut self) -> bool {
        *self.0.borrow_mut() += 1;
        true
    }
}

struct Setup<'a> {
    view: Entity<MainView>,
    fake: Arc<FakeBackend>,
    prints: Rc<RefCell<usize>>,
    _dir: TempDir,
    cx: &'a mut VisualTestContext,
}

fn setup(cx: &mut TestAppContext) -> Setup<'_> {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let backend: Arc<dyn Backend> = fake.clone();
    let prints = Rc::new(RefCell::new(0));
    let p2 = prints.clone();
    let dir = tempfile::tempdir().expect("a data folder");
    let data_dir = dir.path().to_path_buf();
    let b2 = backend.clone();
    cx.update(move |cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(CONNECTED),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
        cx.set_global(Connection {
            switch: SwitchBackend::new(b2, crate::connection::Mode::Fake),
            data_dir,
            verify: crate::connection::fake_verifier,
        });
        cx.set_global(FactoryGlobal(Rc::new(move |_, _| {
            Ok(Box::new(Stub(p2.clone())) as Box<dyn PreviewSurface>)
        })));
        crate::notify_sink::init(cx);
    });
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
    Setup {
        view,
        fake,
        prints,
        _dir: dir,
        cx,
    }
}

fn redraw(cx: &mut VisualTestContext) {
    crate::test_wait::settle(cx);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

fn open(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| v.open(&LocalId(id.into()), window, cx));
    redraw(cx);
}

fn follow(view: &Entity<MainView>, route: Route, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| v.follow_route(route, window, cx));
    redraw(cx);
}

fn offers(action: &dyn Action, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.is_action_available(action, cx))
}

/// Everything the blyg holds, to see that a route wrote nothing.
fn held(fake: &FakeBackend) -> Vec<(LocalId, Status, String)> {
    let mut v: Vec<_> = fake
        .items()
        .into_iter()
        .map(|i| (i.local_id, i.status, i.content_md))
        .collect();
    v.sort_by(|a, b| a.0.0.cmp(&b.0.0));
    v
}

/// 04:T3: each route opens its panel, and none writes anything.
#[gpui_kit::test]
fn a_route_opens_its_panel_and_writes_nothing(cx: &mut TestAppContext) {
    let Setup { view, fake, cx, .. } = setup(cx);
    let before = held(&fake);
    let server_id = fake
        .items()
        .into_iter()
        .find(|i| i.local_id.0 == PUBLISHED)
        .and_then(|i| i.server_id)
        .expect("the published sample post has a server id")
        .0;

    follow(&view, Route::Reading, cx);
    assert_eq!(view.read_with(cx, |v, _| v.reading.view), View::Reading);
    // Asked again, it stays (a menu's toggle would go back to Posts).
    follow(&view, Route::Reading, cx);
    assert_eq!(view.read_with(cx, |v, _| v.reading.view), View::Reading);

    follow(&view, Route::Open(server_id.to_ascii_lowercase()), cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.reading.view, View::Posts);
        assert_eq!(
            v.current.as_ref().map(|i| i.local_id.0.as_str()),
            Some(PUBLISHED)
        );
    });

    follow(&view, Route::Open("01NOTHERE".into()), cx);
    view.read_with(cx, |v, _| {
        assert_eq!(
            v.current.as_ref().map(|i| i.local_id.0.as_str()),
            Some(PUBLISHED),
            "an unknown post opens nothing"
        );
    });

    follow(&view, Route::New, cx);
    assert!(
        view.read_with(cx, |v, _| v.new_post.is_some()),
        "a new post"
    );

    assert_eq!(held(&fake), before, "no route wrote anything");
}

/// 04:T4: Share… is offered for a published post, not for a draft.
#[gpui_kit::test]
fn share_is_offered_only_for_a_published_post(cx: &mut TestAppContext) {
    let Setup { view, cx, .. } = setup(cx);
    open(&view, PUBLISHED, cx);
    assert!(offers(&Share, cx), "a published post can be shared");
    let items = view.read_with(cx, |v, _| v.share_items()).expect("items");
    assert!(items.url.starts_with("https://"), "{items:?}");
    open(&view, DRAFT, cx);
    assert!(!offers(&Share, cx), "a draft has no public address");
}

/// 04:T6: Print… is offered while the preview shows, and prints it.
#[gpui_kit::test]
fn print_is_offered_only_while_the_preview_shows(cx: &mut TestAppContext) {
    let Setup {
        view, prints, cx, ..
    } = setup(cx);
    open(&view, PUBLISHED, cx);
    assert!(!offers(&Print, cx), "no preview yet: dimmed");
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-2"));
    redraw(cx);
    assert!(offers(&Print, cx), "the preview shows");
    cx.dispatch_action(Print);
    cx.run_until_parked();
    assert_eq!(*prints.borrow(), 1, "the preview printed");
}

/// The keys: ⌘P is Print… in File (the HIG's), Ctrl+P on Windows, where
/// the palette keeps Ctrl+Shift+P; Share… is in Post with no key.
#[test]
fn print_and_share_have_their_menu_items_and_keys() {
    let row = |p: Platform, action: &str| {
        crate::keymap::table_for(p)
            .into_iter()
            .find(|k| k.action == action)
            .map(|k| (k.key.to_string(), k.menu))
    };
    assert_eq!(
        row(Platform::Mac, "Print"),
        Some(("cmd-p".to_string(), Some("File › Print…")))
    );
    assert_eq!(
        row(Platform::Windows, "Print"),
        Some(("ctrl-p".to_string(), Some("File › Print…")))
    );
    assert_eq!(
        row(Platform::Windows, "ShowPalette").map(|r| r.0),
        Some("ctrl-shift-p".to_string())
    );
    assert_eq!(
        row(Platform::Mac, "Share"),
        Some((String::new(), Some("Post › Share…")))
    );
    for p in [Platform::Mac, Platform::Windows] {
        let listed = crate::menu_bar::list(p);
        assert!(listed.contains("Print…"), "{p:?}: {listed}");
        assert!(listed.contains("Share…"), "{p:?}: {listed}");
    }
}

/// 04:T5: the Settings row turns notifications on and off, and keeps it.
#[gpui_kit::test]
fn settings_turns_notifications_on_and_off(cx: &mut TestAppContext) {
    let Setup { cx, _dir, .. } = setup(cx);
    assert!(!cx.update(|_, cx| crate::notify_sink::opted_in(cx)), "off");
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
    redraw(cx);
    // Settings is its own window (HIG 02:T10): its rows are drawn there.
    let mut scx = crate::app::settings_window::test_cx(cx);
    crate::app::toolbar::tests::scroll_into_view(&mut scx, "notifications-on");
    let on = scx.debug_bounds("notifications-on").expect("the row");
    scx.simulate_click(on.center(), Modifiers::none());
    scx.run_until_parked();
    assert!(cx.update(|_, cx| crate::notify_sink::opted_in(cx)));
    assert!(kept(cx), "kept in the config file");
    let off = scx.debug_bounds("notifications-off").expect("the row");
    scx.simulate_click(off.center(), Modifiers::none());
    scx.run_until_parked();
    assert!(!cx.update(|_, cx| crate::notify_sink::opted_in(cx)));
    assert!(!kept(cx));
}

/// The config file says notifications are on.
fn kept(cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| crate::settings::get(cx).store.config().notifications())
}

#[gpui_kit::test]
fn the_config_file_turns_notifications_on_and_a_reload_follows_it(cx: &mut TestAppContext) {
    let Setup { cx, .. } = setup(cx);
    assert!(!cx.update(|_, cx| crate::notify_sink::opted_in(cx)), "off");
    // Written by hand, then File › Reload Config.
    cx.update(|_, cx| {
        let on = blyg_core::config::edit::Change::Set("true".into());
        crate::settings::write(&[("notifications", on)], cx).unwrap();
        crate::notify_sink::config_changed(cx);
    });
    assert!(cx.update(|_, cx| crate::notify_sink::opted_in(cx)));
    cx.update(|_, cx| {
        let off = blyg_core::config::edit::Change::Set("false".into());
        crate::settings::write(&[("notifications", off)], cx).unwrap();
        crate::notify_sink::config_changed(cx);
    });
    assert!(!cx.update(|_, cx| crate::notify_sink::opted_in(cx)));
}
