//! --- settings walk --- ⇥ on Settings reaches every control of the page,
//! not only the appearance rows (user testing before 0.36: about 88 of 95
//! couldn't be reached), in the order drawn, each scrolled into view; ⏎ or
//! space presses the one it's on, a field is given the keys, and one esc
//! closes the window.

use super::*;

use gpui_kit::Focusable as _;

use crate::prefs::LayoutPref;

fn setup_with_clips(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    cx.update(|cx| {
        gpui_kit::init(cx);
        super::super::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(CONNECTED),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
    });
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    // A blyg that offers its video clip settings (studio 0.81).
    fake.set_clip_settings(Some(blyg_core::video_clips::ClipSettings {
        mb: Some(25),
        max: Some(100),
        ceiling: Some(100),
    }));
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

/// What ⇥ is on: a row (`row WritingFont`), a control by its id, the
/// field (`field`), or nothing.
fn on(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, cx| {
        let v = view.read(cx);
        if let Some((r, _)) = &v.preview.cursor {
            return Some(format!("row {r:?}"));
        }
        let at = v.preview.walk.clone()?;
        let stop = crate::a11y_scroll::walk(window)
            .into_iter()
            .find(|s| s.at == at)?;
        Some(match stop.field {
            true => "field".to_string(),
            false => stop.name.to_string(),
        })
    })
}

/// ⇥ from where it is to the end of the page: what it was on, in order.
fn walk_to_the_end(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Vec<String> {
    let mut seen = Vec::new();
    for _ in 0..400 {
        keys(cx, "tab");
        match on(view, cx) {
            Some(n) => seen.push(n),
            None => return seen,
        }
    }
    panic!("⇥ never came to the end: {seen:?}");
}

/// ⇥ until it is on `name`.
fn tab_to(view: &Entity<MainView>, cx: &mut VisualTestContext, name: &str) {
    for _ in 0..400 {
        keys(cx, "tab");
        if on(view, cx).as_deref() == Some(name) {
            return;
        }
    }
    panic!("⇥ never reached {name}");
}

fn in_view(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    let (Some(b), Some(view)) = (
        cx.debug_bounds(selector),
        cx.debug_bounds("settings-scroll"),
    ) else {
        return false;
    };
    b.top() >= view.top() && b.bottom() <= view.bottom()
}

/// Every control of the page is a stop, once, in the order drawn: the
/// appearance rows first (a stop each), then LAYOUT, the capture key's
/// field, NOTIFICATIONS and VIDEO CLIPS among the rest. Past the last the
/// keys rest on the page, and ⇥ starts again at the top.
#[gpui_kit::test]
fn tab_reaches_every_control_of_settings(cx: &mut TestAppContext) {
    let (view, cx) = setup_with_clips(cx);
    let cx = &mut open_settings(cx);
    let seen = walk_to_the_end(&view, cx);
    assert_eq!(
        seen[..4],
        [
            "row WritingFont",
            "row UiFont",
            "row Size",
            "row UiSize"
        ],
        "{seen:?}"
    );
    for want in [
        "row Theme",
        "settings.layout-side",
        "settings.layout-stacked",
        "field",
        "settings.notifications-on",
        "clips.mb-49",
        "clips.max-1000",
    ] {
        assert!(seen.iter().any(|s| s == want), "no {want} in {seen:?}");
    }
    let mut once = seen.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), seen.len(), "each stop once: {seen:?}");
    let at = |n: &str| seen.iter().position(|s| s == n).unwrap();
    assert!(at("row Theme") < at("settings.layout-side"));
    assert!(at("settings.layout-side") < at("field"));
    assert!(at("field") < at("settings.notifications-on"));
    assert!(seen.len() > 40, "{} stops: {seen:?}", seen.len());
    keys(cx, "tab");
    assert_eq!(on(&view, cx).as_deref(), Some("row WritingFont"));
    // ⇧⇥ from the page's end is its last stop.
    let last = seen.last().cloned();
    keys(cx, "shift-tab");
    assert_eq!(on(&view, cx), None);
    keys(cx, "shift-tab");
    assert_eq!(on(&view, cx), last);
}

/// A stop below the fold is scrolled into view as ⇥ reaches it.
#[gpui_kit::test]
fn a_stop_below_the_fold_is_scrolled_into_view(cx: &mut TestAppContext) {
    let (view, cx) = setup_with_clips(cx);
    let cx = &mut open_settings(cx);
    assert!(!in_view(cx, "notifications-on"), "below the fold at first");
    tab_to(&view, cx, "settings.notifications-on");
    frame(cx);
    assert!(in_view(cx, "notifications-on"), "in view once ⇥ is on it");
    tab_to(&view, cx, "clips.mb-49");
    frame(cx);
    assert!(in_view(cx, "clips-mb-49"));
}

/// Space or ⏎ presses the control ⇥ is on.
#[gpui_kit::test]
fn space_presses_the_control_tab_is_on(cx: &mut TestAppContext) {
    let (view, cx) = setup_with_clips(cx);
    let cx = &mut open_settings(cx);
    let now = view.read_with(cx, |v, _| v.prefs.layout);
    let other = *LayoutPref::ALL.iter().find(|l| **l != now).unwrap();
    tab_to(&view, cx, &format!("settings.layout-{}", other.value()));
    keys(cx, "space");
    frame(cx);
    assert_eq!(view.read_with(cx, |v, _| v.prefs.layout), other);
    let back = now;
    tab_to(&view, cx, &format!("settings.layout-{}", back.value()));
    keys(cx, "enter");
    frame(cx);
    assert_eq!(view.read_with(cx, |v, _| v.prefs.layout), back);
}

/// The capture key's field: ⇥ gives it the keys, and ⇥ in it goes on to
/// the next stop, the keys back on the page.
#[gpui_kit::test]
fn tab_gives_the_field_the_keys_and_goes_on_from_it(cx: &mut TestAppContext) {
    let (view, cx) = setup_with_clips(cx);
    let cx = &mut open_settings(cx);
    tab_to(&view, cx, "field");
    let field_has_keys = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let v = view.read(cx);
            let s = v.settings.as_ref().unwrap();
            s.hotkey.read(cx).focus_handle(cx).is_focused(window)
        })
    };
    assert!(field_has_keys(cx), "the field has the keys");
    keys(cx, "tab");
    assert!(!field_has_keys(cx));
    let next = on(&view, cx).expect("a stop after the field");
    assert_ne!(next, "field");
    let page_has_keys = cx.update(|window, cx| {
        view.read(cx)
            .settings
            .as_ref()
            .is_some_and(|s| s.focus.is_focused(window))
    });
    assert!(page_has_keys, "the page has the keys again");
}

/// One esc closes Settings, as its bar says, wherever ⇥ is: on a row with
/// nothing being tried, or on a control.
#[gpui_kit::test]
fn one_esc_closes_settings(cx: &mut TestAppContext) {
    let (view, main) = setup_with_clips(cx);
    let cx = &mut open_settings(main);
    keys(cx, "tab");
    assert_eq!(on(&view, cx).as_deref(), Some("row WritingFont"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.settings.is_none()), "one esc");
    let cx = &mut open_settings(main);
    tab_to(&view, cx, "settings.layout-side");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.settings.is_none()));
}
