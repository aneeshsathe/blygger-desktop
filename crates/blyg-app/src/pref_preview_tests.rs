//! --- preview --- Trying themes, fonts and sizes before keeping them, in a
//! headless window with real keystrokes and pointer moves: Settings' rows
//! (keys, hover, click), the command palette's theme and font rows, and the
//! light and dark slots. Nothing is written while trying; ⏎ or a click
//! writes the key; esc and leaving put the kept value back.

use std::sync::Arc;
use std::time::Duration;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};

use super::MainView;
use super::pref_preview::{Pick, Row};
use crate::app::toolbar::tests::scroll_into_view;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::still as settled_bounds;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn setup<'a>(
    cx: &'a mut TestAppContext,
    extra: &str,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    let config = format!("{CONNECTED}{extra}");
    let prefs = Prefs::from_config(ConfigStore::in_memory(&config).config());
    cx.update(|cx| {
        gpui_kit::init(cx);
        super::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(&config),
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
    cx.run_until_parked();
    (view, cx)
}

fn frame(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

fn keys(cx: &mut VisualTestContext, k: &str) {
    cx.simulate_keystrokes(&crate::keymap::keys(k));
    cx.run_until_parked();
    frame(cx);
}

fn config_text(cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| {
        crate::settings::get(cx)
            .store
            .text()
            .unwrap_or_default()
            .to_string()
    })
}

/// ⌘, and the Settings window it opens (HIG 02:T10): its context, to read
/// and press what Settings draws.
fn open_settings(cx: &mut VisualTestContext) -> VisualTestContext {
    keys(cx, "cmd-,");
    for _ in 0..3 {
        cx.executor().advance_clock(Duration::from_millis(150));
        frame(cx);
    }
    let mut scx = crate::app::settings_window::test_cx(cx);
    for _ in 0..3 {
        scx.executor().advance_clock(Duration::from_millis(150));
        frame(&mut scx);
    }
    scx
}

/// ⇥ (⇧⇥, `back`) until Settings' keyboard cursor is on `row`.
fn tab_to_row(view: &Entity<MainView>, cx: &mut VisualTestContext, row: Row, back: bool) {
    for _ in 0..200 {
        if view.read_with(cx, |v, _| v.preview.cursor.as_ref().map(|c| c.0)) == Some(row) {
            return;
        }
        keys(cx, if back { "shift-tab" } else { "tab" });
    }
    panic!("⇥ never reached {row:?}");
}

/// Past the hover dwell.
fn dwell(cx: &mut VisualTestContext) {
    cx.executor()
        .advance_clock(super::pref_preview::HOVER_DWELL * 2);
    frame(cx);
}

/// (shown theme, prefs.theme, kept theme, previewing?)
fn theme_state(
    view: &Entity<MainView>,
    cx: &mut VisualTestContext,
) -> (String, String, String, bool) {
    view.read_with(cx, |v, _| {
        (
            v.theme.id.clone(),
            v.prefs.theme.clone(),
            v.committed_prefs().theme.clone(),
            v.preview.active.is_some(),
        )
    })
}

#[gpui_kit::test]
fn settings_arrows_try_themes_and_enter_keeps_one(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "theme = light\n");
    let cx = &mut open_settings(cx);
    let before = config_text(cx);
    // ⇥ walks the page: writing font, interface font, their sizes, the
    // theme's slot, theme.
    tab_to_row(&view, cx, Row::Theme, false);
    view.read_with(cx, |v, _| {
        assert_eq!(
            v.preview.cursor,
            Some((
                Row::Theme,
                Pick::Theme {
                    dark: false,
                    id: Some("light".into())
                }
            ))
        );
        assert!(v.preview.active.is_none(), "landing on a row tries nothing");
    });
    // → tries the next theme on the whole window, writing nothing.
    keys(cx, "right");
    assert_eq!(
        theme_state(&view, cx),
        ("dark".into(), "dark".into(), "light".into(), true)
    );
    keys(cx, "right");
    assert_eq!(theme_state(&view, cx).0, "mac-light");
    assert!(
        cx.debug_bounds("settings-specimen").is_some(),
        "the specimen is drawn"
    );
    assert_eq!(config_text(cx), before, "trying writes nothing");
    // esc puts the kept theme back, and the cursor on it.
    keys(cx, "escape");
    assert_eq!(
        theme_state(&view, cx),
        ("light".into(), "light".into(), "light".into(), false)
    );
    view.read_with(cx, |v, _| {
        assert!(matches!(&v.preview.cursor, Some((Row::Theme, Pick::Theme { id: Some(id), .. })) if id == "light"));
        assert!(v.settings.is_some(), "esc while trying doesn't close Settings");
    });
    assert_eq!(config_text(cx), before);
    // ⏎ keeps the one being tried and writes it.
    keys(cx, "right");
    keys(cx, "right");
    keys(cx, "enter");
    assert_eq!(
        theme_state(&view, cx),
        (
            "mac-light".into(),
            "mac-light".into(),
            "mac-light".into(),
            false
        )
    );
    assert!(
        config_text(cx).ends_with("theme = mac-light\n"),
        "{}",
        config_text(cx)
    );
    // esc with nothing being tried closes Settings, as its bar says. Its
    // window closes with it: no frame of it to draw.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    view.read_with(cx, |v, _| assert!(v.settings.is_none()));
}

