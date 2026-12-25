//! The blyg's own site settings (title, author, bio, links), saved to the
//! server with `save_settings`. Not the app's Settings (⌘,).
//!
//! --- parity WP5 --- Mode (`defaultVisibility`) and picker typing
//! (`pickerTyping`) are set here too, in the studio's words and options
//! (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/settings.tsx:408-455`, `MODE_OPTIONS` at `:1385-1388`), with
//! "post" for the studio's "item". Each is offered only when the blyg
//! reported it, so Burrow never writes a setting an older studio lacks.

use crate::a11y::Scrolls as _;
use crate::theme_ext::Round as _;
use blyg_core::Settings;
use gpui_kit::base::input::{Escape, InputEvent, InputState, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::vm;
use super::{Load, RSheet};
use crate::app::MainView;
use crate::app::sheet::stops::round;
use crate::type_scale::{TextSize, UiText as _, len};
use blyg_core::{PickerTyping, Visibility};

/// Mode's question (`settings.tsx:438`).
pub(crate) const MODE_QUESTION: &str =
    "When you add a version of a post that has never been public, it is";

/// Mode's choices: the value, its name and its hint (`MODE_OPTIONS`).
pub(crate) const MODES: [(Visibility, &str, &str); 2] = [
    (
        Visibility::Public,
        "Publish mode",
        "public by default, a blog: publishing puts a post on your pages and feed",
    ),
    (
        Visibility::Private,
        "Notebook mode",
        "private by default, a notebook: versions are yours until you choose to make one public",
    ),
];

/// What the studio says under Mode's choices (`settings.tsx:451`).
const MODE_NOTE: &str = "Tools and agents follow this too: in Notebook mode they make a post \
                         public only by asking for it.";

/// Picker typing's question (`settings.tsx:409-411`).
pub(crate) const PICKER_QUESTION: &str = "When you type [[ or ![[, search by typing in";

/// Picker typing's choices (`settings.tsx:413-417`).
pub(crate) const PICKER_TYPING: [(PickerTyping, &str, &str); 3] = [
    (
        PickerTyping::Auto,
        "Automatic",
        "the editor with a mouse, the picker on a touch screen, where it fills the screen",
    ),
    (
        PickerTyping::Editor,
        "The editor",
        "keep typing after the brackets; arrow keys and Enter pick",
    ),
    (
        PickerTyping::Panel,
        "The picker",
        "the picker opens with its own search box",
    ),
];

impl MainView {
    // --- profiles --- pub(crate): the profile sheet's "Edit site settings…".
    pub(crate) fn open_site_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.reading.sheet, Some(RSheet::Site { .. })) {
            self.close_reading_sheet(window, cx);
            return;
        }
        // --- a11y --- each field named by its caption (HIG 01:A5).
        let input = |ph: &'static str,
                     id: &'static str,
                     caption: &'static str,
                     window: &mut Window,
                     cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut s = InputState::new(window, cx).placeholder(ph);
                crate::a11y::text_field(&mut s, id, caption);
                s
            })
        };
        let title = input(
            "Site title",
            "blyg-settings.title",
            "Site title",
            window,
            cx,
        );
        let name = input(
            "Your name (optional)",
            "blyg-settings.author",
            "Author",
            window,
            cx,
        );
        let bio = input(
            "A line about you (optional)",
            "blyg-settings.bio",
            "Bio",
            window,
            cx,
        );
        let timezone = input(
            "UTC (e.g. Europe/Lisbon)",
            "blyg-settings.timezone",
            "Time zone",
            window,
            cx,
        );
        let links = cx.new(|cx| {
            let mut s = links_field(window, cx);
            crate::a11y::text_field(&mut s, "blyg-settings.links", "Links, one per line");
            s
        });
        for i in [&title, &name, &bio, &timezone] {
            let sub = cx.subscribe_in(i, window, |this, _, ev, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.save_site_settings(window, cx);
                }
            });
            self._subs.push(sub);
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.open_reading_sheet(
            RSheet::Site {
                title,
                name,
                bio,
                links,
                timezone,
                load: Load::Loading,
                error: None,
                busy: false,
                focus,
                stops: Default::default(),
                read: None,
            },
            cx,
        );
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.settings() });
        cx.spawn_in(window, async move |this, cx| {
            let r = task.await;
            let _ = this.update_in(cx, |v, window, cx| {
                let Some(RSheet::Site {
                    title,
                    name,
                    bio,
                    links,
                    timezone,
                    load,
                    read,
                    ..
                }) = v.reading.sheet.as_mut()
                else {
                    return;
                };
                if let Ok(s) = &r {
                    *read = Some(s.clone());
                    let set = |e: &Entity<InputState>,
                               t: &Option<String>,
                               window: &mut Window,
                               cx: &mut App| {
                        e.update(cx, |st, cx| {
                            st.set_value(t.clone().unwrap_or_default(), window, cx)
                        })
                    };
                    set(title, &s.site_title, window, cx);
                    set(name, &s.author_name, window, cx);
                    set(bio, &s.author_bio, window, cx);
                    set(timezone, &s.timezone, window, cx);
                    links.update(cx, |st, cx| {
                        st.set_value(
                            vm::format_links(s.author_links.as_deref().unwrap_or_default()),
                            window,
                            cx,
                        )
                    });
                    title.update(cx, |st, cx| st.focus(window, cx));
                }
                *load = Load::from_result(r);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn save_site_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(RSheet::Site {
            title,
            name,
            bio,
            links,
            timezone,
            load,
            error,
            busy,
            read,
            ..
        }) = self.reading.sheet.as_mut()
        else {
            return;
        };
        let (Load::Ready(base), Some(read)) = (load, read.as_ref()) else {
            return;
        };
        if *busy {
            return;
        }
        // Blank is `None` where the blyg had none, else `""`, which clears
        // it: a write's `None` names nothing.
        let text = |e: &Entity<InputState>, was: &Option<String>, cx: &App| {
            let t = e.read(cx).value().trim().to_string();
            (!t.is_empty() || was.is_some()).then_some(t)
        };
        let parsed = vm::parse_links(&links.read(cx).value());
        let author_links = match parsed {
            Ok(l) => l,
            Err(e) => {
                *error = Some(e);
                cx.notify();
                return;
            }
        };
        let edited = Settings {
            site_title: text(title, &read.site_title, cx),
            author_name: text(name, &read.author_name, cx),
            author_bio: text(bio, &read.author_bio, cx),
            author_links: Some(author_links),
            // Sent only if the server reported it; empty clears it (UTC).
            timezone: base
                .timezone
                .as_ref()
                .map(|_| timezone.read(cx).value().trim().to_string()),
            ..base.clone()
        };
        // Only what changed here (B1, user test 0.38.0): the rest, as read
        // when the sheet opened, may have changed on the blyg since.
        let settings = edited.changes_from(read);
        *busy = true;
        *error = None;
        cx.notify();
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move {
            if settings == Settings::default() {
                return Ok(());
            }
            backend.save_settings(&settings)
        });
        cx.spawn_in(window, async move |this, cx| {
            let r = task.await;
            let _ = this.update_in(cx, |v, window, cx| match r {
                Ok(()) => {
                    v.close_reading_sheet(window, cx);
                    v.show_toast(
                        "Site settings saved",
                        Some("Your blyg shows them now".into()),
                        cx,
                    );
                }
                Err(e) => {
                    if let Some(RSheet::Site { error, busy, .. }) = v.reading.sheet.as_mut() {
                        *busy = false;
                        *error = Some(format!("Couldn't save: {e}"));
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Flip "Accept mentions" (saved with the rest on Save).
    pub(crate) fn toggle_accept_mentions(&mut self, cx: &mut Context<Self>) {
        if let Some(RSheet::Site {
            load: Load::Ready(s),
            busy: false,
            ..
        }) = self.reading.sheet.as_mut()
            && let Some(on) = s.accept_mentions.as_mut()
        {
            *on = !*on;
            cx.notify();
        }
    }

    /// Flip "Show responses by default" (saved with the rest on Save).
    pub(crate) fn toggle_responses_default(&mut self, cx: &mut Context<Self>) {
        if let Some(RSheet::Site {
            load: Load::Ready(s),
            busy: false,
            ..
        }) = self.reading.sheet.as_mut()
            && let Some(on) = s.show_responses_default.as_mut()
        {
            *on = !*on;
            cx.notify();
        }
    }

    /// Flip "Highlight generated text by default" (saved with the rest).
    pub(crate) fn toggle_highlight_default(&mut self, cx: &mut Context<Self>) {
        if let Some(RSheet::Site {
            load: Load::Ready(s),
            busy: false,
            ..
        }) = self.reading.sheet.as_mut()
            && let Some(on) = s.highlight_generated_default.as_mut()
        {
            *on = !*on;
            cx.notify();
        }
    }

    /// Choose where the `[[` picker's query is typed (saved with the rest).
    pub(crate) fn set_picker_typing(
        &mut self,
        to: blyg_core::PickerTyping,
        cx: &mut Context<Self>,
    ) {
        if let Some(RSheet::Site {
            load: Load::Ready(s),
            busy: false,
            ..
        }) = self.reading.sheet.as_mut()
            && let Some(t) = s.picker_typing.as_mut()
        {
            *t = to;
            cx.notify();
        }
    }

    /// Choose the blyg's Mode (saved with the rest).
    pub(crate) fn set_default_visibility(&mut self, to: Visibility, cx: &mut Context<Self>) {
        if let Some(RSheet::Site {
            load: Load::Ready(s),
            busy: false,
            ..
        }) = self.reading.sheet.as_mut()
            && let Some(v) = s.default_visibility.as_mut()
        {
            *v = to;
            cx.notify();
        }
    }

    /// Give the sheet's control `name` the keys (a radio's arrows).
    fn site_settings_focus(&self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(RSheet::Site { stops, .. }) = &self.reading.sheet {
            stops.focus(name, window, cx);
        }
    }

    pub(super) fn render_site_sheet(&self, sheet: &RSheet, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let RSheet::Site {
            title,
            name,
            bio,
            links,
            timezone,
            load,
            error,
            busy,
            focus,
            stops,
            ..
        } = sheet
        else {
            return div().into_any_element();
        };
        use crate::app::sheet::stops::{Keys, edge, radio_stop, stop};
        let ring = crate::a11y::ring_colour(&p);
        let label = |s: &'static str| {
            div()
                .mt(px(10.))
                .mb(px(4.))
                .ui_text(TextSize::CaptionLarge)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.muted)
                .child(s)
        };
        // --- ux 0.29 --- in a short window the fields scroll and Save stays.
        let frame = crate::a11y::sheet_body("blyg-settings.body")
            .min_h_0()
            .flex()
            .flex_col()
            .track_focus(focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.close_reading_sheet(window, cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                this.close_reading_sheet(window, cx);
            }))
            .child(self.sheet_heading("Site settings"))
            .child(div().text_color(p.muted).child(crate::keymap::hint(
                "What your blyg shows about itself. Saved to the blyg, not this Mac.",
            )))
            // --- site --- the rest of the public site is in Blyg › Site….
            .child(
                crate::a11y::link(
                    "blyg-settings.more",
                    crate::a11y::spoken("Theme, front page, menus, avatar and more: Blyg › Site…"),
                )
                .cursor_pointer()
                .text_color(p.accent_text())
                .hover(|d| d.underline())
                .child("Theme, front page, menus, avatar and more: Blyg › Site…")
                .map(edge)
                .map(|d| {
                    let h = stops.handle("blyg-settings.more", cx);
                    stop(d, &h, ring, Keys::SpaceAndEnter, cx, |this, window, cx| {
                        this.close_reading_sheet(window, cx);
                        this.open_site(window, cx);
                    })
                })
                .on_click(cx.listener(|this, _, window, cx| {
                    this.close_reading_sheet(window, cx);
                    this.open_site(window, cx);
                })),
            );
        match load {
            Load::Unavailable => {
                return frame
                    .child(
                        div()
                            .mt(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(super::NOT_AVAILABLE),
                    )
                    .child(
                        div()
                            .mt(px(4.))
                            .text_color(p.muted)
                            .child(super::NOT_AVAILABLE_SUB),
                    )
                    .child(self.keys_row(vec![self.key_hint("esc", "close")]))
                    .into_any_element();
            }
            Load::Failed(e) => {
                return frame
                    .child(
                        div()
                            .mt(px(12.))
                            .text_color(p.over_text())
                            .child(format!("Couldn't load them: {e}")),
                    )
                    .child(self.keys_row(vec![self.key_hint("esc", "close")]))
                    .into_any_element();
            }
            Load::Idle | Load::Loading => {
                return frame
                    .child(div().mt(px(12.)).text_color(p.muted).child("Loading…"))
                    .into_any_element();
            }
            Load::Ready(_) => {}
        }
        let (accept, tz, responses) = match load {
            Load::Ready(s) => (
                s.accept_mentions,
                s.timezone.is_some(),
                s.show_responses_default,
            ),
            _ => (None, false, None),
        };
        let (highlight, typing, mode) = match load {
            Load::Ready(s) => (
                s.highlight_generated_default,
                s.picker_typing,
                s.default_visibility,
            ),
            _ => (None, None, None),
        };
        // One radio: its name, then the studio's hint under it.
        let choice = |id: SharedString, name: &'static str, hint: &'static str, on: bool| {
            crate::a11y::radio(id, name, on)
                .aria_description(hint)
                .map(edge)
                .flex()
                .gap(px(6.))
                .cursor_pointer()
                .child(if on { "◉" } else { "○" })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(name)
                        .child(div().text_color(p.muted).child(hint)),
                )
        };
        let question = |q: &'static str| div().mb(px(4.)).child(q);
        let fields = div()
            .id("site-fields")
            .flex_1()
            .min_h_0()
            .scrolls_y()
            .child(label("SITE TITLE"))
            .child(self.input_box(
                crate::theme_ext::input(title, &p).into_any_element(),
                false,
            ))
            .child(label("AUTHOR"))
            .child(self.input_box(
                crate::theme_ext::input(name, &p).into_any_element(),
                false,
            ))
            .child(label("BIO"))
            .child(self.input_box(
                crate::theme_ext::input(bio, &p).into_any_element(),
                false,
            ))
            .child(label("LINKS · one per line: Label | https://…"))
            .child(
                div()
                    .h(len(84.))
                    .px(px(10.))
                    .py(px(7.))
                    .corner(self.theme.radii().control)
                    .border_1()
                    .border_color(if error.is_some() { p.over } else { p.line })
                    .ui_text(TextSize::Body)
                    .child(crate::theme_ext::area(links, &p)),
            )
            .when_some(accept, |d, on| {
                d.child(
                    crate::a11y::checkbox("blyg-settings.accept-mentions", "Accept mentions", on)
                        .mt(px(12.))
                        .flex()
                        .gap(px(8.))
                        .cursor_pointer()
                        .child(if on { "☑" } else { "☐" })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child("Accept mentions")
                                .child(div().text_color(p.muted).child(
                                    "Other blygs can tell yours when they quote, reply to or fork your posts.",
                                )),
                        )
                        .map(edge)
                        .map(|d| {
                            let h = stops.handle("blyg-settings.accept-mentions", cx);
                            stop(d, &h, ring, Keys::Space, cx, |this, _, cx| this.toggle_accept_mentions(cx))
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_accept_mentions(cx))),
                )
            })
            .when(tz, |d| {
                d.child(label("TIME ZONE · dates on your pages"))
                    .child(self.input_box(
                        crate::theme_ext::input(timezone, &p).into_any_element(),
                        false,
                    ))
            })
            .when_some(responses, |d, on| {
                d.child(
                    crate::a11y::checkbox(
                        "blyg-settings.responses-default",
                        "Show responses by default",
                        on,
                    )
                        .mt(px(12.))
                        .flex()
                        .gap(px(8.))
                        .cursor_pointer()
                        .child(if on { "☑" } else { "☐" })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child("Show responses by default")
                                .child(div().text_color(p.muted).child(
                                    "Posts list their verified responses unless you chose otherwise for that post.",
                                )),
                        )
                        .map(edge)
                        .map(|d| {
                            let h = stops.handle("blyg-settings.responses-default", cx);
                            stop(d, &h, ring, Keys::Space, cx, |this, _, cx| this.toggle_responses_default(cx))
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_responses_default(cx))),
                )
            })
            .when_some(highlight, |d, on| {
                d.child(
                    crate::a11y::checkbox(
                        "blyg-settings.highlight-default",
                        "Highlight generated text by default",
                        on,
                    )
                        .mt(px(12.))
                        .flex()
                        .gap(px(8.))
                        .cursor_pointer()
                        .child(if on { "☑" } else { "☐" })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child("Highlight generated text by default")
                                .child(div().text_color(p.muted).child(
                                    "Text written by [TK] generation shows tinted, with a robot badge, unless a post chose otherwise.",
                                )),
                        )
                        .map(edge)
                        .map(|d| {
                            let h = stops.handle("blyg-settings.highlight-default", cx);
                            stop(d, &h, ring, Keys::Space, cx, |this, _, cx| this.toggle_highlight_default(cx))
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_highlight_default(cx))),
                )
            })
            .when_some(typing, |d, now| {
                d.child(label("WRITING")).child(question(PICKER_QUESTION)).child(
                    crate::a11y::radio_group("blyg-settings.picker", PICKER_QUESTION)
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .children(PICKER_TYPING.into_iter().enumerate().map(|(i, (t, name, hint))| {
                            let id = t.as_str();
                            let name_id = SharedString::from(format!("blyg-settings.picker-{id}"));
                            let h = stops.handle(name_id.clone(), cx);
                            choice(name_id, name, hint, now == t)
                                    .debug_selector(move || format!("site-picker-{id}")).map(|d| radio_stop(d,
                                h,
                                now == t,
                                ring,
                                cx,
                                move |this, _, cx| this.set_picker_typing(t, cx),
                                move |this, by, window, cx| {
                                    let (to, ..) =
                                        PICKER_TYPING[round(i, by, PICKER_TYPING.len())];
                                    this.set_picker_typing(to, cx);
                                    this.site_settings_focus(
                                        format!("blyg-settings.picker-{}", to.as_str()),
                                        window,
                                        cx,
                                    );
                                },
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_picker_typing(t, cx)
                            }))
                        })),
                )
            })
            .when_some(mode, |d, now| {
                d.child(label("MODE"))
                    .child(question(MODE_QUESTION))
                    .child(
                        crate::a11y::radio_group("blyg-settings.mode", MODE_QUESTION)
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .children(MODES.into_iter().enumerate().map(|(i, (v, name, hint))| {
                                let id = v.as_str();
                                let name_id = SharedString::from(format!("blyg-settings.mode-{id}"));
                                let h = stops.handle(name_id.clone(), cx);
                                choice(name_id, name, hint, now == v)
                                        .debug_selector(move || format!("site-mode-{id}")).map(|d| radio_stop(d,
                                    h,
                                    now == v,
                                    ring,
                                    cx,
                                    move |this, _, cx| this.set_default_visibility(v, cx),
                                    move |this, by, window, cx| {
                                        let (to, ..) = MODES[round(i, by, MODES.len())];
                                        this.set_default_visibility(to, cx);
                                        this.site_settings_focus(
                                            format!("blyg-settings.mode-{}", to.as_str()),
                                            window,
                                            cx,
                                        );
                                    },
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_default_visibility(v, cx)
                                }))
                            })),
                    )
                    .child(div().mt(px(4.)).text_color(p.muted).child(MODE_NOTE))
            });
        frame
            .child(fields)
            .when_some(error.clone(), |d, e| {
                d.child(div().mt(px(6.)).text_color(p.over_text()).child(e))
            })
            .when(*busy, |d| {
                d.child(div().mt(px(6.)).text_color(p.muted).child("Saving…"))
            })
            .child(
                div()
                    .mt(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .text_color(p.muted)
                    .child(
                        crate::a11y::button("blyg-settings.save", "Save")
                            .map(|d| self.chip_on(d, "Save"))
                            .debug_selector(|| "site-save".into())
                            .map(|d| {
                                let h = stops.handle("blyg-settings.save", cx);
                                let ring = crate::a11y::ring_colour_on(&p, &[p.accent]);
                                stop(d, &h, ring, Keys::SpaceAndEnter, cx, |this, window, cx| {
                                    this.save_site_settings(window, cx)
                                })
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save_site_settings(window, cx)
                            })),
                    )
                    .child(self.key_hint("⏎", "save (in a field)"))
                    .child(self.key_hint("esc", "cancel")),
            )
            .into_any_element()
    }
}

/// A links field: several lines, one per link, but a field like the others
/// for ⇥ (user test 0.38.0, I1): it grows to its rows rather than indenting,
/// so gpui-base passes ⇥ on, as the Reader's compose box does.
pub(crate) fn links_field(window: &mut Window, cx: &mut Context<TextareaState>) -> TextareaState {
    TextareaState::new(window, cx)
        .auto_grow(LINK_ROWS, LINK_ROWS)
        .soft_wrap(true)
}

/// How many lines a links field shows before it scrolls.
const LINK_ROWS: usize = 3;
