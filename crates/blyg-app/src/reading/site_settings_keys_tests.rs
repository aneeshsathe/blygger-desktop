//! User test 0.38.0: Site Settings from the keyboard and to a screen
//! reader. ⇥ reaches Writing's and Mode's radios (each group one stop, its
//! arrows choose) as well as the fields, ⇥ leaves the links field, and a
//! radio's hint is its description.
//!
//! Red before: ⇥ passed over both groups, typed spaces in the links field,
//! and a hint was read as a second line of the radio's name.
//!
//! The focus is read as a screen reader reads it (`gpui_focus`), so this is
//! left out of a `--release` run.
#![cfg(debug_assertions)]

use blyg_core::{PickerTyping, Visibility};
use gpui_kit::{Entity, Focusable as _, SharedString, TestAppContext, VisualTestContext};

use super::site_settings::{MODES, PICKER_TYPING};
use super::{Load, RSheet};
use crate::a11y_support_tests::*;
use crate::app::MainView;
use crate::test_wait::settle_drawn as settle;

fn open(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    let (view, cx) = ax_main_window(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1400.), gpui_kit::px(1600.)));
    cx.dispatch_action(super::SiteSettings);
    settle(cx);
    settle(cx);
    assert!(view.read_with(cx, |v, _| matches!(
        v.reading.sheet,
        Some(RSheet::Site {
            load: Load::Ready(_),
            ..
        })
    )));
    (view, cx)
}

fn id(s: &str) -> String {
    format!(
        "{:?}",
        gpui_kit::ElementId::from(SharedString::from(s.to_string()))
    )
}

fn focused(cx: &mut VisualTestContext) -> String {
    let t = ax_tree(cx);
    t["gpui_focus"]
        .as_str()
        .map(|k| ax_element_id(&t, k))
        .unwrap_or_default()
}

fn tab_to(cx: &mut VisualTestContext, want: &str) -> Vec<String> {
    let mut seen = Vec::new();
    for _ in 0..30 {
        let f = focused(cx);
        if f == id(want) {
            return seen;
        }
        seen.push(f);
        cx.simulate_keystrokes("tab");
        settle(cx);
    }
    panic!("⇥ never reached {want}: {seen:?}");
}

fn loaded<T>(
    view: &Entity<MainView>,
    cx: &mut VisualTestContext,
    f: impl Fn(&blyg_core::Settings) -> T,
) -> T {
    view.read_with(cx, |v, _| match &v.reading.sheet {
        Some(RSheet::Site {
            load: Load::Ready(s),
            ..
        }) => f(s),
        _ => panic!("the sheet"),
    })
}

/// B3: ⇥ reaches the chosen radio of Writing and of Mode, one stop each;
/// the arrows choose, and the keys go with the choice.
#[gpui_kit::test]
fn tab_reaches_the_radio_groups_and_the_arrows_choose(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let now = loaded(&view, cx, |s| s.picker_typing).expect("reported");
    let picker = format!("blyg-settings.picker-{}", now.as_str());
    let seen = tab_to(cx, &picker);
    let others: Vec<String> = PICKER_TYPING
        .iter()
        .filter(|(t, _, _)| *t != now)
        .map(|(t, _, _)| id(&format!("blyg-settings.picker-{}", t.as_str())))
        .collect();
    assert!(
        !seen.iter().any(|s| others.contains(s)),
        "one stop: {seen:?}"
    );
    cx.simulate_keystrokes("down");
    settle(cx);
    let next = loaded(&view, cx, |s| s.picker_typing).expect("reported");
    assert_ne!(next, now);
    assert_eq!(
        focused(cx),
        id(&format!("blyg-settings.picker-{}", next.as_str()))
    );
    assert!(matches!(
        next,
        PickerTyping::Auto | PickerTyping::Editor | PickerTyping::Panel
    ));

    let mode = loaded(&view, cx, |s| s.default_visibility).expect("reported");
    tab_to(cx, &format!("blyg-settings.mode-{}", mode.as_str()));
    cx.simulate_keystrokes("down");
    settle(cx);
    let flipped = loaded(&view, cx, |s| s.default_visibility);
    assert_eq!(
        flipped,
        Some(match mode {
            Visibility::Private => Visibility::Public,
            _ => Visibility::Private,
        })
    );
}

/// I1: ⇥ leaves the links field, typing nothing.
#[gpui_kit::test]
fn tab_leaves_the_links_field(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let text = view.update_in(cx, |v, window, cx| {
        let Some(RSheet::Site { links, .. }) = &v.reading.sheet else {
            panic!("the sheet");
        };
        links.update(cx, |st, cx| st.focus(window, cx));
        links.read(cx).value().to_string()
    });
    settle(cx);
    cx.simulate_keystrokes("tab");
    settle(cx);
    let (value, still) = view.update_in(cx, |v, window, cx| {
        let Some(RSheet::Site { links, .. }) = &v.reading.sheet else {
            panic!("the sheet");
        };
        let l = links.read(cx);
        (l.value().to_string(), l.focus_handle(cx).is_focused(window))
    });
    assert_eq!(value, text, "nothing typed");
    assert!(!still, "the keys moved on");
}

/// I4: a radio's hint is its description.
#[gpui_kit::test]
fn a_radios_hint_is_its_description(cx: &mut TestAppContext) {
    let (_view, cx) = open(cx);
    let t = ax_tree(cx);
    for (v, _, hint) in MODES {
        let a = ax(
            &t,
            SharedString::from(format!("blyg-settings.mode-{}", v.as_str())),
        );
        assert_eq!(a["description"], hint, "{a}");
    }
    for (p, _, hint) in PICKER_TYPING {
        let a = ax(
            &t,
            SharedString::from(format!("blyg-settings.picker-{}", p.as_str())),
        );
        assert_eq!(a["description"], hint, "{a}");
    }
}
