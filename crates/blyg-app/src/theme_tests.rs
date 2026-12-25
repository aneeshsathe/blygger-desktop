//! --- themes --- Headless GPUI tests: every theme renders every surface
//! (posts, the stream with its quote boxes, Settings, a toast) without
//! panicking, Settings switches themes and writes `theme`, and a user theme
//! with its own SVG ornaments renders.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::config::theme::Registry;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};

use super::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn setup<'a>(
    cx: &'a mut TestAppContext,
    config: &str,
    themes: Option<Registry>,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    let config = config.to_string();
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
        if let Some(r) = themes {
            cx.set_global(crate::theme::Themes::new(r));
        }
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

fn switch_to(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) {
    let id = id.to_string();
    view.update_in(cx, |v, window, cx| {
        v.prefs.theme = id;
        v.apply_prefs_live(window, cx);
    });
    frame(cx);
}

#[gpui_kit::test]
fn every_theme_renders_every_surface(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, CONNECTED, None);
    let ids = crate::theme::builtins().registry.ids();
    assert_eq!(ids.len(), blyg_core::config::theme::BUILTIN.len());
    for id in &ids {
        switch_to(&view, id, cx);
        view.read_with(cx, |v, _| {
            assert_eq!(&v.theme.id, id);
            assert_eq!(v.palette, v.theme.palette);
        });
        // The stream (quote boxes, dividers between posts), then back.
        cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
        frame(cx);
        cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
        frame(cx);
        // Settings (the themes list with swatches), then a toast.
        cx.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
        frame(cx);
        // Its own window (HIG 02:T10), which esc closes.
        crate::app::settings_window::test_cx(cx).simulate_keystrokes("escape");
        cx.run_until_parked();
        view.update(cx, |v, cx| v.show_toast("Published v3", None, cx));
        frame(cx);
    }
    // Fonts: a theme's apply until the config sets its own.
    switch_to(&view, "portolan", cx);
    view.read_with(cx, |v, _| assert_eq!(v.prefs.writing().family, "ETBembo"));
    switch_to(&view, "fortress", cx);
    view.read_with(cx, |v, _| {
        // Windows has no Menlo: the theme gets its substitute.
        let menlo = if cfg!(target_os = "windows") {
            "Consolas"
        } else {
            "Menlo"
        };
        assert_eq!(v.prefs.ui().family, menlo);
        assert!(v.palette.dark);
    });
    switch_to(&view, "system", cx);
    view.read_with(cx, |v, _| assert_eq!(v.prefs.writing().family, "Literata"));
}

#[gpui_kit::test]
fn settings_lists_themes_and_writes_the_choice(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, CONNECTED, None);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
    cx.run_until_parked();
    let cx = &mut crate::app::settings_window::test_cx(cx);
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(150));
        frame(cx);
    }
    for id in [
        "system",
        "light",
        "dark",
        "mac-light",
        "mac-dark",
        "cutaway",
        "konkan",
    ] {
        let sel: &'static str = Box::leak(format!("th-{id}").into_boxed_str());
        assert!(cx.debug_bounds(sel).is_some(), "{sel} isn't in Settings");
    }
    crate::app::toolbar::tests::scroll_into_view(cx, "th-aizome");
    let b = crate::test_wait::still(cx, "th-aizome");
    cx.simulate_click(b.center(), Modifiers::none());
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert_eq!(v.prefs.theme, "aizome");
        assert_eq!(v.theme.id, "aizome");
    });
    let text = cx.update(|_, cx| {
        crate::settings::get(cx)
            .store
            .text()
            .unwrap_or_default()
            .to_string()
    });
    assert!(text.ends_with("theme = aizome\n"), "{text}");
}

