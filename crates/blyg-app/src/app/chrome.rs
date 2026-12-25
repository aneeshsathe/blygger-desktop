//! The window's chrome: the title bar, the config-problems banner, the
//! status bar and toasts.

use super::*;
use crate::a11y::GrowHit as _;
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _};

#[path = "scroll_edge.rs"]
pub(crate) mod scroll_edge;

#[cfg(test)]
#[path = "a11y_core_tests.rs"]
mod a11y_core_tests;
#[cfg(test)]
#[path = "announce_tests.rs"]
mod announce_tests;
#[cfg(test)]
#[path = "inactive_window_tests.rs"]
mod inactive_window_tests;
#[cfg(test)]
#[path = "reduce_motion_sites_tests.rs"]
pub(crate) mod reduce_motion_sites_tests;
#[cfg(test)]
#[path = "tab_order_tests.rs"]
mod tab_order_tests;
#[cfg(test)]
#[path = "toolbar_layout_tests.rs"]
mod toolbar_layout_tests;
#[cfg(test)]
#[path = "window_menu_tests.rs"]
mod window_menu_tests;

gpui_kit::actions!(blygger, [DismissToast]);

/// The room between a toast and the bar under it.
const TOAST_GAP: f32 = 8.;

/// --- private items --- Every sticky toast's last line: the two ways out
/// of one. The notices in `server_notice.rs` use the toast's second line
/// for their own body, so they never reached
/// the sticky toast's version of this, and the
/// card said nothing about how to get rid of it — nor was there a key that
/// could, so a keyboard-only user couldn't (user testing, 0.29.2). The
/// toast draws it itself now, so no caller has to spend `sub` on it.
/// Spelled the same on both platforms, so it needs no `platform_text`.
pub(crate) const STICKY_DISMISS: &str = "Click or press esc to dismiss";

/// Words of the status bar that are cut short, all of them before anything
/// that can be pressed, where the window has no room for the line.
pub(super) fn gives_way<E: Styled>(mut words: E) -> E {
    words.style().flex_shrink = Some(1000.);
    words.min_w_0()
}

/// Cut with "…" where there's no room. It clips a point clear of the words
/// on each side, which a letter's soft edge can cross, and moves nothing.
pub(super) fn cut_short<E: Styled>(words: E) -> E {
    words.truncate().px(px(1.)).mx(px(-1.))
}

impl MainView {
    pub(super) fn show_toast(
        &mut self,
        text: impl Into<SharedString>,
        sub: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.show_toast_with(text, sub, false, crate::a11y::Priority::Polite, cx);
    }

