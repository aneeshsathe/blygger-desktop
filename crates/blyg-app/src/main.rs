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

#[cfg(test)]
mod a11y_names_tests;
mod about; // --- about ---
mod ai;
mod app;
mod capture;
mod capture_service; // --- capture --- Services (macOS), clipboard chip (Windows)
mod cli;
mod composer; // --- composer --- (@-mentions and spellcheck)
mod connection;
mod dev_flags;
mod excerpt; // --- excerpts as written --- (studio 0.80)
mod fake;
mod fonts;
#[cfg(test)]
mod hig_deep_links_tests;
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
mod never_rename_tests;
mod ornament; // --- themes ---
mod platform;
mod platform_text;
mod prefs;
#[cfg(test)]
mod reduce_motion_tests;
mod scenes;
mod settings;
#[cfg(test)]
mod test_wait;
#[cfg(test)]
mod text_floor_tests;
mod theme;
mod theme_ext; // --- themes --- (chrome surfaces: sheets, popovers, fields)
mod title_marks; // --- title marks --- (studio 0.80)
mod update;
mod vm;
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
            flags.data_dir_override,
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

    let app = gpui_kit::application();
    // Dock click with no window open → reopen the main window.
    {
        let (b, f) = (backend.clone(), fake.clone());
        app.on_reopen(move |cx| {
            let alive =
                capture::main_window(cx).is_some_and(|h| h.update(cx, |_, _, _| ()).is_ok());
            if !alive {
                let prefs = settings::prefs(cx);
                open_main(b.clone(), f.clone(), prefs, Instant::now(), cx);
            }
        });
    }
    app.run(move |cx: &mut App| {
        gpui_kit::init(cx);
        platform::set_dock_icon_unless_bundled();
        platform::init(cx); // Windows: Esc closes the Menu panel
        settings::init(store, tokens, notice, cx);
        cx.set_global(themes); // --- themes ---
        ai::init(cx);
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
        refresh_menus(cx); // --- blyg switcher --- (Blyg › Switch To lists them)
        capture::init(backend.clone(), &prefs, cx);
        capture_service::init(cx); // --- capture ---
        // --- auto-update --- (off in fake mode, tests and BLYGGER_NO_UPDATE)
        update::init(state_dir, cx);
        about::init(cx); // --- about ---

        open_main(backend.clone(), fake.clone(), prefs.clone(), launched, cx);
        // Polite activation in automation: don't steal focus from the user.
        cx.activate(!no_activate());
    });
    ExitCode::SUCCESS
}

