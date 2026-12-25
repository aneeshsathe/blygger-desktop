//! Burrow › About Burrow (also Help › About Burrow): a small window with
//! the version and build, the updater's state, the connection (host and
//! detected server capabilities, never the token), the data and config
//! paths, links, and "Copy build info" for bug reports.
//!
//! `info` holds the data and the copied text; this file is the window.

pub mod info;

#[cfg(test)]
mod tests;

use crate::a11y::GrowHit as _;
use crate::a11y::Scrolls as _;
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiScale, UiText as _, apply, len};
use std::path::{Path, PathBuf};
use std::time::Duration;

use blyg_core::ConfigStore;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::connection::{self, Mode};
use crate::prefs::Prefs;
use crate::theme::Rule;
use info::{BuildInfo, ConnectionInfo, Report, UpdateInfo}; // --- themes --- dividers

gpui_kit::actions!(blygger, [ShowAbout, CloseAbout]);

/// The About window's key context (keymap `Scope::About`): ⌘W (Ctrl+W on
/// Windows) closes it.
pub const CONTEXT: &str = "About";

/// `packaging/icon.svg` at 512 px, the same bytes as the Dock icon.
static ICON_PNG: &[u8] = include_bytes!("../../../../packaging/icon-512.png");

const W: f32 = 460.;
const H: f32 = 770.;

/// The open About window, if any (there's only ever one).
#[derive(Default)]
pub struct AboutGlobal {
    pub window: Option<WindowHandle<AboutView>>,
    /// It's on its way (GPUI opens a window on the event loop's next
    /// turn): another request opens no second one.
    opening: bool,
}

impl Global for AboutGlobal {}

/// Register the action (both menu items dispatch it).
pub fn init(cx: &mut App) {
    cx.set_global(AboutGlobal::default());
    // Deferred: dispatched from inside the About window itself, that window
    // is busy and couldn't be brought forward (a second one would open).
    cx.on_action(|_: &ShowAbout, cx| cx.defer(open));
}

/// The About window, if it's open.
pub fn window(cx: &App) -> Option<WindowHandle<AboutView>> {
    cx.try_global::<AboutGlobal>().and_then(|g| g.window)
}

/// Open the About window, or bring the open one forward.
pub fn open(cx: &mut App) {
    open_with(prefs(cx), cx);
}

/// The window follows the interface's text size while it is open.
pub(crate) fn scale_changed(scale: UiScale, cx: &mut App) {
    if let Some(h) = window(cx) {
        let _ = h.update(cx, |_, window, _| apply(scale, window));
    }
}

