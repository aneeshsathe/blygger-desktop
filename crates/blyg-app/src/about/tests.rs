//! The About window, headless: the menu action opens it (once), and "Copy
//! build info" copies the report without paths.

use gpui_kit::{Modifiers, TestAppContext, VisualTestContext};

use super::{ShowAbout, window};

fn setup(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        super::init(cx);
    });
}

#[gpui_kit::test]
fn the_menu_action_opens_the_about_window_once(cx: &mut TestAppContext) {
    setup(cx);
    assert!(cx.update(|cx| window(cx)).is_none());
    cx.update(|cx| cx.dispatch_action(&ShowAbout));
    cx.run_until_parked();
    let first = cx.update(|cx| window(cx)).expect("About window open");
    assert_eq!(cx.update(|cx| cx.windows().len()), 1);
    // Asking again brings the same window forward.
    cx.update(|cx| cx.dispatch_action(&ShowAbout));
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| window(cx)), Some(first));
    assert_eq!(cx.update(|cx| cx.windows().len()), 1);
}

/// About is the app menu's first item on a Mac, Help's last on Windows,
/// which has no app menu (the HIG plan's `02:T7`).
#[test]
fn each_platforms_menu_has_about_blygger() {
    use crate::platform_text::Platform;
    for (p, menu) in [(Platform::Mac, "Burrow"), (Platform::Windows, "Help")] {
        let m = crate::menu_bar::bar(p, &Default::default())
            .into_iter()
            .find(|m| m.name == menu)
            .unwrap_or_else(|| panic!("no {menu} menu"));
        assert!(
            m.items.iter().any(|i| matches!(
                i,
                gpui_kit::MenuItem::Action { name, action, .. }
                    if name == "About Burrow" && action.name().ends_with("ShowAbout")
            )),
            "{menu} › About Burrow"
        );
    }
    // The standard place on a Mac: first in the app menu. Windows has no
    // app menu; its About is the last item of Help (checked above).
    let app = crate::menu_bar::bar(Platform::Mac, &Default::default())
        .into_iter()
        .next()
        .expect("app menu");
    assert!(matches!(
        &app.items[0],
        gpui_kit::MenuItem::Action { name, .. } if name == "About Burrow"
    ));
}

#[gpui_kit::test]
fn copy_build_info_puts_the_report_on_the_clipboard(cx: &mut TestAppContext) {
    setup(cx);
    cx.update(super::open);
    cx.run_until_parked();
    let h = cx.update(|cx| window(cx)).expect("open");
    let vcx = &mut VisualTestContext::from_window(h.into(), cx);
    vcx.run_until_parked();
    for id in [
        "about-check",
        "about-github",
        "about-release",
        "about-license",
        "about-reveal-data",
        "about-contributors",
    ] {
        assert!(vcx.debug_bounds(id).is_some(), "{id} is drawn");
    }
    let b = vcx.debug_bounds("about-copy").expect("copy button");
    vcx.simulate_click(b.center(), Modifiers::none());
    vcx.run_until_parked();
    let text = vcx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .expect("copied");
    assert!(text.starts_with("Burrow "), "{text}");
    assert!(text.contains(&format!("Version:      {}", env!("CARGO_PKG_VERSION"))));
    assert!(text.contains("Commit:"), "{text}");
    assert!(
        text.contains("Update:       checks are off (test build)"),
        "{text}"
    );
    assert!(text.contains("Blyg:         not connected"), "{text}");
    assert!(!text.contains('/'), "no paths: {text}");
}

/// Live: the host only (never the URL's path, never the token) and what the
/// backend found out about the server.
#[gpui_kit::test]
fn a_live_connection_shows_the_host_and_capabilities(cx: &mut TestAppContext) {
    use std::sync::Arc;

    use blyg_core::config::{MemoryTokenStore, TokenStore as _};
    use blyg_core::{Backend, ConfigStore};

    use crate::connection::{Connection, Mode, SwitchBackend};
    use crate::fake::FakeBackend;

    setup(cx);
    let dir = tempfile::tempdir().unwrap();
    let url = "https://blyg.example.com/";
    let tokens = MemoryTokenStore::default();
    tokens.set(url, "sekrit-owner-token").unwrap();
    let fake = Arc::new(FakeBackend::new());
    fake.set_provenance_available(false);
    let backend: Arc<dyn Backend> = fake;
    cx.update(|cx| {
        crate::settings::init(
            ConfigStore::in_memory(&format!("blyg-url = {url}\n")),
            Arc::new(tokens),
            None,
            cx,
        );
        cx.set_global(Connection {
            switch: SwitchBackend::new(backend, Mode::Live),
            data_dir: dir.path().to_path_buf(),
            verify: crate::connection::fake_verifier,
        });
    });
    let r = cx.update(|cx| super::report(cx));
    assert_eq!(
        r.connection,
        super::info::ConnectionInfo::Live {
            host: "blyg.example.com".into(),
            caps: super::info::capabilities(true, true, false),
        }
    );
    let text = r.copy_text();
    assert!(
        text.contains("Blyg:              blyg.example.com\n"),
        "{text}"
    );
    assert!(text.contains("AI disclosure:     no\n"), "{text}");
    assert!(!text.contains("sekrit"), "{text}");
}

/// ⌘W closes About, as each platform binds it: Ctrl+W on Windows, where
/// GPUI's `platform` modifier is the Windows key (the window used to read
/// `platform` itself, so Ctrl+W did nothing there).
#[gpui_kit::test]
fn close_window_closes_about_on_the_windows_key_table(cx: &mut TestAppContext) {
    close_window_closes_about_with(crate::platform_text::Platform::Windows, cx);
}

#[gpui_kit::test]
fn close_window_closes_about_on_the_mac_key_table(cx: &mut TestAppContext) {
    close_window_closes_about_with(crate::platform_text::Platform::Mac, cx);
}

fn close_window_closes_about_with(p: crate::platform_text::Platform, cx: &mut TestAppContext) {
    use crate::platform_text::Platform;
    setup(cx);
    cx.update(|cx| crate::windows_keys_tests::bind_keys_as(p, cx));
    cx.update(super::open);
    cx.run_until_parked();
    let h = cx.update(|cx| window(cx)).expect("open");
    let vcx = &mut VisualTestContext::from_window(h.into(), cx);
    vcx.run_until_parked();
    let close = match p {
        Platform::Mac => "cmd-w",
        Platform::Windows => "ctrl-w",
    };
    vcx.simulate_keystrokes(close);
    vcx.run_until_parked();
    assert_eq!(
        cx.update(|cx| cx.windows().len()),
        0,
        "{p:?}: {close} closed About"
    );
}

/// HIG 01:A17. (That it follows the size while it is open is held with the
/// main window's: `hig_visual_tests/text_scale_tests.rs` plays `about`.)
#[gpui_kit::test]
fn the_window_opens_at_the_interfaces_text_size(cx: &mut TestAppContext) {
    use crate::type_scale::UiScale;
    use gpui_kit::px;

    setup(cx);
    let mut prefs = cx.update(|cx| super::prefs(cx));
    prefs.ui_scale = UiScale::from_percent(150.);
    cx.update(|cx| super::open_with(prefs, cx));
    cx.run_until_parked();
    let h = cx.update(|cx| window(cx)).expect("open");
    let rem = h.update(cx, |_, window, _| window.rem_size());
    assert_eq!(rem.expect("open"), px(24.));
}