fn open_main(
    backend: Arc<dyn Backend>,
    fake: Option<Arc<FakeBackend>>,
    prefs: Prefs,
    launched: Instant,
    cx: &mut App,
) {
    let bounds = Bounds::centered(None, size(px(1100.), px(720.)), cx);
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(vm::window_title(settings::blyg_url(cx).as_deref()).into()),
            // Windows keeps its own title bar: GPUI draws no caption buttons
            // (minimise, maximise, close) into a transparent one.
            appears_transparent: cfg!(target_os = "macos"),
            traffic_light_position: Some(point(px(12.), px(11.))),
        }),
        window_min_size: Some(size(px(640.), px(360.))),
        app_id: Some(blyg_core::config::APP_ID.into()),
        focus: !no_activate(),
        ..Default::default()
    };
    match cx.open_window(opts, |window, cx| {
        cx.new(|cx| MainView::new(backend, fake, prefs, launched, window, cx))
    }) {
        Ok(handle) => {
            capture::set_main(handle, cx);
            if no_activate() {
                let _ = handle.update(cx, |_, window, _| order_front_regardless(window));
            }
            if let Some(scenario) = dev_flags::get().demo.scene {
                let _ = handle.update(cx, |view, window, cx| view.run_demo(scenario, window, cx));
            } else {
                // --- reading compose --- launch on the reading screen.
                let _ = handle.update(cx, |view, window, cx| view.launch_into_reading(window, cx));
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
pub(crate) fn refresh_menus(cx: &mut App) {
    let blygs = app::switcher::entries(cx);
    cx.set_menus(menus_with(composer::spellcheck_enabled(cx), &blygs));
}

#[cfg_attr(not(test), expect(dead_code, reason = "tests use it"))]
fn menus(spellcheck: bool) -> Vec<Menu> {
    menus_with(spellcheck, &[])
}

fn menus_with(spellcheck: bool, blygs: &[app::switcher::Entry]) -> Vec<Menu> {
    use gpui_kit::base::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
    vec![
        Menu {
            name: "Burrow".into(),
            items: vec![
                // --- about --- (also in Help)
                MenuItem::action("About Burrow", about::ShowAbout),
                MenuItem::separator(),
                MenuItem::action("Settings…", app::OpenSettings),
                MenuItem::action("Check for Updates…", update::CheckForUpdates), // --- auto-update ---
                MenuItem::action("Open Config File", app::OpenConfigFile),
                MenuItem::action("Reload Config", app::ReloadConfig),
                MenuItem::action("Quick Capture", app::ShowCapture),
                MenuItem::separator(),
                MenuItem::action("Connect…", app::switcher::ConnectBlyg),
                MenuItem::action("Disconnect…", app::Disconnect),
                MenuItem::separator(),
                MenuItem::action("Quit Burrow", app::Quit),
            ],
            disabled: false,
        },
        Menu {
            name: "Edit".into(),
            items: vec![
                MenuItem::action("Undo", Undo),
                MenuItem::action("Redo", Redo),
                MenuItem::separator(),
                MenuItem::action("Cut", Cut),
                MenuItem::action("Copy", Copy),
                MenuItem::action("Paste", Paste),
                MenuItem::action("Select All", SelectAll),
                // --- format ---
                MenuItem::separator(),
                MenuItem::submenu(Menu {
                    name: "Format".into(),
                    items: vec![
                        MenuItem::action("Bold", app::format::FormatBold),
                        MenuItem::action("Italic", app::format::FormatItalic),
                        MenuItem::action("Formula", app::format::InsertFormula),
                        // --- format row ---
                        MenuItem::action("Link", app::format::row::FormatLink),
                        MenuItem::action("Strikethrough", app::format::row::FormatStrike),
                        MenuItem::action("Superscript", app::format::row::FormatSuperscript),
                        MenuItem::action("Subscript", app::format::row::FormatSubscript),
                        MenuItem::action("Highlight", app::format::row::FormatHighlight),
                        MenuItem::action("Task List", app::format::row::TaskList),
                        MenuItem::action("Table", app::format::row::InsertTable),
                        MenuItem::action("Blockquote", app::format::row::FormatBlockquote),
                        MenuItem::action("Code Block", app::format::row::InsertCodeBlock),
                        MenuItem::action("Image Small", app::format::row::ImageSmall),
                        MenuItem::action("Image Medium", app::format::row::ImageMedium),
                        MenuItem::action("Image Full Width", app::format::row::ImageFull),
                        MenuItem::separator(),
                        MenuItem::action("Formatting Buttons", app::format::row::ToggleFormatRow),
                    ],
                    disabled: false,
                }),
                // --- composer ---
                MenuItem::submenu(Menu {
                    name: "Spelling".into(),
                    items: vec![
                        MenuItem::action("Check Spelling While Typing", composer::ToggleSpellcheck)
                            .checked(spellcheck),
                    ],
                    disabled: false,
                }),
            ],
            disabled: false,
        },
        Menu {
            name: "Post".into(),
            items: vec![
                MenuItem::action("New Post", app::NewDraft),
                MenuItem::action("Find…", app::FocusSearch),
                MenuItem::separator(),
                MenuItem::action("Publish…", app::Publish),
                MenuItem::action("Draft a Change Note", app::note_ai::DraftChangeNote), // --- access-ai ---
                MenuItem::action("Make Draft", app::scratch::MakeDraft),
                MenuItem::action("Fragment ⇄ Thread", app::ToggleKind),
                MenuItem::action("Open on the Web", app::OpenPermalink),
                MenuItem::action("Copy Link", app::upkeep::CopyLink), // --- upkeep ---
                MenuItem::action("Copies Elsewhere…", app::syndication::ShowCopiesElsewhere), // --- syndication ---
                MenuItem::separator(),
                MenuItem::action("Generate (TK)", ai::AiGenerate),
                MenuItem::action("Shorten to Fit 1000", ai::AiShorten),
                // --- reading & versions ---
                MenuItem::separator(),
                MenuItem::action("Versions…", app::reading::ShowVersions),
                MenuItem::action("Lineage…", app::reading::ShowLineage),
                MenuItem::action("Catch Up…", app::reading::catchup::CatchUp), // --- catch up ---
                MenuItem::action("Quote…", app::reading::QuotePicker),
                // --- own posts ---
                MenuItem::action("Reply", app::reading::own::ReplyToPost),
                MenuItem::action("Quote into a Thread", app::reading::own::QuotePost),
                MenuItem::action("Link Post · New Fragment", app::reading::own::LinkToPost),
                // --- hoppers ---
                MenuItem::action("Put in Hopper…", app::reading::hoppers::HopperPicker),
                // --- contacts ---
                MenuItem::action(
                    "Add Author to Contacts…",
                    app::reading::contacts::AddAuthorToContacts,
                ),
                // --- shelf ---
                MenuItem::action("Saved…", app::shelf::ShowShelf),
                MenuItem::action("Save / Remove from Saved", app::shelf::ToggleShelf),
                // --- tangles --- the quote tray, split view
                MenuItem::action("Put on Quote Tray", app::tray::AddToTray),
                MenuItem::action("Open Beside", app::split::OpenBeside),
                MenuItem::action("Quote Selection in Draft", app::notes::QuoteToDraft),
                MenuItem::action("Clip Page to Draft", app::browser::ClipPage), // --- capture ---
                // --- extensions ---
                MenuItem::action("Extensions…", app::extensions::ShowExtensions),
                // --- delete & withdraw ---
                MenuItem::separator(),
                MenuItem::action("Discard Changes…", app::discard::DiscardChanges),
                MenuItem::action("Delete Draft…", app::discard::DeleteDraft),
                MenuItem::action("Withdraw…", app::discard::Withdraw),
            ],
            disabled: false,
        },
        // --- reading & versions ---
        Menu {
            name: "Blyg".into(),
            items: vec![
                // --- blyg switcher ---
                MenuItem::action("Switch Blyg…", app::switcher::ShowBlygSwitcher),
                MenuItem::submenu(Menu {
                    name: "Switch To".into(),
                    items: app::switcher::menu_items(blygs),
                    disabled: false,
                }),
                MenuItem::action("Add a Blyg…", app::switcher::AddBlyg),
                MenuItem::action("Manage Blygs…", app::switcher::ManageBlygs),
                MenuItem::separator(),
                // --- end blyg switcher ---
                MenuItem::action("Reading", app::reading::ShowReading),
                // --- stream ---
                MenuItem::action("Stream", app::reading::stream::StreamMode),
                MenuItem::action("Reader", app::reading::stream::ReaderMode),
                // --- reading compose ---
                MenuItem::action("Compose While Reading", app::reading::compose::FocusCompose),
                // --- reader folders ---
                MenuItem::action("Sources Pane", app::reading::sources::ToggleSources),
                MenuItem::action("New Folder…", app::reading::sources::NewFolder),
                MenuItem::action("New Hopper…", app::reading::hoppers::NewHopper), // --- hoppers ---
                MenuItem::action("Publish Trail…", app::trails::PublishTrail),     // --- trails ---
                MenuItem::action("Check All Feeds Now", app::reading::sources::CheckFeeds),
                MenuItem::action("Mark All Read…", app::reading::sources::MarkAllRead),
                // --- agentic writer ---
                MenuItem::action(
                    "Write an Agentic Feed Edition Now",
                    app::reading::agentic_writer::WriteAgenticEdition,
                ),
                // --- agentic driver ---
                MenuItem::action(
                    "Regenerate the Agentic Feed Now",
                    app::reading::agentic::RegenerateAgentic,
                ),
                // --- browse ---
                MenuItem::action("Back", app::reading::browse::ReaderBack),
                MenuItem::action(
                    "Browsing History",
                    app::reading::browse::ToggleBrowseHistory,
                ),
                MenuItem::action("Responses", app::reading::ShowMentions),
                MenuItem::action("Subscriptions", app::reading::ShowSubscriptions),
                MenuItem::action("Contacts…", app::reading::contacts::ShowContacts), // --- contacts ---
                MenuItem::separator(),
                MenuItem::action("Subscribe…", app::reading::SubscribeTo),
                MenuItem::action(
                    "Subscribe to This Blyg…",
                    app::reading::agentic::SubscribeToThisBlyg,
                ), // --- agentic driver ---
                // --- OPML ---
                MenuItem::action(
                    "Import Subscriptions from OPML…",
                    app::reading::opml::ImportOpml,
                ),
                MenuItem::action(
                    "Export Subscriptions as OPML…",
                    app::reading::opml::ExportOpml,
                ),
                // --- discover ---
                MenuItem::action("Discover Blygs…", app::reading::discover::ShowDiscover),
                // --- studio 0.71 ---
                MenuItem::action("Retry Reads", app::reading::retry_reads::RetryReads),
                MenuItem::action("Site Settings…", app::reading::SiteSettings),
                // --- access-ai ---
                MenuItem::action("Client Access…", app::access::ShowClientAccess),
                MenuItem::action("AI on Your Blyg…", app::server_ai::ShowServerAi),
                // --- dictionary ---
                MenuItem::action("Dictionary…", app::server_ai::dictionary::ShowDictionary),
                MenuItem::action("Site…", app::site::ShowSite), // --- site ---
                // --- upkeep ---
                MenuItem::action("Stale Refs…", app::upkeep::ShowStaleQuotes),
                MenuItem::action("Signals…", app::upkeep::ShowSignals),
                // --- profiles ---
                MenuItem::separator(),
                MenuItem::action("Profile", app::profiles::ShowProfile),
                MenuItem::action("Open Profile…", app::profiles::OpenProfile),
                MenuItem::action("My Profile", app::profiles::MyProfile),
            ],
            disabled: false,
        },
        Menu {
            name: "View".into(),
            items: vec![
                // --- full editor ---
                MenuItem::action("Write", app::studio::ViewWrite),
                MenuItem::action("List + Editor + Preview", app::studio::ViewSplit),
                MenuItem::action("Full Editor", app::studio::ViewStudio),
                MenuItem::action("Preview", app::TogglePreview),
                MenuItem::action("Focus", app::focus::ToggleFocus), // --- focus ---
                MenuItem::action("Quiet Writing", app::quiet::ToggleQuietWriting), // --- quiet ---
                MenuItem::separator(),
                // --- palette ---
                MenuItem::action("Command Palette…", app::command_palette::ShowPalette),
                MenuItem::action("Nearby Thoughts", app::nearby::ToggleNearby), // --- nearby ---
                MenuItem::separator(),
                MenuItem::action("Bigger", app::FontBigger),
                MenuItem::action("Smaller", app::FontSmaller),
                MenuItem::action("Actual Size", app::FontReset),
                // --- split ---
                MenuItem::separator(),
                MenuItem::action("Left Post", app::split::FocusLeftPost),
                MenuItem::action("Right Post", app::split::FocusRightPost),
                // --- browser ---
                MenuItem::separator(),
                MenuItem::action("Open Browser…", app::browser::OpenBrowser),
                MenuItem::action("Show/Hide Browser Pane", app::browser::ToggleBrowser),
                MenuItem::action("Notes", app::notes::ToggleNotes), // --- notes ---
            ],
            disabled: false,
        },
        // --- onboarding ---
        Menu {
            name: "Help".into(),
            items: vec![
                MenuItem::action("Burrow Tutorial", app::onboarding::ShowTutorial),
                // --- about --- (also in the Burrow menu)
                MenuItem::separator(),
                MenuItem::action("About Burrow", about::ShowAbout),
            ],
            disabled: false,
        },
    ]
}

// --- buttons ---
#[cfg(test)]
mod menu_tests {
    use gpui_kit::MenuItem;

    /// Menus, shortcuts and toolbar buttons all come from `keymap::table()`:
    /// every menu item here is a table row with the same menu path and
    /// action, and every row with a menu is in a menu.
    #[test]
    fn menus_match_the_keymap_table() {
        let table = crate::keymap::table();
        let mut shown = Vec::new();
        for menu in super::menus(true) {
            let items: Vec<(String, MenuItem)> = if menu.name == "Edit" {
                // The standard text-editing items are gpui-base's actions;
                // only its submenus (Spelling) are ours.
                menu.items
                    .into_iter()
                    .filter_map(|i| match i {
                        MenuItem::Submenu(sub) => Some(sub),
                        _ => None,
                    })
                    .flat_map(|sub| {
                        let prefix = format!("Edit › {}", sub.name);
                        sub.items.into_iter().map(move |i| (prefix.clone(), i))
                    })
                    .collect()
            } else {
                let name = menu.name.to_string();
                menu.items.into_iter().map(|i| (name.clone(), i)).collect()
            };
            for (menu_name, item) in items {
                if let MenuItem::Action { name, action, .. } = item {
                    let path = format!("{menu_name} › {name}");
                    let action = action.name().rsplit("::").next().unwrap_or_default();
                    assert!(
                        table
                            .iter()
                            .any(|k| k.menu == Some(path.as_str()) && k.action == action),
                        "menu item {path} ({action}) isn't in keymap::table()"
                    );
                    shown.push(path);
                }
            }
        }
        for k in table.iter().filter_map(|k| k.menu) {
            assert!(
                shown.iter().any(|s| s == k),
                "{k} is in the table but no menu"
            );
        }
    }
}