fn open_with(prefs: Prefs, cx: &mut App) {
    if let Some(h) = window(cx)
        && h.update(cx, |_, window, _| activate(window)).is_ok()
    {
        return;
    }
    if cx.default_global::<AboutGlobal>().opening {
        return;
    }
    crate::fonts::ensure(prefs.ui().bundled, cx);
    crate::fonts::ensure(prefs.writing().bundled, cx);
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(W), px(H)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some("About Burrow".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(12.), px(11.))),
        }),
        focus: !crate::no_activate(),
        is_resizable: false,
        is_minimizable: false,
        app_id: Some(blyg_core::config::APP_ID.into()),
        ..Default::default()
    };
    // GPUI opens it on the event loop's next turn.
    cx.default_global::<AboutGlobal>().opening = true;
    let opening = cx.open_window(opts, move |window, cx| {
        apply(prefs.ui_scale, window);
        cx.new(|cx| AboutView::new(window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = opening.await;
        cx.update(|cx| {
            cx.default_global::<AboutGlobal>().opening = false;
            match opened {
                Ok(h) => {
                    let _ = h.update(cx, |_, window, _| activate(window));
                    cx.default_global::<AboutGlobal>().window = Some(h);
                }
                Err(e) => eprintln!("blygger: couldn't open the About window: {e}"),
            }
        });
    })
    .detach();
}

fn activate(window: &mut Window) {
    if crate::no_activate() {
        crate::order_front_regardless(window);
    } else {
        window.activate_window();
    }
}

fn prefs(cx: &App) -> Prefs {
    let mut prefs = match cx.try_global::<crate::settings::AppConfig>() {
        Some(c) => Prefs::from_config(c.store.config()),
        None => Prefs::from_config(ConfigStore::in_memory("").config()),
    };
    prefs.apply_theme_override();
    prefs
}

fn data_dir(cx: &App) -> PathBuf {
    cx.try_global::<connection::Connection>()
        .map(|c| c.data_dir.clone())
        .unwrap_or_else(blyg_core::config::data_dir)
}

fn config_path(cx: &App) -> Option<PathBuf> {
    cx.try_global::<crate::settings::AppConfig>()
        .map(|c| c.store.primary().to_path_buf())
}

/// What the app knows about the server it's connected to.
fn connection_info(cx: &App) -> ConnectionInfo {
    let Some(c) = cx.try_global::<connection::Connection>() else {
        return ConnectionInfo::Disconnected;
    };
    let b = &c.switch;
    let caps = || {
        use blyg_core::Backend as _;
        info::capabilities(
            b.server_extensions()
                .unwrap_or_else(|| b.read_extensions_available()),
            b.read_state_sync(),
            b.provenance_available(),
        )
    };
    match c.switch.mode() {
        Mode::Disconnected => ConnectionInfo::Disconnected,
        Mode::Fake => ConnectionInfo::Sample { caps: caps() },
        Mode::Live => {
            let host = cx
                .try_global::<crate::settings::AppConfig>()
                .and_then(|a| a.store.config().blyg_url().and_then(crate::vm::url_host))
                .unwrap_or_else(|| "unknown".into());
            ConnectionInfo::Live { host, caps: caps() }
        }
    }
}

/// How this binary was built. Test builds say the same on every machine and
/// commit, as the window is laid out around it (`text_scale_tests`).
fn built() -> BuildInfo {
    let b = BuildInfo::current();
    if !cfg!(test) {
        return b;
    }
    BuildInfo {
        sha: "1a2b3c4d", // and dirty: the longest a commit gets here
        dirty: true,
        epoch: Some(1_790_517_780),
        profile: "debug",
        arch: "arm64",
        universal: false,
        ..b
    }
}

/// Everything the window shows (except the paths).
pub fn report(cx: &App) -> Report {
    let last_check = blyg_core::state::AppState::load(&data_dir(cx)).last_update_check;
    Report {
        build: built(),
        macos: if cfg!(test) {
            "15.6.1 (Build 24G90)".into() // as `built`
        } else {
            macos_version().to_string()
        },
        update: UpdateInfo {
            auto_update: prefs(cx).auto_update,
            last_check,
            status: crate::update::status_text(cx),
        },
        connection: connection_info(cx),
        server_outdated: cx
            .try_global::<connection::Connection>()
            .is_some_and(|c| blyg_core::Backend::server_outdated(&*c.switch)),
    }
}

/// The OS name and version for the report. Elsewhere than macOS: the OS name.
#[cfg(not(target_os = "macos"))]
pub fn macos_version() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else {
        std::env::consts::OS
    }
}

/// `15.6.1 (Build 24G90)`, from NSProcessInfo.
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "Cocoa FFI: NSProcessInfo's version string")]
pub fn macos_version() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| {
        use objc2::runtime::AnyObject;
        use objc2::{class, msg_send};
        // SAFETY: NSProcessInfo is thread-safe; nil is checked at each step
        // and the UTF-8 buffer is copied before the autoreleased string goes.
        let s = unsafe {
            let pi: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
            if pi.is_null() {
                return "unknown".into();
            }
            let s: *mut AnyObject = msg_send![pi, operatingSystemVersionString];
            if s.is_null() {
                return "unknown".into();
            }
            let p: *const std::ffi::c_char = msg_send![s, UTF8String];
            if p.is_null() {
                return "unknown".into();
            }
            std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
        };
        s.strip_prefix("Version ").unwrap_or(&s).to_string()
    })
}

