//! Burrow: a Notational-Velocity-style GPUI client for a blyg.
//!
//! With a `blyg-url` in the config and its owner token in the Keychain, the
//! app runs on `LiveBackend` (local SQLite + sync with the blyg). With none,
//! it asks you to connect one. `BLYGGER_FAKE=1 cargo run -p blyg-app` runs
//! the full UI on in-memory sample data instead (see `connection.rs`).
//!
//! Settings come from one plain-text config file (see `blygger +show-config
//! --default --docs`); `blygger +action` runs a command-line action instead
//! of the app (see `cli.rs`).

// A GUI program on Windows, so no console window opens behind the app.
// Debug builds keep the console for their logs.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod a11y; // HIG 01:A1: roles, names and keys for hand-built controls
mod a11y_display; // HIG 03:M-D, M-E: Reduce Transparency, Increase Contrast…
#[cfg(test)]
mod a11y_display_tests;
#[cfg(test)]
mod a11y_names_tests;
mod a11y_scroll; // HIG 01: a control out of view, for a screen reader
#[cfg(test)]
mod a11y_scroll_tests;
#[cfg(test)]
mod a11y_spoken_tests;
#[cfg(test)]
mod a11y_support_tests;
#[cfg(test)]
mod a11y_tests;
mod about; // --- about ---
mod ai;
mod app;
mod ax_marks; // HIG 01:A8: the marks and small pictures in words
mod ax_reveal; // HIG 01 R6: a screen reader walks past a long list's view
#[cfg(test)]
mod ax_reveal_tests;
#[cfg(test)]
mod capsule_tests;
mod capture;
mod capture_service; // --- capture --- Services (macOS), clipboard chip (Windows)
mod cli;
mod composer; // --- composer --- (@-mentions and spellcheck)
mod connection;
mod deeplink; // HIG 04:T3: blygger:// links open panels
mod dev_flags;
mod excerpt; // --- excerpts as written --- (studio 0.80)
mod fake;
mod fonts;
#[cfg(test)]
mod hig_deep_links_tests;
#[cfg(test)]
mod hig_icons_tests;
#[cfg(test)]
mod hig_menu_structure_tests;
#[cfg(test)]
mod hig_ratchet_tests;
#[cfg(test)]
mod hig_scan_tests;
#[cfg(test)]
mod hig_standard_keys_tests;
#[cfg(test)]
mod hig_toggle_state_tests;
#[cfg(test)]
mod hig_visual_tests;
mod image_fit; // --- image resize --- shrink before upload (studio 0.78)
mod images;
#[cfg(test)]
mod key_handlers_tests;
mod keymap;
#[cfg(test)]
mod keymap_docs;
#[cfg(test)]
mod markdown_link_tests;
mod menu_bar; // the menu bar and the Dock menu, per platform
#[cfg(test)]
mod menu_bar_tests;
#[cfg(test)]
mod never_rename_tests;
mod notify_sink; // HIG 04:T5: the one sink for notifications and the badge
#[cfg(test)]
mod notify_sink_tests;
mod ocr;
mod ornament; // --- themes ---
mod platform;
mod platform_text;
mod post_ax; // HIG 01 R6: a post's words as accessibility nodes
#[cfg(test)]
mod post_ax_tests;
mod prefs;
#[cfg(test)]
mod radii_tests;
#[cfg(test)]
mod real_fonts_tests;
#[cfg(test)]
mod reduce_motion_tests;
mod scenes;
mod settings;
mod share; // HIG 04:T4: the share sheet
#[cfg(test)]
mod share_tests;
#[cfg(test)]
mod studio_words_tests;
mod system_accent; // HIG 03:M-H: the system's accent colour
#[cfg(test)]
mod system_accent_tests;
#[cfg(test)]
mod test_wait;
mod theme;
mod theme_ext; // --- themes --- (chrome surfaces: sheets, popovers, fields)
mod theme_inactive; // HIG 03:M-G: an inactive window's quiet palette
#[cfg(test)]
mod theme_pairs_tests;
mod title_marks; // --- title marks --- (studio 0.80)
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the setting that scales it comes next (HIG 01:A17)"
    )
)]
mod type_scale; // HIG 01:A17: the interface's text sizes and their scale
#[cfg(test)]
mod type_scale_tests;
mod under_rows; // the sidebar ornaments' strength under rows (HIG 03)
mod update;
mod vm;
mod window_frame; // --- window frame --- the main window reopens where it was
#[cfg(test)]
mod window_frame_tests;
#[cfg(test)]
mod windows_keys_tests;
// --- format row --- the formatting row's laws, the TK position law,
// image resizing and studio 0.78's settings.
#[cfg(test)]
mod excerpt_tests; // --- excerpts as written --- (studio 0.80)
#[cfg(test)]
#[path = "app/format_text_tests.rs"]
mod format_text_tests;
#[cfg(test)]
mod image_fit_tests;
#[cfg(test)]
mod settings_0_78_tests;
#[cfg(test)]
#[path = "app/text_blocks_tests.rs"]
mod text_blocks_tests;
#[cfg(test)]
mod title_marks_tests;
#[cfg(test)]
#[path = "app/tk_position_tests.rs"]
mod tk_position_tests;
#[cfg(test)]
mod ux035_tests;
// The WebView2 hosting shared by the preview and the browser pane.
#[cfg(all(target_os = "windows", not(test)))]
mod webview2_host;
#[cfg(target_os = "windows")]
mod windows_menu;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use blyg_core::config::{ConfigFiles, MemoryTokenStore, TokenStore};
use blyg_core::{Backend, ConfigStore};
use gpui_kit::*;