#[gpui_kit::test]
fn a_user_theme_with_svg_ornaments_renders(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let art = dir.path().join("art.svg");
    std::fs::write(
        &art,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M1 9 L5 1 L9 9Z"/></svg>"#,
    )
    .unwrap();
    let a = art.display();
    let text = format!(
        "inherit = konkan\nname = Mine\ntitlebar.band = svg({a})\nsidebar.ground = svg({a}, #ffffff)\n\
         sidebar.top = svg({a})\neditor.frame = svg({a})\ntexture = svg({a})\n\
         divider = svg({a})\nempty.art = svg({a})\n"
    );
    let mut r = Registry::builtin();
    r.add_user("mine", &text, &dir.path().join("mine"));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    let (view, cx) = setup(cx, &format!("{CONNECTED}theme = mine\n"), Some(r));
    view.read_with(cx, |v, _| {
        assert_eq!(v.theme.id, "mine");
        assert!(!v.theme.builtin);
        assert!(v.config.problems.is_empty(), "{:?}", v.config.problems);
    });
    frame(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    frame(cx);
}

/// --- ux 0.29 --- Text drawn in a theme's accent goes through
/// `Palette::accent_text` (the accent, darkened or lightened until it reads
/// at 4.5:1 on the ground): the Agentic feed's italic summaries were drawn in
/// the raw accent, 3.76:1 in Konkan and 4.37:1 in Saltspace. Every
/// built-in's `accent_text` is held to 4.5:1 by `theme_ext`'s tests; this
/// scan keeps the raw accent from being used as a text colour.
#[test]
fn accent_coloured_text_goes_through_accent_text() {
    let raw: Vec<String> = ["p", "self.palette", "pal", "palette"]
        .iter()
        .map(|who| format!("text_color({who}.accent)"))
        .collect();
    let mut bad = Vec::new();
    for (path, src) in crate::platform_text::scan::crate_sources() {
        for (n, line) in src.lines().enumerate() {
            if raw.iter().any(|r| line.contains(r.as_str())) {
                bad.push(format!("  src/{path}:{} {}", n + 1, line.trim()));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "text in a theme's raw accent, which can read under 4.5:1:\n{}\n\
         Use .text_color(p.accent_text()) (the accent made to read on p's ground).",
        bad.join("\n")
    );
}

/// HIG 03:M-D: a change of the system's display settings reaches the main
/// window. With Increase Contrast forced and the `Changed` global set (as
/// `a11y_display::watch` does on the notification), the window draws with
/// the increased palette and no ornaments; with it gone and the global set
/// again, it is back to the theme's own.
#[gpui_kit::test]
fn a_display_settings_change_reaches_the_window(cx: &mut TestAppContext) {
    use crate::a11y_display::{Changed, Display, force};
    let _off = force(Display::default());
    let (view, cx) = setup(cx, "theme = kumiko\n", None);
    // In front: a window behind draws its theme's quiet palette (03:M-G).
    cx.update(|w, _| w.activate_window());
    frame(cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.theme.id, "kumiko");
        assert!(!v.palette.increased);
    });
    let on = force(Display {
        increase_contrast: true,
        ..Display::default()
    });
    cx.update(|_, cx| cx.set_global(Changed));
    frame(cx);
    view.read_with(cx, |v, _| {
        assert!(v.palette.increased, "the window took the increased palette");
        assert_eq!(v.palette, v.theme.palette);
        assert!(!v.theme.has(blyg_core::config::theme::Slot::SidebarGround));
    });
    drop(on);
    cx.update(|_, cx| cx.set_global(Changed));
    frame(cx);
    view.read_with(cx, |v, _| {
        assert!(!v.palette.increased, "and back");
        assert_eq!(v.palette, crate::theme::builtins().get("kumiko").palette);
    });
}

/// HIG 03:M-H: the system's accent reaches the main window when it changes
/// (`Changed`, as `a11y_display::watch` sets it), in Paper, which follows
/// it, and back to Paper's own red when the system goes to multicolour.
#[gpui_kit::test]
fn a_system_accent_change_reaches_the_window(cx: &mut TestAppContext) {
    use crate::a11y_display::{Changed, Display, force};
    use crate::system_accent::SystemAccent;
    let _off = force(Display::default());
    let (view, cx) = setup(cx, "theme = light\n", None);
    cx.update(|w, _| w.activate_window());
    frame(cx);
    let own = crate::theme::builtins().get("light").palette;
    view.read_with(cx, |v, _| assert_eq!(v.palette, own));
    let purple = blyg_core::config::theme::Rgba(0x953d96ff);
    let on = force(Display {
        accent: Some(SystemAccent::same(purple)),
        ..Display::default()
    });
    cx.update(|_, cx| cx.set_global(Changed));
    frame(cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.palette.accent, crate::theme::hsla(purple));
        assert_eq!(v.palette.bg, own.bg, "only the accent");
    });
    drop(on);
    cx.update(|_, cx| cx.set_global(Changed));
    frame(cx);
    view.read_with(cx, |v, _| assert_eq!(v.palette, own, "and back"));
}

