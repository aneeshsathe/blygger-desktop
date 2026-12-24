//! --- video clips --- Settings › VIDEO CLIPS (studio 0.81-0.82): the
//! largest clip and how many the blyg holds, saved one key at a time; the
//! blyg's own ceiling is only shown. Hidden on a blyg without clips.

use blyg_core::Backend;
use blyg_core::video_clips::ClipSettings;

use crate::app::trails_tests::setup;

/// Settings, in its own window (HIG 02:T10): that window's context.
fn open_settings(cx: &mut gpui_kit::VisualTestContext) -> gpui_kit::VisualTestContext {
    cx.dispatch_action(crate::app::OpenSettings);
    crate::test_wait::settle_drawn(cx);
    crate::app::settings_window::test_cx(cx)
}

fn stored(fake: &crate::fake::FakeBackend) -> ClipSettings {
    Backend::video_clip_settings(fake).unwrap().unwrap()
}

#[gpui_kit::test]
fn clip_settings_are_saved_one_key_at_a_time(cx: &mut gpui_kit::TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.set_clip_settings(Some(ClipSettings {
        mb: Some(7),
        max: Some(100),
        ceiling: Some(20),
    }));
    let cx = &mut open_settings(cx);
    assert!(
        cx.debug_bounds("clips-mb-7").is_some(),
        "the size row is drawn"
    );
    // Over the blyg's ceiling: not offered.
    assert!(cx.debug_bounds("clips-mb-49").is_none());
    assert!(view.read_with(cx, |v, _| {
        v.render_clip_note().is_some_and(|n| n.contains("20 MB"))
    }));
    view.update(cx, |v, cx| v.clips_choose_mb(15, cx));
    crate::test_wait::settle(cx);
    assert_eq!(
        stored(&fake),
        ClipSettings {
            mb: Some(15),
            max: Some(100),
            ceiling: Some(20)
        }
    );
    view.update(cx, |v, cx| v.clips_choose_max(0, cx));
    crate::test_wait::settle(cx);
    assert_eq!(stored(&fake).max, Some(0), "turned off");
    assert_eq!(stored(&fake).mb, Some(15), "the other key kept");
}

#[gpui_kit::test]
fn no_clip_settings_without_clips(cx: &mut gpui_kit::TestAppContext) {
    let (_view, fake, cx) = setup(cx);
    fake.set_clip_settings(None);
    let cx = &mut open_settings(cx);
    assert!(cx.debug_bounds("clips-mb-7").is_none());
}