/// Finder (Explorer on Windows), with `path` selected (or its folder, if it
/// doesn't exist yet).
#[expect(clippy::disallowed_types, reason = "Finder or Explorer shows the file")]
fn reveal(path: &Path) {
    if cfg!(target_os = "windows") {
        let mut cmd = std::process::Command::new("explorer.exe");
        if path.exists() {
            // One argument: Explorer parses `/select,` and the path itself.
            let mut arg = std::ffi::OsString::from("/select,");
            arg.push(path);
            cmd.arg(arg);
        } else if let Some(parent) = path.parent().filter(|p| p.exists()) {
            cmd.arg(parent);
        } else {
            return;
        }
        if let Err(e) = cmd.spawn() {
            eprintln!("blygger: couldn't open Explorer: {e}");
        }
        return;
    }
    let mut cmd = std::process::Command::new("/usr/bin/open");
    if path.exists() {
        cmd.arg("-R").arg(path);
    } else if let Some(parent) = path.parent().filter(|p| p.exists()) {
        cmd.arg(parent);
    } else {
        return;
    }
    if let Err(e) = cmd.spawn() {
        eprintln!("blygger: couldn't open Finder: {e}");
    }
}

pub struct AboutView {
    focus: FocusHandle,
    /// "Copied" shows on the button for a moment after a copy.
    copied: bool,
}