#[gpui_kit::test]
fn fonts_and_size_are_tried_and_put_back_on_leaving(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "");
    let before = config_text(cx);
    let scx = &mut open_settings(cx);
    let kept_writing = view.read_with(scx, |v, _| v.prefs.writing().label);
    keys(scx, "tab");
    keys(scx, "right");
    let tried = view.read_with(scx, |v, _| v.prefs.writing().label);
    assert_ne!(tried, kept_writing, "→ tries the next writing font");
    view.read_with(scx, |v, _| {
        assert_eq!(v.committed_prefs().writing().label, kept_writing);
    });
    // Leaving the row puts it back.
    keys(scx, "tab");
    view.read_with(scx, |v, _| {
        assert_eq!(v.prefs.writing().label, kept_writing);
        assert!(v.preview.active.is_none());
    });
    // The interface font, the same way.
    keys(scx, "down");
    let kept_ui = view.read_with(scx, |v, _| v.committed_prefs().ui().label);
    view.read_with(scx, |v, _| assert_ne!(v.prefs.ui().label, kept_ui));
    // Size: → is a point bigger, tried.
    keys(scx, "tab");
    keys(scx, "right");
    keys(scx, "right");
    view.read_with(scx, |v, _| {
        assert_eq!(v.prefs.font_size, crate::prefs::DEFAULT_SIZE + 2.);
        assert_eq!(v.committed_prefs().font_size, crate::prefs::DEFAULT_SIZE);
    });
    assert_eq!(config_text(scx), before, "trying writes nothing");
    // Closing Settings (its Close Window) puts everything back.
    scx.dispatch_action(crate::menu_bar::CloseWindow);
    scx.run_until_parked();
    frame(cx);
    view.read_with(cx, |v, _| {
        assert!(!v.settings.is_some());
        assert_eq!(v.prefs.font_size, crate::prefs::DEFAULT_SIZE);
        assert_eq!(v.prefs.ui().label, kept_ui);
        assert!(v.preview.active.is_none());
    });
    assert_eq!(config_text(cx), before);
    // ⏎ on a tried size keeps it.
    let cx = &mut open_settings(cx);
    // ⇧⇥ from nothing: up from the page's end to WRITING SIZE.
    tab_to_row(&view, cx, Row::Size, true);
    view.read_with(cx, |v, _| {
        assert_eq!(v.preview.cursor.as_ref().map(|c| c.0), Some(Row::Size));
    });
    keys(cx, "left");
    keys(cx, "enter");
    view.read_with(cx, |v, _| {
        assert_eq!(v.prefs.font_size, crate::prefs::DEFAULT_SIZE - 1.);
        assert!(v.preview.active.is_none());
    });
    assert!(
        config_text(cx).contains("font-size = 18"),
        "{}",
        config_text(cx)
    );
}

