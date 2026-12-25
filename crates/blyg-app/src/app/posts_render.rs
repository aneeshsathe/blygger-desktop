//! Drawing the Posts screen's omnibar, list and rows. The search and the
//! selection behind them live in `posts.rs`.

use super::*;
use crate::a11y::A11y as _;
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _, len};
use crate::under_rows::RowsEnd;

/// The empty list's connect half (`EMPTY_SAMPLE` in app.rs is the other).
const EMPTY_CONNECT: crate::platform_text::Text =
    crate::platform_text::ui_text("⏎ Connect your blyg…");

impl MainView {
    /// The omnibar's field, named for a screen reader (HIG 01:A5).
    pub(super) fn new_omnibar(window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        let omni = cx.new(|cx| InputState::new(window, cx).placeholder("Search or start writing…"));
        crate::a11y::text_field_in(&omni, "omnibar.field", "Search or start writing", cx);
        omni
    }

    pub(super) fn render_omnibar(
        &self,
        ui_font: &SharedString,
        size: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let hint = if self.mode == Mode::Search {
            self.list.hint()
        } else {
            String::new()
        };
        div()
            .id("omnibar")
            .map(|d| self.omnibar_quote_drop(d, cx)) // --- tray ---
            .debug_selector(|| "omnibar".into())
            .h(px(self.omni_h()))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(14.))
            .rule_b(&p)
            .child(
                crate::a11y::decorative()
                    .ui_text(TextSize::Lead)
                    .text_color(p.muted)
                    .child("⌕"),
            )
            .child(
                div()
                    .debug_selector(|| "omnibar-text".into())
                    .flex_1()
                    .font_family(ui_font.clone())
                    .ui_text_pt(size - 1.)
                    .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                        cx.stop_propagation();
                        this.move_selection(-1, window, cx);
                    }))
                    .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                        cx.stop_propagation();
                        this.move_selection(1, window, cx);
                    }))
                    .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                        cx.stop_propagation();
                        this.set_query_text("", window, cx);
                    }))
                    .child(crate::theme_ext::input(&self.omni, &p)),
            )
            .when(!hint.is_empty(), |d| {
                d.child(
                    div()
                        .flex_none()
                        .font_family(self.theme.chrome_font(&self.prefs))
                        .ui_text(TextSize::Callout)
                        .text_color(p.muted)
                        .child(hint),
                )
            })
    }

    pub(super) fn render_list(
        &self,
        len: ListLength,
        ui_font: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_side();
        let lsize = self.prefs.list_size();
        let count = self.list.results().len();
        super::restore::hold_scroll(&self.list_scroll, count, super::restore::List::Posts, cx);
        // --- themes --- the sidebar's ground, then the rows, then the mist.
        let base = div()
            .debug_selector(|| "posts-pane".into())
            .flex_none()
            .relative()
            .overflow_hidden()
            .bg(p.bg)
            .text_color(p.ink)
            .border_color(self.palette.side_line)
            .font_family(ui_font.clone())
            .pt(crate::ornament::sidebar_inset(&self.theme));
        // Its ornament is quieter down to where the rows, or the message in
        // their place, end.
        let (message_end, probe) = RowsEnd::probe();
        let rows_end = if count == 0 {
            message_end
        } else {
            RowsEnd::list(&self.list_scroll)
        };
        let base = base.children(crate::ornament::sidebar_ground(
            &self.theme,
            rows_end.clone(),
        ));
        let base = match len {
            ListLength::Width(w) => base.w(w).h_full().border_r_1(),
            ListLength::Height(h) => base.h(h).w_full().border_b_1(),
        };
        if count == 0 && self.offers_connect(cx) {
            // Setup was skipped: say how to connect, or try sample data.
            return base
                .child(
                    div()
                        .relative()
                        .child(probe)
                        .p(px(14.))
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .children(crate::ornament::empty_art(&self.theme))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.))
                                .ui_text_pt(lsize)
                                .text_color(p.muted)
                                .child(
                                    crate::a11y::link("posts.empty-connect", EMPTY_CONNECT.get())
                                        .debug_selector(|| "empty-connect".into())
                                        .cursor_pointer()
                                        .text_color(p.ink)
                                        .hover(|s| s.underline())
                                        .child(EMPTY_CONNECT.get())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_connect(window, cx)
                                        })),
                                )
                                .child("·")
                                .child(
                                    crate::a11y::link("posts.empty-sample", EMPTY_SAMPLE)
                                        .debug_selector(|| "empty-sample".into())
                                        .cursor_pointer()
                                        .hover(|s| s.underline())
                                        .child(EMPTY_SAMPLE)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.onboarding_sample_data(window, cx)
                                        })),
                                ),
                        ),
                )
                .into_any_element();
        }
        if count == 0 {
            let q = self.list.trimmed_query().to_string();
            // --- loose ends --- / --- capture --- operators and addresses.
            let msg = self
                .list
                .empty_message()
                .unwrap_or_else(|| "Nothing here yet. Type to start writing.".to_string());
            return base
                .child(
                    div()
                        .relative()
                        .child(probe)
                        .p(px(14.))
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .when(q.is_empty(), |d| {
                            d.children(crate::ornament::empty_art(&self.theme))
                        })
                        .child(
                            div()
                                .italic()
                                .ui_text_pt(lsize)
                                .text_color(p.muted)
                                .child(msg),
                        ),
                )
                .into_any_element();
        }
        // A draft chip's outline, over the ornament: once a frame.
        let outline = crate::under_rows::edge(&self.theme);
        // HIG 03:L-B: the scroll edge, while rows lie under the chrome. At
        // rest nothing does, and the first row's words aren't faded.
        let scrolled = self.list_scroll.0.borrow().base_handle.offset().y < px(0.);
        let edge = scrolled
            .then(|| crate::app::chrome::scroll_edge::edge("posts", p.bg, self.prefs.ui_scale));
        // --- loose ends --- the summary in words, over the rows.
        base.flex()
            .flex_col()
            .children(self.render_loose_ends(cx))
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        // --- delight --- the list crossfades on a blyg switch.
                        self.delight_list(
                            crate::a11y::list("posts.list", "Posts")
                                // --- tab order --- a stop of its own: ↑/↓ and ⏎.
                                .track_focus(&self.tab.list)
                                .on_key_down(cx.listener(Self::posts_list_key))
                                .size_full()
                                .child(crate::a11y::in_uniform_list(
                                    &self.list_scroll,
                                    uniform_list(
                                        "items",
                                        count,
                                        cx.processor(
                                            move |this,
                                                  range: std::ops::Range<usize>,
                                                  _window,
                                                  cx| {
                                                range
                                                    .map(|ix| {
                                                        this.render_row(ix, lsize, outline, cx)
                                                    })
                                                    .collect::<Vec<_>>()
                                            },
                                        ),
                                    )
                                    .track_scroll(&self.list_scroll)
                                    .size_full(),
                                ))
                                .into_any_element(),
                        ),
                    )
                    // Over the rows.
                    .children(edge),
            )
            .children(crate::ornament::scroll_edge(&self.theme, rows_end))
            // --- tab order --- round the whole pane, so over the mist at
            // its foot as well as the rows.
            .map(|d| {
                let shown = self.ring_shown(&self.tab.list);
                let ring = crate::a11y::sidebar_ring(&self.theme);
                crate::a11y::focus_ring(d, shown, "focus-ring posts.list", ring)
            })
    }

    /// --- a11y --- A screen reader asked for row `ix` (`ax_reveal`).
    pub(crate) fn reveal_posts_row(&mut self, ix: usize, cx: &mut Context<Self>) {
        let count = self.list.results().len();
        crate::ax_reveal::in_uniform(&self.list_scroll, ix, count);
        cx.notify();
    }

    pub(super) fn render_row(
        &self,
        ix: usize,
        lsize: f32,
        outline: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let item = &self.list.results()[ix];
        let selected = self.list.selected() == Some(&item.local_id);
        // --- themes --- sidebar colours; the selected row's own.
        let p = if selected {
            self.palette.on_sel()
        } else {
            self.palette.on_side()
        };
        let chrome = self.theme.chrome_font(&self.prefs);
        let large = self.prefs.ui_scale.is_large();
        // --- title marks --- struck, raised and highlighted words drawn,
        // with the search's matches over them.
        let spans = crate::title_marks::item(item);
        // The row's name: its title as drawn, without the marks.
        let name: String = spans.iter().map(|s| s.text.as_str()).collect();
        let title = crate::excerpt::styled(
            &spans,
            &crate::excerpt::Look {
                marks: Some((
                    self.list.query().to_string(),
                    HighlightStyle {
                        color: Some(p.accent),
                        font_weight: Some(FontWeight::SEMIBOLD),
                        ..Default::default()
                    },
                )),
                ..crate::excerpt::look(p, lsize, 1., p.ink)
            },
        );
        let (pill_text, pill_pub) = vm::pill(item);
        // Once per row: the label scan reads the whole post.
        let held = self.labels_held(&item.content_md);
        let pub_tip: Option<SharedString> = pill_pub.then(|| vm::published_tip(item).into());
        let id = item.local_id.clone();
        // --- shelf --- a hairline under the last shelved row (absolute, so
        // every row keeps the one height `uniform_list` needs).
        let shelf_end = ix + 1 == self.list.shelf_len() && ix + 1 < self.list.results().len();
        let settle_id = item.local_id.clone(); // --- delight ---
        // Keyed by the post, not its place (HIG 01:A3). While the omnibar
        // has the keyboard (no ancestor of the list), no row is the
        // accessibility focus; while the list has it (⇥, `tab_order.rs`),
        // the selected row is its cursor (`a11y.rs`, core wave).
        // --- a11y images --- the marks beside its title start its name;
        // its status (long when published) is its description (A8).
        let shelved = self.list.is_on_shelf(&item.local_id);
        let state = self.posts_row_state(item);
        let reveal = reading::on_view(cx, move |this, _, cx| this.reveal_posts_row(ix, cx));
        let el = crate::a11y::row_answering(
            crate::a11y::keyed("posts.row", id.0.clone()),
            name,
            state,
            selected,
            crate::a11y::Answers::default().show(reveal),
        )
        .in_set(ix, self.list.results().len())
        .keyboard_cursor(selected)
        .aria_description(crate::ax_marks::post_description(
            item.status,
            pub_tip.as_ref(),
        ))
        .py(px(6.))
        .text_color(p.ink)
        .when(shelf_end, |d| {
            d.relative().child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(1.))
                    .bg(self.palette.side_line),
            )
        })
        .map(|row| crate::ornament::row(&self.theme, row, selected))
        .on_click(cx.listener(move |this, _, window, cx| this.open(&id, window, cx)))
        .child(
            div()
                .ui_text_pt(lsize)
                .line_height(relative(1.35))
                .flex()
                .items_center()
                .gap(px(5.))
                // --- shelf --- a post kept to hand.
                .when(shelved, |d| {
                    d.child(
                        div()
                            .id(("row-shelf", ix))
                            .flex_none()
                            .ui_text_pt(lsize * 0.8)
                            .tooltip(|_, cx| {
                                cx.new(|_| {
                                    reading::Tip(
                                        crate::keymap::hint(
                                            "Saved · ⌃⌘B opens Saved · ⌥⌘B removes it",
                                        )
                                        .into(),
                                    )
                                })
                                .into()
                            })
                            .child(shelf::GLYPH),
                    )
                })
                .child(div().min_w_0().flex_1().truncate().child(title)),
        )
        .child(
            div()
                .mt(px(2.))
                .flex()
                .items_center()
                .gap(px(7.))
                .font_family(chrome)
                .ui_text(TextSize::Small)
                .text_color(p.muted)
                // Unpublished edits in their own colour (`color-edited`)
                // and slot (`marker.edited`, Fortress's Δ), so they don't
                // read as unread (`marker.new`, the accent dot).
                .when_some(vm::edits_tip(item), |d, tip| {
                    let tip = format!("Unpublished edits: {tip}");
                    d.child(
                        div()
                            .id(("row-edited", ix))
                            .tooltip(move |_, cx| cx.new(|_| reading::Tip(tip.clone())).into())
                            .child(
                                // Its own shape where colour can't tell it
                                // from unread (HIG 03:M-D, M-H).
                                crate::ax_marks::unread_shape(true, &self.theme, &self.palette)
                                    .map(|s| {
                                        crate::app::focus::dot_shape(s, p.edited).into_any_element()
                                    })
                                    .or_else(|| {
                                        crate::ornament::marker(
                                            &self.theme,
                                            blyg_core::config::theme::Slot::MarkerEdited,
                                            p.edited,
                                            chrome,
                                        )
                                    })
                                    .unwrap_or_else(|| {
                                        div().size(px(6.)).capsule().bg(p.edited).into_any_element()
                                    }),
                            ),
                    )
                })
                // Larger text in a narrow list: the kind gives way, never
                // the status or the time.
                .map(|d| match large {
                    true => d.child(div().min_w_0().truncate().child(vm::kind_label(item.kind))),
                    false => d.child(vm::kind_label(item.kind)),
                })
                .children(self.upkeep_row_marker(item, ix, p.muted)) // --- upkeep ---
                .child(
                    div()
                        .id(("row-pill", ix))
                        .when(large, |d| d.flex_none())
                        .px(px(6.))
                        .corner(self.theme.radii().chip)
                        .border_1()
                        .line_height(len(15.))
                        .border_color(match (pill_pub, selected) {
                            (true, _) => p.accent,
                            // The selected row has a ground of its own.
                            (_, true) => p.edge(),
                            _ => outline,
                        })
                        .when_some(pub_tip.clone().filter(|_| !held), |d, tip| {
                            d.text_color(p.accent_text()).tooltip(move |_, cx| {
                                cx.new(|_| reading::Tip(tip.to_string())).into()
                            })
                        })
                        .when(pill_pub, |d| d.text_color(p.accent_text()))
                        .child(pill_text)
                        // Below studio 0.47: this post waits for its labels.
                        .when(held, |d| {
                            let (bg, ink) = self.palette.tip();
                            d.tooltip(move |_, cx| {
                                cx.new(|_| toolbar::ButtonTip {
                                    text: crate::keymap::hint(server_notice::HELD_TIP).into(),
                                    reason: None,
                                    bg,
                                    ink,
                                    font: chrome,
                                })
                                .into()
                            })
                        }),
                )
                .when_some(pub_tip, |d, tip| {
                    d.children(
                        crate::ornament::marker(
                            &self.theme,
                            blyg_core::config::theme::Slot::MarkerPinned,
                            p.accent,
                            chrome,
                        )
                        .map(|m| {
                            div()
                                .id(("row-published", ix))
                                .tooltip(move |_, cx| {
                                    cx.new(|_| reading::Tip(tip.to_string())).into()
                                })
                                .child(m)
                        }),
                    )
                })
                .map(|d| {
                    let when = vm::relative_time(&item.updated, self.now);
                    match large {
                        true => d.child(div().flex_none().whitespace_nowrap().child(when)),
                        false => d.child(when),
                    }
                }),
        )
        .map(|cell| crate::ornament::row_wrap(&self.theme, cell));
        self.delight_row(el, &settle_id) // --- delight ---
    }
}

impl MainView {
    /// A Posts row's marks as the state its name starts with
    /// (`ax_marks::post_state`): the row and the cursor's announcement
    /// (HIG 01:A7) say it alike.
    pub(super) fn posts_row_state(&self, item: &Item) -> Option<&'static str> {
        crate::ax_marks::post_state(
            self.list.is_on_shelf(&item.local_id),
            crate::vm::has_unpublished_edits(item),
            self.has_stale_quote(item),
        )
    }

    /// A Posts row's name, as the row says it: its state, then its title
    /// as drawn without the marks.
    pub(super) fn posts_row_name(&self, item: &Item) -> SharedString {
        let spans = crate::title_marks::item(item);
        let title: String = spans.iter().map(|s| s.text.as_str()).collect();
        crate::a11y::stated_name(self.posts_row_state(item), title)
    }
}
