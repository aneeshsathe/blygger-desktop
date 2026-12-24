//! --- find --- Find in the post (the HIG plan's `02:T8`): Edit › Find's
//! bar over the editor. ⌘F opens it with the selection (or the last text),
//! every match is marked in the editor, ⏎ and ⌘G go to the next, ⇧⏎ and
//! ⇧⌘G to the one before, and esc closes it with the keyboard back in the
//! post. ⌘E takes the selection as the text to find without opening the
//! bar, ⌘J brings the caret back into view.
//!
//! The matching and the marks are gpui-base's own search (its
//! `set_search_query`, without its panel). What this doesn't do: replace,
//! or find in the preview, the reading list or a sheet. Searching posts is
//! the omnibar, a search field (⌘L, ⌥⌘F), not this.

use super::*;
use crate::type_scale::{TextSize, UiText as _, len};

gpui_kit::actions!(
    blygger,
    [
        Find,
        FindNext,
        FindPrevious,
        UseSelectionForFind,
        JumpToSelection,
    ]
);

/// The bar's state: closed, or open with its field.
#[derive(Default)]
pub(crate) struct FindBar {
    /// The bar's field, made the first time it opens.
    field: Option<Entity<InputState>>,
    open: bool,
    /// The text ⌘E took, for the next ⌘F or ⌘G.
    query: String,
    _sub: Option<Subscription>,
}

impl FindBar {
    #[cfg(test)]
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// The bar's text (tests).
    #[cfg(test)]
    pub(crate) fn field_text(&self, cx: &App) -> Option<String> {
        self.field.as_ref().map(|f| f.read(cx).value().to_string())
    }
}

impl MainView {
    /// The post's editor is what Find works in: a post is open in it and
    /// the Posts screen is showing.
    fn find_has_post(&self) -> bool {
        self.reading.view == reading::View::Posts
            && (self.current.is_some() || self.new_post.is_some())
    }

