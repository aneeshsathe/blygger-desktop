//! --- system entry --- The main window's side of the ways in from the
//! system (HIG plan 04): a `blygger://` link's route (`deeplink.rs`,
//! 04:T3), Post › Share… (04:T4, `share.rs`), File › Print… (04:T6) and
//! Settings › Notifications (04:T5, `notify_sink.rs`).
//!
//! Share… and Print… are always answered: when they can't act (a draft
//! has no public address, no preview is showing) they say why in a toast,
//! and the palette dims them with the same reason ([`MainView::system_entry_reason`]).
//! A menu item that looked enabled and did nothing read as broken.

use super::*;
use crate::deeplink::Route;

gpui_kit::actions!(blygger, [Share, Print]);

/// Why Share… has nothing to share.
const NOTHING_TO_SHARE: &str = "Open a published post first";
/// Why Print… has nothing to print.
const NOTHING_TO_PRINT: crate::platform_text::Text =
    crate::platform_text::ui_text("Show the preview first (⌃⌘E)");

impl MainView {
    /// Hook (`menu_actions`): Share… and Print…, always (each says why when
    /// it can't act).
    pub(super) fn system_entry_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &Share, window, cx| this.share_now(None, window, cx)))
            .on_action(cx.listener(|this, _: &Print, _, cx| this.print_preview(cx)))
    }

    /// Why Share… or Print… can't act now (`None`: it can), for the
    /// palette; their toasts say the same.
    pub(crate) fn system_entry_reason(&self, action: &str) -> Option<String> {
        match action {
            "Share" => self
                .share_items()
                .is_none()
                .then(|| NOTHING_TO_SHARE.into()),
            "Print" => (!self.studio.preview_printable()).then(|| NOTHING_TO_PRINT.get().into()),
            _ => None,
        }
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

    /// A reading post's page (made absolute against its origin) and title.
    pub(crate) fn share_reading_row(
        &self,
        row: &blyg_core::ReadingItem,
    ) -> Option<crate::share::ShareItems> {
        crate::share::reading_items(row)
    }

    /// Show the share sheet for the post in front (or `items`), at the
    /// window's centre. Without one (Windows), the link is copied instead.
    pub(crate) fn share_now(
        &mut self,
        items: Option<crate::share::ShareItems>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(items) = items.or_else(|| self.share_items()) else {
            return self.show_toast("Nothing to share", Some(NOTHING_TO_SHARE.into()), cx);
        };
        let at = crate::share::anchor(window.viewport_size());
        if !crate::share::show(&items, window, at) {
            cx.write_to_clipboard(ClipboardItem::new_string(items.url.clone()));
            self.show_toast("Link copied", Some(items.url.into()), cx);
        }
    }

    /// File › Print…: the preview, through the system's print panel.
    fn print_preview(&mut self, cx: &mut Context<Self>) {
        if !self.studio.print() {
            self.show_toast("Nothing to print", Some(NOTHING_TO_PRINT.get().into()), cx);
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
                    notifications_note(crate::notify_sink::refused(cx)),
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

/// What Settings › Notifications says, as this platform does it: macOS asks
/// for permission and badges the Dock; Windows shows nothing yet (04:T5w),
/// so its note says so rather than promising a Dock. `refused`: macOS
/// said no the last time, and the setting went back off.
pub(crate) fn notifications_note(refused: bool) -> String {
    const NOTE: crate::platform_text::Text = crate::platform_text::ui_text_per_platform(
        "New responses to your published posts, and an agentic edition you asked for, \
         while Burrow is in the background. Never while you're using it. When you turn them \
         on, macOS asks for permission first. The Dock icon counts the posts with responses \
         you haven't read.",
        "New responses to your published posts, and an agentic edition you asked for, \
         while Burrow is in the background. Windows doesn't show them yet: the setting is \
         kept, but nothing will appear.",
    );
    const REFUSED: &str = "macOS refused permission, so they're off. Allow Burrow in \
                           System Settings › Notifications, then turn them on here.";
    if refused {
        format!("{REFUSED} {}", NOTE.get())
    } else {
        NOTE.get().to_string()
    }
}