    /// Every toast: shown, and said once to a screen reader at `priority`
    /// (HIG 01:A7; the toast isn't a live region, so it's said once). A
    /// `sticky` one stays until it's dismissed (or another replaces it):
    /// its own lines are free for the caller, as the toast draws
    /// [`STICKY_DISMISS`] under whatever it holds, and says it too.
    pub(super) fn show_toast_with(
        &mut self,
        text: impl Into<SharedString>,
        sub: Option<SharedString>,
        sticky: bool,
        priority: crate::a11y::Priority,
        cx: &mut Context<Self>,
    ) {
        self.toast_seq += 1;
        let id = self.toast_seq;
        let ms = if sub.is_some() { 3200 } else { 2600 };
        let text = text.into();
        Self::log_toast(&text, sub.as_deref(), cx); // --- error log ---
        let said = toast_said(&text, sub.as_deref(), sticky);
        self.toast = Some(Toast {
            id,
            text,
            sub,
            leaving: false,
        });
        if sticky {
            self.studio.guards.sticky_toast = Some(id);
        }
        crate::a11y::announce(said, priority, cx);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(ms))
                .await;
            let _ = this.update(cx, |v, cx| {
                if v.studio.guards.sticky_toast == Some(id) {
                    return; // until it's clicked
                }
                if let Some(t) = v.toast.as_mut().filter(|t| t.id == id) {
                    t.leaving = true;
                    cx.notify();
                }
            });
            cx.background_executor()
                .timer(Duration::from_millis(220))
                .await;
            let _ = this.update(cx, |v, cx| {
                if v.toast.as_ref().is_some_and(|t| t.id == id)
                    && v.studio.guards.sticky_toast != Some(id)
                {
                    v.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The sync state changed to `new`: news (offline, failing, the blyg
    /// down) is said once as it starts, and once as it ends, never at each
    /// change of its count (HIG 01:A7). The status bar shows it all.
    ///
    /// A connection that flaps is said once: "Sync resumed" waits
    /// [`SYNC_RESUMED_AFTER`] and is dropped if the news comes back, and
    /// the same news again within [`SYNC_NEWS_QUIET`] of its end is quiet,
    /// and so is that spell's end.
    pub(super) fn sync_changed(&mut self, new: blyg_core::SyncStatus, cx: &mut Context<Self>) {
        use crate::a11y::Priority::Polite;
        let old = std::mem::replace(&mut self.sync, new);
        let (was, is) = (news_kind(old), news_kind(new));
        if was == is {
            return;
        }
        let now = cx.background_executor().now();
        let n = cx.default_global::<SyncNews>();
        match is {
            Some(kind) => {
                // A "resumed" still waiting: the user still hears the news.
                let waiting = n
                    .resume_at
                    .is_some_and(|t| now.saturating_duration_since(t) < SYNC_RESUMED_AFTER);
                n.resume_at = None;
                let believed = if waiting { n.told } else { None };
                let just_ended = n.ended.is_some_and(|(k, at)| {
                    k == kind && now.saturating_duration_since(at) < SYNC_NEWS_QUIET
                });
                let say = believed != Some(kind) && !(believed.is_none() && just_ended);
                n.told = if say || believed == Some(kind) {
                    Some(kind)
                } else {
                    None
                };
                crate::a11y::cancel(SYNC_RESUMED, cx);
                if say {
                    crate::a11y::announce(sync_spoken(new), Polite, cx);
                }
            }
            None => {
                let kind = was.expect("was news: they differ");
                n.ended = Some((kind, now));
                if n.told.is_some() {
                    n.resume_at = Some(now);
                    crate::a11y::announce_after(
                        SYNC_RESUMED,
                        SYNC_RESUMED_AFTER,
                        "Sync resumed",
                        Polite,
                        cx,
                    );
                }
            }
        }
    }

    /// The Mac's window items, the main window's own (`menu_bar`): only a
    /// window that has them offers them, so the menu greys them out with
    /// About or nothing in front. Close Window waits while a sheet is up,
    /// as on any Mac. Closing is safe: every edit is already saved, and the
    /// Dock icon or a Dock menu command opens the window again.
    pub(super) fn window_actions(&self, d: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        use crate::menu_bar::{CloseWindow, Minimize, ToggleFullScreen, Zoom};
        d.on_action(cx.listener(|_, _: &Minimize, window, _| window.minimize_window()))
            .on_action(cx.listener(|_, _: &Zoom, window, _| window.zoom_window()))
            .on_action(cx.listener(|_, _: &ToggleFullScreen, window, _| window.toggle_fullscreen()))
            .when(!self.sheet.is_open(), |d| {
                d.on_action(cx.listener(|_, _: &CloseWindow, window, cx| {
                    crate::menu_bar::main_closed(cx);
                    window.remove_window();
                }))
            })
    }

    /// --- private items --- The actions a sticky notice answers to, on the
    /// main window's root (`app.rs`).
    pub(super) fn toast_actions(&self, d: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        d.on_action(cx.listener(Self::dismiss_toast))
    }

    /// esc on a notice that's waiting for you. With none up, esc means
    /// exactly what it always meant: the action hands the key back, and
    /// every other esc — a sheet's `Escape`, a search, leaving a screen —
    /// is a listener that runs after the bindings, so it still gets it.
    fn dismiss_toast(&mut self, _: &DismissToast, _: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.studio.guards.sticky_toast.take() else {
            cx.propagate();
            return;
        };
        self.toast = None;
        self.blyg_setup_offer_dismissed(id, cx); // --- parity WP11 ---
        cx.notify();
    }

    /// The theme this window draws in (HIG 03:M-G): the prefs' theme in
    /// front, its quiet one behind (`theme_inactive.rs`), so every surface
    /// that reads `palette` or `theme` follows.
    pub(super) fn frame_theme(
        prefs: &Prefs,
        appearance: WindowAppearance,
        window: &Window,
        cx: &App,
    ) -> (Arc<Theme>, Palette) {
        let theme =
            crate::theme::resolve(prefs, appearance, crate::theme_inactive::active(window), cx);
        let palette = theme.palette;
        (theme, palette)
    }

    /// The window came to the front or went behind: redraw in the theme's
    /// own or its quiet palette. Whether it's now in front.
    pub(super) fn follow_activation(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        self.apply_theme(window, cx);
        cx.notify();
        window.is_window_active()
    }

    /// The title bar, with the active blyg as its title (on a Mac; Windows
    /// shows the title in its own title bar).
    pub(super) fn render_title_row(
        &self,
        ui_font: &SharedString,
        show_title: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.render_titlebar(
            ui_font,
            show_title && cfg!(target_os = "macos"),
            show_title
                .then(|| self.render_blyg_title(ui_font, cx))
                .flatten(),
        )
    }

    pub(super) fn render_titlebar(
        &self,
        ui_font: &SharedString,
        show_title: bool,
        blyg_title: Option<AnyElement>, // --- blyg switcher ---
    ) -> impl IntoElement {
        let p = self.palette;
        let connected = blyg_title.is_some(); // --- blyg switcher ---
        div()
            .id("titlebar")
            // On Windows the OS title bar moves the window, and a drag area
            // here would answer HTCAPTION for the toolbar and Menu buttons
            // drawn over it, so clicks on them would drag the window instead.
            .when(!cfg!(target_os = "windows"), |d| {
                d.window_control_area(WindowControlArea::Drag)
            })
            .debug_selector(|| "titlebar".into())
            .h(px(self.titlebar_h()))
            .flex_none()
            .relative()
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            // HIG 03:L-B: nothing behind the row. It lies on the window's
            // ground; only the toolbar's groups have one of their own
            // (`theme_ext::bar_group`), and the panes under it end the
            // chrome with a scroll edge (`scroll_edge.rs`).
            // --- buttons --- the toolbar hides the title when it needs the room
            // --- blyg switcher --- with a blyg, the title is the switcher.
            .when_some(blyg_title, |d, t| d.child(t))
            .when(show_title && !connected, |d| {
                d.child(
                    div()
                        .font_family(ui_font.clone())
                        .font_weight(FontWeight::MEDIUM)
                        .ui_text(TextSize::Callout)
                        .text_color(p.ink)
                        .child(self.title.clone()),
                )
            })
    }

    /// Config file problems, with line numbers, in a dismissible banner.
    pub(super) fn render_problems(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.config.problems.is_empty() || self.config.problems_dismissed {
            return None;
        }
        let p = self.palette;
        let n = self.config.problems.len();
        let errors = self.config.problems.iter().any(|d| d.is_error());
        const SHOWN: usize = 4;
        let lines = self
            .config
            .problems
            .iter()
            .take(SHOWN)
            .map(|d| div().truncate().child(d.short()));
        Some(
            div()
                .id("config-problems")
                .flex_none()
                .flex()
                .gap(px(10.))
                .px(px(14.))
                .py(px(7.))
                .rule_b(&p)
                .bg(p.panel())
                .font_family(self.theme.chrome_font(&self.prefs))
                .ui_text(TextSize::Label)
                .text_color(p.muted)
                .child(
                    div()
                        .flex_none()
                        .size(px(7.))
                        .mt(px(5.))
                        .capsule()
                        .bg(if errors { p.over } else { p.amber }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .text_color(p.ink)
                                .font_weight(FontWeight::MEDIUM)
                                .child(crate::keymap::hint_owned(format!(
                                    "The config file has {n} problem{} · ⌘⇧, reloads it after you fix {}",
                                    if n == 1 { "" } else { "s" },
                                    if n == 1 { "it" } else { "them" }
                                ))),
                        )
                        .children(lines)
                        .when(n > SHOWN, |d| {
                            d.child(format!(
                                "…and {} more (blygger +validate-config lists them all)",
                                n - SHOWN
                            ))
                        }),
                )
                .child(
                    crate::a11y::button("problems.open", "Open the config file")
                        .flex_none()
                        .hit_tall(18.5)
                        .cursor_pointer()
                        .hover(|s| s.text_color(p.ink))
                        .on_click(cx.listener(|this, _, _, cx| this.open_config_file_now(cx)))
                        .child("Open"),
                )
                .child(
                    crate::a11y::button("problems.dismiss", "Dismiss the config problems")
                        .flex_none()
                        .hit_slop(6.5, 18.5)
                        .text_center()
                        .cursor_pointer()
                        .hover(|s| s.text_color(p.ink))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.problems_dismissed = true;
                            cx.notify();
                        }))
                        .child("✕"),
                )
                .into_any_element(),
        )
    }

    pub(super) fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette.on_status();
        let chrome = self.theme.chrome_font(&self.prefs);
        let disconnected =
            crate::connection::mode(cx) == Some(crate::connection::Mode::Disconnected);
        let news = !disconnected && !self.loading && vm::sync_is_news(self.sync);
        let (sync_text, dot) = if disconnected {
            ("not connected".to_string(), vm::SyncDot::Grey)
        } else if self.loading && !self.publishing {
            ("loading your posts…".to_string(), vm::SyncDot::Busy)
        } else {
            vm::sync_label(self.sync, self.publishing)
        };
        let dot_color = match dot {
            vm::SyncDot::Green => p.green,
            vm::SyncDot::Amber => p.amber,
            vm::SyncDot::Busy => p.accent,
            vm::SyncDot::Grey => p.grey,
            vm::SyncDot::Red => p.over,
        };
        // --- themes --- the dot is a mark on the status bar's own ground.
        let dot_color =
            crate::theme_ext::readable(dot_color, self.palette.status, crate::theme_ext::MARK);
        // --- follow-ups --- Reading / Mentions / Subscriptions show their
        // own status, not the current post's.
        let screen = reading::vm::screen_status(self.reading.view, self.unread);
        let item = self.current.as_ref().filter(|_| screen.post);
        let chars = item.map(|i| i.char_count()).unwrap_or(0);
        let kind = item.map(|i| i.kind).unwrap_or(Kind::Fragment);
        let (count, level) = vm::counter(kind, chars);
        let banner = vm::banner(kind, chars);

        let dot_el = div().size(px(7.)).flex_none().capsule().bg(dot_color);
        // Syncing, the dot breathes. Under Reduce Motion it holds still in
        // the busy colour, which it takes at once (`delight_dot` cuts).
        let dot_el = if dot == vm::SyncDot::Busy {
            match delight::motion("sync-pulse") {
                delight::Motion::Still => self.delight_dot(dot_el, dot_color),
                delight::Motion::Moving => dot_el
                    .with_animation(
                        "pulse",
                        Animation::new(Duration::from_millis(1400)).repeat(),
                        |d, t| {
                            let tri = 1.0 - (2.0 * t - 1.0).abs();
                            d.opacity(1.0 - 0.75 * tri)
                        },
                    )
                    .into_any_element(),
            }
        } else {
            self.delight_dot(dot_el, dot_color) // --- delight ---
        };

        let bar = div()
            .id("status")
            .debug_selector(|| "status".into())
            .h(px(self.status_h()))
            .flex_none()
            .relative()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(14.))
            .border_t_1()
            .border_color(self.palette.status_line)
            .bg(self.palette.status)
            .font_family(chrome)
            .ui_text(TextSize::Label)
            .text_color(p.muted)
            .when_some(item, |d, item| {
                d.child(
                    crate::a11y::action_button(
                        "status.kind",
                        format!("Kind: {}", vm::kind_label(item.kind)),
                        "ToggleKind",
                    )
                    .cursor_pointer()
                    .hit_tall(18.5)
                    .hover(|s| s.text_color(p.ink))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_kind_now(window, cx)))
                    .child(vm::kind_label(item.kind)),
                )
                // --- delight --- the counter's colour eases.
                // --- a11y --- said in words, when a screen reader goes to it.
                .child(
                    crate::a11y::text("status.count", vm::counter_words(item.kind, chars))
                        .map(gives_way)
                        .child(
                            self.delight_counter(
                                div()
                                    .map(cut_short)
                                    .when(level == vm::Level::Over, |d| {
                                        d.font_weight(FontWeight::SEMIBOLD)
                                    })
                                    .child(count),
                                match level {
                                    vm::Level::Warn => self.palette.on_status_text(p.warn),
                                    vm::Level::Over => self.palette.on_status_text(p.over),
                                    _ => p.muted,
                                },
                            ),
                        ),
                )
            })
            // --- full editor ---
            .children(self.studio_status(&p).filter(|_| screen.post))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .justify_center()
                    .text_color(self.palette.on_status_text(p.over))
                    .children(banner.map(|b| div().min_w_0().map(cut_short).child(b))),
            )
            .children(screen.to_read.map(|t| div().id("to-read").child(t)))
            .children(self.render_server_notice())
            .children(self.render_ext_notice(cx)) // --- extensions ---
            .children(self.render_macro_status(cx)) // --- browser macros ---
            .children(self.render_update_notice(cx)) // --- auto-update ---
            .children(self.render_ai_status()) // --- AI ---
            .children(self.render_ai_unresolved().filter(|_| screen.post)) // --- impyrt sources ---
            // The dot's colour is said in words: the sync text names it, a
            // status a screen reader announces as it changes (HIG 01:A2).
            // Not connected: a button that opens Connect.
            .child(
                if disconnected {
                    crate::a11y::button("status.sync", "Not connected: connect your blyg")
                        .debug_selector(|| "sync-status-connect".into())
                        .cursor_pointer()
                        .hit_tall(18.5)
                        .hover(|s| s.text_color(p.ink).underline())
                        .tooltip(|_, cx| {
                            cx.new(|_| reading::Tip("Connect your blyg…".into())).into()
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            if !this.sheet.is_open() {
                                this.open_connect(window, cx)
                            }
                        }))
                } else if news {
                    crate::a11y::status("status.sync", sync_text.clone())
                } else {
                    // Not announced: "syncing… synced" at every autosave
                    // would talk over the typing.
                    crate::a11y::group("status.sync", sync_text.clone())
                }
                .flex()
                .items_center()
                .gap(px(6.))
                .map(gives_way)
                .child(dot_el)
                .child(div().map(cut_short).child(sync_text)),
            )
            // --- conflicts --- an item still in conflict says so, and a
            // click shows the resolve sheet again (issue #52).
            .children(item.filter(|i| i.conflict).map(|i| {
                let id = i.local_id.clone();
                crate::a11y::button("status.conflict", "Sync conflict: resolve…")
                    .text_color(self.palette.on_status_text(self.palette.over))
                    .min_w_0()
                    .map(cut_short)
                    .cursor_pointer()
                    .hit_tall(18.5)
                    .hover(|d| d.underline())
                    .child("sync conflict · resolve…")
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            reading::Tip(
                                "The server's copy changed while you edited. Click to choose \
                                 which to keep; publishing waits until then."
                                    .into(),
                            )
                        })
                        .into()
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.reopen_conflict(&id, window, cx);
                    }))
                    .into_any_element()
            }))
            // --- new post --- "New note · saved locally · …" while in it.
            .children(match self.new_post_label() {
                Some(l) => Some(div().child(l.to_string()).into_any_element()),
                // "public vN · unpublished edits" says how to publish or
                // discard them on hover.
                None => item.map(|item| {
                    let tip = vm::edits_tip(item);
                    div()
                        .id("version")
                        .map(gives_way)
                        .map(cut_short)
                        // --- private items --- "private · p2": the status
                        // bar is the one place the p-number has room.
                        .child(vm::private_version_label(
                            item,
                            &self.backend.private_state(&item.local_id),
                        ))
                        .when_some(tip, |d, tip| {
                            d.tooltip(move |_, cx| cx.new(|_| reading::Tip(tip.clone())).into())
                        })
                        .into_any_element()
                }),
            })
            // --- themes ---
            .children(crate::ornament::status(
                &self.theme,
                self.status_data(),
                chrome,
            ));

        if self.shake_gen == 0 {
            return bar.into_any_element();
        }
        let anim = Animation::new(Duration::from_millis(350));
        match delight::motion("shake") {
            // Under Reduce Motion the refusal is a flash: the bar's ground
            // starts tinted with the over-limit colour and eases back.
            delight::Motion::Still => {
                let (ground, over) = (self.palette.status, self.palette.over);
                let from = delight::mix(ground, over, 0.35);
                bar.with_animation(("shake", self.shake_gen), anim, move |d, t| {
                    d.bg(delight::mix(from, ground, t))
                })
                .into_any_element()
            }
            delight::Motion::Moving => bar
                .with_animation(("shake", self.shake_gen), anim, |d, t| {
                    d.left(px(shake_offset(t)))
                })
                .into_any_element(),
        }
    }

    /// --- themes --- What the status ornaments show: posts touched per day
    /// over the last two weeks (the tide and block sparklines).
    pub(super) fn status_data(&self) -> crate::ornament::StatusData {
        if !self
            .theme
            .has(blyg_core::config::theme::Slot::StatusOrnament)
        {
            return crate::ornament::StatusData {
                activity: Vec::new(),
            };
        }
        let mut activity = vec![0u32; 14];
        for item in self.list.results() {
            if let Ok(t) = chrono::DateTime::parse_from_rfc3339(&item.updated) {
                let days = (self.now - t.with_timezone(&chrono::Utc)).num_days();
                if (0..14).contains(&days) {
                    activity[13 - days as usize] += 1;
                }
            }
        }
        crate::ornament::StatusData { activity }
    }

    pub(super) fn render_toast(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // The floor is what the bars recorded last frame; they record it
        // again as they paint.
        let floor = self.studio.guards.toast_floor.take();
        // Off macOS, announcements speak through a live node drawn here.
        let region = crate::a11y::announcer_region(cx);
        let Some(t) = self.toast.as_ref() else {
            return region;
        };
        let leaving = t.leaving;
        let sticky = self.studio.guards.sticky_toast == Some(t.id);
        // A toast is a status a screen reader announces; one that waits
        // to be dismissed is a button that dismisses it (HIG 01:A2).
        let said = match &t.sub {
            Some(sub) => sentences(&[t.text.as_ref(), sub.as_ref()]),
            None => t.text.to_string(),
        };
        // Said as it came (`show_toast_with`): neither is a live region.
        let el = if sticky {
            crate::a11y::button("toast.dismiss", sentences(&[said.as_str(), "Dismiss"]))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(id) = this.studio.guards.sticky_toast.take() {
                        this.blyg_setup_offer_dismissed(id, cx); // --- parity WP11 ---
                    }
                    this.toast = None;
                    cx.notify();
                }))
        } else {
            crate::a11y::status("toast.status", said)
        }
        .debug_selector(|| "toast".into())
        .max_w(px(420.))
        .px(px(12.))
        .py(px(9.))
        .map(|d| crate::theme_ext::toast(d, &self.theme))
        .font_family(self.theme.chrome_font(&self.prefs))
        .ui_text(TextSize::CalloutLarge)
        .child(t.text.clone())
        .when_some(t.sub.clone(), |d, sub| {
            d.child(div().opacity(0.7).child(sub))
        })
        // --- private items --- A notice that waits says how to end it.
        .when(sticky, |d| {
            d.child(
                div()
                    .id("toast-dismiss")
                    .debug_selector(|| "toast-dismiss".into())
                    .mt(px(3.))
                    .opacity(0.55)
                    .child(STICKY_DISMISS),
            )
        });
        // --- ux 0.29 --- The toast sits in a box from the window's top
        // down to the highest bar it must stay above (or the status bar),
        // and left of the native preview: it wraps there instead of
        // running under the preview, and covers no footer or compose bar.
        let holder = div()
            .absolute()
            .top_0()
            .left(px(14.))
            // --- full editor: clear of the native preview ---
            .right(self.studio_toast_right())
            .map(|d| match floor {
                Some(f) => d.h(px((f - TOAST_GAP).max(0.))),
                None => d.bottom(px(self.status_h() + 12.)),
            })
            .flex()
            .flex_col()
            .justify_end()
            .items_end();
        Some(
            holder
                .children(region)
                .child({
                    let id = ElementId::NamedInteger(
                        "toast".into(),
                        (t.id * 2 + leaving as usize) as u64,
                    );
                    let anim =
                        Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint());
                    let v = move |t: f32| if leaving { 1.0 - t } else { t };
                    match delight::motion("toast") {
                        // Under Reduce Motion it fades where it rests.
                        delight::Motion::Still => el
                            .with_animation(id, anim, move |d, t| d.opacity(v(t)))
                            .into_any_element(),
                        delight::Motion::Moving => el
                            .with_animation(id, anim, move |d, t| {
                                d.opacity(v(t)).mb(px(-8.0 * (1.0 - v(t))))
                            })
                            .into_any_element(),
                    }
                })
                .into_any_element(),
        )
    }

    /// --- ux 0.29 --- A bar's marker: toasts stay above its top (drawn
    /// over the bar, the size of the bar's box).
    pub(crate) fn toast_floor_probe(&self) -> AnyElement {
        let floor = self.studio.guards.toast_floor.clone();
        canvas(
            |_, _, _| (),
            move |b, (), _, _| {
                let top = b.top().as_f32();
                floor.set(Some(floor.get().map_or(top, |f| f.min(top))));
            },
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }
}

