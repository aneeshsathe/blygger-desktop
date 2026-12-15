//! --- trash --- The unsubscribe trash (studio 0.78, `blyg_core::trash`),
//! at the end of the Subscriptions screen as the studio shows it at the end
//! of Sources: "Trash · N" ("deleted after 30 days"), each source with what
//! it keeps and the days left, *restore* and *delete now* (asked twice).
//! Hidden while empty, and where the blyg keeps no trash (a studio before
//! 0.78, where unsubscribing deletes at once, as it always did).

use blyg_core::SubId;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::MainView;
use crate::theme::Rule;
use crate::type_scale::{TextSize, UiText as _}; // --- themes --- dividers

/// What a click on a trashed source does.
#[derive(Clone, Copy)]
enum TrashOp {
    Restore,
    Purge,
}

/// The Unsubscribe button's label: asking once more names where it goes
/// when the blyg keeps a trash.
pub(super) fn unsubscribe_label(confirming: bool, trash: bool) -> &'static str {
    match (confirming, trash) {
        (false, _) => "Unsubscribe",
        (true, true) => blyg_core::trash::UNSUBSCRIBE_CONFIRM,
        (true, false) => "Unsubscribe? click again",
    }
}

/// The button's name to a screen reader: the same, with the blyg.
pub(super) fn unsubscribe_name(confirming: bool, trash: bool, title: &str) -> String {
    match (confirming, trash) {
        (false, _) => format!("Unsubscribe from {title}"),
        (true, true) => {
            format!("Unsubscribe from {title}? To the trash for 30 days. Press again")
        }
        (true, false) => format!("Unsubscribe from {title}? Press again"),
    }
}

/// What unsubscribing says once done.
pub(super) fn unsubscribed_toast(trash: bool) -> &'static str {
    if trash {
        blyg_core::trash::UNSUBSCRIBED_TO_TRASH
    } else {
        "Unsubscribed"
    }
}

impl MainView {
    /// Whether the blyg keeps a trash (as last read).
    pub(super) fn trash_kept(&self) -> bool {
        self.reading.trash.is_some()
    }

    /// The Unsubscribe button on row `id`: the first click asks, the second
    /// unsubscribes.
    pub(super) fn unsubscribe_clicked(&mut self, id: SubId, cx: &mut Context<Self>) {
        if self.reading.unsub_confirm.as_ref() == Some(&id) {
            self.reading.unsub_confirm = None;
            self.sub_unsubscribe(id, cx);
        } else {
            self.reading.unsub_confirm = Some(id);
            cx.notify();
        }
    }

    /// *restore* on a trashed source.
    pub(crate) fn trash_restore_clicked(
        &mut self,
        id: SubId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reading.purge_confirm = None;
        self.trash_op(id, TrashOp::Restore, cx);
        // --- 0.33.0 --- the tour's trash step.
        self.tutorial_key(crate::app::onboarding::Key::TrashRestore, window, cx);
    }

    /// *delete now* on a trashed source: the first click asks, the second
    /// deletes it and its marks for good.
    pub(super) fn trash_purge_clicked(&mut self, id: SubId, cx: &mut Context<Self>) {
        if self.reading.purge_confirm.as_ref() == Some(&id) {
            self.reading.purge_confirm = None;
            self.trash_op(id, TrashOp::Purge, cx);
        } else {
            self.reading.purge_confirm = Some(id);
            cx.notify();
        }
    }

    fn trash_op(&mut self, id: SubId, op: TrashOp, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move {
            match op {
                TrashOp::Restore => backend.restore_subscription(&id).map(|s| Some(s.title)),
                TrashOp::Purge => backend.purge_subscription(&id).map(|()| None),
            }
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                v.reading.subs = v.backend.subscriptions();
                v.reading.trash = v.backend.subscription_trash();
                let msg = match r {
                    Ok(Some(title)) => blyg_core::trash::restored_toast(&title),
                    Ok(None) => blyg_core::trash::PURGED.to_string(),
                    Err(blyg_core::CoreError::NotFound) => {
                        blyg_core::trash::ALREADY_GONE.to_string()
                    }
                    Err(e) => format!("Couldn't change the trash: {e}"),
                };
                v.show_toast(msg, None, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// "Trash · N" and its rows, at the end of the Subscriptions screen;
    /// `None` while it's empty or the blyg keeps none.
    pub(super) fn render_trash_group(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let trash = self
            .reading
            .trash
            .as_ref()
            .filter(|t| !t.entries.is_empty())?;
        let p = self.palette.on_page();
        let now = self.now.timestamp_millis();
        let rows = trash.entries.iter().enumerate().map(|(i, t)| {
            let confirming = self.reading.purge_confirm.as_ref() == Some(&t.id);
            let (id1, id2) = (t.id.clone(), t.id.clone());
            div()
                .id(("trash-row", i))
                .debug_selector(move || format!("trash-row-{i}"))
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(16.))
                .py(px(8.))
                .rule_b(&p)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_color(p.muted).child(t.name().to_string()))
                        .child(
                            div()
                                .ui_text(TextSize::Small)
                                .text_color(p.muted)
                                .truncate()
                                .child(t.line(now)),
                        ),
                )
                .when(trash.writes, |d| {
                    d.child(
                        crate::a11y::button(
                            crate::a11y::keyed("trash.restore", &t.id),
                            format!("Restore {}", t.name()),
                        )
                        .map(|d| self.chip_on(d, "Restore"))
                        .debug_selector(move || format!("trash-restore-{i}"))
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.trash_restore_clicked(id1.clone(), window, cx)
                            },
                        )),
                    )
                    .child({
                        let label = if confirming {
                            blyg_core::trash::PURGE_CONFIRM
                        } else {
                            "Delete now"
                        };
                        crate::a11y::button(
                            crate::a11y::keyed("trash.purge", &t.id),
                            format!("{label}: {}", t.name()),
                        )
                        .map(|d| self.chip_on(d, label))
                        .debug_selector(move || format!("trash-purge-{i}"))
                        .when(confirming, |d| {
                            d.border_color(p.over).text_color(p.over_text())
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.trash_purge_clicked(id2.clone(), cx)
                        }))
                    })
                })
        });
        Some(
            div()
                .debug_selector(|| "trash-group".into())
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .px(px(16.))
                        .pt(px(14.))
                        .pb(px(6.))
                        .ui_text(TextSize::Label)
                        .text_color(p.muted)
                        .rule_b(&p)
                        .child(format!("Trash · {}", trash.entries.len()))
                        .child(blyg_core::trash::TRASH_NOTE),
                )
                .children(rows)
                .into_any_element(),
        )
    }
}