#[gpui_kit::test]
fn resting_on_a_chip_tries_it_and_a_click_keeps_it(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "theme = light\n");
    let cx = &mut open_settings(cx);
    let before = config_text(cx);
    scroll_into_view(cx, "th-kumiko");
    let kumiko = settled_bounds(cx, "th-kumiko");
    cx.simulate_mouse_move(kumiko.center(), None, Modifiers::none());
    // Not at once: a sweep across the chips doesn't flash every theme.
    frame(cx);
    assert_eq!(theme_state(&view, cx).0, "light");
    dwell(cx);
    assert_eq!(
        theme_state(&view, cx),
        ("kumiko".into(), "kumiko".into(), "light".into(), true)
    );
    // Straight on to the next chip: no stop at the kept theme.
    let shola = settled_bounds(cx, "th-shola");
    cx.simulate_mouse_move(shola.center(), None, Modifiers::none());
    dwell(cx);
    assert_eq!(theme_state(&view, cx).0, "shola");
    // Off the chips: back to the kept theme.
    let header = settled_bounds(cx, "settings-content");
    cx.simulate_mouse_move(
        gpui_kit::point(
            header.right() - gpui_kit::px(4.),
            header.bottom() - gpui_kit::px(4.),
        ),
        None,
        Modifiers::none(),
    );
    dwell(cx);
    assert_eq!(
        theme_state(&view, cx),
        ("light".into(), "light".into(), "light".into(), false)
    );
    assert_eq!(config_text(cx), before, "resting writes nothing");
    // A click keeps it.
    let kumiko = settled_bounds(cx, "th-kumiko");
    cx.simulate_click(kumiko.center(), Modifiers::none());
    dwell(cx);
    assert_eq!(
        theme_state(&view, cx),
        ("kumiko".into(), "kumiko".into(), "kumiko".into(), false)
    );
    assert!(
        config_text(cx).ends_with("theme = kumiko\n"),
        "{}",
        config_text(cx)
    );
}

#[gpui_kit::test]
fn the_palette_tries_themes_as_you_move_and_esc_puts_yours_back(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "theme = light\n");
    let before = config_text(cx);
    keys(cx, "ctrl-cmd-p");
    // Opening it tries nothing.
    assert_eq!(theme_state(&view, cx).0, "light");
    cx.simulate_input("theme: kumiko");
    cx.run_until_parked();
    assert_eq!(
        theme_state(&view, cx),
        ("kumiko".into(), "kumiko".into(), "light".into(), true)
    );
    // A font row tries the font instead, and the theme goes back.
    view.update_in(cx, |v, window, cx| {
        v.palette_preview_selected(window, cx);
        let o = v.cmd_palette.open.as_mut().unwrap();
        let i = o
            .entries
            .iter()
            .position(|e| e.label == "Writing font: ET Book")
            .unwrap();
        o.shown = vec![i];
        o.sel = 0;
        v.palette_preview_selected(window, cx);
    });
    view.read_with(cx, |v, _| {
        assert_eq!(v.theme.id, "light");
        assert_eq!(v.prefs.writing().label, "ET Book");
    });
    assert_eq!(config_text(cx), before, "trying writes nothing");
    // esc closes and puts it all back.
    keys(cx, "escape");
    view.read_with(cx, |v, _| {
        assert!(v.cmd_palette.open.is_none());
        assert!(v.preview.active.is_none());
        assert_eq!(v.prefs.writing().label, "Literata");
    });
    assert_eq!(config_text(cx), before);
    // ⏎ keeps the highlighted theme.
    keys(cx, "ctrl-cmd-p");
    cx.simulate_input("theme: kumiko");
    cx.run_until_parked();
    keys(cx, "enter");
    assert_eq!(
        theme_state(&view, cx),
        ("kumiko".into(), "kumiko".into(), "kumiko".into(), false)
    );
    assert!(
        config_text(cx).ends_with("theme = kumiko\n"),
        "{}",
        config_text(cx)
    );
}

#[gpui_kit::test]
fn the_dark_slot_tries_and_writes_theme_dark(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "theme = cutaway\ntheme-dark = fortress\n");
    // The test window is light: the light slot is in use.
    assert_eq!(theme_state(&view, cx).0, "cutaway");
    let cx = &mut open_settings(cx);
    view.read_with(cx, |v, _| assert!(!v.preview.dark_slot));
    scroll_into_view(cx, "theme-slot-dark");
    let slot = settled_bounds(cx, "theme-slot-dark");
    cx.simulate_click(slot.center(), Modifiers::none());
    frame(cx);
    view.read_with(cx, |v, _| assert!(v.preview.dark_slot));
    tab_to_row(&view, cx, Row::Theme, false);
    view.read_with(cx, |v, _| {
        assert_eq!(
            v.preview.cursor,
            Some((
                Row::Theme,
                Pick::Theme {
                    dark: true,
                    id: Some("fortress".into())
                }
            ))
        );
    });
    // Trying a dark-mode theme while macOS is light shows it anyway.
    keys(cx, "right");
    view.read_with(cx, |v, _| {
        assert_eq!(v.theme.id, "portolan");
        assert_eq!(v.prefs.theme_dark.as_deref(), Some("portolan"));
        assert_eq!(v.prefs.theme, "cutaway", "the light slot is untouched");
        assert_eq!(v.committed_prefs().theme_dark.as_deref(), Some("fortress"));
    });
    // Even trying the kept dark theme shows it (not the light one).
    keys(cx, "left");
    assert_eq!(theme_state(&view, cx).0, "fortress");
    keys(cx, "right");
    keys(cx, "enter");
    let text = config_text(cx);
    assert!(text.contains("theme = cutaway\n"), "{text}");
    assert!(text.ends_with("theme-dark = portolan\n"), "{text}");
    view.read_with(cx, |v, _| {
        // Kept for dark mode; the light window shows the light theme again.
        assert_eq!(v.theme.id, "cutaway");
        assert!(
            v.toast
                .as_ref()
                .is_some_and(|t| t.text.contains("dark-mode theme"))
        );
    });
    // "Same as light" removes theme-dark.
    scroll_into_view(cx, "thd-same");
    let same = settled_bounds(cx, "thd-same");
    cx.simulate_click(same.center(), Modifiers::none());
    frame(cx);
    let text = config_text(cx);
    assert!(!text.contains("theme-dark"), "{text}");
    view.read_with(cx, |v, _| assert_eq!(v.prefs.theme_dark, None));
}

