//! Opening the panel: GPUI opens a window on the event loop's next turn,
//! so whatever arrives while it opens ("Capture in Burrow" selections, a
//! second hotkey press) waits for that one panel instead of being lost or
//! opening another.

use std::sync::Arc;

use blyg_core::{Backend, ConfigStore};
use gpui_kit::{App, TestAppContext};

use super::{CaptureGlobal, CaptureView};
use crate::capture_service::with_capture;
use crate::fake::{FakeBackend, Timing};
use crate::hig_visual_tests::text_scale_tests::writing_holds;
use crate::prefs::Prefs;
use crate::type_scale::UiScale;

fn setup(cx: &mut TestAppContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory("").config());
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let backend: Arc<dyn Backend> = fake;
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        super::headless_tests::init_without_hotkey(backend, &prefs, cx);
    });
}

/// Every open capture panel.
fn panels(cx: &mut TestAppContext) -> Vec<gpui_kit::WindowHandle<CaptureView>> {
    cx.update(|cx| {
        cx.windows()
            .into_iter()
            .filter_map(|w| w.downcast::<CaptureView>())
            .collect()
    })
}

fn text(cx: &mut TestAppContext) -> String {
    let panel = cx
        .update(|cx| cx.global::<CaptureGlobal>().window)
        .expect("the panel is open");
    panel
        .update(cx, |v, _, cx| v.editor.read(cx).value().to_string())
        .expect("the panel is alive")
}

#[gpui_kit::test]
fn a_quote_sent_to_a_closed_panel_lands_in_it(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx| super::open_with("> the tide came in", cx));
    cx.run_until_parked();
    assert_eq!(panels(cx).len(), 1);
    assert_eq!(text(cx), with_capture("", "> the tide came in"));
}

#[gpui_kit::test]
fn two_quotes_in_one_turn_open_one_panel_holding_both(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(|cx: &mut App| {
        super::open_with("> first", cx);
        super::open_with("> second", cx);
    });
    cx.run_until_parked();
    assert_eq!(panels(cx).len(), 1, "one panel");
    assert_eq!(
        text(cx),
        with_capture(&with_capture("", "> first"), "> second")
    );
}

/// HIG 01:A17: the panel opens at the prefs' interface text size, follows it
/// while it is open, and its writing text keeps its own.
#[gpui_kit::test]
fn the_panel_follows_the_interfaces_text_size(cx: &mut TestAppContext) {
    use gpui_kit::{VisualTestContext, px};
    setup(cx);
    let mut prefs = cx.update(|cx| cx.global::<CaptureGlobal>().prefs.clone());
    prefs.ui_scale = UiScale::from_percent(150.);
    cx.update(|cx| super::prefs_changed(&prefs, cx));
    cx.update(super::open);
    cx.run_until_parked();
    let panel = panels(cx)[0];
    let editor = panel.update(cx, |v, _, _| v.editor.clone()).expect("open");
    let cx = &mut VisualTestContext::from_window(panel.into(), cx);
    assert_eq!(cx.update(|window, _| window.rem_size()), px(24.));
    let follow = |scale, cx: &mut VisualTestContext| {
        prefs.ui_scale = scale;
        // From the app: the main window hands the prefs on, not the panel.
        let app: &mut TestAppContext = cx;
        app.update(|cx| super::prefs_changed(&prefs, cx));
    };
    // 19 pt at 1.5, rounded.
    writing_holds(&editor, 29., follow, cx);
}