use app::MainView;
use connection::{Connection, Disconnected, Mode, SwitchBackend};
use fake::FakeBackend;
use prefs::Prefs;

fn main() -> ExitCode {
    #[cfg(target_os = "windows")]
    dev_flags::prefer_swap_chain();
    #[cfg(target_os = "windows")]
    install_crash_log();
    let flags = match dev_flags::init() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("blygger: {e}");
            return ExitCode::from(2);
        }
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    // A `.verify` bundle (burrow-verify.sh --bundle) started without the
    // script's fake mode and data dir would run on the real data: refuse an
    // app start and every `+action` that reads config or data.
    #[cfg(target_os = "macos")]
    {
        let action = match cli::route(&args) {
            cli::Route::Action(a, _) => Some(a),
            cli::Route::App => None,
        };
        if let Some(e) = platform::verify_bundle_refusal_for(
            action,
            platform::main_bundle_id().as_deref(),
            flags.fake.on,
            // Not whether they're set: an empty one means the real place.
            blyg_core::config::paths::own_data_dir(),
            blyg_core::config::paths::own_config(),
        ) {
            eprintln!("blygger: {e}");
            return ExitCode::from(2);
        }
    }
    if let Some(code) = cli::run(&args) {
        return code;
    }
    // Past `--version`, `--help` and every `+action`: this is an app start.
    // Before any window, config or backend work.
    if let Err(e) = dev_flags::refuse_ignored() {
        eprintln!("blygger: {e}");
        return ExitCode::from(2);
    }
    let launched = Instant::now();

    let files = ConfigFiles::discover();
    let notice = settings::migrate_on_launch(&files.primary);
    let themes_dir = files.themes_dir();
    let store = ConfigStore::open(files);
    let themes = theme::Themes::load(Some(themes_dir));
    for d in settings::diagnostics(store.loaded(), &themes.registry) {
        eprintln!("blygger: {d}");
    }
    // --- extensions --- lines naming no installed extension, ungranted
    // capabilities, bad manifests (as `+validate-config` says).
    for d in cli::extension_diagnostics(&store) {
        eprintln!("blygger: {d}");
    }
    let mut prefs = Prefs::from_config(store.config());
    prefs.apply_theme_override();
    // Fake mode never touches the real Keychain.
    let fake_mode = flags.fake.on;
    // BLYGGER_TEST_TOKEN (automation against a local `wrangler dev`): an
    // in-memory token for the configured blyg-url, and no Keychain at all.
    let tokens: Arc<dyn TokenStore> = if fake_mode {
        Arc::new(MemoryTokenStore::default())
    } else if let Some(t) = &flags.test_token {
        let m = MemoryTokenStore::default();
        if let Some(u) = store.config().blyg_url() {
            let _ = m.set(u, t.trim());
        }
        Arc::new(m)
    } else {
        Arc::new(blyg_core::config::KeychainTokenStore)
    };

    // Which backend: fake (dev), live (a configured blyg with a token), or
    // disconnected until the Connect sheet succeeds.
    let data_dir = blyg_core::config::data_dir();
    images::init(&data_dir);
    let fake = fake_mode.then(|| Arc::new(FakeBackend::new()));
    // BLYGGER_FAKE_NO_PROVENANCE=1: act like a Worker without the provenance
    // extension (to see the publish-without-disclosure warning).
    if let Some(f) = &fake
        && flags.fake.no_provenance
    {
        f.set_provenance_available(false);
    }
    let (inner, mode): (Arc<dyn Backend>, Mode) = match (&fake, store.config().blyg_url()) {
        (Some(f), _) => (f.clone(), Mode::Fake),
        (None, Some(url)) => {
            match connection::open_live(&data_dir, url, &tokens, store.config().sync_cadence()) {
                Ok(Some(live)) => (live, Mode::Live),
                Ok(None) => {
                    eprintln!("blygger: no owner token for {url} in the Keychain; connect again");
                    (Arc::new(Disconnected), Mode::Disconnected)
                }
                Err(e) => {
                    eprintln!("blygger: couldn't open the local database: {e}");
                    (Arc::new(Disconnected), Mode::Disconnected)
                }
            }
        }
        (None, None) => (Arc::new(Disconnected), Mode::Disconnected),
    };
    if flags.timing {
        println!("backend={mode:?}");
    }
    // --- blyg switcher --- fake mode: each blyg its own sample backend.
    let opener = fake
        .as_ref()
        .map(|f| connection::fake_opener(f.clone(), store.config().blyg_url()));
    let switch = SwitchBackend::new(inner, mode);
    // --- blyg switcher --- the folder the live blyg was opened on.
    if mode == Mode::Live {
        switch.set_live_dir(
            store
                .config()
                .blyg_url()
                .map(|u| blyg_core::config::blygs::data_dir_for(&data_dir, u)),
        );
    }
    let backend: Arc<dyn Backend> = switch.clone();
    let connection = Connection {
        switch,
        data_dir,
        verify: if fake_mode {
            connection::fake_verifier
        } else {
            connection::live_verifier
        },
    };

    let state_dir = connection.data_dir.clone(); // --- auto-update ---

    platform::one_full_screen_item(); // before AppKit builds the View menu
    let app = gpui_kit::application();
    // Open the main window again: a Dock click with none open, or a Dock
    // menu command after File › Close Window (`menu_bar::Reopen`).
    let reopen: menu_bar::OpenMain = {
        let (b, f) = (backend.clone(), fake.clone());
        std::rc::Rc::new(move |cx: &mut App| {
            let prefs = settings::prefs(cx);
            open_main(b.clone(), f.clone(), prefs, Instant::now(), cx)
        })
    };
    {
        let reopen = reopen.clone();
        app.on_reopen(move |cx| {
            let alive =
                capture::main_window(cx).is_some_and(|h| h.update(cx, |_, _, _| ()).is_ok());
            if !alive {
                reopen(cx).detach();
            }
        });
    }
    // HIG 04:T3: `blygger:` links, from macOS or the command line.
    let incoming = deeplink::listen(&app, &args);
    app.run(move |cx: &mut App| {
        gpui_kit::init(cx);
        a11y_display::watch(cx); // HIG 03:M-D, M-E
        platform::set_dock_icon_unless_bundled();
        platform::init(cx); // Windows: Esc closes the Menu panel
        settings::init(store, tokens, notice, cx);
        cx.set_global(themes); // --- themes ---
        ai::init(cx);
        // --- error log file --- Help › Error Log… lists the last run's
        // errors too, kept in the data folder.
        // Not in the real data folder on the sample data (`kept_in`).
        if let Some(dir) =
            app::edit::error_log_file::kept_in(dev_flags::get(), &connection.data_dir)
        {
            app::edit::error_log_file::keep(dir, cx);
        }
        cx.set_global(connection);
        if let Some(o) = opener {
            cx.set_global(connection::BlygOpener(o)); // --- blyg switcher ---
        }
        // A remote image (a profile avatar) landed in the cache: repaint.
        {
            let (tx, rx) = async_channel::unbounded::<()>();
            images::set_on_loaded(move || {
                let _ = tx.try_send(());
            });
            cx.spawn(async move |cx| {
                while rx.recv().await.is_ok() {
                    cx.update(|cx| cx.refresh_windows());
                }
            })
            .detach();
        }
        fonts::ensure(prefs.writing().bundled, cx);
        fonts::ensure(prefs.ui().bundled, cx);
        // Status bar, hints and pills are always Inter (as in the mock).
        fonts::ensure(Some(fonts::Bundle::Inter), cx);

        app::bind_keys(cx);
        cx.on_action(|_: &app::Quit, cx| cx.quit());
        cx.on_action(|_: &app::ShowCapture, cx| capture::toggle(cx));
        // --- composer --- the system spell checker, on unless `spellcheck = false`.
        composer::init(composer::system_engine(), prefs.spellcheck, cx);
        cx.on_action(|_: &composer::ToggleSpellcheck, cx| {
            if let Err(e) = composer::toggle_spellcheck(cx) {
                eprintln!("blygger: {e}");
            }
        });
        cx.set_global(menu_bar::Reopen(reopen));
        menu_bar::init(cx); // Hide, the Window menu, full screen, the Dock menu
        refresh_menus(cx); // --- blyg switcher --- (Blyg › Switch To lists them)
        capture::init(backend.clone(), &prefs, cx);
        capture_service::init(cx); // --- capture ---
        deeplink::init(incoming, cx); // HIG 04:T3
        notify_sink::init(cx); // HIG 04:T5
        // --- auto-update --- (off in fake mode, tests and BLYGGER_NO_UPDATE)
        update::init(state_dir, cx);
        about::init(cx); // --- about ---

        open_main(backend.clone(), fake.clone(), prefs.clone(), launched, cx).detach();
        // Polite activation in automation: don't steal focus from the user.
        cx.activate(!no_activate());
    });
    ExitCode::SUCCESS
}