impl AboutView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        // Follow the system appearance when theme = system.
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();
        AboutView {
            focus,
            copied: false,
        }
    }

    pub fn copy_build_info(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(report(cx).copy_text()));
        self.copied = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1600))
                .await;
            let _ = this.update(cx, |v, cx| {
                v.copied = false;
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for AboutView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::a11y::frame(window);
        let mut prefs = prefs(cx);
        // --- themes ---
        let look = window.appearance();
        let theme = crate::theme::resolve(&prefs, look, crate::theme_inactive::active(window), cx);
        prefs.adopt_theme_fonts(&theme);
        crate::fonts::ensure(prefs.ui().bundled, cx);
        crate::fonts::ensure(prefs.writing().bundled, cx);
        let p = theme.palette;
        let large = UiScale::of(window).is_large();
        let ui_font: SharedString = prefs.ui().family.into();
        let serif: SharedString = prefs.writing().family.into();
        let r = report(cx);
        let b = &r.build;

        let label = |s: &'static str| {
            div()
                .w(len(104.))
                .flex_none()
                .pt(px(1.))
                .ui_text(TextSize::CaptionLarge)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.muted)
                .child(s)
        };
        let row = |l: &'static str, value: AnyElement| {
            div()
                .flex()
                .items_start()
                .gap(px(10.))
                .py(px(2.5))
                .child(label(l))
                .child(div().flex_1().min_w_0().child(value))
        };
        let text = |s: String| div().child(s).into_any_element();
        let section = |title: &'static str| {
            div()
                .mt(px(12.))
                .mb(px(4.))
                .pb(px(3.))
                .rule_b(&p)
                .ui_text(TextSize::CaptionLarge)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(crate::theme_ext::readable(
                    p.accent,
                    p.panel(),
                    crate::theme_ext::TEXT,
                ))
                .child(title)
        };
        // `about-x` is the debug selector; `about.x` the AX identifier.
        let ax_id = |id: &'static str| ElementId::Name(id.replacen('-', ".", 1).into());
        let link = |id: &'static str, s: &'static str| {
            crate::a11y::link(ax_id(id), s)
                .debug_selector(move || id.to_string())
                .cursor_pointer()
                .text_color(crate::theme_ext::readable(
                    p.accent,
                    p.panel(),
                    crate::theme_ext::TEXT,
                ))
                .hover(|s| s.underline())
                .child(s)
        };
        let button = |id: &'static str, s: SharedString| {
            crate::a11y::button(ax_id(id), s.clone())
                .debug_selector(move || id.to_string())
                .px(px(10.))
                .py(px(3.))
                .flex_none()
                .corner(theme.radii().button)
                .border_1()
                .border_color(p.edge())
                .bg(p.panel())
                .cursor_pointer()
                .hover(move |s| s.border_color(p.accent).text_color(p.accent_text()))
                .child(s)
        };
        let path_row = |l: &'static str, id: &'static str, path: Option<PathBuf>| {
            let shown = path
                .as_deref()
                .map(blyg_core::config::paths::tilde)
                .unwrap_or_else(|| "unknown".into());
            // The path wraps in the value column; the link sits under the
            // label, so a long path doesn't squeeze it.
            div()
                .flex()
                .items_start()
                .gap(px(10.))
                .py(px(2.5))
                .child(
                    div()
                        .w(len(104.))
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(label(l))
                        .when_some(path, |d, path| {
                            d.child(
                                link(id, "Reveal in Finder")
                                    .aria_label(format!("Reveal {l} in Finder"))
                                    .ui_text(TextSize::Small)
                                    .on_click(move |_, _, _| reveal(&path)),
                            )
                        }),
                )
                .child(div().flex_1().min_w_0().child(shown))
        };

        let header = div()
            .flex()
            .items_center()
            .gap(px(16.))
            .child(
                img(std::sync::Arc::new(Image::from_bytes(
                    ImageFormat::Png,
                    ICON_PNG.to_vec(),
                )))
                .size(px(72.))
                .flex_none(),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .when(large, |d| d.flex_1().min_w_0())
                    .gap(px(2.))
                    .child(
                        div()
                            .font_family(serif.clone())
                            .ui_text(TextSize::Display28)
                            .child("Burrow"),
                    )
                    .child(div().text_color(p.muted).child(format!(
                        "Version {} ({})",
                        b.version,
                        b.commit()
                    )))
                    .child(
                        div()
                            .font_family(serif)
                            .italic()
                            .text_color(p.muted)
                            .child("Burrow is a blygger client."),
                    )
                    .child(
                        link("about-contributors", "Made by its contributors")
                            .on_click(|_, _, cx| cx.open_url(info::CONTRIBUTORS_URL)),
                    ),
            );

        let caps = r.connection.caps().iter().map(|c| {
            row(
                c.label,
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .size(px(7.))
                            .capsule()
                            .when(c.on, |d| {
                                d.bg(crate::theme_ext::readable(
                                    p.green,
                                    p.bg,
                                    crate::theme_ext::MARK,
                                ))
                            })
                            .when(!c.on, |d| d.border_1().border_color(p.grey)),
                    )
                    .child(if c.on { "yes" } else { "no" })
                    .into_any_element(),
            )
        });

        let version = b.version;
        // Its own window, not a sheet over one: a group, not a modal dialog.
        crate::a11y::group("about.window", "About Burrow")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &CloseAbout, window, _| {
                window.remove_window();
            }))
            .on_key_down(cx.listener(|_, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    window.remove_window();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .text_color(p.ink)
            .font_family(ui_font)
            .ui_text(TextSize::CalloutLarge)
            // The transparent title bar: a drag area the height of the
            // main window's.
            .child(
                div()
                    .h(px(34.))
                    .flex_none()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .id("about-body")
                    .flex_1()
                    .min_h_0()
                    .scrolls_y()
                    .px(px(28.))
                    .pb(px(12.))
                    .child(header)
                    .child(section("BUILD"))
                    .child(row("Commit", text(b.commit())))
                    .child(row("Built", text(b.date())))
                    .child(row("Profile", text(b.profile.to_string())))
                    .child(row("Architecture", text(b.arch_line())))
                    .child(row("macOS", text(r.macos.clone())))
                    .child(section("UPDATES"))
                    .child(row(
                        "Auto-update",
                        text(info::auto_update_value(r.update.auto_update).to_string()),
                    ))
                    .child(row("Last check", text(r.update.last_check_text())))
                    .child(row("Status", text(r.update.status.clone())))
                    .child(
                        div().pl(len(114.)).pt(px(4.)).flex().child(
                            button("about-check", "Check for Updates…".into())
                                .on_click(|_, _, cx| cx.defer(crate::update::check_now)),
                        ),
                    )
                    .child(section("CONNECTION"))
                    .child(row("Blyg", text(r.connection.summary())))
                    .children(caps)
                    // Older than studio 0.47: as the status bar says.
                    .when(r.server_outdated, |d| {
                        d.child(
                            div()
                                .pl(len(114.))
                                .pt(px(4.))
                                .line_height(relative(1.4))
                                .child(
                                    div()
                                        .text_color(p.warn_text())
                                        .child(crate::app::server_notice::OUTDATED_TOAST),
                                )
                                .child(div().text_color(p.muted).child(crate::keymap::hint(
                                    crate::app::server_notice::OUTDATED_ABOUT,
                                )))
                                .child(
                                    crate::a11y::link(
                                        "about.server-help",
                                        crate::app::server_notice::OUTDATED_LINK,
                                    )
                                    .hit_tall(17.5)
                                    .mt(px(1.5)) // 3, less the growth
                                    .cursor_pointer()
                                    .text_color(p.accent_text())
                                    .hover(|s| s.underline())
                                    .child(crate::app::server_notice::OUTDATED_LINK)
                                    .on_click(|_, _, cx| {
                                        cx.open_url(crate::app::server_notice::SERVER_HELP_URL)
                                    }),
                                ),
                        )
                    })
                    .child(section("FILES"))
                    .child(path_row("Data", "about-reveal-data", Some(data_dir(cx))))
                    .child(path_row("Config", "about-reveal-config", config_path(cx))),
            )
            .child(
                div()
                    .flex_none()
                    .px(px(28.))
                    .py(px(10.))
                    .flex()
                    .when(large, |d| d.flex_wrap())
                    .items_center()
                    .gap(px(12.))
                    .bg(p.panel())
                    .rule_t(&p)
                    .child(link("about-github", "GitHub").on_click(|_, _, cx| {
                        cx.open_url(&info::repo_url());
                    }))
                    .child(div().text_color(p.muted).child("·"))
                    .child(
                        link("about-release", "Release notes").on_click(move |_, _, cx| {
                            cx.open_url(&info::release_url(version));
                        }),
                    )
                    .child(div().text_color(p.muted).child("·"))
                    .child(link("about-license", "License").on_click(|_, _, cx| {
                        cx.open_url(&info::license_url());
                    }))
                    .child(div().flex_1())
                    .child(
                        button(
                            "about-copy",
                            if self.copied {
                                "Copied".into()
                            } else {
                                "Copy build info".into()
                            },
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.copy_build_info(cx))),
                    ),
            )
    }
}

/// `BLYGGER_DEMO=about`: open the window; with `BLYGGER_SNAPSHOT`, save its
/// frame (in a `blygger_snap` build; see reading/demo.rs) and quit.
pub fn demo(step: usize, cx: &mut App) {
    match step {
        0 => open(cx),
        2 => {
            let (Some(h), Some(path)) = (window(cx), crate::dev_flags::get().snapshot.path.clone())
            else {
                return;
            };
            let _ = h.update(cx, |_, window, cx| {
                cx.spawn_in(window, async move |_, cx| {
                    for _ in 0..3 {
                        let _ = cx.update(|window, cx| window.draw(cx).clear(cx));
                        cx.background_executor()
                            .timer(Duration::from_millis(300))
                            .await;
                    }
                    let _ = cx.update(|window, cx| {
                        window.draw(cx).clear(cx);
                        crate::app::reading::demo::snap::save_frame(window, &path);
                        cx.quit();
                    });
                })
                .detach();
            });
        }
        _ => {}
    }
}
