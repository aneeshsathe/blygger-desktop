//! --- studio theme --- The studio's own palette in Blyg › Site… ›
//! Appearance, after the public theme, as the studio's Settings has it
//! (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/settings.tsx:1925-1965`): "Same as public", Auto, each preset
//! and the custom palette. Shown only where the blyg reports
//! `studioTheme`; a click chooses one, and Save sends that key alone.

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

fn open_appearance(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    // Tall enough that the whole section is on screen: a click lands only
    // on what is drawn in the window.
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1400.), gpui_kit::px(2400.)));
    cx.dispatch_action(ShowSite);
    settle(cx);
    view.update(cx, |v, cx| {
        let s = v.site.sheet.as_mut().expect("the sheet");
        assert_eq!(s.load, Load::Ready);
        s.section = Section::Appearance;
        cx.notify();
    });
    settle(cx);
}

/// Scroll the sheet's section until `selector` is inside it: a click
/// lands only on what is drawn there.
fn scroll_to(cx: &mut VisualTestContext, selector: &'static str) {
    for _ in 0..60 {
        let b = crate::test_wait::still(cx, selector);
        let section = cx.debug_bounds("site-section").expect("the section");
        if b.bottom() <= section.bottom() && b.top() >= section.top() {
            return;
        }
        cx.simulate_event(gpui_kit::ScrollEvent {
            position: section.center(),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                gpui_kit::px(0.),
                gpui_kit::px(-120.),
            )),
            ..Default::default()
        });
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    panic!("couldn't scroll {selector} into the section");
}

/// The sample blyg reports `studioTheme` as a studio defaults it: empty,
/// the public theme.
#[test]
fn the_sample_blyg_wears_the_public_theme_in_its_studio() {
    let fake = FakeBackend::with_timing(Timing::instant());
    assert_eq!(
        fake.site_config().unwrap().studio_theme.as_deref(),
        Some("")
    );
}

#[gpui_kit::test]
fn choosing_a_studio_theme_saves_studio_theme_alone(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open_appearance(&view, cx);
    for sel in [
        "site-studio-theme-same",
        "site-studio-theme-auto",
        "site-studio-theme-paper",
        "site-studio-theme-nord",
    ] {
        assert!(cx.debug_bounds(sel).is_some(), "{sel}");
    }
    scroll_to(cx, "site-studio-theme-nord");
    let b = crate::test_wait::still(cx, "site-studio-theme-nord");
    cx.simulate_click(b.center(), Modifiers::none());
    settle(cx);
    view.update_in(cx, |v, window, cx| {
        let s = v.site.sheet.as_ref().unwrap();
        assert_eq!(s.form.studio_theme.as_deref(), Some("nord"));
        assert_eq!(s.form.theme, s.base.theme, "the public theme is untouched");
        assert_eq!(
            s.form.patch(&s.base).keys().collect::<Vec<_>>(),
            ["studioTheme"],
            "a write names only what changed"
        );
        v.save_site(window, cx);
    });
    settle(cx);
    let saved = fake.site_config().unwrap();
    assert_eq!(saved.studio_theme.as_deref(), Some("nord"));
    assert_eq!(saved.theme.as_deref(), Some("auto"));
}

/// A blyg that doesn't report it (a studio before 0.72): no choice.
#[gpui_kit::test]
fn an_unreported_studio_theme_shows_no_choice(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx);
    open_appearance(&view, cx);
    view.update(cx, |v, cx| v.site_edit(cx, |s| s.form.studio_theme = None));
    settle(cx);
    assert!(cx.debug_bounds("site-studio-theme-same").is_none());
    assert!(cx.debug_bounds("site-studio-theme-nord").is_none());
}

/// 0.39 user test: the hint says which studio (the blyg's web one, in a
/// browser, not Burrow), and how to get a palette of your own.
#[test]
fn the_hint_names_the_web_studio_and_how_to_make_a_palette() {
    let hint = super::super::studio_theme::hint();
    assert!(
        hint.contains("your blyg's web studio and its reader (in a browser)"),
        "{hint}"
    );
    assert!(!hint.starts_with("This studio"), "{hint}");
    assert!(hint.contains("under Public theme"), "{hint}");
}