#[gpui_kit::test]
fn a_kept_change_elsewhere_never_writes_what_is_being_tried(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "theme = light\n");
    // ⌘+ is the main window's (Settings is a window of its own, 02:T10).
    let main = cx;
    let cx = &mut open_settings(main);
    tab_to_row(&view, cx, Row::Theme, false);
    keys(cx, "right");
    assert_eq!(theme_state(&view, cx).0, "dark");
    // ⌘+ keeps a size; the theme being tried isn't written with it.
    keys(main, "cmd-=");
    let text = config_text(cx);
    assert!(text.contains("font-size = 20"), "{text}");
    assert!(text.contains("theme = light"), "{text}");
    assert!(!text.contains("theme = dark"), "{text}");
    view.read_with(cx, |v, _| {
        assert_eq!(v.prefs.theme, "light");
        assert!(v.preview.active.is_none());
    });
}

/// The interface's size as `view` draws it, as it is kept, and as its window
/// has it, in percent.
fn ui_size(view: &Entity<MainView>, cx: &mut VisualTestContext) -> [u16; 3] {
    let (shown, kept) = view.read_with(cx, |v, _| {
        (
            v.prefs.ui_scale.percent(),
            v.committed_prefs().ui_scale.percent(),
        )
    });
    let window = cx.update(|w, _| crate::type_scale::UiScale::of(w).percent());
    [shown, kept, window]
}

/// INTERFACE SIZE: the arrows try a step on every open window and write
/// nothing, esc puts yours back, ⏎ and a click keep one.
#[gpui_kit::test]
fn the_interface_size_is_tried_on_every_window_and_kept(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "");
    cx.update(|_, cx| crate::about::open(cx));
    cx.run_until_parked();
    let main = cx.update(|w, _| w.window_handle());
    let windows = cx.update(|_, cx| cx.windows());
    let about = *windows.iter().find(|w| **w != main).expect("About");
    let in_about = |cx: &mut VisualTestContext| {
        about
            .update(cx, |_, w, _| crate::type_scale::UiScale::of(w).percent())
            .expect("About is open")
    };
    cx.update(|window, _| window.activate_window());
    let before = config_text(cx);
    // The main window's bar, and Settings in a window of its own (02:T10).
    let bar = |cx: &mut VisualTestContext| settled_bounds(cx, "titlebar").size.height;
    let low = bar(cx);
    let main = cx;
    let cx = &mut open_settings(main);
    for _ in 0..4 {
        keys(cx, "tab");
    }
    assert_eq!(ui_size(&view, cx), [100; 3]);
    keys(cx, "right");
    keys(cx, "right");
    assert_eq!(ui_size(&view, cx), [125, 100, 125], "tried");
    assert_eq!(ui_size(&view, main), [125, 100, 125], "in the main window");
    assert_eq!(in_about(cx), 125);
    assert!(bar(main) > low, "on the whole window");
    assert_eq!(config_text(cx), before, "trying writes nothing");
    keys(cx, "escape");
    assert_eq!(ui_size(&view, cx), [100; 3], "esc puts yours back");
    assert_eq!((in_about(cx), bar(main)), (100, low));

    // Up to 200%, and no further. The row stays in view as the page grows.
    for _ in 0..7 {
        keys(cx, "right");
        assert_size_row_in_view(cx);
    }
    assert_eq!(ui_size(&view, cx), [200, 100, 200]);
    keys(cx, "enter");
    assert_eq!(ui_size(&view, cx), [200; 3], "⏎ keeps it");
    assert!(config_text(cx).contains("ui-text-size = 200\n"));
    // (The writing size is another setting, untouched.)
    assert!(!config_text(cx).contains("font-size"));
    click_size(cx, "usz-175");
    assert_eq!(ui_size(&view, cx), [175; 3], "a click keeps one");
    let text = config_text(cx);
    assert!(text.contains("ui-text-size = 175\n"), "{text}");

    // The next launch opens with it.
    let next = ConfigStore::in_memory(&text);
    assert_eq!(Prefs::from_config(next.config()).ui_scale.percent(), 175);
}