/// HIG 03:M-H: with a blue accent (macOS's and Windows' default) a post's
/// unpublished-edits dot, blue in Paper, is drawn as its Differentiate
/// Without Colour shape, so it isn't taken for an unread dot; with a red
/// one it's the plain dot.
#[gpui_kit::test]
fn a_blue_accent_gives_the_edited_mark_its_shape(cx: &mut TestAppContext) {
    use crate::a11y_display::{Changed, Display, force};
    use crate::system_accent::SystemAccent;
    let with = |accent: u32| {
        let a = blyg_core::config::theme::Rgba(accent);
        force(Display {
            accent: Some(SystemAccent::same(a)),
            ..Display::default()
        })
    };
    let _red = with(0xe0383eff);
    let (view, cx) = setup(
        cx,
        "blyg-url = https://blyg.example.com\ntheme = light\n",
        None,
    );
    frame(cx);
    // A published post, edited since.
    let id = blyg_core::LocalId("01J9PX1".into());
    view.update_in(cx, |v, window, cx| {
        v.open(&id, window, cx);
        v.editor.update(cx, |s, cx| s.focus(window, cx));
    });
    cx.run_until_parked();
    cx.simulate_input("So ");
    crate::test_wait::settle(cx);
    let edited = view.read_with(cx, |v, _| {
        let item = v.backend.item(&id).expect("held");
        crate::vm::has_unpublished_edits(&item)
    });
    assert!(edited);
    let shape = crate::ax_marks::DotShape::Centre.selector();
    frame(cx);
    assert!(cx.debug_bounds(shape).is_none(), "red: the plain dot");
    let _blue = with(0x007affff);
    cx.update(|_, cx| cx.set_global(Changed));
    frame(cx);
    assert!(cx.debug_bounds(shape).is_some(), "blue: its shape");
}

/// An accent set in the config file wins over the system's.
#[gpui_kit::test]
fn the_configs_accent_wins_in_the_window(cx: &mut TestAppContext) {
    use crate::a11y_display::{Display, force};
    use crate::system_accent::SystemAccent;
    use blyg_core::config::theme::Rgba;
    let _on = force(Display {
        accent: Some(SystemAccent::same(Rgba(0x953d96ff))),
        ..Display::default()
    });
    let (view, cx) = setup(cx, "theme = light\ncolor-accent = #225533\n", None);
    cx.update(|w, _| w.activate_window());
    frame(cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.palette.accent, crate::theme::hsla(Rgba(0x225533ff)));
    });
}

// --- the Mac themes --- (`mac-light`, `mac-dark`)

const MAC: [&str; 2] = ["mac-light", "mac-dark"];

/// They are plain themes, listed after Paper and Ink, one light and one dark.
#[test]
fn the_mac_themes_are_listed_after_paper_and_ink() {
    let groups = crate::theme::builtins().grouped();
    let plain: Vec<_> = groups[0]
        .1
        .iter()
        .map(|t| (t.id.as_str(), t.name.as_str(), t.palette.dark))
        .collect();
    assert_eq!(
        plain,
        [
            ("light", "Paper", false),
            ("dark", "Ink", true),
            ("mac-light", "Mac Light", false),
            ("mac-dark", "Mac Dark", true),
        ]
    );
}