pub(crate) fn shake_offset(t: f32) -> f32 {
    // keyframes: 25% -6, 50% +6, 75% -3, 100% 0
    let k = [
        (0.0, 0.0),
        (0.25, -6.0),
        (0.5, 6.0),
        (0.75, -3.0),
        (1.0, 0.0),
    ];
    for w in k.windows(2) {
        let ((t0, v0), (t1, v1)) = (w[0], w[1]);
        if t <= t1 {
            let f = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
            return v0 + (v1 - v0) * f;
        }
    }
    0.0
}

/// What a toast says to a screen reader: its lines, and for one that
/// waits, how to dismiss it.
pub(crate) fn toast_said(text: &str, sub: Option<&str>, sticky: bool) -> String {
    let dismiss = if sticky { STICKY_DISMISS } else { "" };
    sentences(&[text, sub.unwrap_or(""), dismiss])
}

/// "Sync resumed" waits this long, and is dropped if the news comes back.
pub(crate) const SYNC_RESUMED_AFTER: Duration = Duration::from_secs(2);
/// The same news again within this of its end isn't said again.
pub(crate) const SYNC_NEWS_QUIET: Duration = Duration::from_secs(10);
/// The delayed "Sync resumed"'s key.
const SYNC_RESUMED: &str = "sync.resumed";