/// The main window's options: it opens at `opening`, on its display.
fn main_window_options(
    opening: window_frame::Opening,
    title: String,
    focus: bool,
) -> WindowOptions {
    let (min_w, min_h) = window_frame::MIN_SIZE;
    WindowOptions {
        window_bounds: Some(opening.bounds),
        display_id: opening.display,
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            // Windows keeps its own title bar: GPUI draws no caption buttons
            // (minimise, maximise, close) into a transparent one.
            appears_transparent: cfg!(target_os = "macos"),
            traffic_light_position: Some(app::bars::traffic_lights(type_scale::UiScale::DEFAULT)),
        }),
        window_min_size: Some(size(px(min_w), px(min_h))),
        app_id: Some(blyg_core::config::APP_ID.into()),
        focus,
        ..Default::default()
    }
}

/// Opens the main window. GPUI opens a window on the next turn of the
/// event loop, so this hands back a task that finishes once the window is
/// open and set up: await it to act on the window, or drop it. The open
/// itself is detached here, so dropping the task cancels nothing (GPUI
/// cancels a window whose open task is dropped). While one is opening,
/// another call opens none and its task waits for that one: a second main
/// window would take the backend's events from the first.
fn open_main(
    backend: Arc<dyn Backend>,
    fake: Option<Arc<FakeBackend>>,
    prefs: Prefs,
    launched: Instant,
    cx: &mut App,
) -> Task<()> {
    if let Some(MainOpening(open)) = cx.try_global::<MainOpening>()
        && let Some(open) = open.clone()
        && !open.is_closed()
    {
        return wait_for(open, cx);
    }
    let (done, open) = async_channel::bounded::<()>(1);
    cx.set_global(MainOpening(Some(open.clone())));
    let title = app::window_title::opening(settings::blyg_url(cx).as_deref());
    let opts = main_window_options(window_frame::opening(cx), title, !no_activate());
    let opening = cx.open_window(opts, move |window, cx| {
        let view = cx.new(|cx| MainView::new(backend, fake, prefs, launched, window, cx));
        // Before the first frame, so it's drawn on the screen it opens on.
        view.update(cx, |view, cx| {
            if let Some(scenario) = dev_flags::get().demo.scene {
                view.run_demo(scenario, window, cx);
            } else {
                // --- restore --- where the last window was left, else
                // on the reading screen.
                view.relaunch(window, cx);
            }
        });
        view
    });
    cx.spawn(async move |cx| {
        let opened = opening.await;
        cx.update(|cx| {
            cx.set_global(MainOpening(None));
            main_opened(opened, cx);
        });
        drop(done);
    })
    .detach();
    wait_for(open, cx)
}

