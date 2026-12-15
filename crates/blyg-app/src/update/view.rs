//! --- auto-update --- The main window's side of `crate::update`: the quiet
//! status-bar notice and the manual check's toast. A child module of `app`
//! (like the other hooks) so it can use `MainView`'s toast.

use crate::a11y::GrowHit as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::MainView;
use crate::update::{self, NoticeAction};

impl MainView {
    /// A toast from the updater ("You're up to date (0.3.0)").
    pub(crate) fn update_toast(&mut self, text: String, cx: &mut Context<Self>) {
        self.show_toast(text, None, cx);
    }

    /// "Burrow X is ready · Restart to update · What's new" (or available,
    /// or can't update in place), when there's something to say.
    pub(super) fn render_update_notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let notice = update::notice(cx)?;
        // --- themes --- links on the status bar's own ground.
        let link_color = self.palette.on_status_text(self.palette.accent);
        let scale = self.prefs.ui_scale;
        let narrow = scale.is_large() && f32::from(self.nearby.window.width) < 1000. * scale.get();
        let look = |d: Stateful<Div>| {
            d.cursor_pointer()
                .hit_tall(18.5)
                .text_color(link_color)
                .flex_none()
                .hover(|s| s.underline())
        };
        Some(
            div()
                .id("update-notice")
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .hit_tall(18.5) // it clips its links
                .overflow_hidden()
                .child(div().truncate().child(notice.text))
                .when_some(notice.action, |d, (label, action)| {
                    d.child("·").child(
                        crate::a11y::button("update.action", label)
                            .map(look)
                            .child(label)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                // Deferred: it may quit, or toast into this view.
                                cx.defer(move |cx| match action {
                                    NoticeAction::Restart => update::restart_to_update(cx),
                                    NoticeAction::Download => update::download_now(cx),
                                });
                            })),
                    )
                })
                // Larger text in a narrow window: what it's for and what to
                // do about it; what's new is in the Help menu too.
                .when_some(notice.link.filter(|_| !narrow), |d, (label, url)| {
                    d.child("·").child(
                        crate::a11y::link("update.link", label)
                            .map(look)
                            .child(label)
                            .on_click(move |_, _, cx| {
                                cx.open_url(&url);
                            }),
                    )
                })
                .into_any_element(),
        )
    }
}