type NewsKind = std::mem::Discriminant<blyg_core::SyncStatus>;

/// What the screen reader was last told of the sync state (a global: the
/// main window's state is at its size cap, `size_cap.rs`).
#[derive(Default)]
struct SyncNews {
    /// The news it was told and hasn't heard the end of (or whose end is
    /// still waiting, `resume_at`).
    told: Option<NewsKind>,
    /// When a "Sync resumed" was asked for.
    resume_at: Option<std::time::Instant>,
    /// The last news to end, and when.
    ended: Option<(NewsKind, std::time::Instant)>,
}

impl gpui_kit::Global for SyncNews {}

/// Which news kind a sync state is (`vm::sync_is_news`), so a count that
/// ticks while offline isn't news again.
fn news_kind(s: blyg_core::SyncStatus) -> Option<NewsKind> {
    vm::sync_is_news(s).then(|| std::mem::discriminant(&s))
}

/// The sync state in words, for a screen reader: the status bar's line
/// as sentences ("Offline. 1 change waiting."), not its "·".
pub(crate) fn sync_spoken(s: blyg_core::SyncStatus) -> String {
    let parts: Vec<String> = vm::sync_label(s, false)
        .0
        .split(" · ")
        .map(|p| {
            let mut c = p.trim().chars();
            match c.next() {
                Some(f) => f.to_uppercase().chain(c).collect(),
                None => String::new(),
            }
        })
        .collect();
    let refs: Vec<&str> = parts.iter().map(String::as_str).collect();
    let mut out = sentences(&refs);
    if !out.ends_with(['.', '!', '?', '…']) {
        out.push('.');
    }
    out
}

/// Sentences one after another, each ended once: `["Saved.", "Dismiss"]`
/// reads "Saved. Dismiss", not "Saved.. Dismiss".
fn sentences(parts: &[&str]) -> String {
    let mut out = String::new();
    for p in parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
        if !out.is_empty() {
            if !out.ends_with(['.', '!', '?', '…']) {
                out.push('.');
            }
            out.push(' ');
        }
        out.push_str(p);
    }
    out
}