/// Finishes once the open `open` belongs to is done: its channel closes
/// when the last sender, the open's task, is gone.
fn wait_for(open: async_channel::Receiver<()>, cx: &mut App) -> Task<()> {
    cx.spawn(async move |_| {
        let _ = open.recv().await;
    })
}

/// The main window on its way: what a second `open_main` waits on.
struct MainOpening(Option<async_channel::Receiver<()>>);

impl Global for MainOpening {}

/// What `open_main` does once the window is open.
fn main_opened(opened: Result<WindowHandle<MainView>, impl std::fmt::Display>, cx: &mut App) {
    match opened {
        Ok(handle) => {
            capture::set_main(handle, cx);
            menu_bar::follow_full_screen(handle, cx);
            if let Some(dir) = window_frame::data_dir(cx) {
                window_frame::keep(handle.into(), dir, cx);
            }
            let _ = handle.update(cx, |_, window, _| platform::answer_hit_tests(window));
            if no_activate() {
                let _ = handle.update(cx, |_, window, _| order_front_regardless(window));
            }
        }
        Err(e) => eprintln!("blygger: couldn't open the main window: {e}"),
    }
}

/// Windows: a GUI program has nowhere to print a panic, and a panic inside
/// a window callback ends the process at once. Write what happened to
/// `%LOCALAPPDATA%\Blygger\crash.log` (the latest crash only) and say so.
#[cfg(target_os = "windows")]
#[expect(unsafe_code, reason = "Win32 FFI: MessageBoxW from the panic hook")]
fn install_crash_log() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let dir = blyg_core::config::data_dir();
        let path = dir.join("crash.log");
        let report = format!(
            "Burrow {} crashed at {}\n\n{info}\n\n{}\n",
            env!("CARGO_PKG_VERSION"),
            chrono::Utc::now().to_rfc3339(),
            std::backtrace::Backtrace::force_capture()
        );
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&path, report);
        previous(info);
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
        }
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let text = wide(&format!(
            "Burrow hit a bug and has to close.\n\nWhat happened is saved in {}",
            path.display()
        ));
        let caption = wide("Burrow");
        const MB_ICONERROR: u32 = 0x10;
        // SAFETY: two NUL-terminated UTF-16 strings that outlive the call.
        unsafe { MessageBoxW(0, text.as_ptr(), caption.as_ptr(), MB_ICONERROR) };
    }));
}