const SIZE_ROW: &str = "settings-row-INTERFACE SIZE";

/// A real click where the size's chip is drawn.
fn click_size(cx: &mut VisualTestContext, chip: &'static str) {
    let at = settled_bounds(cx, chip).center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    frame(cx);
}

/// INTERFACE SIZE is wholly in the page's view; its top, and whether it
/// rests on an edge of that view or the page is at an end.
fn assert_size_row_in_view(cx: &mut VisualTestContext) -> (gpui_kit::Pixels, bool) {
    let px = gpui_kit::px;
    let row = settled_bounds(cx, SIZE_ROW);
    let view = settled_bounds(cx, "settings-scroll");
    let page = settled_bounds(cx, "settings-content");
    assert!(
        row.top() >= view.top() - px(1.) && row.bottom() <= view.bottom() + px(1.),
        "{row:?} isn't wholly in {view:?}"
    );
    let near = |a: gpui_kit::Pixels, b: gpui_kit::Pixels| (a - b).abs() <= px(1.);
    let clamped = near(row.top(), view.top())
        || near(row.bottom(), view.bottom())
        || near(page.top(), view.top())
        || page.bottom() <= view.bottom() + px(1.);
    (row.top(), clamped)
}

/// The sizes are chips, and the row stays where it is in the window as the
/// page grows around it: − and + ran away from the pointer (25 to 39 pt a
/// step) and, at 150%, under the window's foot.
#[gpui_kit::test]
fn the_interface_size_row_stays_under_the_pointer(cx: &mut TestAppContext) {
    let least = crate::window_frame::MIN_SIZE;
    for (w, h) in [(1100., 800.), (900., 700.), least] {
        let (view, cx) = setup(cx, "");
        // Settings' own window (HIG 02:T10), at each size.
        let cx = &mut open_settings(cx);
        cx.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(h)));
        frame(cx);
        scroll_into_view(cx, SIZE_ROW);
        let (mut top, _) = assert_size_row_in_view(cx);
        let mut held = |cx: &mut VisualTestContext, what: &str| {
            let (now, clamped) = assert_size_row_in_view(cx);
            assert!(
                clamped || (now - top).abs() <= gpui_kit::px(2.),
                "{w}x{h}, {what}: the row went from {top:?} to {now:?}"
            );
            top = now;
        };
        for (chip, percent) in [("usz-200", 200), ("usz-100", 100), ("usz-125", 125)] {
            click_size(cx, chip);
            assert_eq!(ui_size(&view, cx), [percent; 3], "{w}x{h}, {chip}");
            held(cx, chip);
        }
        // An arrow's try and esc, the same.
        keys(cx, "right");
        assert_eq!(ui_size(&view, cx), [150, 125, 150]);
        held(cx, "right");
        keys(cx, "right");
        held(cx, "right");
        keys(cx, "escape");
        assert_eq!(ui_size(&view, cx), [125; 3]);
        held(cx, "escape");
    }
}

/// Resting on a size tries nothing; a size the config has between two steps
/// has a chip of its own while it is the kept one, and the keys stop at it.
#[gpui_kit::test]
fn a_size_between_steps_has_its_chip_while_it_is_kept(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "ui-text-size = 130\n");
    let cx = &mut open_settings(cx);
    let chips = ["usz-100", "usz-110", "usz-125", "usz-130", "usz-150"];
    let at = chips.map(|c| settled_bounds(cx, c).origin);
    assert!(at.is_sorted_by_key(|p| (p.y, p.x)), "in order: {at:?}");
    let rest = settled_bounds(cx, "usz-150").center();
    cx.simulate_mouse_move(rest, None, Modifiers::none());
    cx.executor()
        .advance_clock(super::pref_preview::HOVER_DWELL * 3);
    frame(cx);
    assert_eq!(ui_size(&view, cx), [130; 3], "resting tries nothing");
    for _ in 0..4 {
        keys(cx, "tab");
    }
    for (key, percent) in [("left", 125), ("right", 130), ("right", 150)] {
        keys(cx, key);
        assert_eq!(ui_size(&view, cx)[0], percent, "{key}");
    }
    keys(cx, "enter");
    frame(cx);
    assert!(cx.debug_bounds("usz-130").is_none(), "no longer kept");
}

