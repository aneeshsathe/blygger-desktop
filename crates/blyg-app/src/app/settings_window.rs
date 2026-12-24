//! --- settings window --- Settings in a window of its own (HIG *settings*
//! › macOS; the HIG plan's `02:T10` and its Decisions): ⌘, (Ctrl+, on
//! Windows) opens it, or brings the open one forward; there's only ever
//! one. Its title is "Burrow Settings", and it can't be minimised or zoomed
//! (those buttons are dimmed: it isn't resizable or minimisable). Esc, its
//! close button or the window's own close button shut it, and it reopens
//! on the part of the page it was left on, in this session and after a
//! relaunch (`state.json`'s `settings_scroll`), unless a size was being
//! tried as it closed or the interface's size has changed since: the page
//! is laid out anew then, and it opens at its top.
//!
//! The content is the page it always was, `render_settings_page` on the
//! main window's `MainView`, which keeps the page's state (`settings`) and
//! answers its clicks and keys: only the host changed. The window's own
//! view, [`SettingsHost`], draws that page in its own theme (quiet while
//! it is behind, `theme_inactive`) at the interface's text size, under the
//! main window's key context, so the page's keys are the ones it had.
//! A change made there (a theme, a size) reaches the main window as it
//! draws next (`settings_follow`).
//!
//! What it doesn't do: there's no toolbar of panes yet (the page is one
//! scrolling page, its sections in order); the title doesn't name a pane.

use std::sync::Arc;

use blyg_core::state::AppState;
use gpui_kit::base::input::InputState;
use gpui_kit::*;

use super::MainView;
use super::settings_page::SettingsSheet;
use crate::theme::Theme;

/// The window's title.
pub(crate) const TITLE: &str = "Burrow Settings";
/// Its size when it opens, in points, at 100%: it is as much wider as the
/// interface's text is larger (`width`), so the page wraps as it does at
/// 100%, and scrolls for the rest.
const SIZE: (f32, f32) = (720., 680.);

/// The window's width at the interface size `scale`.
fn width(scale: crate::type_scale::UiScale) -> Pixels {
    px(SIZE.0 * scale.get())
}

/// The open Settings window, if any (there's only ever one).
#[derive(Default)]
struct SettingsWindow {
    window: Option<WindowHandle<SettingsHost>>,
    /// It's on its way (GPUI opens a window on the event loop's next
    /// turn): another ⌘, opens no second one.
    opening: bool,
    /// The interface's size (percent) as it last closed, this session: a
    /// place kept at another size is no place on this one.
    closed_at: Option<u16>,
}

impl Global for SettingsWindow {}

/// The Settings window, while it's open.
pub(crate) fn window(cx: &App) -> Option<WindowHandle<SettingsHost>> {
    cx.try_global::<SettingsWindow>().and_then(|g| g.window)
}

/// The window's options: titled, centred, minimise and zoom dimmed.
/// The open Settings window's own test context, drawn and settled: what it
/// shows is read from it, and its keys are sent to it.
#[cfg(test)]
pub(crate) fn test_cx(cx: &mut gpui_kit::VisualTestContext) -> gpui_kit::VisualTestContext {
    let handle = cx
        .update(|_, cx| window(cx))
        .expect("Settings is open in its own window");
    let mut scx = gpui_kit::VisualTestContext::from_window(handle.into(), cx);
    crate::test_wait::settle_drawn(&mut scx);
    scx
}

pub(crate) fn options(cx: &App) -> WindowOptions {
    // (No config in a test that builds the options alone: 100%.)
    let scale = match cx.has_global::<crate::settings::AppConfig>() {
        true => crate::settings::prefs(cx).ui_scale,
        false => crate::type_scale::UiScale::from_percent(100.),
    };
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(width(scale), px(SIZE.1)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        focus: !crate::no_activate(),
        is_resizable: false,
        is_minimizable: false,
        app_id: Some(blyg_core::config::APP_ID.into()),
        ..Default::default()
    }
}

/// Bring `window` to the front.
fn activate(window: &mut Window) {
    if crate::no_activate() {
        crate::order_front_regardless(window);
    } else {
        window.activate_window();
    }
}

/// The Settings window's view: the main window's page, in this window.
pub(crate) struct SettingsHost {
    main: WeakEntity<MainView>,
    /// The main window, where what outlives the page (a preview kept or
    /// put back) is drawn.
    main_window: AnyWindowHandle,
    /// The interface size its width was last set for.
    sized_for: Option<u16>,
}