    pub(super) fn find_actions(&self, d: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        d.on_action(cx.listener(Self::on_find))
            .on_action(
                cx.listener(|this, _: &FindNext, window, cx| this.find_step(true, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &FindPrevious, window, cx| this.find_step(false, window, cx)),
            )
            .on_action(cx.listener(Self::use_selection_for_find))
            .on_action(cx.listener(Self::jump_to_selection))
            // Esc closes the bar from its field or from the post (⌘G
            // selects a match in the post): before the editor's own esc,
            // which goes back to the omnibar.
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.find.open && this.find_has_keys(window, cx) {
                    cx.stop_propagation();
                    this.close_find(window, cx);
                }
            }))
    }

    /// The keyboard is in the find bar's field or the post's editor.
    fn find_has_keys(&self, window: &Window, cx: &App) -> bool {
        let field = self
            .find
            .field
            .as_ref()
            .is_some_and(|f| f.read(cx).focus_handle(cx).is_focused(window));
        field || self.editor.read(cx).focus_handle(cx).is_focused(window)
    }

    /// ⌘F: open the bar with the selection to find (else the last text),
    /// its text selected. Elsewhere (Reading) the screen's own ⌘F has it.
    fn on_find(&mut self, _: &Find, window: &mut Window, cx: &mut Context<Self>) {
        if !self.find_has_post() {
            cx.propagate();
            return;
        }
        let selected = self.editor.read(cx).selected_text().to_string();
        if !selected.is_empty() && !selected.contains('\n') {
            self.find.query = selected;
        }
        let field = self.find_field(window, cx);
        let query = self.find.query.clone();
        field.update(cx, |s, cx| {
            s.set_value(query, window, cx);
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        self.find.open = true;
        self.find_search(cx);
        cx.notify();
    }

    fn find_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(f) = &self.find.field {
            return f.clone();
        }
        let placeholder =
            crate::keymap::hint("Find in this post  ⏎ next · ⇧⏎ previous · esc closes");
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        crate::a11y::text_field_in(&field, "find.field", "Find in this post", cx);
        let sub = cx.subscribe_in(
            &field,
            window,
            |this, f, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    this.find.query = f.read(cx).value().to_string();
                    this.find_search(cx);
                }
                InputEvent::PressEnter { shift, .. } => this.find_step(!shift, window, cx),
                _ => {}
            },
        );
        self.find._sub = Some(sub);
        self.find.field = Some(field.clone());
        field
    }

    /// Mark the matches of the bar's text in the post.
    fn find_search(&mut self, cx: &mut Context<Self>) {
        let query = self.find.query.clone();
        self.editor.update(cx, |s, cx| {
            if query.is_empty() {
                s.close_search(cx);
            } else {
                s.set_search_query(query, true, cx);
            }
        });
    }

    /// ⏎ / ⌘G (`forward`) or ⇧⏎ / ⇧⌘G: select the next or previous match,
    /// in view. The keyboard stays where it is.
    fn find_step(&mut self, forward: bool, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.find_has_post() || self.find.query.is_empty() {
            return;
        }
        self.find_search(cx);
        self.editor.update(cx, |s, cx| {
            let found = if forward {
                s.next_search_match(cx)
            } else {
                s.previous_search_match(cx)
            };
            if let Some(r) = found {
                s.set_selected_range(r, cx);
            }
        });
        cx.notify();
    }

    /// ⌘E: the selection is what the next ⌘G finds.
    fn use_selection_for_find(
        &mut self,
        _: &UseSelectionForFind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.find_has_post() {
            return;
        }
        let selected = self.editor.read(cx).selected_text().to_string();
        if selected.is_empty() {
            return;
        }
        self.find.query = selected.clone();
        if let Some(f) = &self.find.field {
            f.update(cx, |s, cx| s.set_value(selected, window, cx));
        }
        self.find_search(cx);
        cx.notify();
    }

    /// ⌘J: scroll the editor back to the caret.
    fn jump_to_selection(&mut self, _: &JumpToSelection, _: &mut Window, cx: &mut Context<Self>) {
        if !self.find_has_post() {
            return;
        }
        self.editor.update(cx, |s, cx| {
            let r = s.selected_range();
            let reversed = s.is_selection_reversed();
            s.set_selected_range_with_direction(r, reversed, cx);
        });
    }

    /// Esc in the bar: close it, the marks go, the keyboard is back in the
    /// post with the match it found selected.
    pub(crate) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find.open = false;
        self.editor.update(cx, |s, cx| {
            s.close_search(cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    /// The bar over the post, while it's open.
    pub(super) fn render_find_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.find.open || !self.find_has_post() {
            return None;
        }
        let field = self.find.field.as_ref()?;
        let p = self.palette.on_page();
        let session = self.editor.read(cx).search_session();
        let count = match (session.matcher.len(), self.find.query.is_empty()) {
            (_, true) => String::new(),
            (0, false) => "Not found".to_string(),
            (n, false) => match session.matcher.current() {
                Some(i) => format!("{} of {n}", i + 1),
                None => format!("{n} found"),
            },
        };
        let theme = &self.theme;
        let button = |d: Stateful<Div>| {
            d.min_w(len(28.))
                .h(len(22.))
                .px(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(theme.chip_radius))
                .cursor_pointer()
                .text_color(p.ink)
                .hover(|s| s.bg(p.hover()))
        };
        Some(
            div()
                .id("find-bar")
                .key_context(crate::keymap::FIND_BAR)
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(14.))
                .py(px(6.))
                .rule_b(&p)
                .font_family(self.chrome())
                .ui_text(TextSize::Callout)
                .text_color(p.ink)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(160.))
                        .child(crate::theme_ext::input(field, &p)),
                )
                .child(
                    crate::a11y::text("find.count", count.clone())
                        .text_color(p.muted)
                        .child(count),
                )
                .child(
                    crate::a11y::button("find.previous", "Previous match")
                        .map(button)
                        .child("‹")
                        .on_click(
                            cx.listener(|this, _, window, cx| this.find_step(false, window, cx)),
                        ),
                )
                .child(
                    crate::a11y::button("find.next", "Next match")
                        .map(button)
                        .child("›")
                        .on_click(
                            cx.listener(|this, _, window, cx| this.find_step(true, window, cx)),
                        ),
                )
                .child(
                    crate::a11y::button("find.done", "Done")
                        .map(button)
                        .child("Done")
                        .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx))),
                )
                .into_any_element(),
        )
    }
}
