//! --- find --- Find in the post (the HIG plan's `02:T8`): Edit › Find's
//! bar over the editor. ⌘F opens it with the selection (or the last text),
//! every match is marked in the editor, ⏎ and ⌘G go to the next, ⇧⏎ and
//! ⇧⌘G to the one before, and esc closes it with the keyboard back in the
//! post. ⌘E takes the selection as the text to find without opening the
//! bar, ⌘J brings the caret back into view.
//!
//! Edit › Find › Find and Replace… (no key on a Mac, where ⌥⌘F is the
//! search field's; Ctrl+H on Windows) opens it with a second field: Replace
//! puts the replacement over the match that is selected (else the next one)
//! and goes on to the next, Replace All over every match, each one undo
//! step. ⇥ goes round the bar: the fields, then its buttons; ⏎ or space
//! presses the button that has the keys.
//!
//! ⌘F takes the selection only when it was made after Find last left one:
//! what Find itself selected is not a new text to find, so the typed one
//! stays. With the bar closed, ⌘G that finds nothing past the selection
//! says so, and ⌘G in a TK with nothing to find says once that generating
//! moved to ⌃⌘G.
//!
//! The matching and the marks are gpui-base's own search (its
//! `set_search_query`, without its panel); the steps go from the selection.
//! What this doesn't do: find in the preview, the reading list or a sheet.
//! Searching posts is the omnibar, a search field (⌘L, ⌥⌘F), not this.

use std::ops::Range;

use super::*;
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _, len};

gpui_kit::actions!(
    blygger,
    [
        Find,
        FindAndReplace,
        FindNext,
        FindPrevious,
        UseSelectionForFind,
        JumpToSelection,
    ]
);

/// The bar's buttons, in the order ⇥ reaches them after its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Button {
    Previous,
    Next,
    Replace,
    ReplaceAll,
    Done,
}

impl Button {
    const ALL: [Button; 5] = [
        Button::Previous,
        Button::Next,
        Button::Replace,
        Button::ReplaceAll,
        Button::Done,
    ];

    /// Only with the replace field.
    fn replaces(self) -> bool {
        matches!(self, Button::Replace | Button::ReplaceAll)
    }
}

/// What ⇥ goes round in the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    Field,
    ReplaceField,
    Button(Button),
}

/// The one-line note ⌘G in a TK gives, once a session: ⌘G was Generate.
pub(crate) const GENERATE_MOVED: crate::platform_text::Text =
    crate::platform_text::ui_text("Generate is now ⌃⌘G (⌘G is Find Next)");

/// The bar's state: closed, or open with its fields.
#[derive(Default)]
pub(crate) struct FindBar {
    /// The bar's field, made the first time it opens.
    field: Option<Entity<InputState>>,
    /// The replace field, made the first time Find and Replace opens.
    replace: Option<Entity<InputState>>,
    open: bool,
    /// The replace field and its buttons show.
    replacing: bool,
    /// The text ⌘E took, for the next ⌘F or ⌘G.
    query: String,
    /// The selection as Find last left it: still that one at the next ⌘F,
    /// it isn't a text to find.
    left: Option<Range<usize>>,
    /// ⌘G in a TK has said that Generate moved.
    told_generate: bool,
    /// The buttons' focus, as `Button::ALL`.
    buttons: Vec<FocusHandle>,
    _subs: Vec<Subscription>,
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

    /// The replace field's text, while it shows (tests).
    #[cfg(test)]
    pub(crate) fn replace_text(&self, cx: &App) -> Option<String> {
        let f = self.replace.as_ref().filter(|_| self.replacing)?;
        Some(f.read(cx).value().to_string())
    }

    /// The bar's stop that has the keys (tests).
    #[cfg(test)]
    pub(crate) fn stop_focused(&self, window: &Window, cx: &App) -> Option<Stop> {
        stop_focused(self, window, cx)
    }

    fn button(&self, b: Button) -> Option<&FocusHandle> {
        let i = Button::ALL.iter().position(|x| *x == b)?;
        self.buttons.get(i)
    }

    /// The stops ⇥ goes round, in order.
    fn stops(&self) -> Vec<Stop> {
        let mut out = vec![Stop::Field];
        if self.replacing {
            out.push(Stop::ReplaceField);
        }
        out.extend(
            Button::ALL
                .into_iter()
                .filter(|b| self.replacing || !b.replaces())
                .map(Stop::Button),
        );
        out
    }
}