/// With larger text a row can be below the fold: the keys bring the chip
/// they reach into view.
#[gpui_kit::test]
fn larger_text_keeps_the_chip_under_the_keys_in_view(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "ui-text-size = 200\ntheme = light\n");
    // Settings' own window (HIG 02:T10), at the size the page had.
    let cx = &mut open_settings(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(900.), gpui_kit::px(700.)));
    frame(cx);
    tab_to_row(&view, cx, Row::Theme, false);
    let chip = settled_bounds(cx, "th-light");
    let view = settled_bounds(cx, "settings-scroll");
    assert!(
        chip.top() >= view.top() && chip.bottom() <= view.bottom(),
        "{chip:?} in {view:?}"
    );
}

/// ⌘+, ⌘− and ⌘0 are the writing size's alone.
#[gpui_kit::test]
fn the_size_keys_leave_the_interface_alone(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "ui-text-size = 150\n");
    assert_eq!(ui_size(&view, cx), [150; 3], "the window opens with it");
    for (key, size) in [
        ("cmd-=", 20.),
        ("cmd--", 19.),
        ("cmd-=", 20.),
        ("cmd-0", 19.),
    ] {
        keys(cx, key);
        assert_eq!(view.read_with(cx, |v, _| v.prefs.font_size), size, "{key}");
        assert_eq!(ui_size(&view, cx), [150; 3], "{key}");
    }
}

/// A config file read again sets it at once; a value that can't be is said
/// and held to the nearest that can.
#[gpui_kit::test]
fn a_bad_interface_size_is_held_to_one_that_works(cx: &mut TestAppContext) {
    for (value, percent, says) in [
        ("125", 125, false),
        ("130", 130, false), // not a step of Settings', and fine
        ("500", 200, true),
        ("20", 100, true),
        ("-3", 100, true),
        ("NaN", 100, true),
        ("inf", 100, true),
        ("huge", 100, true),
    ] {
        let store = ConfigStore::in_memory(&format!("ui-text-size = {value}\n"));
        let scale = Prefs::from_config(store.config()).ui_scale;
        assert_eq!(scale.percent(), percent, "{value}");
        let (view, cx) = setup(cx, &format!("ui-text-size = {value}\n"));
        assert_eq!(ui_size(&view, cx), [percent; 3], "{value}");
        let said = view.read_with(cx, |v, _| !v.config.problems.is_empty());
        assert_eq!(said, says, "{value}");
    }
}

/// Tab to INTERFACE SIZE, and → to try 110%.
fn try_a_size(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        keys(cx, "tab");
    }
    keys(cx, "right");
}

/// Resting on a theme or a font while a size is being tried leaves the size:
/// the page would reflow, the chip leave the pointer, and the two previews
/// take turns at the dwell's pace.
#[gpui_kit::test]
fn resting_on_a_chip_leaves_the_size_being_tried(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "theme = light\n");
    // Settings' own window (HIG 02:T10), at the size the page had.
    let cx = &mut open_settings(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1100.), gpui_kit::px(800.)));
    frame(cx);
    try_a_size(cx);
    keys(cx, "right");
    assert_eq!(ui_size(&view, cx), [125, 100, 125]);
    let chips = [Pick::UiFont("Menlo"), Pick::WritingFont("Charter")];
    for (chip, sel) in chips.iter().zip(["uf3", "wf3"]) {
        let at = settled_bounds(cx, sel);
        cx.simulate_mouse_move(at.center(), None, Modifiers::none());
        for _ in 0..6 {
            dwell(cx);
            assert_eq!(ui_size(&view, cx), [125, 100, 125], "{chip:?}");
            assert_eq!(settled_bounds(cx, sel), at, "{chip:?} moved");
        }
    }
    // A chip rested on just before the key doesn't come after it.
    keys(cx, "escape");
    let at = settled_bounds(cx, "uf3").center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    keys(cx, "right");
    dwell(cx);
    assert_eq!(ui_size(&view, cx), [110, 100, 110]);
}

/// Scrolls Settings down by `by`.
fn wheel(cx: &mut VisualTestContext, by: f32) {
    let at = settled_bounds(cx, "settings-scroll").center();
    cx.simulate_event(gpui_kit::ScrollEvent {
        position: at,
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-by))),
        ..Default::default()
    });
    cx.run_until_parked();
}

