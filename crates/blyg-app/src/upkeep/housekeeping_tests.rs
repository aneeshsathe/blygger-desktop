//! --- quote refresh --- Settings › HOUSEKEEPING (studio 0.79's Settings →
//! Housekeeping): how often quote refresh runs and how many threads a run
//! may re-bake, saved on the blyg one key at a time, and hidden when the
//! blyg doesn't run it.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::quote_refresh::{QuoteRefreshSettings, Schedule};
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn setup(
    cx: &mut TestAppContext,
    served: bool,
) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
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
    fake.set_quote_refresh_served(served);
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

/// Settings, in its own window (HIG 02:T10): that window's context.
fn open_settings(cx: &mut VisualTestContext) -> VisualTestContext {
    cx.dispatch_action(crate::app::OpenSettings);
    crate::test_wait::settle_drawn(cx);
    crate::app::settings_window::test_cx(cx)
}

/// A chip is drawn (the page scrolls, so the test chooses as its click
/// handler does).
fn drawn(cx: &mut VisualTestContext, sel: &str) {
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    assert!(cx.debug_bounds(sel).is_some(), "{sel} is drawn");
}

fn stored(fake: &FakeBackend) -> QuoteRefreshSettings {
    Backend::quote_refresh_settings(fake).unwrap().unwrap()
}

/// Studio's five choices, in its order and words.
#[test]
fn how_often_offers_studios_five_choices() {
    let words: Vec<&str> = super::housekeeping::SCHEDULES
        .iter()
        .map(|(s, _)| s.label())
        .collect();
    assert_eq!(
        words,
        [
            "Run now only",
            "Every hour",
            "Every 6 hours",
            "Daily at 07:00",
            "Mondays at 07:00"
        ]
    );
    assert_eq!(
        super::housekeeping::SCHEDULES.map(|(s, _)| s),
        Schedule::ALL
    );
}

/// The row reads the blyg's two settings; a choice saves that key only.
#[gpui_kit::test]
fn housekeeping_saves_one_setting_at_a_time(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx, true);
    let cx = &mut open_settings(cx);
    assert!(cx.debug_bounds("settings-row-HOUSEKEEPING").is_some());
    let read = view.read_with(cx, |v, _| v.upkeep.housekeeping.ready().copied());
    assert_eq!(
        read,
        Some(QuoteRefreshSettings {
            schedule: Some(Schedule::Daily),
            limit: Some(25),
        })
    );
    drawn(cx, "qr-schedule-weekly");
    view.update(cx, |v, cx| {
        v.housekeeping_choose_schedule(Schedule::Weekly, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        stored(&fake),
        QuoteRefreshSettings {
            schedule: Some(Schedule::Weekly),
            limit: Some(25),
        }
    );
    drawn(cx, "qr-limit-100");
    view.update(cx, |v, cx| v.housekeeping_choose_limit(100, cx));
    cx.run_until_parked();
    assert_eq!(
        stored(&fake),
        QuoteRefreshSettings {
            schedule: Some(Schedule::Weekly),
            limit: Some(100),
        }
    );
    let shown = view.read_with(cx, |v, _| v.upkeep.housekeeping.ready().copied());
    assert_eq!(shown.and_then(|s| s.limit), Some(100));
}

/// A blyg without quote refresh: no row at all.
#[gpui_kit::test]
fn housekeeping_hides_when_the_blyg_doesnt_run_it(cx: &mut TestAppContext) {
    let (_view, _fake, cx) = setup(cx, false);
    let cx = &mut open_settings(cx);
    assert!(cx.debug_bounds("settings-page").is_some());
    assert!(cx.debug_bounds("settings-row-HOUSEKEEPING").is_none());
}
