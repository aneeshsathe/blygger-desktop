//! Subscriptions (⇧⌘S): subscribe with a preview first, unsubscribe (to
//! the blyg's trash for 30 days, where it keeps one: `trash.rs`),
//! pause/resume, and the blogroll flag. Following is client-local: there are
//! no follower counts anywhere.

use blyg_core::{SubId, SubscriptionKind};
use gpui_kit::base::input::{Escape, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::RSheet;
use crate::a11y::A11y as _;
use crate::a11y::Scrolls as _;
use crate::app::MainView;
use crate::theme::Rule;
use crate::theme_ext::Selected;
use crate::type_scale::{TextSize, UiText as _, len}; // --- themes --- dividers

impl MainView {
    pub(super) fn open_subscribe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| {
            let mut s =
                InputState::new(window, cx).placeholder("A blyg or feed address, e.g. https://…");
            crate::a11y::text_field(&mut s, "subscribe.address", "Blyg or feed address");
            s
        });
        let sub = cx.subscribe_in(&input, window, |this, _, ev, window, cx| match ev {
            InputEvent::PressEnter { .. } => this.subscribe_enter(window, cx),
            InputEvent::Change => {
                // Editing the address throws the old preview away.
                if let Some(RSheet::Subscribe {
                    previewed, error, ..
                }) = this.reading.sheet.as_mut()
                {
                    *previewed = None;
                    *error = None;
                    cx.notify();
                }
            }
            _ => {}
        });
        self._subs.push(sub);
        input.update(cx, |s, cx| s.focus(window, cx));
        self.open_reading_sheet(
            RSheet::Subscribe {
                input,
                previewed: None,
                error: None,
                busy: false,
            },
            cx,
        );
    }

    /// ⏎: preview first; ⏎ again on an unchanged address subscribes.
    pub(crate) fn subscribe_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(RSheet::Subscribe {
            input,
            previewed,
            error,
            busy,
        }) = self.reading.sheet.as_mut()
        else {
            return;
        };
        if *busy {
            return;
        }
        let url = input.read(cx).value().trim().to_string();
        if url.is_empty() {
            return;
        }
        *busy = true;
        *error = None;
        let confirm = previewed.as_ref().is_some_and(|(u, _)| *u == url);
        let title = previewed.as_ref().map(|(_, p)| p.title.clone());
        let backend = self.backend.clone();
        cx.notify();
        if confirm {
            let u = url.clone();
            let task = cx.background_spawn(async move { backend.subscribe(&u, title.as_deref()) });
            cx.spawn_in(window, async move |this, cx| {
                let r = task.await;
                let _ = this.update_in(cx, |v, window, cx| match r {
                    Ok(s) => {
                        v.close_reading_sheet(window, cx);
                        v.reading.subs = v.backend.subscriptions();
                        v.show_toast(format!("Subscribed to {}", s.title), None, cx);
                        v.offer_contact_after_subscribe(&s, window, cx); // --- contacts ---
                    }
                    Err(e) => v.subscribe_failed(e.to_string(), window, cx),
                });
            })
            .detach();
        } else {
            let u = url.clone();
            let task = cx.background_spawn(async move { backend.preview_subscription(&u) });
            cx.spawn_in(window, async move |this, cx| {
                let r = task.await;
                let _ = this.update_in(cx, |v, window, cx| match r {
                    Ok(p) => {
                        if let Some(RSheet::Subscribe {
                            previewed, busy, ..
                        }) = v.reading.sheet.as_mut()
                        {
                            *previewed = Some((url, p));
                            *busy = false;
                        }
                        cx.notify();
                    }
                    Err(e) => v.subscribe_failed(e.to_string(), window, cx),
                });
            })
            .detach();
        }
    }

    fn subscribe_failed(&mut self, msg: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(RSheet::Subscribe {
            input, error, busy, ..
        }) = self.reading.sheet.as_mut()
        {
            *busy = false;
            *error = Some(msg);
            // Windows: keep the keyboard in the field, so Esc still cancels.
            if cfg!(target_os = "windows") {
                let input = input.clone();
                input.update(cx, |s, cx| s.focus(window, cx));
            }
        }
        cx.notify();
    }

    /// Unsubscribe (asked twice first, `unsubscribe_clicked`): to the trash
    /// for 30 days where the blyg keeps one.
    pub(super) fn sub_unsubscribe(&mut self, sub_id: SubId, cx: &mut Context<Self>) {
        self.sub_op(sub_id, SubOp::Unsubscribe, cx);
    }

    fn sub_op(&mut self, sub_id: SubId, op: SubOp, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let id = sub_id.clone();
        let task = cx.background_spawn(async move {
            match op {
                SubOp::Pause(p) => backend.pause_subscription(&id, p),
                SubOp::Blogroll(b) => backend.set_subscription(&id, Some(b), None),
                SubOp::Unsubscribe => backend.unsubscribe(&id),
            }
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                v.reading.subs = v.backend.subscriptions();
                v.reading.sub_sel = v
                    .reading
                    .sub_sel
                    .min(v.reading.subs.len().saturating_sub(1));
                v.reading.trash = v.backend.subscription_trash(); // --- trash ---
                match r {
                    Ok(()) if matches!(op, SubOp::Unsubscribe) => {
                        let to_trash = v.trash_kept();
                        v.show_toast(super::trash::unsubscribed_toast(to_trash), None, cx)
                    }
                    Ok(()) => {}
                    Err(e) => {
                        v.show_toast(format!("Couldn't change the subscription: {e}"), None, cx)
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_subscriptions_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let add = crate::a11y::button("subscriptions.subscribe", "Subscribe…")
            .map(|d| self.chip_on(d, "+ Subscribe…"))
            .on_click(cx.listener(|this, _, window, cx| this.open_subscribe(window, cx)))
            .into_any_element();
        // --- OPML ---
        let import = crate::a11y::button("subscriptions.opml-import", "Import OPML…")
            .map(|d| self.chip_on(d, "Import OPML…"))
            .debug_selector(|| "opml-import-chip".into())
            .on_click(cx.listener(|this, _, window, cx| this.opml_pick(window, cx)))
            .into_any_element();
        let export = crate::a11y::button("subscriptions.opml-export", "Export OPML…")
            .map(|d| self.chip_on(d, "Export OPML…"))
            .on_click(cx.listener(|this, _, window, cx| this.opml_export(window, cx)))
            .into_any_element();
        // --- discover ---
        let discover = crate::a11y::button("subscriptions.discover", "Discover…")
            .map(|d| self.chip_on(d, "Discover…"))
            .debug_selector(|| "discover-chip".into())
            .on_click(cx.listener(|this, _, window, cx| this.open_discover(window, cx)))
            .into_any_element();
        let header = self.screen_header(
            "Subscriptions",
            "following is private to this blyg · esc back".into(),
            vec![discover, import, export, add],
        );
        // Read once, not per row.
        let over = p.over_text();
        let n = self.reading.subs.len();
        let rows = self.reading.subs.iter().enumerate().map(|(i, s)| {
            let paused = s.status == "paused";
            let large = self.prefs.ui_scale.is_large();
            let selected = i == self.reading.sub_sel;
            let confirming = self.reading.unsub_confirm.as_deref() == Some(s.id.as_str());
            let (id1, id2, id3) = (s.id.clone(), s.id.clone(), s.id.clone());
            let blogroll = s.in_blogroll;
            // --- reader folders --- which folder it's in (local only).
            let id4 = s.id.clone();
            let folder = self
                .reading
                .filed
                .get(&s.id)
                .and_then(|f| self.reading.folders.iter().find(|x| &x.id == f))
                .map(|f| f.name.clone());
            // --- a11y --- a row named by the subscription, where it is,
            // the selected one the keyboard's (HIG 01:A3).
            crate::a11y::row(
                crate::a11y::keyed("subscriptions.row", &s.id),
                s.title.clone(),
                selected,
            )
            .in_set(i, n)
            .keyboard_cursor(selected)
            .flex()
            .when(large, |d| d.flex_wrap())
            .items_center()
            .gap(px(10.))
            .px(px(16.))
            .py(px(9.))
            .rule_b(&p)
            .when(selected, |d| d.selected_on(&p, p.sel))
            .map(|d| crate::ornament::page_row(&self.theme, d, selected))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.reading.sub_sel = i;
                cx.notify();
            }))
            // A screen reader's press selects it, as a click does.
            .map(|d| {
                super::on_ax(
                    d,
                    gpui_kit::accesskit::Action::Click,
                    cx,
                    move |this, _, cx| {
                        this.reading.sub_sel = i;
                        cx.notify();
                    },
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(large, |d| d.flex_basis(len(260.)))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .items_center()
                            .child(div().font_weight(FontWeight::MEDIUM).child(s.title.clone()))
                            .child(
                                div()
                                    .ui_text(TextSize::CaptionLarge)
                                    .text_color(p.muted)
                                    .child(match s.kind {
                                        SubscriptionKind::Blyg => "blyg",
                                        SubscriptionKind::Rss => "RSS",
                                    }),
                            )
                            .when(paused, |d| {
                                d.child(
                                    div()
                                        .px(px(6.))
                                        .rounded_full()
                                        .ui_text(TextSize::CaptionLarge)
                                        .bg(p.notice_bg)
                                        .text_color(p.notice)
                                        .child("paused"),
                                )
                            })
                            .when(s.status == "degraded", |d| {
                                d.child(
                                    div()
                                        .ui_text(TextSize::CaptionLarge)
                                        .text_color(over)
                                        .child("having trouble fetching"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .ui_text(TextSize::Label)
                            .text_color(p.muted)
                            .truncate()
                            .child(super::vm::host(&s.origin)),
                    )
                    // --- contacts --- the blyg's last poll of it.
                    .child({
                        let (line, bad) = super::contacts::poll::status_line(s, self.now);
                        div()
                            .debug_selector(move || format!("sub-poll-{i}"))
                            .ui_text(TextSize::Small)
                            .truncate()
                            .text_color(if bad { over } else { p.muted })
                            .child(line)
                    })
                    // --- trash --- the same blyg under two addresses
                    // (studio 0.78's daily check), said in full.
                    .children(super::contacts::poll::same_blyg(s).map(|said| {
                        div()
                            .debug_selector(move || format!("sub-same-blyg-{i}"))
                            .ui_text(TextSize::Small)
                            .text_color(p.amber_text())
                            .child(said)
                    })),
            )
            // --- reader folders --- choose its folder.
            .child(
                crate::a11y::button(
                    crate::a11y::keyed("subscriptions.folder", &s.id),
                    format!(
                        "Folder for {}: {}",
                        s.title,
                        folder.as_deref().unwrap_or("none")
                    ),
                )
                .map(|d| self.chip_on(d, format!("{} ▾", folder.as_deref().unwrap_or("No folder"))))
                .when(folder.is_none(), |d| d.text_color(p.muted))
                .tooltip(|_, cx| {
                    cx.new(|_| {
                        super::Tip(
                            crate::keymap::hint("The Reader's folder for it (on this Mac only)")
                                .into(),
                        )
                    })
                    .into()
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.open_source_menu(
                            super::sources::MenuTarget::Sub(id4.clone()),
                            e.position,
                            true,
                            cx,
                        )
                    }),
                )
                // A press (a screen reader's lands at the centre)
                // opens it as the mouse-down does.
                .on_click(|_, _, cx| cx.stop_propagation()),
            )
            .child(
                crate::a11y::checkbox(
                    crate::a11y::keyed("subscriptions.blogroll", &s.id),
                    format!("Blogroll: {}", s.title),
                    blogroll,
                )
                .map(|d| {
                    self.chip_on(
                        d,
                        if blogroll {
                            "☑ blogroll"
                        } else {
                            "☐ blogroll"
                        },
                    )
                })
                .when(blogroll, |d| d.text_color(p.accent_text()))
                .tooltip(|_, cx| {
                    cx.new(|_| super::Tip("List it on your blyg's blogroll".into()))
                        .into()
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.sub_op(id1.clone(), SubOp::Blogroll(!blogroll), cx)
                })),
            )
            .child(
                crate::a11y::button(
                    crate::a11y::keyed("subscriptions.pause", &s.id),
                    format!("{} {}", if paused { "Resume" } else { "Pause" }, s.title),
                )
                .map(|d| self.chip_on(d, if paused { "Resume" } else { "Pause" }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.sub_op(id2.clone(), SubOp::Pause(!paused), cx)
                })),
            )
            .child(
                crate::a11y::button(
                    crate::a11y::keyed("subscriptions.unsubscribe", &s.id),
                    super::trash::unsubscribe_name(confirming, self.trash_kept(), &s.title),
                )
                .map(|d| {
                    self.chip_on(
                        d,
                        super::trash::unsubscribe_label(confirming, self.trash_kept()),
                    )
                })
                .debug_selector(move || format!("unsub-{i}"))
                .when(confirming, |d| d.border_color(p.over).text_color(over))
                .on_click(
                    cx.listener(move |this, _, _, cx| this.unsubscribe_clicked(id3.clone(), cx)),
                ),
            )
        });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .font_family(self.prefs.ui().family)
            .ui_text(TextSize::Body)
            .child(header)
            .child(
                div()
                    .id("subs-list")
                    .flex_1()
                    .scrolls_y()
                    .when(self.reading.subs.is_empty(), |d| {
                        d.child(self.empty_note(
                            "No subscriptions yet. + Subscribe… adds a blyg or a feed.",
                        ))
                    })
                    .child(
                        crate::a11y::list("subscriptions.list", "Subscriptions")
                            .flex()
                            .flex_col()
                            .children(rows),
                    )
                    .children(self.render_trash_group(cx)), // --- trash ---
            )
            .children(self.render_source_menu(cx)) // --- reader folders ---
            .into_any_element()
    }

    pub(super) fn render_subscribe_sheet(
        &self,
        sheet: &RSheet,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let RSheet::Subscribe {
            input,
            previewed,
            error,
            busy,
        } = sheet
        else {
            return div().into_any_element();
        };
        let preview = previewed.as_ref().map(|(_, pv)| {
            div()
                .id("sub-preview")
                .mt(px(10.))
                .p(px(10.))
                .rounded(px(self.theme.radius))
                .border_1()
                .border_color(p.line)
                .bg(p.panel())
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(pv.title.clone()),
                        )
                        .child(div().text_color(p.muted).child(match pv.kind {
                            SubscriptionKind::Blyg => "a blyg",
                            SubscriptionKind::Rss => "an RSS/Atom feed",
                        })),
                )
                .when_some(pv.origin.clone(), |d, o| {
                    d.child(
                        div()
                            .ui_text(TextSize::Callout)
                            .text_color(p.muted)
                            .child(o),
                    )
                })
                .when(pv.site_mismatch == Some(true), |d| {
                    d.child(
                        div()
                            .mt(px(4.))
                            .ui_text(TextSize::Callout)
                            .text_color(p.amber_text())
                            .child(
                                "The feed says it belongs to a different site than the address.",
                            ),
                    )
                })
        });
        div()
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                this.close_reading_sheet(window, cx);
            }))
            .child(self.sheet_heading("Subscribe"))
            .child(
                div()
                    .mb(px(8.))
                    .text_color(p.muted)
                    .child("Paste a blyg or a feed. You'll see what it is before subscribing."),
            )
            .child(self.input_box(
                crate::theme_ext::input(input, &p).into_any_element(),
                error.is_some(),
            ))
            .when_some(error.clone(), |d, e| {
                d.child(div().mt(px(6.)).text_color(p.over_text()).child(e))
            })
            .when(*busy, |d| {
                d.child(div().mt(px(6.)).text_color(p.muted).child("Checking…"))
            })
            .children(preview)
            // The keys are buttons too (`platform::key_button`).
            .child(
                self.keys_row(vec![])
                    .child(crate::platform::key_button(
                        self.key_hint(
                            "⏎",
                            if previewed.is_some() {
                                "subscribe"
                            } else {
                                "preview"
                            },
                        ),
                        "subscribe.enter",
                        if previewed.is_some() {
                            "Subscribe"
                        } else {
                            "Preview"
                        },
                        cx.listener(|this, _, window, cx| this.subscribe_enter(window, cx)),
                    ))
                    .child(crate::platform::key_button(
                        self.key_hint("esc", "cancel"),
                        "subscribe.cancel",
                        "Cancel",
                        cx.listener(|this, _, window, cx| this.close_reading_sheet(window, cx)),
                    )),
            )
            .into_any_element()
    }
}

#[derive(Clone, Copy)]
enum SubOp {
    Pause(bool),
    Blogroll(bool),
    Unsubscribe,
}
