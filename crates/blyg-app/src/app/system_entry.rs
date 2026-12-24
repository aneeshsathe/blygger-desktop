//! --- system entry --- The main window's side of the ways in from the
//! system (HIG plan 04): a `blygger://` link's route (`deeplink.rs`,
//! 04:T3), Post › Share… (04:T4, `share.rs`), File › Print… (04:T6) and
//! Settings › Notifications (04:T5, `notify_sink.rs`).
//!
//! Share… and Print… are offered only when they can act (the menu bar
//! dims an item no window takes): Share… for a published post or a
//! reading post with a web page, Print… while the preview shows.

use super::*;
use crate::deeplink::Route;

gpui_kit::actions!(blygger, [Share, Print]);

impl MainView {
    /// Hook (`menu_actions`): Share… and Print…, while they can act.
    pub(super) fn system_entry_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.when(self.share_items().is_some(), |d| {
            d.on_action(cx.listener(|this, _: &Share, window, cx| this.share_now(None, window, cx)))
        })
        .when(self.studio.preview_printable(), |d| {
            d.on_action(cx.listener(|this, _: &Print, _, cx| this.print_preview(cx)))
        })
    }

    /// What Share… would share: the post in front (as Copy Link finds it).
    pub(crate) fn share_items(&self) -> Option<crate::share::ShareItems> {
        if self.reading.view == reading::View::Reading {
            let key = self.reading_post_in_front()?;
            let row = self
                .reading
                .rows
                .iter()
                .find(|r| reading::vm::key(r) == key)?;
            return self.share_reading_row(row);
        }
        crate::share::items_for(crate::share::Selection::Own(self.current.as_ref()?))
    }

    /// A reading post's page and title.
    pub(crate) fn share_reading_row(
        &self,
        row: &blyg_core::ReadingItem,
    ) -> Option<crate::share::ShareItems> {
        let title = reading::vm::row_title(row);
        crate::share::items_for(crate::share::Selection::Reading {
            page: row.page.as_deref(),
            title: &title,
        })
    }

    /// Show the share sheet for the post in front (or `items`), at the
    /// pointer. Without one (Windows), the link is copied instead.
    pub(crate) fn share_now(
        &mut self,
        items: Option<crate::share::ShareItems>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(items) = items.or_else(|| self.share_items()) else {
            return self.show_toast(
                "Nothing to share",
                Some("Open a published post first".into()),
                cx,
            );
        };
        if !crate::share::show(&items, window, window.mouse_position()) {
            cx.write_to_clipboard(ClipboardItem::new_string(items.url.clone()));
            self.show_toast("Link copied", Some(items.url.into()), cx);
        }
    }

    /// File › Print…: the preview, through the system's print panel.
    fn print_preview(&mut self, cx: &mut Context<Self>) {
        if !self.studio.print() {
            self.show_toast(
                "Nothing to print",
                Some(crate::keymap::hint("Show the preview first (⌃⌘E)").into()),
                cx,
            );
        }
    }

    /// Where a `blygger://` link goes, in this window. Only panels open:
    /// nothing is saved or sent.
    pub(crate) fn follow_route(
        &mut self,
        route: Route,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match route {
            Route::New => self.new_draft(&NewDraft, window, cx),
            Route::Reading => {
                if self.reading.view != reading::View::Reading {
                    self.show_view(reading::View::Reading, window, cx);
                }
            }
            Route::Open(id) => {
                let found = self.backend.items().into_iter().find(|i| {
                    i.server_id
                        .as_ref()
                        .is_some_and(|s| s.0.eq_ignore_ascii_case(&id))
                });
                match found {
                    Some(item) => {
                        if self.reading.view != reading::View::Posts {
                            self.show_view(reading::View::Posts, window, cx);
                        }
                        self.open(&item.local_id, window, cx);
                    }
                    None => self.show_toast(
                        "That post isn't here",
                        Some("The link names a post this blyg doesn't hold".into()),
                        cx,
                    ),
                }
            }
            // The capture panel is its own window (`deeplink::follow`).
            Route::Capture { text, url, title } => {
                if let Some(q) =
                    crate::deeplink::capture_text(&text, url.as_deref(), title.as_deref())
                {
                    crate::capture::open_with(&q, cx);
                }
            }
        }
    }

    /// Settings › Notifications: off or on (asking for permission when
    /// turned on).
    pub(crate) fn render_notifications_setting(&self, cx: &mut Context<Self>) -> AnyElement {
        use crate::app::settings_page::{note, radios, row};
        let p = self.palette;
        let theme = &*self.theme;
        let on = crate::notify_sink::opted_in(cx);
        let chip = |id: &'static str, label: &'static str, chosen: bool| {
            crate::a11y::radio(
                ElementId::Name(format!("settings.{id}").into()),
                label,
                chosen,
            )
            .debug_selector(move || id.into())
            .px(px(10.))
            .py(px(3.))
            .map(|d| crate::theme_ext::chip(d, theme, chosen))
            .cursor_pointer()
            .hover(|s| s.border_color(p.accent).bg(p.hover()))
            .child(label)
        };
        row(
            self.prefs.ui_scale,
            &p,
            "NOTIFICATIONS",
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    radios("settings.notifications", "Notifications")
                        .child(chip("notifications-off", "Off", !on).on_click(
                            cx.listener(|this, _, _, cx| this.set_notifications(false, cx)),
                        ))
                        .child(chip("notifications-on", "On", on).on_click(
                            cx.listener(|this, _, _, cx| this.set_notifications(true, cx)),
                        )),
                )
                .child(note(
                    &p,
                    "New responses to your published posts, and an agentic edition you asked \
                     for, while Burrow is in the background. Never while you're using it. \
                     The Dock icon counts the posts with responses you haven't read.",
                )),
        )
        .into_any_element()
    }

    fn set_notifications(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Err(e) = crate::notify_sink::set_opted_in(on, cx) {
            self.show_toast(e, None, cx);
        }
        cx.notify();
    }
}
