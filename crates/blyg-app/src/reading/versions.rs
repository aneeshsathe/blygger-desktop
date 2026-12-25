//! Versions: the `‹ vN ▾ ›` pill on someone else's post (current + pinned
//! only, spec §8.4), and your own post's full private history (⌘Y) with
//! restore and a type-to-confirm pin.

use crate::a11y::GrowHit as _;
use crate::a11y::Scrolls as _;
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _, len};
use blyg_core::{LocalId, Version};
use gpui_kit::base::input::{Escape, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::vm::{self, Pill};
use super::{Load, OwnVersions, RSheet, View};
use crate::a11y::A11y as _;
use crate::app::MainView;
use crate::theme::Rule;
use crate::theme_ext::Selected; // --- themes --- dividers

impl MainView {
    /// The pill for the open reading item, from the shown versions only.
    pub(crate) fn pill_model(&self) -> Option<Pill> {
        let o = self.reading.opened.as_ref()?;
        let shown = o.shown.ready()?;
        vm::pill(shown, o.ix?, self.now)
    }

    pub(super) fn render_pill(
        &self,
        o: &super::Opened,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = self.palette.on_page();
        let pm = match &o.shown {
            Load::Loading => {
                return Some(div().child("versions…").into_any_element());
            }
            Load::Ready(_) => self.pill_model()?,
            _ => return None,
        };
        let pin_color: Hsla = p.notice;
        // --- a11y --- the arrows are buttons, greyed ones disabled.
        let arrow = |id: &'static str, glyph: &'static str, enabled: bool, delta: isize| {
            crate::a11y::button(
                id,
                if delta < 0 {
                    "Older version"
                } else {
                    "Newer version"
                },
            )
            .ax_disabled(!enabled)
            .w(len(22.))
            .h(len(20.))
            .flex()
            .items_center()
            .justify_center()
            .corner(self.theme.radii().pill)
            .text_color(p.ink)
            .when(!enabled, |d| d.opacity(0.25))
            .when(enabled, |d| d.cursor_pointer().hover(|s| s.bg(p.sel)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if enabled {
                    this.step_version(delta, cx)
                }
            }))
            .child(glyph)
        };
        let dropdown = o.dropdown.then(|| {
            crate::a11y::menu("versions.menu", "Versions")
                .occlude()
                .absolute()
                .top(len(22.))
                .left_0()
                .min_w(px(190.))
                .p(px(4.))
                .corner(self.theme.radii().row)
                .bg(p.panel())
                .border_1()
                .border_color(p.line)
                .shadow_lg()
                .children(pm.entries.iter().map(|(label, date, ix, said)| {
                    let ix = *ix;
                    crate::a11y::menu_item(
                        crate::a11y::keyed("versions.entry", label),
                        said.clone(),
                    )
                    .px(px(8.))
                    .py(px(5.))
                    .corner(self.theme.radii().control)
                    .flex()
                    .justify_between()
                    .gap(px(10.))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.sel))
                    .text_color(p.ink)
                    .child(label.clone())
                    .child(div().text_color(p.muted).child(date.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_version(ix, cx)))
                }))
        });
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(2.))
                .p(px(1.))
                .corner(self.theme.radii().pill)
                .border_1()
                .border_color(p.line)
                .font_weight(FontWeight::SEMIBOLD)
                .ui_text(TextSize::Small)
                .child(arrow("versions.older", "‹", pm.can_older, -1))
                .child(
                    crate::a11y::button("versions.pill", pm.said.clone())
                        .shortcut_of("ShowVersions")
                        .aria_expanded(o.dropdown)
                        .relative()
                        .px(px(8.))
                        .hit_tall(18.)
                        .cursor_pointer()
                        .text_color(if pm.pinned { pin_color } else { p.accent })
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(o) = this.reading.opened.as_mut() {
                                o.dropdown = !o.dropdown;
                            }
                            cx.notify();
                        }))
                        .child(pm.label.clone())
                        .children(dropdown.map(|d| deferred(d).with_priority(1))),
                )
                .child(arrow("versions.newer", "›", pm.can_newer, 1))
                .into_any_element(),
        )
    }

    // ------------------------------------------------------------ own posts

    /// ⌘Y: your post's history (Posts), or the version list (Reading).
    pub(super) fn toggle_versions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // --- responses --- your own post's verified mentions, listed under it.
        if matches!(self.reading.mentions, Load::Idle) && self.reading.available {
            self.load_mentions(cx);
        }
        if self.reading.view == View::Reading {
            if let Some(o) = self.reading.opened.as_mut() {
                o.dropdown = !o.dropdown;
                cx.notify();
            }
            return;
        }
        if self.reading.view != View::Posts {
            return;
        }
        if self.reading.own.take().is_some() {
            self.focus_after_sheet(window, cx);
            cx.notify();
            return;
        }
        let Some(item) = self.current.clone() else {
            self.show_toast("Open a post first", None, cx);
            return;
        };
        if item.version == 0 || item.server_id.is_none() {
            self.show_toast("Not published yet, so there's no history", None, cx);
            return;
        }
        self.reading.own = Some(OwnVersions {
            id: item.local_id.clone(),
            list: Load::Loading,
            sel: Some(item.version),
            item: item.clone(),
            network: None,
        });
        window.focus(&self.focus, cx);
        self.load_own_versions(item.local_id, cx);
        cx.notify();
    }

    /// Re-read the open history's post and its responses off the UI thread
    /// (on open and on store events): the pane draws from this cache.
    pub(crate) fn refresh_own_post(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.reading.own.as_ref().map(|o| o.id.clone()) else {
            return;
        };
        let backend = self.backend.clone();
        let id2 = id.clone();
        let task = cx.background_spawn(async move {
            let item = backend.item(&id2)?;
            let network = item.server_id.as_ref().and_then(|sid| {
                let origin = backend.base_url()?;
                let list = backend.responses(&origin, &sid.0);
                Some((origin, sid.0.clone(), list))
            });
            Some((item, network))
        });
        cx.spawn(async move |this, cx| {
            let Some((item, network)) = task.await else {
                return;
            };
            let _ = this.update(cx, |v, cx| {
                if let Some(own) = v.reading.own.as_mut().filter(|o| o.id == id) {
                    own.item = item;
                    own.network = network;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn load_own_versions(&mut self, id: LocalId, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let id2 = id.clone();
        let task = cx.background_spawn(async move { backend.versions(&id2) });
        self.refresh_own_post(cx);
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                if let Some(own) = v.reading.own.as_mut().filter(|o| o.id == id) {
                    own.list = match r {
                        Ok(list) => Load::Ready(list),
                        Err(e) => Load::Failed(e.to_string()),
                    };
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn own_selected(&self) -> Option<(LocalId, Version, u32)> {
        let own = self.reading.own.as_ref()?;
        let list = own.list.ready()?;
        let v = list.iter().find(|v| Some(v.version) == own.sel)?.clone();
        let current = self.backend.item(&own.id)?.version;
        Some((own.id.clone(), v, current))
    }

    pub(crate) fn ask_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, v, _)) = self.own_selected() else {
            return;
        };
        if v.pinned || v.endcap {
            return;
        }
        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("type pin");
            crate::a11y::text_field(&mut s, "versions.pin-confirm", "Type pin to confirm");
            s
        });
        let sub = cx.subscribe_in(&input, window, |this, _, ev, window, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                this.confirm_pin(window, cx);
            }
        });
        self._subs.push(sub);
        input.update(cx, |s, cx| s.focus(window, cx));
        self.open_reading_sheet(
            RSheet::Pin {
                id,
                version: v.version,
                input,
                error: None,
                busy: false,
            },
            cx,
        );
    }

    /// ⏎ in the pin sheet: pins only when the typed word is exactly "pin".
    pub(crate) fn confirm_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(RSheet::Pin {
            id,
            version,
            input,
            error,
            busy,
        }) = self.reading.sheet.as_mut()
        else {
            return;
        };
        if *busy {
            return;
        }
        let typed = input.read(cx).value().to_string();
        if !vm::pin_confirmed(&typed) {
            *error = Some(format!("Type “{}” to confirm.", vm::PIN_WORD));
            cx.notify();
            return;
        }
        *busy = true;
        let (id, version) = (id.clone(), *version);
        let backend = self.backend.clone();
        let id2 = id.clone();
        let task = cx.background_spawn(async move { backend.pin(&id2, version) });
        cx.spawn_in(window, async move |this, cx| {
            let r = task.await;
            let _ = this.update_in(cx, |v, window, cx| match r {
                Ok(()) => {
                    v.close_reading_sheet(window, cx);
                    v.show_toast(
                        format!("Pinned v{version}"),
                        Some("Served forever at its own address".into()),
                        cx,
                    );
                    v.load_own_versions(id, cx);
                }
                Err(e) => {
                    if let Some(RSheet::Pin { error, busy, .. }) = v.reading.sheet.as_mut() {
                        *busy = false;
                        *error = Some(format!("Couldn't pin: {e}"));
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn ask_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, v, current)) = self.own_selected() else {
            return;
        };
        if v.endcap {
            return;
        }
        // --- discard changes --- restoring the current version is
        // Discard changes: the same sheet and path as ⌥⌘Z.
        if v.version == current {
            if let Some(item) = self.backend.item(&id) {
                self.ask_discard_changes(&item, window, cx);
            }
            return;
        }
        let dirty = self.backend.item(&id).is_some_and(|i| i.dirty);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.open_reading_sheet(
            RSheet::Restore {
                id,
                version: v.version,
                next: current + 1,
                dirty,
                focus,
            },
            cx,
        );
    }

    fn confirm_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(RSheet::Restore { id, version, .. }) = self.reading.sheet.take() else {
            return;
        };
        cx.notify();
        // The same path as Discard changes (discard.rs), so the editor
        // can't save the old text back over the restored one.
        self.restore_working_copy(id, version, false, window, cx);
    }

    /// Hook: the editor pane is replaced by the history while ⌘Y is open.
    pub(crate) fn render_own_versions(
        &self,
        body_font: &SharedString,
        size: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let own = self.reading.own.as_ref()?;
        let p = self.palette.on_page();
        // Cached when the pane opened and on store events: no store reads here.
        let item = &own.item;
        let host = crate::vm::url_host(self.base_url.as_deref().unwrap_or("")).unwrap_or_default();
        let kind = crate::vm::kind_label(item.kind);
        let pin_color: Hsla = p.notice;

        let side: AnyElement = match &own.list {
            Load::Ready(list) => {
                let rows = vm::own_rows(list, item.version, self.now);
                let sel = own.sel;
                let actions = list.iter().find(|v| Some(v.version) == sel).map(|v| {
                    let dirty = crate::vm::has_unpublished_edits(item);
                    (v.version, vm::own_actions(v, item.version, dirty))
                });
                let n = rows.len();
                div()
                    .flex()
                    .flex_col()
                    // --- a11y --- a list of the versions (HIG 01:A3).
                    .child(
                        crate::a11y::list("versions.own-list", "Versions")
                            .flex()
                            .flex_col()
                            .children(rows.into_iter().enumerate().map(|(i, r)| {
                                let v = r.version;
                                let on = Some(v) == sel;
                                let pinned = r.badge == "📌";
                                crate::a11y::row(
                                    ("versions.own", v as usize),
                                    format!("Version {v}"),
                                    on,
                                )
                                .in_set(i, n)
                                .flex()
                                .gap(px(8.))
                                .p(px(8.))
                                .corner(self.theme.radii().row)
                                .cursor_pointer()
                                .when(on, |d| {
                                    d.selected_on(&p, p.sel).border_l_2().border_color(p.accent)
                                })
                                .hover(|s| s.bg(p.sel))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(own) = this.reading.own.as_mut() {
                                        own.sel = Some(v);
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .w(crate::type_scale::len(30.))
                                        .flex_none()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.muted)
                                        .child(format!("v{v}")),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(div().italic().truncate().child(r.note))
                                        .child(
                                            div()
                                                .ui_text(TextSize::Small)
                                                .text_color(p.muted)
                                                .child(r.when),
                                        ),
                                )
                                .when(!r.badge.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .flex_none()
                                            .px(px(6.))
                                            .h(len(16.))
                                            .corner(self.theme.radii().chip)
                                            .border_1()
                                            .ui_text(TextSize::CaptionLarge)
                                            .border_color(if r.badge == "📌" {
                                                pin_color
                                            } else {
                                                p.accent
                                            })
                                            .text_color(if r.badge == "📌" {
                                                pin_color
                                            } else {
                                                p.accent
                                            })
                                            .child(r.badge),
                                    )
                                })
                                // --- themes --- `marker.pinned` beside a pin, as
                                // on the posts list (Fortress's ☼).
                                .when(pinned, |d| {
                                    d.children(
                                        crate::ornament::marker(
                                            &self.theme,
                                            blyg_core::config::theme::Slot::MarkerPinned,
                                            p.accent,
                                            self.chrome(),
                                        )
                                        .map(|m| {
                                            div()
                                                .id(("own-v-pin", v as usize))
                                                .tooltip(|_, cx| {
                                                    cx.new(|_| {
                                                        super::Tip(crate::vm::PINNED_TIP.into())
                                                    })
                                                    .into()
                                                })
                                                .child(m)
                                        }),
                                    )
                                })
                            })),
                    )
                    .when_some(actions, |d, (v, a)| {
                        d.child(
                            div()
                                .mt(px(12.))
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                // --- follow-ups --- the chips come from
                                // `OwnAction` only (--- own fork --- "Fork
                                // this pin" on a pin of yours is one of them).
                                .children(a.list().into_iter().map(|act| {
                                    match act {
                                        vm::OwnAction::Pinned => div()
                                            .px(px(8.))
                                            .py(px(3.))
                                            .opacity(0.5)
                                            .ui_text(TextSize::Label)
                                            .child(act.label(v))
                                            .into_any_element(),
                                        vm::OwnAction::Pin => {
                                            crate::a11y::button("versions.own-pin", act.label(v))
                                                .map(|d| self.chip_on(d, act.label(v)))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.ask_pin(window, cx)
                                                }))
                                                .into_any_element()
                                        }
                                        // --- own fork ---
                                        vm::OwnAction::Fork => {
                                            let tip = act.tip(v);
                                            crate::a11y::button("versions.own-fork", act.label(v))
                                                .map(|d| self.chip_on(d, act.label(v)))
                                                .tooltip(move |_, cx| {
                                                    cx.new(|_| super::Tip(tip.clone())).into()
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.fork_own_pin(v, window, cx)
                                                    },
                                                ))
                                                .into_any_element()
                                        }
                                        vm::OwnAction::ForkNeedsPin => {
                                            let tip = act.tip(v);
                                            crate::a11y::button("versions.own-fork", act.label(v))
                                                .ax_disabled(true)
                                                .aria_description(tip.clone())
                                                .map(|d| self.chip_disabled_on(d, act.label(v)))
                                                .tooltip(move |_, cx| {
                                                    cx.new(|_| super::Tip(tip.clone())).into()
                                                })
                                                .into_any_element()
                                        }
                                        vm::OwnAction::Restore => crate::a11y::button(
                                            "versions.own-restore",
                                            act.label(v),
                                        )
                                        .map(|d| self.chip_on(d, act.label(v)))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.ask_restore(window, cx)
                                        }))
                                        .into_any_element(),
                                        // --- discard changes --- the current
                                        // version, while the post has edits.
                                        vm::OwnAction::Discard => crate::a11y::button(
                                            "versions.own-discard",
                                            act.label(v),
                                        )
                                        .map(|d| self.chip_on(d, act.label(v)))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.ask_restore(window, cx)
                                        }))
                                        .into_any_element(),
                                    }
                                }))
                                // --- upkeep --- "Changes from vN": a word diff.
                                .children(self.upkeep_diff_chip(&own.id, list, v, cx))
                                .children(self.syndication_chip(&own.id, cx)), // --- syndication ---
                        )
                    })
                    .into_any_element()
            }
            Load::Failed(e) => self.retry_note(format!("Couldn't load the history: {e}"), cx),
            _ => self.muted_note("Loading the history…"),
        };

        let sel = own.sel.unwrap_or(item.version);
        let meta = own
            .list
            .ready()
            .and_then(|l| l.iter().find(|v| v.version == sel).cloned());
        let is_current = sel == item.version;
        let doc_header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .mb(px(12.))
            .font_family(self.chrome())
            .ui_text(TextSize::Callout)
            .text_color(p.muted)
            .child(format!("{host} · {kind}"))
            .when(is_current, |d| {
                d.child(
                    div()
                        .px(px(6.))
                        .corner(self.theme.radii().chip)
                        .border_1()
                        .border_color(p.accent)
                        .text_color(p.accent_text())
                        .child(format!("current · v{sel}")),
                )
            })
            .when(!is_current, |d| {
                d.child(format!(
                    "v{sel} · {}",
                    meta.as_ref()
                        .map(|m| crate::vm::relative_time(&m.published_at, self.now))
                        .unwrap_or_default()
                ))
            })
            .when(meta.as_ref().is_some_and(|m| m.pinned), |d| {
                d.child(
                    div()
                        .px(px(6.))
                        .corner(self.theme.radii().chip)
                        .border_1()
                        .border_color(pin_color)
                        .text_color(pin_color)
                        .child("📌 pinned, public forever"),
                )
            })
            .when(
                !is_current && meta.as_ref().is_some_and(|m| !m.pinned),
                |d| d.child("· private to you"),
            );
        // The current version renders as it publishes, in the reader's
        // WebView; older ones have no text until restored.
        let dirty_note = (is_current && item.dirty).then(|| {
            div()
                .mb(px(10.))
                .font_family(self.chrome())
                .ui_text(TextSize::Label)
                .text_color(p.muted)
                .child("The working copy, with unpublished edits")
        });
        // --- upkeep --- the word diff, while "Changes from vN" is on.
        let diff = self.upkeep_diff_body(&own.id, sel, body_font, size);
        let body: AnyElement = if let Some(diff) = diff {
            diff
        } else if is_current && self.studio.reader.active() {
            self.reader_pane(&p, cx)
        } else if is_current {
            div().flex_1().into_any_element()
        } else if meta.as_ref().is_some_and(|m| m.endcap) {
            div()
                .flex_1()
                .px(px(32.))
                .child(self.muted_note("The withdrawal marker: this version has no text."))
                .into_any_element()
        } else {
            div()
                .flex_1()
                .px(px(32.))
                .child(self.muted_note(crate::keymap::hint_owned(format!(
                    "Restore v{sel} to read its text: it goes into the editor, and nothing \
                     is published until you press ⌘⏎."
                ))))
                .into_any_element()
        };

        Some(
            div()
                .id("own-versions")
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                    if this.reading.sheet.is_none() {
                        cx.stop_propagation();
                        this.reading.own = None;
                        this.focus_after_sheet(window, cx);
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .id(crate::a11y::keyed("own-doc", &own.id.0))
                        .debug_selector(|| "own-doc".into())
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .scrolls_y()
                        .rule_r(&p)
                        .font_family(body_font.clone())
                        .content_text(size)
                        .line_height(relative(1.6))
                        .child(
                            // Scrolls where the post would have no room.
                            div()
                                .id("own-above")
                                .scrolls_y()
                                .flex_shrink(1.)
                                .min_h(len(48.))
                                .pt(px(22.))
                                .px(px(32.))
                                .child(doc_header)
                                .children(dirty_note),
                        )
                        .child(body)
                        // --- responses --- who quoted, stubbed or forked it.
                        .children(own.network.as_ref().and_then(|(origin, sid, network)| {
                            self.render_responses(origin, sid, network, cx)
                        })),
                )
                .child(
                    div()
                        .id("own-side")
                        .w(px(crate::app::side::VERSIONS_SIDE_PX))
                        .flex_none()
                        .scrolls_y()
                        .p(px(14.))
                        .font_family(self.chrome())
                        .ui_text(TextSize::Body)
                        .child(
                            div()
                                .mb(px(10.))
                                .flex()
                                .when(self.prefs.ui_scale.is_large(), |d| {
                                    d.flex_wrap().gap_x(px(8.))
                                })
                                .justify_between()
                                .ui_text(TextSize::Small)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.muted)
                                .child("VERSIONS")
                                .child(crate::keymap::hint("⌘Y / esc closes")),
                        )
                        .child(side),
                )
                .into_any_element(),
        )
    }

    pub(super) fn render_version_sheet(
        &self,
        sheet: &RSheet,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        match sheet {
            RSheet::Pin {
                version,
                input,
                error,
                busy,
                ..
            } => div()
                .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                    cx.stop_propagation();
                    this.close_reading_sheet(window, cx);
                }))
                .child(self.sheet_heading(format!("Pin v{version} forever?")))
                .child(
                    div()
                        .line_height(relative(1.45))
                        .text_color(p.muted)
                        .child(PIN_NOTE),
                )
                .child(
                    div()
                        .mt(px(6.))
                        .mb(px(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(PIN_FINAL),
                )
                .child(self.input_box(
                    crate::theme_ext::input(input, &p).into_any_element(),
                    error.is_some(),
                ))
                .when_some(error.clone(), |d, e| {
                    d.child(div().mt(px(6.)).text_color(p.over_text()).child(e))
                })
                .when(*busy, |d| {
                    d.child(div().mt(px(6.)).text_color(p.muted).child("Pinning…"))
                })
                .child(self.keys_row(vec![
                    self.key_hint(
                        crate::keymap::hint("pin ⏎"),
                        crate::keymap::hint("type pin, then ⏎ to confirm"),
                    ),
                    self.key_hint("esc", "cancel"),
                ]))
                .into_any_element(),
            RSheet::Restore {
                version,
                next,
                dirty,
                focus,
                ..
            } => crate::a11y::sheet_body("versions.restore-body")
                .track_focus(focus)
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    match ev.keystroke.key.as_str() {
                        "enter" => this.confirm_restore(window, cx),
                        "escape" => this.close_reading_sheet(window, cx),
                        _ => return,
                    }
                    cx.stop_propagation();
                }))
                .child(self.sheet_heading(format!("Restore v{version}?")))
                .child(
                    div()
                        .line_height(relative(1.45))
                        .text_color(p.muted)
                        .child(restore_note(*next)),
                )
                .when(*dirty, |d| {
                    d.child(
                        div()
                            .mt(px(8.))
                            .text_color(p.over_text())
                            .child("Your unpublished edits in the editor will be replaced."),
                    )
                })
                .child(self.keys_row(vec![
                    self.key_hint("⏎", "restore to the editor"),
                    self.key_hint("esc", "cancel"),
                ]))
                .into_any_element(),
            _ => div().into_any_element(),
        }
    }
}

/// What pinning a version means (the Pin sheet's words, and its dialog's).
pub(super) const PIN_NOTE: &str = "This version will be served forever, at a permanent address, even \
     if you edit or withdraw the post later. Others can quote and fork it.";
pub(super) const PIN_FINAL: &str = "You can't undo this.";

/// What restoring a version does (the Restore sheet's words, and its
/// dialog's).
pub(super) fn restore_note(next: u32) -> String {
    crate::keymap::hint_owned(format!(
        "Its text goes back into the editor. Nothing is published until you \
         press ⌘⏎, and then it publishes as v{next}. Versions never go backwards."
    ))
}