/// The row is put back by the size's change alone: nothing else has to draw
/// the window again.
#[gpui_kit::test]
fn the_size_row_settles_by_itself(cx: &mut TestAppContext) {
    let (_view, cx) = setup(cx, "");
    // Settings' own window (HIG 02:T10), at the size the page had.
    let cx = &mut open_settings(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1100.), gpui_kit::px(800.)));
    frame(cx);
    let top = settled_bounds(cx, SIZE_ROW).top();
    let at = settled_bounds(cx, "usz-200").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds(SIZE_ROW).expect("the row").top(), top);
}

/// The row is held for the size's change only: the next scroll is yours.
#[gpui_kit::test]
fn a_chosen_size_leaves_the_page_free_to_scroll(cx: &mut TestAppContext) {
    let (_view, cx) = setup(cx, "");
    // Settings' own window (HIG 02:T10), at the size the page had.
    let cx = &mut open_settings(cx);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1100.), gpui_kit::px(800.)));
    frame(cx);
    click_size(cx, "usz-125");
    let before = settled_bounds(cx, SIZE_ROW).top();
    wheel(cx, 60.);
    let after = settled_bounds(cx, SIZE_ROW).top();
    assert_eq!(after, before - gpui_kit::px(60.));
}

/// Settings closed while a size was being tried, or the size changed with it
/// closed: it opens at its top.
#[gpui_kit::test]
fn settings_opens_at_its_top_after_a_size_was_tried(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "");
    let at_top = |cx: &mut VisualTestContext| {
        let page = settled_bounds(cx, "settings-content").top();
        assert_eq!(page, settled_bounds(cx, "settings-scroll").top());
    };
    // With the page scrolled, the row is higher than it opens. Settings is a
    // window of its own (HIG 02:T10), closed here by its Close Window.
    let try_scrolled = |main: &mut VisualTestContext| {
        let cx = &mut open_settings(main);
        cx.simulate_resize(gpui_kit::size(gpui_kit::px(900.), gpui_kit::px(700.)));
        frame(cx);
        wheel(cx, 200.);
        click_size(cx, "usz-110");
        keys(cx, "right");
        assert_eq!(ui_size(&view, cx), [125, 110, 125]);
        cx.dispatch_action(crate::menu_bar::CloseWindow);
        cx.run_until_parked();
        frame(main);
        let open = main.update(|_, cx| crate::app::settings_window::window(cx).is_some());
        assert!(!open, "closed");
        assert_eq!(ui_size(&view, main), [110; 3]);
    };
    let shows_top = |main: &mut VisualTestContext| {
        let cx = &mut open_settings(main);
        at_top(cx);
        cx.dispatch_action(crate::menu_bar::CloseWindow);
        cx.run_until_parked();
    };
    shows_top(cx);
    try_scrolled(cx);
    shows_top(cx);
    // The config's size changes while it is closed.
    try_scrolled(cx);
    for size in ["200", "100"] {
        reload_with(&view, &format!("ui-text-size = {size}\n"), cx);
    }
    shows_top(cx);
}

/// The config file says `extra` now, and is read again.
fn reload_with(view: &Entity<MainView>, extra: &str, cx: &mut VisualTestContext) {
    let store = ConfigStore::in_memory(&format!("{CONNECTED}{extra}"));
    view.update_in(cx, |v, window, cx| {
        cx.global_mut::<crate::settings::AppConfig>().store = store;
        v.reload_config_now(window, cx);
    });
    frame(cx);
}

/// What the keys would keep is what is shown: after the config is read
/// again, or another setting is kept, the cursor is on the kept option.
#[gpui_kit::test]
fn enter_never_keeps_a_size_that_is_no_longer_shown(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, "");
    // ⌘+ is the main window's (Settings is a window of its own, 02:T10).
    let main = cx;
    let cx = &mut open_settings(main);
    try_a_size(cx);
    reload_with(&view, "ui-text-size = 150\n", cx);
    assert_eq!(ui_size(&view, cx), [150; 3]);
    keys(cx, "enter");
    assert_eq!(ui_size(&view, cx), [150; 3], "after a reload");
    keys(cx, "right");
    assert_eq!(ui_size(&view, cx), [175, 150, 175]);
    keys(main, "cmd-=");
    assert_eq!(ui_size(&view, cx), [150; 3]);
    keys(cx, "enter");
    assert_eq!(ui_size(&view, cx), [150; 3], "after ⌘+");
}

