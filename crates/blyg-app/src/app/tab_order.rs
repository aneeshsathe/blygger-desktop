//! --- tab order --- Tab and ⇧Tab between the panes and fields (HIG plan
//! 01:A9, R8, R9; oracle O8, `tab_order_tests.rs`).
//!
//! # Which keys move the focus where
//!
//! - ⇥ / ⇧⇥ (`FocusNext` / `FocusPrevious`, the keymap's `Main` rows):
//!   the next or previous stop, in the order the window paints them. On the
//!   Posts screen that is the omnibar, the Posts list, the editor, then
//!   whatever else holds a field (the notes drawer, a split's editor); on
//!   the Reading screen, the sources pane, the reading list (and its
//!   search field), the open post, the compose box. Mentions, Subscriptions
//!   and the stream are one stop each (the reading body), with their
//!   fields.
//! - The editor keeps ⇥ and ⇧⇥: gpui-base's `Input` binds them deeper, to
//!   indent and outdent, and a multi-line field takes them. ⌃⇥ / ⌃⇧⇥ are
//!   bound to the same two actions and nothing in the editor holds them, so
//!   they leave it: the Mac's way out of a text view (HIG *keyboards*:
//!   "Move to the next group of controls"), and Windows reads Ctrl+Tab
//!   alike. A single-line field passes ⇥ on (gpui-base's `IndentInline`
//!   propagates there), so the omnibar and a sheet's fields move on ⇥.
//! - Where a view gives ⇥ a meaning of its own, it takes the action first,
//!   being nearer the focus: Settings' rows (`settings_page.rs`), the
//!   contact form's fields (`contacts/sheet.rs`), a profile's tabs
//!   (`profiles/view.rs`).
//! - A sheet, a dialog or a palette keeps ⇥ inside itself (`tab_trap`):
//!   the step goes on until the focus is back inside it, and with no other
//!   stop there the focus stays where it was.
//!
//! # What it doesn't do
//!
//! - Move the focus without a key: nothing here runs on a timer, a sync or
//!   a sheet closing.
//! - Make every button a stop. The toolbar's and a sheet's buttons have no
//!   focus handle; Full Keyboard Access reaches them through the
//!   accessibility tree (HIG 01:A1), not through ⇥.
//! - Draw a ring on a text field: gpui-base draws the field's own caret and
//!   border. The ring (`a11y::focus_ring`) is for the panes, which have
//!   none.

use super::*;

#[cfg(test)]
#[path = "focus_ring_tests.rs"]
mod focus_ring_tests;
use crate::app::reading::sources_vm::Pane;
use crate::app::reading::stream_vm::ReadMode;

gpui_kit::actions!(
    blygger,
    [
        /// ⇥ (⌃⇥ from the editor): the next pane or field.
        FocusNext,
        /// ⇧⇥ (⌃⇧⇥ from the editor): the previous pane or field.
        FocusPrevious
    ]
);

/// The panes' own focus targets, and the boxes that keep ⇥ inside them.
pub(crate) struct Stops {
    /// The Posts list.
    pub list: FocusHandle,
    /// The Reader's three panes.
    pub sources: FocusHandle,
    pub reading_list: FocusHandle,
    pub reading_post: FocusHandle,
    /// The sheet host's dialog, the reading sheets', the command palette's,
    /// the extensions' and the AI helpers' (traps only, never stops).
    pub sheet: FocusHandle,
    pub reading_sheet: FocusHandle,
    pub palette: FocusHandle,
    pub ext: FocusHandle,
    pub ai: FocusHandle,
}

impl Stops {
    pub(crate) fn new(cx: &mut App) -> Self {
        let stop = |cx: &mut App| cx.focus_handle().tab_stop(true);
        Self {
            list: stop(cx),
            sources: stop(cx),
            reading_list: stop(cx),
            reading_post: stop(cx),
            sheet: cx.focus_handle(),
            reading_sheet: cx.focus_handle(),
            palette: cx.focus_handle(),
            ext: cx.focus_handle(),
            ai: cx.focus_handle(),
        }
    }
}

