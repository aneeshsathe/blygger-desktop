//! --- contacts --- The Contacts sheet: the book (search, rows with Edit,
//! Check page and Remove, "+ Add contact"), or the add / edit form. Every
//! button of the book is a Tab stop (`tab_stop`), so ⇥ reaches them all
//! inside the sheet's trap (`tab_order.rs`).

use crate::a11y::GrowHit as _;
use crate::a11y::Scrolls as _;
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _, len};
use gpui_kit::base::input::Escape;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{ContactsSheet, Form, NOT_SERVED};
use crate::a11y::A11y as _;
use crate::app::MainView;
use crate::theme_ext::Selected;

/// What the sheet says about handles (Studio's address-book hint).
pub(crate) const ABOUT: &str = "Type @handle while writing. When you publish, it becomes a link \
to the person, and the handle stays here, private to you. A mention notifies nobody, and \
past versions keep the link they were published with.";

/// --- tab order --- `d` (an `a11y::button`) as a Tab stop on `stop`:
/// its ring is a border in `ring` while the keyboard has it, and ⏎ or
/// space presses it, as a click does.
fn tab_stop(
    d: Stateful<Div>,
    stop: &FocusHandle,
    ring: Hsla,
    press: impl Fn(&mut MainView, &mut Window, &mut Context<MainView>) + 'static,
    cx: &mut Context<MainView>,
) -> Stateful<Div> {
    d.track_focus(stop)
        .border(px(2.))
        .border_color(gpui_kit::transparent_black())
        .focus_visible(move |st| st.border_color(ring))
        .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
            if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                cx.stop_propagation();
                press(this, window, cx);
            }
        }))
}