/// The window closed while a size was being tried: About and the capture
/// panel, which outlive it, go back to the kept one.
#[gpui_kit::test]
fn a_window_that_closes_takes_its_preview_along(cx: &mut TestAppContext) {
    let (view, vcx) = setup(cx, "");
    vcx.update(|_, cx| {
        let backend: Arc<dyn Backend> = Arc::new(FakeBackend::with_timing(Timing::instant()));
        let prefs = crate::settings::prefs(cx);
        crate::capture::headless_tests::init_without_hotkey(backend, &prefs, cx);
        crate::about::open(cx);
    });
    vcx.run_until_parked();
    let main = vcx.update(|w, _| w.window_handle());
    let windows = vcx.update(|_, cx| cx.windows());
    let about = *windows.iter().find(|w| **w != main).expect("About");
    vcx.update(|window, _| window.activate_window());
    let scx = &mut open_settings(vcx);
    try_a_size(scx);
    let sizes = |cx: &mut VisualTestContext| {
        let size = |_, w: &mut gpui_kit::Window, _: &mut gpui_kit::App| {
            crate::type_scale::UiScale::of(w).percent()
        };
        let about = about.update(cx, size).expect("About is open");
        (
            about,
            cx.cx
                .update(|cx| crate::capture::headless_tests::next_ui_size(cx)),
        )
    };
    assert_eq!(sizes(vcx), (110, 110), "tried");
    vcx.update(|window, _| window.remove_window());
    drop(view);
    vcx.cx.update(|_| {}); // GPUI lets go of it as an update ends
    vcx.run_until_parked();
    assert_eq!(sizes(vcx), (100, 100));
}

// --- settings walk --- ⇥ through every control of the page.
#[path = "settings_walk_tests.rs"]
mod settings_walk;

/// HIG 03:M-F: Settings says what a light theme does in dark mode. With no
/// `theme-dark`, the dark slot's first chip is the light theme's pair (or
/// the light theme, when it has none), and the light slot's note names it.
#[test]
fn the_theme_rows_say_where_a_light_theme_goes_in_dark_mode() {
    use super::pref_preview::{follow_label, slot_note};
    let themes = crate::theme::builtins();
    let mut p = Prefs {
        theme: "cutaway".into(),
        ..Prefs::default()
    };
    // The chip names whose pair it is, and the note how to keep the theme
    // (0.37's user test: "Its pair" named nobody, and nothing said how).
    assert_eq!(follow_label(&p, themes), "Cutaway's pair: Fortress");
    let note = slot_note(false, false, &p, themes);
    assert!(note.contains("Fortress, its pair"), "{note}");
    assert!(!note.contains("stays in dark mode"), "{note}");
    assert!(
        note.ends_with("To keep Cutaway at night, choose it under ☾ Dark."),
        "{note}"
    );
    p.theme = "light".into();
    assert_eq!(follow_label(&p, themes), "Paper's pair: Ink");
    p.theme = "cutaway".into();
    // An explicit dark theme is named as before.
    p.theme_dark = Some("portolan".into());
    let note = slot_note(false, true, &p, themes);
    assert!(note.contains("Portolan is your dark theme"), "{note}");
    // A theme with no pair (System; a user's) stays, as the note says.
    p.theme = "system".into();
    p.theme_dark = None;
    // System is Paper and Ink: its dark chip says what dark mode shows
    // (it said "Same as light" while dark mode showed Ink).
    assert_eq!(follow_label(&p, themes), "System: Ink");
    let note = slot_note(false, false, &p, themes);
    assert!(note.contains("System switches to Ink"), "{note}");
    // A theme with no pair is the same in both.
    p.theme = "fortress".into();
    assert_eq!(follow_label(&p, themes), "Same as light");
}

/// The dark slot is the one in use in dark mode when the light theme has
/// a pair, `theme-dark` or not: Settings opens on it, and keeping a light
/// theme then says it shows only in light mode.
#[gpui_kit::test]
fn a_paired_theme_puts_the_dark_slot_in_use_in_dark_mode(cx: &mut TestAppContext) {
    use super::pref_preview::dark_slot_in_effect;
    let paired = Prefs {
        theme: "cutaway".into(),
        ..Prefs::default()
    };
    cx.update(|cx| {
        assert!(dark_slot_in_effect(true, &paired, cx));
        assert!(!dark_slot_in_effect(false, &paired, cx));
        let lone = Prefs {
            theme: "system".into(),
            ..Prefs::default()
        };
        assert!(!dark_slot_in_effect(true, &lone, cx));
    });
}