impl MainView {
    pub(super) fn tab_actions(&self, d: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        d.on_action(
            cx.listener(|this, _: &FocusNext, window, cx| this.focus_step(true, window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &FocusPrevious, window, cx| this.focus_step(false, window, cx)),
        )
    }

    /// ⇥ or ⇧⇥: the next or previous stop, inside the sheet the focus is
    /// in, if any.
    fn focus_step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let step = |window: &mut Window, cx: &mut App| {
            if forward {
                window.focus_next(cx)
            } else {
                window.focus_prev(cx)
            }
        };
        self.reader_tab_from_pane(window, cx);
        let trap = self.tab_trap(window, cx);
        let from = window.focused(cx);
        step(window, cx);
        if let Some(trap) = trap {
            // As gpui-base's own trap walks: one cycle at most, ending at
            // the first stop seen twice.
            let mut seen = Vec::new();
            while !trap.contains_focused(window, cx) {
                let now = window.focused(cx);
                if seen.contains(&now) {
                    // No other stop inside: the focus stays where it was.
                    if let Some(from) = &from {
                        window.focus(from, cx);
                    }
                    break;
                }
                seen.push(now);
                step(window, cx);
            }
        }
        self.reader_pane_follows_focus(window, cx);
        cx.notify();
    }

    /// The innermost sheet or dialog holding the focus, whose ⇥ stays in it.
    fn tab_trap(&self, window: &Window, cx: &App) -> Option<FocusHandle> {
        let t = &self.tab;
        let mut traps = vec![
            t.sheet.clone(),
            t.reading_sheet.clone(),
            t.palette.clone(),
            t.ext.clone(),
            t.ai.clone(),
            self.onboarding.focus.clone(),
        ];
        traps.extend(self.sheet.get::<SettingsSheet>().map(|s| s.focus.clone()));
        traps.extend(self.profiles.focus.clone());
        traps.extend(self.site.sheet.as_ref().map(|s| s.focus.clone()));
        traps.extend(self.ext.slots.sheet.as_ref().map(|s| s.focus.clone()));
        traps.extend(
            self.reading
                .trails
                .publish
                .as_ref()
                .map(|s| s.focus.clone()),
        );
        let mut active: Option<FocusHandle> = None;
        for trap in traps {
            if trap.contains_focused(window, cx)
                && active.as_ref().is_none_or(|a| a.contains(&trap, window))
            {
                active = Some(trap);
            }
        }
        active
    }

    /// The Reader's panes, with their stops.
    fn reader_panes(&self) -> [(Pane, &FocusHandle); 3] {
        [
            (Pane::Sources, &self.tab.sources),
            (Pane::List, &self.tab.reading_list),
            (Pane::Post, &self.tab.reading_post),
        ]
    }

    /// The Reader is on screen with its panes.
    pub(crate) fn reader_has_panes(&self) -> bool {
        self.reading.view == reading::View::Reading
            && self.reading.mode == ReadMode::Reader
            && self.reading.available
    }

    /// ←/→ choose the Reader's pane without moving the focus (a click on
    /// a row puts it on the reading body): ⇥ goes on from the pane chosen.
    fn reader_tab_from_pane(&self, window: &mut Window, cx: &mut App) {
        if !self.reader_has_panes() {
            return;
        }
        let in_body = window.focused(cx).is_some_and(|f| {
            f == self.reading.focus || self.reader_panes().iter().any(|(_, h)| **h == f)
        });
        let Some((_, pane)) = self
            .reader_panes()
            .into_iter()
            .find(|(p, _)| *p == self.reading.pane)
        else {
            return;
        };
        if in_body && pane.is_rendered(window) && !pane.is_focused(window) {
            window.focus(pane, cx);
        }
    }

    /// The pane ⇥ reached is the one the Reader's keys act on.
    fn reader_pane_follows_focus(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.reader_has_panes() {
            return;
        }
        let reached = self
            .reader_panes()
            .into_iter()
            .find(|(_, h)| h.contains_focused(window, cx))
            .map(|(p, _)| p);
        if let Some(pane) = reached {
            self.set_pane(pane, cx);
        }
    }

    /// The Posts list's keys while it has the focus (⇥ from the omnibar):
    /// ↑/↓ move the selection, ⏎ opens the selected post in the editor.
    pub(super) fn posts_list_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev.keystroke.key.as_str() {
            "up" => self.move_selection(-1, window, cx),
            "down" => self.move_selection(1, window, cx),
            "enter" => match self.list.selected().cloned() {
                Some(id) => self.open(&id, window, cx),
                None => return,
            },
            _ => return,
        }
        cx.stop_propagation();
    }
}