/// Chosen in Settings, one for each of macOS's looks, they follow it as a
/// pair: the lines are written, and what they say is picked.
#[gpui_kit::test]
fn the_mac_themes_pair_in_settings(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, CONNECTED, None);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
    cx.run_until_parked();
    let cx = &mut crate::app::settings_window::test_cx(cx);
    for (slot, chip) in [
        ("theme-slot-light", "th-mac-light"),
        // The dark slot's chips are `thd-…`.
        ("theme-slot-dark", "thd-mac-dark"),
    ] {
        for at in [slot, chip] {
            crate::app::toolbar::tests::scroll_into_view(cx, at);
            let b = crate::test_wait::still(cx, at);
            cx.simulate_click(b.center(), Modifiers::none());
            cx.run_until_parked();
        }
    }
    view.read_with(cx, |v, _| {
        let p = v.committed_prefs();
        assert_eq!(p.theme, "mac-light");
        assert_eq!(p.theme_dark.as_deref(), Some("mac-dark"));
    });
    let text = cx.update(|_, cx| {
        let store = &crate::settings::get(cx).store;
        store.text().unwrap_or_default().to_string()
    });
    let prefs = Prefs::from_config(ConfigStore::in_memory(&text).config());
    for (os, id) in [
        (gpui_kit::WindowAppearance::Light, MAC[0]),
        (gpui_kit::WindowAppearance::Dark, MAC[1]),
    ] {
        let t = crate::theme::builtins().pick_for(&prefs, os, Default::default(), true);
        assert_eq!(t.id, id, "{text}");
    }
}

/// The reader's page takes their colours; only Paper and Ink are drawn with
/// the stylesheet's own.
#[test]
fn the_readers_page_takes_the_mac_themes_paper() {
    let t = crate::theme::builtins();
    for (id, paper) in [(MAC[0], "#ffffff"), (MAC[1], "#1e1e1e")] {
        let css = crate::theme::reader_theme_css(&t.get(id));
        assert!(css.contains(&format!("--paper: {paper}")), "{id}: {css}");
    }
}

/// The posts list's selected row is an inset, rounded rectangle of flat
/// colour, with every row as far in, so titles line up.
#[test]
fn the_mac_themes_selected_row_is_an_inset_rounded_rectangle() {
    use gpui_kit::{InteractiveElement, Styled, div, px};
    let t = crate::theme::builtins();
    for id in MAC {
        let th = t.get(id);
        assert_eq!(th.id, id);
        assert!(crate::ornament::row_inset(&th), "{id}");
        let mut row = crate::ornament::row(&th, div().id("row"), true);
        let s = row.style();
        let r = Some(px(th.radius).into());
        let c = &s.corner_radii;
        for got in [c.top_left, c.top_right, c.bottom_left, c.bottom_right] {
            assert_eq!(got, r, "{id}");
        }
        assert_eq!(s.background, Some(th.palette.sel.into()), "{id}");
        assert!(s.box_shadow.is_none(), "{id}: no glow or shadow");
        assert!(s.border_color.is_none(), "{id}: no outline");
    }
}

/// `inset` shapes the posts list's row and nothing else: the list with the
/// keys keeps the plain look's accent wash, and a list on the page its
/// full-width rows.
#[test]
fn an_inset_row_keeps_the_plain_looks_grounds() {
    use gpui_kit::{Styled, div};
    let mut r = Registry::builtin();
    let text = "inherit = light\nrow.selected = inset\n";
    r.add_user("mine", text, std::path::Path::new("/tmp/mine"));
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    let t = crate::theme::Themes::new(r);
    let (mine, paper) = (t.get("mine"), t.get("light"));
    let page = |th: &crate::theme::Theme| {
        let mut d = crate::ornament::page_row(th, div(), true);
        let s = d.style();
        (s.background.clone(), s.corner_radii.clone())
    };
    assert_eq!(page(&mine), page(&paper));
    assert!(!crate::ornament::row_shaped(&mine));
    assert!(crate::ornament::row_shaped(&t.get("cutaway")));
}