/// The stop of `bar` that has the keys, if one has.
fn stop_focused(bar: &FindBar, window: &Window, cx: &App) -> Option<Stop> {
    let focused = |f: &Option<Entity<InputState>>| {
        f.as_ref()
            .is_some_and(|f| f.read(cx).focus_handle(cx).is_focused(window))
    };
    if focused(&bar.field) {
        return Some(Stop::Field);
    }
    if bar.replacing && focused(&bar.replace) {
        return Some(Stop::ReplaceField);
    }
    Button::ALL
        .into_iter()
        .find(|b| bar.button(*b).is_some_and(|h| h.is_focused(window)))
        .map(Stop::Button)
}

/// The match after `sel` (`forward`) or before it, and whether that went
/// round the end of the post to get there.
fn step_from(
    ranges: &[Range<usize>],
    sel: &Range<usize>,
    forward: bool,
) -> Option<(Range<usize>, bool)> {
    let on = ranges.iter().position(|r| r == sel);
    if forward {
        let after = match on {
            Some(i) => ranges.get(i + 1),
            None => ranges.iter().find(|r| r.start >= sel.end),
        };
        match after {
            Some(r) => Some((r.clone(), false)),
            None => ranges.first().map(|r| (r.clone(), true)),
        }
    } else {
        let before = match on {
            Some(i) => i.checked_sub(1).and_then(|i| ranges.get(i)),
            None => ranges.iter().rev().find(|r| r.end <= sel.start),
        };
        match before {
            Some(r) => Some((r.clone(), false)),
            None => ranges.last().map(|r| (r.clone(), true)),
        }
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
        d.on_action(cx.listener(|this, _: &Find, window, cx| this.open_find(false, window, cx)))
            .on_action(
                cx.listener(|this, _: &FindAndReplace, window, cx| {
                    this.open_find(true, window, cx)
                }),
            )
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

    /// The stop of the bar that has the keys, if one has.
    fn find_stop_focused(&self, window: &Window, cx: &App) -> Option<Stop> {
        stop_focused(&self.find, window, cx)
    }

    /// The keyboard is in the find bar or the post's editor.
    fn find_has_keys(&self, window: &Window, cx: &App) -> bool {
        self.find_stop_focused(window, cx).is_some()
            || self.editor.read(cx).focus_handle(cx).is_focused(window)
    }

    /// ⌘F, or Find and Replace (`replace`): open the bar with the selection
    /// to find (else the last text), its text selected. Elsewhere (Reading)
    /// the screen's own ⌘F has it.
    fn open_find(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.find_has_post() {
            cx.propagate();
            return;
        }
        let (selected, range) = {
            let e = self.editor.read(cx);
            (e.selected_text().to_string(), e.selected_range())
        };
        // A selection Find itself left is no new text to find.
        let fresh = self.find.left.as_ref() != Some(&range);
        if fresh && !selected.is_empty() && !selected.contains('\n') {
            self.find.query = selected;
        }
        self.find.left = Some(range);
        if !self.find.open {
            self.find.replacing = false;
        }
        self.find.replacing |= replace;
        let field = self.find_field(window, cx);
        let query = self.find.query.clone();
        field.update(cx, |s, cx| s.set_value(query.clone(), window, cx));
        let to = match (replace, query.is_empty()) {
            (true, false) => self.find_replace_field(window, cx),
            _ => {
                if self.find.replacing {
                    self.find_replace_field(window, cx);
                }
                field
            }
        };
        to.update(cx, |s, cx| {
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
        self.find._subs.push(sub);
        self.find.buttons = Button::ALL.iter().map(|_| cx.focus_handle()).collect();
        self.find.field = Some(field.clone());
        field
    }

    fn find_replace_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(f) = &self.find.replace {
            return f.clone();
        }
        let placeholder = crate::keymap::hint("Replace with  ⏎ replaces and finds the next");
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        crate::a11y::text_field_in(&field, "find.replace-field", "Replace with", cx);
        let sub = cx.subscribe_in(&field, window, |this, _, ev: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                this.replace_step(window, cx);
            }
        });
        self.find._subs.push(sub);
        self.find.replace = Some(field.clone());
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

    /// The matches of the bar's text, and the selection.
    fn find_matches(&mut self, cx: &mut Context<Self>) -> (Vec<Range<usize>>, Range<usize>) {
        self.find_search(cx);
        let e = self.editor.read(cx);
        let ranges = e.search_session().matcher.matched_ranges().to_vec();
        (ranges, e.selected_range())
    }

    /// Select `r` in the post (in view), as Find leaves it.
    fn find_select(&mut self, r: Range<usize>, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |s, cx| s.set_selected_range(r.clone(), cx));
        self.find.left = Some(r);
    }

    /// ⏎ / ⌘G (`forward`) or ⇧⏎ / ⇧⌘G: select the next or previous match,
    /// in view. The keyboard stays where it is. With the bar closed, a
    /// step that finds nothing past the selection says so.
    fn find_step(&mut self, forward: bool, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.find_has_post() {
            return;
        }
        if self.find.query.is_empty() {
            self.find_tell_generate_moved(cx);
            return;
        }
        let (ranges, sel) = self.find_matches(cx);
        let quiet = self.find.open;
        match step_from(&ranges, &sel, forward) {
            None if !quiet => {
                let q = self.find.query.clone();
                self.show_toast(format!("No more matches for “{q}”"), None, cx);
            }
            None => {}
            Some((r, wrapped)) => {
                if wrapped && !quiet {
                    let back = if forward {
                        "back to the first"
                    } else {
                        "back to the last"
                    };
                    self.show_toast(format!("No more matches: {back}"), None, cx);
                }
                self.find_select(r, cx);
            }
        }
        cx.notify();
    }

    /// ⌘G with nothing to find, in a TK: say once a session that ⌘G was
    /// Generate.
    fn find_tell_generate_moved(&mut self, cx: &mut Context<Self>) {
        if self.find.told_generate {
            return;
        }
        let (text, caret) = {
            let e = self.editor.read(cx);
            (e.value().to_string(), e.cursor())
        };
        if crate::ai::generate::under_caret(&text, caret) == crate::ai::generate::Under::Nothing {
            return;
        }
        self.find.told_generate = true;
        self.show_toast(GENERATE_MOVED.get(), None, cx);
    }

    /// The replace field's text.
    fn replacement(&self, cx: &App) -> String {
        self.find
            .replace
            .as_ref()
            .map(|f| f.read(cx).value().to_string())
            .unwrap_or_default()
    }

    /// Replace: the replacement over the selected match (else the next
    /// one), then the next match selected. One undo step.
    fn replace_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.find_has_post() || self.find.query.is_empty() {
            return;
        }
        let with = self.replacement(cx);
        let (ranges, sel) = self.find_matches(cx);
        let target = match ranges.contains(&sel) {
            true => sel,
            false => match step_from(&ranges, &sel, true) {
                Some((r, _)) => r,
                None => return,
            },
        };
        self.editor.update(cx, |s, cx| {
            s.set_selected_range(target.clone(), cx);
            s.replace(with.clone(), window, cx);
        });
        self.after_edit(cx);
        let after = target.start + with.len();
        let (ranges, _) = self.find_matches(cx);
        match step_from(&ranges, &(after..after), true) {
            Some((r, _)) => self.find_select(r, cx),
            None => self.find_select(after..after, cx),
        }
        cx.notify();
    }

    /// Replace All: the replacement over every match. One undo step.
    fn replace_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.find_has_post() || self.find.query.is_empty() {
            return;
        }
        let with = self.replacement(cx);
        let (ranges, _) = self.find_matches(cx);
        if ranges.is_empty() {
            return;
        }
        let old = self.editor.read(cx).value().to_string();
        let mut new = String::with_capacity(old.len());
        let mut at = 0;
        for r in &ranges {
            new.push_str(&old[at..r.start]);
            new.push_str(&with);
            at = r.end;
        }
        new.push_str(&old[at..]);
        let caret = ranges[0].start + with.len();
        self.splice_editor(&old, &new, Some(caret), window, cx);
        self.find.left = Some(caret..caret);
        let n = ranges.len();
        self.show_toast(
            format!("Replaced {n} match{}", if n == 1 { "" } else { "es" }),
            None,
            cx,
        );
        self.find_search(cx);
        cx.notify();
    }

    /// ⇥ / ⇧⇥ in the bar: round its fields and buttons.
    fn find_tab(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.find_stop_focused(window, cx) else {
            cx.propagate();
            return;
        };
        let stops = self.find.stops();
        let i = stops.iter().position(|s| *s == at).unwrap_or(0);
        let n = stops.len();
        let next = stops[if forward {
            (i + 1) % n
        } else {
            (i + n - 1) % n
        }];
        match next {
            Stop::Field => {
                if let Some(f) = self.find.field.clone() {
                    f.update(cx, |s, cx| s.focus(window, cx));
                }
            }
            Stop::ReplaceField => {
                if let Some(f) = self.find.replace.clone() {
                    f.update(cx, |s, cx| s.focus(window, cx));
                }
            }
            Stop::Button(b) => {
                if let Some(h) = self.find.button(b) {
                    window.focus(h, cx);
                }
            }
        }
        cx.notify();
    }

    fn find_press(&mut self, b: Button, window: &mut Window, cx: &mut Context<Self>) {
        match b {
            Button::Previous => self.find_step(false, window, cx),
            Button::Next => self.find_step(true, window, cx),
            Button::Replace => self.replace_step(window, cx),
            Button::ReplaceAll => self.replace_all(window, cx),
            Button::Done => self.close_find(window, cx),
        }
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
        self.find.left = Some(self.editor.read(cx).selected_range());
        cx.notify();
    }

    /// The bar over the post, while it's open.
    pub(super) fn render_find_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.find.open || !self.find_has_post() {
            return None;
        }
        let field = self.find.field.as_ref()?;
        let p = self.palette.on_page();
        let (ranges, sel) = {
            let e = self.editor.read(cx);
            let s = e.search_session();
            (s.matcher.matched_ranges(), e.selected_range())
        };
        let n = ranges.len();
        let count = match (n, self.find.query.is_empty()) {
            (_, true) => String::new(),
            (0, false) => "Not found".to_string(),
            (n, false) => match ranges.iter().position(|r| *r == sel) {
                Some(i) => format!("{} of {n}", i + 1),
                None => format!("{n} found"),
            },
        };
        let theme = &self.theme;
        let ring = crate::a11y::ring_colour(&p);
        let button = |b: Button, id: &'static str, label: &'static str, shows: &'static str| {
            let focus = self.find.button(b).cloned();
            crate::a11y::button(id, label)
                .min_w(len(28.))
                .h(len(22.))
                .px(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .corner(theme.radii().chip)
                .cursor_pointer()
                .text_color(p.ink)
                .hover(|s| s.bg(p.hover()))
                // The ring while ⇥ has put the keys here.
                .border(px(2.))
                .border_color(gpui_kit::transparent_black())
                .when_some(focus, |d, h| {
                    d.track_focus(&h)
                        .focus_visible(move |s| s.border_color(ring))
                })
                .child(shows)
                .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                    match ev.keystroke.key.as_str() {
                        "enter" | "space" => this.find_press(b, window, cx),
                        "escape" => this.close_find(window, cx),
                        _ => return,
                    }
                    cx.stop_propagation();
                }))
                .on_click(cx.listener(move |this, _, window, cx| this.find_press(b, window, cx)))
        };
        let field_box = |f: &Entity<InputState>| {
            div()
                .flex_1()
                .min_w(px(160.))
                .child(crate::theme_ext::input(f, &p))
        };
        let line = || div().flex().items_center().gap(px(8.));
        let first = line()
            .child(field_box(field))
            .child(
                crate::a11y::text("find.count", count.clone())
                    .text_color(p.muted)
                    .child(count),
            )
            .child(button(
                Button::Previous,
                "find.previous",
                "Previous match",
                "‹",
            ))
            .child(button(Button::Next, "find.next", "Next match", "›"));
        let done = button(Button::Done, "find.done", "Done", "Done");
        let bar = div()
            .id("find-bar")
            .key_context(crate::keymap::FIND_BAR)
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(14.))
            .py(px(6.))
            .rule_b(&p)
            .font_family(self.chrome())
            .ui_text(TextSize::Callout)
            .text_color(p.ink)
            // ⇥ goes round the bar while it has the keys.
            .on_action(
                cx.listener(|this, _: &crate::app::tab_order::FocusNext, window, cx| {
                    this.find_tab(true, window, cx)
                }),
            )
            .on_action(cx.listener(
                |this, _: &crate::app::tab_order::FocusPrevious, window, cx| {
                    this.find_tab(false, window, cx)
                },
            ));
        let bar = match self.find.replace.as_ref().filter(|_| self.find.replacing) {
            Some(replace) => bar.child(first).child(
                line()
                    .child(field_box(replace))
                    .child(button(
                        Button::Replace,
                        "find.replace",
                        "Replace",
                        "Replace",
                    ))
                    .child(button(
                        Button::ReplaceAll,
                        "find.replace-all",
                        "Replace All",
                        "Replace All",
                    ))
                    .child(done),
            ),
            None => bar.child(first.child(done)),
        };
        Some(bar.into_any_element())
    }
}