impl MainView {
    pub(crate) fn render_contacts_sheet(
        &self,
        s: &ContactsSheet,
        cx: &mut Context<Self>,
    ) -> (f32, AnyElement) {
        let p = self.palette.on_page();
        let ring = crate::a11y::ring_colour(&p);
        let heading = s.heading();
        let mut body =
            // The group holds the keyboard for the form's keys; the search
            // field inside has it while the list shows, so the cursor row is
            // marked selected only (the field stays the accessibility focus).
            // The host's dialog says the title (`SheetView::title`).
            crate::a11y::sheet_body("contacts.sheet")
                .track_focus(&s.focus)
                .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                    cx.stop_propagation();
                    this.cancel_contact_form(window, cx);
                }))
                .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                    this.contacts_key(ev, cx)
                }))
                // --- tab order --- ⇥ / ⇧⇥ between the form's fields.
                .on_action(cx.listener(|this, _: &crate::app::tab_order::FocusNext, window, cx| {
                    this.contacts_tab(false, window, cx)
                }))
                .on_action(cx.listener(
                    |this, _: &crate::app::tab_order::FocusPrevious, window, cx| {
                        this.contacts_tab(true, window, cx)
                    },
                ))
                .flex()
                .flex_col()
                .child(self.sheet_heading(heading));
        if let Some(q) = s.offer.as_ref().and_then(|o| o.question.clone()) {
            body = body.child(div().mb(px(4.)).font_weight(FontWeight::MEDIUM).child(q));
        }
        if s.served == Some(false) {
            return (
                480.,
                body.child(div().text_color(p.muted).child(NOT_SERVED))
                    .child(self.keys_row(vec![self.key_hint("esc", "close")]))
                    .into_any_element(),
            );
        }
        if let Some(f) = &s.form {
            return (
                520.,
                body.child(self.render_contact_form(f, s, cx))
                    .into_any_element(),
            );
        }
        body = body
            .child(
                div()
                    .mb(px(8.))
                    .text_color(p.muted)
                    .line_height(relative(1.4))
                    .child(ABOUT),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().child(self.input_box(
                        crate::theme_ext::input(&s.search, &p).into_any_element(),
                        false,
                    )))
                    .child(
                        tab_stop(
                            crate::a11y::button("contact.add", "Add contact"),
                            &s.add_stop,
                            ring,
                            |this, window, cx| this.new_contact(window, cx),
                            cx,
                        )
                        .child(self.chip("contact-add", "+ Add contact"))
                        .debug_selector(|| "contact-add".into())
                        .on_click(cx.listener(|this, _, window, cx| this.new_contact(window, cx))),
                    ),
            );
        if let Some(e) = &s.error {
            body = body.child(div().mt(px(6.)).text_color(p.over_text()).child(e.clone()));
        }
        let shown = s.shown(cx);
        let n = shown.len();
        let large = self.prefs.ui_scale.is_large();
        let rows = crate::a11y::list("contacts.list", "People")
            .mt(px(8.))
            .max_h(px(360.))
            .scrolls_y()
            .flex()
            .flex_col()
            .when(shown.is_empty(), |d| {
                d.child(
                    div()
                        .py(px(10.))
                        .text_color(p.muted)
                        .child(if s.book.is_empty() {
                            if s.served.is_none() {
                                "Loading your address book…"
                            } else {
                                "No contacts yet. + Add contact, or Post › Add Author to Address Book… \
                             on a post you're reading."
                            }
                        } else {
                            "No contact matches."
                        }),
                )
            })
            .children(shown.into_iter().enumerate().map(|(i, c)| {
                let selected = i == s.sel;
                let (edit, check, remove) = (c.id.clone(), c.id.clone(), c.id.clone());
                let confirming = s.confirm_remove.as_deref() == Some(c.id.as_str());
                let checking = s.checking.as_deref() == Some(c.id.as_str());
                let checked = c.checked_ids().len();
                let open = c.origin.clone();
                let [edit_stop, check_stop, remove_stop] = s
                    .row_stops
                    .borrow_mut()
                    .entry(c.id.clone())
                    .or_insert_with(|| std::array::from_fn(|_| cx.focus_handle().tab_stop(true)))
                    .clone();
                let (edit_key, check_key, remove_key) = (c.id.clone(), c.id.clone(), c.id.clone());
                crate::a11y::row(
                    SharedString::from(format!("contact.row-{}", c.id)),
                    format!("@{} {}", c.handle, c.display_name()),
                    selected,
                )
                .in_set(i, n)
                .without_press() // its buttons do it all
                .debug_selector(move || format!("contact-row-{i}"))
                .flex()
                .when(large, |d| d.flex_wrap())
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .py(px(6.))
                .corner(self.theme.radii().control)
                .when(selected, |d| d.selected_on(&p, p.sel))
                .hover(|d| d.bg(p.sel))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(large, |d| d.flex_basis(len(330.)))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .gap(px(6.))
                                .items_baseline()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.accent_text())
                                        .child(format!("@{}", c.handle)),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(c.display_name().to_string()),
                                ),
                        )
                        .child(
                            crate::a11y::link(
                                SharedString::from(format!("contact.url-{i}")),
                                c.origin.clone(),
                            )
                            .truncate()
                            .ui_text(TextSize::Label)
                            .hit_tall(18.5)
                            .text_color(p.muted)
                            .cursor_pointer()
                            .hover(|d| d.text_color(p.accent_text()))
                            .on_click(move |_, _, cx| cx.open_url(&open))
                            .child(match checked {
                                0 => c.origin.clone(),
                                1 => format!("{} · 1 checked address", c.origin),
                                n => format!("{} · {n} checked addresses", c.origin),
                            }),
                        ),
                )
                .child(
                    tab_stop(
                        crate::a11y::button(
                            SharedString::from(format!("contact.edit-{i}")),
                            format!("Edit @{}", c.handle),
                        ),
                        &edit_stop,
                        ring,
                        move |this, window, cx| this.edit_contact(edit_key.clone(), window, cx),
                        cx,
                    )
                    .child(self.chip(format!("contact-edit-{i}"), "Edit"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.edit_contact(edit.clone(), window, cx)
                    })),
                )
                .child(
                    tab_stop(
                        crate::a11y::button(
                            SharedString::from(format!("contact.check-{i}")),
                            format!("Check @{}'s page", c.handle),
                        ),
                        &check_stop,
                        ring,
                        move |this, _, cx| this.check_contact(check_key.clone(), cx),
                        cx,
                    )
                    .child(self.chip(
                        format!("contact-check-{i}"),
                        if checking {
                            "Checking…"
                        } else {
                            "Check page"
                        },
                    ))
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            crate::app::reading::Tip(
                                "Your blyg reads their page for the other addresses it \
                                     lists as theirs (rel=\"me\"); those go in the link"
                                    .into(),
                            )
                        })
                        .into()
                    })
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.check_contact(check.clone(), cx)),
                    ),
                )
                .child(
                    tab_stop(
                        crate::a11y::button(
                            SharedString::from(format!("contact.remove-{i}")),
                            if confirming {
                                format!("Remove @{}? Press again to remove", c.handle)
                            } else {
                                format!("Remove @{}", c.handle)
                            },
                        ),
                        &remove_stop,
                        ring,
                        move |this, _, cx| this.remove_contact(remove_key.clone(), cx),
                        cx,
                    )
                    .child(
                        self.chip(
                            format!("contact-remove-{i}"),
                            if confirming {
                                "Remove? click again"
                            } else {
                                "Remove"
                            },
                        )
                        .when(confirming, |d| {
                            d.border_color(p.over).text_color(p.over_text())
                        }),
                    )
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.remove_contact(remove.clone(), cx)),
                    ),
                )
            }));
        body = body.child(rows).child(self.keys_row(vec![
            self.key_hint("↑↓", "move"),
            self.key_hint("⏎", "edit"),
            self.key_hint("esc", "close"),
        ]));
        (580., body.into_any_element())
    }

    fn render_contact_form(&self, f: &Form, s: &ContactsSheet, cx: &mut Context<Self>) -> Div {
        let p = self.palette.on_page();
        let large = self.prefs.ui_scale.is_large();
        let label = |t: &'static str, help: &'static str| {
            div()
                .when(large, |d| d.flex_wrap())
                .mt(px(10.))
                .mb(px(4.))
                .flex()
                .gap(px(8.))
                .items_baseline()
                .child(
                    div()
                        .ui_text(TextSize::CaptionLarge)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.muted)
                        .child(t),
                )
                .child(
                    div()
                        .when(large, |d| d.max_w_full())
                        .ui_text(TextSize::Small)
                        .text_color(p.muted)
                        .child(help),
                )
        };
        let field = |e: &gpui_kit::Entity<gpui_kit::base::input::InputState>| {
            self.input_box(crate::theme_ext::input(e, &p).into_any_element(), false)
        };
        let save = if s.offer.is_some() || f.editing.is_none() {
            "add contact"
        } else {
            "save"
        };
        let cancel = if s.offer.is_some() { "not now" } else { "back" };
        div()
            .child(label("HANDLE", "private to you"))
            .child(field(&f.handle))
            .child(label("DISPLAY NAME", "shown on the public page"))
            .child(field(&f.name))
            .child(label(
                "URL",
                "where the person can be found: a blyg, or a social profile",
            ))
            .child(field(&f.url))
            .when_some(f.error.clone(), |d, e| {
                d.child(div().mt(px(6.)).text_color(p.over_text()).child(e))
            })
            .when(f.busy, |d| {
                d.child(div().mt(px(6.)).text_color(p.muted).child("Saving…"))
            })
            .child(
                self.keys_row(vec![])
                    .child(crate::platform::key_button(
                        self.key_hint("⏎", save),
                        "contacts.save",
                        if save == "save" {
                            "Save"
                        } else {
                            "Add contact"
                        },
                        cx.listener(|this, _, window, cx| this.save_contact(window, cx)),
                    ))
                    .child(self.key_hint("tab", "next field"))
                    .child(crate::platform::key_button(
                        self.key_hint("esc", cancel),
                        "contacts.cancel",
                        if s.offer.is_some() { "Not now" } else { "Back" },
                        cx.listener(|this, _, window, cx| this.cancel_contact_form(window, cx)),
                    )),
            )
    }

    /// ⇥ / ⇧⇥ in the sheet: between the form's fields, in a ring.
    fn contacts_tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let form = self
            .sheet
            .get::<ContactsSheet>()
            .is_some_and(|s| s.form.is_some());
        if form {
            self.contact_form_tab(back, window, cx);
        } else {
            cx.propagate();
        }
    }

    /// The sheet's keys: ↑/↓ over the list (⇥ is `contacts_tab`).
    fn contacts_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(s) = self.sheet.get_mut::<ContactsSheet>() else {
            return;
        };
        let key = ev.keystroke.key.as_str();
        if s.form.is_some() {
            return;
        }
        let n = s.shown(cx).len();
        match key {
            "down" => s.sel = (s.sel + 1).min(n.saturating_sub(1)),
            "up" => s.sel = s.sel.saturating_sub(1),
            _ => return,
        }
        s.confirm_remove = None;
        cx.stop_propagation();
        cx.notify();
    }
}