impl Render for SettingsHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // ⇥ walks the page's controls (`settings_walk.rs`).
        crate::a11y::frame_walked(window);
        let Some(main) = self.main.upgrade() else {
            return div().into_any_element();
        };
        let prefs = main.read(cx).prefs.clone();
        crate::type_scale::apply(prefs.ui_scale, window);
        // As wide as the text is large (it isn't resizable by hand).
        let percent = prefs.ui_scale.percent();
        if self
            .sized_for
            .replace(percent)
            .is_some_and(|was| was != percent)
        {
            let height = window.viewport_size().height;
            window.resize(size(width(prefs.ui_scale), height));
            cx.notify(); // drawn again at its new width
        }
        let look = main.read(cx).preview_appearance(window);
        let theme = crate::theme::resolve(&prefs, look, crate::theme_inactive::active(window), cx);
        main.update(cx, |v, cx| v.render_settings_window(theme, window, cx))
    }
}

impl MainView {
    /// ⌘, (`OpenSettings`): open the Settings window, or bring the open one
    /// to the front.
    pub(super) fn open_settings_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(h) = self::window(cx) {
            // Another main window's (this one was opened again since):
            // that one goes, and this one's opens.
            let me = cx.entity().downgrade();
            let ours = h.read(cx).is_ok_and(|host| host.main == me);
            if ours && h.update(cx, |_, window, _| activate(window)).is_ok() {
                return;
            }
            let _ = h.update(cx, |_, window, _| window.remove_window());
            cx.default_global::<SettingsWindow>().window = None;
        }
        if cx.default_global::<SettingsWindow>().opening {
            return;
        }
        cx.default_global::<SettingsWindow>().opening = true;
        let main = cx.entity().downgrade();
        let main_window = window.window_handle();
        let opts = options(cx);
        let opening = cx.open_window(opts, move |window, cx| {
            window.set_window_title(TITLE);
            if let Some(main) = main.upgrade() {
                main.update(cx, |v, cx| v.settings_opened(window, cx));
            }
            let weak = main.clone();
            window.on_window_should_close(cx, move |_, cx| {
                if let Some(main) = weak.upgrade() {
                    main.update(cx, |v, cx| v.settings_closing(cx));
                }
                true
            });
            // It goes with the main window's view.
            let gone = main.clone();
            cx.new(|cx| {
                if let Some(m) = gone.upgrade() {
                    cx.observe_release_in(&m, window, |_, _, window, _| window.remove_window())
                        .detach();
                }
                SettingsHost {
                    main,
                    main_window,
                    sized_for: None,
                }
            })
        });
        cx.spawn(async move |_, cx| {
            let opened = opening.await;
            cx.update(|cx| {
                let g = cx.default_global::<SettingsWindow>();
                g.opening = false;
                match opened {
                    Ok(h) => {
                        g.window = Some(h);
                        let _ = h.update(cx, |_, window, _| activate(window));
                    }
                    Err(e) => eprintln!("blygger: couldn't open the Settings window: {e}"),
                }
            });
        })
        .detach();
    }

    /// The Settings window is open (`window`): the page's state, made in
    /// that window, and what it reads.
    fn settings_opened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.prefs.hotkey.clone();
        let hotkey = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(current)
                .placeholder("ctrl+alt+B")
        });
        crate::a11y::text_field_in(&hotkey, "settings.hotkey", "Quick capture hotkey", cx); // HIG 01:A5
        let sub = cx.subscribe_in(&hotkey, window, |this, input, ev, window, cx| {
            if let gpui_kit::base::input::InputEvent::PressEnter { .. } = ev {
                let text = input.read(cx).value().to_string();
                this.apply_hotkey(text, window, cx);
            }
        });
        self._subs.push(sub);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.settings_preview_reset(window, cx); // --- preview ---
        // Where it was left (kept in `state.json`, so a relaunch has it).
        let down =
            crate::window_frame::data_dir(cx).and_then(|d| AppState::load(&d).settings_scroll);
        let scroll = ScrollHandle::new();
        let closed_at = cx.default_global::<SettingsWindow>().closed_at;
        let same_size = closed_at.is_none_or(|p| p == self.prefs.ui_scale.percent());
        if let Some(down) = down.filter(|_| same_size) {
            scroll.set_offset(point(px(0.), px(-down)));
        }
        self.settings = Some(SettingsSheet {
            hotkey,
            hotkey_error: None,
            focus,
            scroll,
        });
        self.changelog_settings_refresh(cx); // --- reader view / changelog ---
        self.background_rules_refresh(cx); // --- background ---
        self.reader_order_refresh(true, cx); // --- reader order ---
        self.count_read_refresh(true, cx); // --- studio 0.71 ---
        self.housekeeping_refresh(cx); // --- quote refresh ---
        self.clips_refresh(cx); // --- video clips ---
        cx.notify();
    }

    /// The Settings window is closing (its close button): keep where the
    /// page was, and put back a preview it was trying.
    fn settings_closing(&mut self, cx: &mut Context<Self>) {
        let main_window = self.settings_main_window(cx);
        let Some(s) = self.settings.take() else {
            return;
        };
        // A size being tried lays the page out anew: it opens at its top.
        use super::pref_preview::Pick;
        let sizing = matches!(self.preview.trying(), Some(Pick::Size(_) | Pick::UiSize(_)));
        let down = if sizing {
            0.
        } else {
            (-f32::from(s.scroll.offset().y)).max(0.)
        };
        cx.default_global::<SettingsWindow>().closed_at =
            Some(self.committed_prefs().ui_scale.percent());
        if let Some(dir) = crate::window_frame::data_dir(cx)
            && AppState::load(&dir).settings_scroll != Some(down)
            && let Err(e) = AppState::update(&dir, |st| st.settings_scroll = Some(down))
        {
            eprintln!("blygger: couldn't keep Settings' place: {e}");
        }
        cx.default_global::<SettingsWindow>().window = None;
        // The preview's look is the main window's: put it back there.
        let main = cx.entity();
        cx.defer(move |cx| {
            if let Some(w) = main_window {
                let _ = w.update(cx, |_, window, cx| {
                    main.update(cx, |v, cx| {
                        v.end_preview_from(super::pref_preview::Origin::Settings, window, cx);
                        v.apply_theme(window, cx);
                        cx.notify();
                    })
                });
            }
        });
        cx.notify();
    }

    /// The main window the Settings window was opened from.
    fn settings_main_window(&self, cx: &App) -> Option<AnyWindowHandle> {
        window(cx).and_then(|h| h.read(cx).ok().map(|host| host.main_window))
    }

    /// Esc or the page's Close: shut the Settings window (`window`).
    pub(crate) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let main_window = self.settings_main_window(cx);
        self.settings_closing(cx);
        window.remove_window();
        if let Some(w) = main_window {
            cx.defer(move |cx| {
                let _ = w.update(cx, |_, window, _| activate(window));
            });
        }
    }

    /// Shut the Settings window from the main window (the first-run flow
    /// starting over it).
    pub(crate) fn shut_settings(&mut self, cx: &mut Context<Self>) {
        let Some(h) = self::window(cx) else {
            return;
        };
        self.settings_closing(cx);
        cx.defer(move |cx| {
            let _ = h.update(cx, |_, window, _| window.remove_window());
        });
    }

    /// Settings' button for something done in the main window (a tour, the
    /// first-run flow): shut Settings, then `f` in the main window, whichever
    /// window the click came from.
    pub(crate) fn leave_settings_for(
        &mut self,
        f: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let main_window = self.settings_main_window(cx);
        self.shut_settings(cx);
        let main = cx.entity();
        cx.defer(move |cx| {
            let Some(w) = main_window else {
                return;
            };
            let _ = w.update(cx, |_, window, cx| {
                activate(window);
                main.update(cx, |v, cx| f(v, window, cx));
            });
        });
    }

    /// The page's scroll, while Settings is open.
    #[cfg(test)]
    pub(crate) fn settings_scroll(&self) -> Option<&ScrollHandle> {
        self.settings.as_ref().map(|s| &s.scroll)
    }

    /// Hook (`preview_frame`, as the main window draws): while Settings is
    /// open beside it, a change made there (a theme tried or kept, a text
    /// size) is drawn here too, in this window's look (quiet while it's
    /// behind).
    pub(super) fn settings_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_none() {
            return;
        }
        if crate::type_scale::apply(self.prefs.ui_scale, window) {
            self.reading.remeasure();
            self.reading_search_scaled(window, cx);
            self.centre_traffic_lights(window);
        }
        let look = self.preview_appearance(window);
        (self.theme, self.palette) = Self::frame_theme(&self.prefs, look, window, cx);
    }

    /// The Settings window's content: the page, drawn in `theme` (the
    /// Settings window's own look).
    fn render_settings_window(
        &mut self,
        theme: Arc<Theme>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(s) = self.settings.as_ref() else {
            return div().into_any_element();
        };
        let (hotkey, error, focus, scroll) = (
            s.hotkey.clone(),
            s.hotkey_error.clone(),
            s.focus.clone(),
            s.scroll.clone(),
        );
        let ui_font: SharedString = self.prefs.ui().family.into();
        let palette = theme.palette;
        let kept = (
            std::mem::replace(&mut self.theme, theme),
            std::mem::replace(&mut self.palette, palette),
        );
        let page =
            self.render_settings_page(&hotkey, error.as_deref(), &focus, &scroll, &ui_font, cx);
        (self.theme, self.palette) = kept;
        div()
            .id("settings-window")
            .key_context(super::CONTEXT)
            .size_full()
            .relative()
            .on_action(cx.listener(|this, _: &super::OpenSettings, window, cx| {
                // ⌘, in Settings: it's in front already.
                let _ = (this, cx);
                activate(window);
            }))
            // ⌘W closes it, as esc does; it offers no Minimize or Zoom.
            .on_action(
                cx.listener(|this, _: &crate::menu_bar::CloseWindow, window, cx| {
                    this.close_settings(window, cx)
                }),
            )
            .child(page)
            .into_any_element()
    }
}