/// Run a backend call that parses other people's content (profiles, public
/// items) on a background thread, turning a parser panic into an error. A
/// panic that escapes a background task aborts the whole app.
pub(crate) fn guarded<T>(f: impl FnOnce() -> blyg_core::Result<T>) -> blyg_core::Result<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| {
        Err(blyg_core::CoreError::Other(
            "couldn't read that page (it has something Burrow didn't expect)".into(),
        ))
    })
}

/// `BLYGGER_NO_ACTIVATE=1`: never take focus from the frontmost app (used by
/// automated screenshot runs so they can't swallow the user's keystrokes).
pub fn no_activate() -> bool {
    dev_flags::get().no_activate
}

/// Show a window without activating the app (automation only): an app that
/// never activates doesn't get its windows ordered in otherwise.
#[cfg(not(target_os = "macos"))]
pub fn order_front_regardless(_window: &Window) {}

/// Show a window without activating the app (automation only): an app that
/// never activates doesn't get its windows ordered in otherwise.
#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "Cocoa FFI: orderFrontRegardless on the window's NSWindow"
)]
pub fn order_front_regardless(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    if let RawWindowHandle::AppKit(h) = handle.as_raw() {
        let view = h.ns_view.as_ptr() as *mut objc2::runtime::AnyObject;
        // SAFETY: ns_view is a live NSView owned by this window; we're on the
        // main thread (GPUI's foreground executor).
        unsafe {
            let ns_window: *mut objc2::runtime::AnyObject = objc2::msg_send![view, window];
            if !ns_window.is_null() {
                let _: () = objc2::msg_send![ns_window, orderFrontRegardless];
            }
        }
    }
}

/// --- composer --- Rebuild the menu bar (the Spelling item's check mark).
/// --- blyg switcher --- and Blyg › Switch To (the signed-in blygs).
/// The main window's toggles too (`menu_bar::Toggles`).
pub(crate) fn refresh_menus(cx: &mut App) {
    let blygs = app::switcher::entries(cx);
    let (undo, redo) = app::undo::names(cx);
    let state = menu_bar::MenuState {
        spellcheck: composer::spellcheck_enabled(cx),
        blygs: &blygs,
        full_screen: menu_bar::full_screen(cx),
        toggles: menu_bar::toggles(cx),
        undo,
        redo,
    };
    cx.set_menus(menu_bar::bar(platform_text::Platform::HERE, &state));
    menu_bar::built(cx);
    platform::give_appkit_the_services_menu();
}
