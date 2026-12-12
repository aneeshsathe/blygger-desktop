//! --- settings 0.78 --- Studio 0.78's `socialAvatar` (Profile, right
//! after the avatar) and `linksBlogroll` (Links, after the OPML file) in
//! Blyg › Site…: shown only where the blyg reports them, a click switches
//! one, and Save sends that key alone.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};

use super::super::{Load, Section, ShowSite};
use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle;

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

fn open_at(section: Section, view: &Entity<MainView>, cx: &mut VisualTestContext) {
    // Tall enough that the whole section is on screen: a click lands only
    // on what is drawn in the window.
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1400.), gpui_kit::px(2400.)));
    cx.dispatch_action(ShowSite);
    settle(cx);
    view.update(cx, |v, cx| {
        let s = v.site.sheet.as_mut().expect("the sheet");
        assert_eq!(s.load, Load::Ready);
        s.section = section;
        cx.notify();
    });
    settle(cx);
}

/// The sample blyg reports both, as studio 0.78 defaults them.
#[test]
fn the_sample_blyg_reports_both_as_studio_defaults_them() {
    let fake = FakeBackend::with_timing(Timing::instant());
    let c = fake.site_config().unwrap();
    assert_eq!(c.social_avatar, Some(true), "socialAvatar defaults on");
    assert_eq!(c.links_blogroll, Some(false), "linksBlogroll defaults off");
}

#[gpui_kit::test]
fn the_avatar_toggle_switches_and_saves_alone(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open_at(Section::Profile, &view, cx);
    assert!(
        cx.debug_bounds("site-social-avatar").is_some(),
        "the avatar toggle under the avatar"
    );
    // Once the sheet has slid in and the row is scrolled to.
    crate::app::toolbar::tests::scroll_into_view(cx, "site-social-avatar");
    let b = crate::test_wait::still(cx, "site-social-avatar");
    cx.simulate_click(b.center(), Modifiers::none());
    settle(cx);
    view.update_in(cx, |v, window, cx| {
        let s = v.site.sheet.as_ref().unwrap();
        assert_eq!(s.form.social_avatar, Some(false));
        let patch = s.form.patch(&s.base);
        assert_eq!(
            patch.keys().collect::<Vec<_>>(),
            ["socialAvatar"],
            "a write names only what changed"
        );
        v.save_site(window, cx);
    });
    settle(cx);
    assert_eq!(fake.site_config().unwrap().social_avatar, Some(false));
}

#[gpui_kit::test]
fn the_blogroll_toggle_switches_and_saves_alone(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open_at(Section::Links, &view, cx);
    assert!(
        cx.debug_bounds("site-links-blogroll").is_some(),
        "the blogroll toggle in Links"
    );
    // Once the sheet has slid in and the row is scrolled to.
    crate::app::toolbar::tests::scroll_into_view(cx, "site-links-blogroll");
    let b = crate::test_wait::still(cx, "site-links-blogroll");
    cx.simulate_click(b.center(), Modifiers::none());
    settle(cx);
    view.update_in(cx, |v, window, cx| {
        let s = v.site.sheet.as_ref().unwrap();
        assert_eq!(s.form.links_blogroll, Some(true));
        assert_eq!(
            s.form.patch(&s.base).keys().collect::<Vec<_>>(),
            ["linksBlogroll"]
        );
        v.save_site(window, cx);
    });
    settle(cx);
    assert_eq!(fake.site_config().unwrap().links_blogroll, Some(true));
}

/// A blyg that doesn't report them (a studio before 0.78): no toggle.
#[gpui_kit::test]
fn unreported_keys_show_no_toggle(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx);
    open_at(Section::Profile, &view, cx);
    view.update(cx, |v, cx| {
        v.site_edit(cx, |s| {
            s.form.social_avatar = None;
            s.form.links_blogroll = None;
        })
    });
    settle(cx);
    assert!(cx.debug_bounds("site-social-avatar").is_none());
    view.update(cx, |v, cx| v.site_edit(cx, |s| s.section = Section::Links));
    settle(cx);
    assert!(cx.debug_bounds("site-links-blogroll").is_none());
}
