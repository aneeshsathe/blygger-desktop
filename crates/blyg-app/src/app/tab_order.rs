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
//!   indent and outdent, and the editor is a field gpui-base indents (a
//!   multi-line `PlainText` layout). ⌃⇥ / ⌃⇧⇥ are bound to the same two
//!   actions and nothing in the editor holds them, so they leave it: the
//!   Mac's way out of a text view (HIG *keyboards*: "Move to the next group
//!   of controls"), and Windows reads Ctrl+Tab alike.
//! - A field gpui-base doesn't indent passes ⇥ on (its `IndentInline`
//!   propagates): a single line (the omnibar, a sheet's fields), and an
//!   auto-growing box, multi-line as it is: the Reader's compose box
//!   (`auto_grow`; `LayoutMode::is_indentable` is false for it). So ⇥
//!   leaves the compose box rather than typing a tab
//!   (`the_compose_box_passes_tab_on` holds that).
//! - The Posts list, with the keys: ↑/↓ move the selection, ⏎ opens it,
//!   esc goes back to the omnibar. Typing a letter there does nothing (it
//!   isn't sent on to the search field: that needs the modifiers read by
//!   hand, which the key-handler scan reviews).
//! - Where a view gives ⇥ a meaning of its own, it takes the action first,
//!   being nearer the focus: Settings' rows (`settings_page.rs`), the
//!   contact form's fields (`contacts/sheet.rs`), a profile's tabs
//!   (`profiles/view.rs`).
//! - A sheet, a dialog or a palette keeps ⇥ inside itself (`tab_trap`):
//!   the step goes on until the focus is back inside it, and with no other
//!   stop there the focus stays where it was. With the focus behind an
//!   open sheet (a click beside it), ⇥ goes into the sheet.
//! - An open menu (the sources', the versions', the notes' ⋯, the toolbar's », Windows' Menu) keeps
//!   the focus where it is while Esc would close it: ⇥ does nothing until
//!   then.
//!
//! # Where the keys go when their pane goes
//!
//! A pane that had the keys can leave the window (⌥⌘S hides the sources,
//! Full Editor or Focus hides the Posts list, a narrow window drops a
//! column, a search empties the list). GPUI then dispatches from the
//! window's root, under which `Main`'s keys don't match: nothing would
//! answer until a click. `tab_focus_lost` (GPUI's focus-lost listener)
//! hands them on, in one place, to the first of these that is drawn: the
//! reading body on a reading screen, the editor when a post is open, the
//! omnibar, the editor, the window itself.
//!
//! # The Reader's pane and the keys
//!
//! While one of the Reader's panes has the keys, the pane the keys act on
//! (`reading.pane`) and the focus move together (`reader_pane_sync`, each
//! frame): ←/→ choose a pane and the keys follow it (so its ring shows,
//! and the reading list's cursor row is told: GPUI tells it only under a
//! focused ancestor); a click that focuses a pane makes it the pane (the
//! post's only with a post open). With the keys on the reading body (a
//! click on a row), the ring is still on the pane they act on.
//!
//! # What it doesn't do
//!
//! - Move the focus without a key or a click: nothing here runs on a
//!   timer, a sync or a sheet closing. (A pane leaving the window is the
//!   one case: its keys are handed on, above.)
//! - Make every button a stop. The toolbar's and most sheets' buttons have
//!   no focus handle; Full Keyboard Access reaches them through the
//!   accessibility tree (HIG 01:A1), not through ⇥. The exceptions are
//!   sheets whose controls are what they're for: the find bar's, the error
//!   log's and the address book's buttons (⏎ or space presses them), and
//!   every control of the setup walk and Site Settings, a radio group one
//!   stop whose arrows choose; all but the find bar's are made stops by
//!   `sheet::stops` (user test 0.38.0), inside the sheet's trap.
//! - Draw a ring on a text field: gpui-base draws the field's own caret and
//!   border. The ring (`a11y::focus_ring`) is for the panes, which have
//!   none, and shows only while the pane has the keys from the keyboard in
//!   the active window (`ring_shown`, worked out each frame).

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
    /// What has the keys from the keyboard, in the active window, this
    /// frame: the one handle whose ring shows.
    ring: Option<FocusHandle>,
    /// The Reader's pane at the last frame (to tell ←/→ from a click).
    pane: Option<Pane>,
    /// The focus was in one of the panes (a stop, or a field inside one,
    /// such as the reading list's search) at the last frame.
    in_pane: bool,
    /// What had the focus at the last few frames, the latest last: where ⇥
    /// goes back to in a sheet with no stop of its own (`focus_step`).
    recent: Vec<WeakFocusHandle>,
    /// `tab_focus_lost`, while the window lives.
    _lost: Subscription,
}

/// How many of the last focused handles are kept (`Stops::recent`).
const RECENT: usize = 8;

impl Stops {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<MainView>) -> Self {
        let stop = |cx: &mut Context<MainView>| cx.focus_handle().tab_stop(true);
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
            ring: None,
            pane: None,
            in_pane: false,
            recent: Vec::new(),
            _lost: cx.on_focus_lost(window, MainView::tab_focus_lost),
        }
    }

    /// The panes' own stops.
    fn panes(&self) -> [&FocusHandle; 4] {
        [
            &self.list,
            &self.sources,
            &self.reading_list,
            &self.reading_post,
        ]
    }
}

impl MainView {
    /// Each frame, before the panes draw: the Reader's pane and the keys
    /// kept together, and which ring shows; then ⇥ and ⇧⇥ on the root.
    pub(super) fn tab_frame(
        &mut self,
        d: Stateful<Div>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.reader_pane_sync(window, cx);
        // (The last frame's tree: what was drawn when the focus was there.)
        self.tab.in_pane = self
            .tab
            .panes()
            .iter()
            .any(|h| h.contains_focused(window, cx));
        let focused = window.focused(cx);
        if let Some(f) = &focused {
            let f = f.downgrade();
            self.tab.recent.retain(|r| *r != f);
            if self.tab.recent.len() == RECENT {
                self.tab.recent.remove(0);
            }
            self.tab.recent.push(f);
        }
        self.tab.ring = focused
            .filter(|_| window.last_input_was_keyboard() && crate::theme_inactive::active(window))
            .map(|f| self.ring_for(f));
        d.on_action(
            cx.listener(|this, _: &FocusNext, window, cx| this.focus_step(true, window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &FocusPrevious, window, cx| this.focus_step(false, window, cx)),
        )
    }

    /// What the ring goes round when `f` has the keys: `f` itself, but for
    /// the reading body over the Reader's panes (a click on a row leaves
    /// the keys there), the pane they act on, where it is drawn.
    fn ring_for(&self, f: FocusHandle) -> FocusHandle {
        if f != self.reading.focus || !self.reader_has_panes() {
            return f;
        }
        let fit = self.reader_fit();
        match self.reading.pane {
            Pane::Sources if fit.sources => self.tab.sources.clone(),
            Pane::List if fit.list => self.tab.reading_list.clone(),
            Pane::Post => self.tab.reading_post.clone(),
            _ => f,
        }
    }

    /// A menu drawn in the window is open, and Esc from where the focus is
    /// would close it. It has no focus of its own, so ⇥ would move the
    /// focus underneath it. (With the focus where Esc doesn't reach the
    /// menu, such as a field beside it, ⇥ moves on: never a dead end.)
    fn menu_open(&self, window: &Window, cx: &App) -> bool {
        let reading = &self.reading;
        let reading_menu = match reading.view {
            reading::View::Reading => {
                reading.src_menu.is_some() || reading.opened.as_ref().is_some_and(|o| o.dropdown)
            }
            reading::View::Subscriptions => reading.src_menu.is_some(),
            _ => false,
        };
        (reading_menu
            && reading.focus.contains_focused(window, cx)
            && !self.reading_field_focused(window, cx))
            || (self.notes.open && self.notes.menu && self.notes.has_keyboard(window, cx))
            || crate::platform::menu_open(cx)
    }

    /// ⇥ or ⇧⇥: the next or previous stop, inside the sheet that is up, if
    /// any. Nothing while a menu is open ([`Self::menu_open`]).
    fn focus_step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let step = |window: &mut Window, cx: &mut App| {
            if forward {
                window.focus_next(cx)
            } else {
                window.focus_prev(cx)
            }
        };
        let trap = self.tab_trap(window, cx);
        if trap.is_none() && self.menu_open(window, cx) {
            return;
        }
        self.reader_tab_from_pane(window, cx);
        let from = window.focused(cx);
        step(window, cx);
        if let Some(trap) = trap {
            // As gpui-base's own trap walks: one cycle at most, ending at
            // the first stop seen twice.
            let mut seen = Vec::new();
            while !trap.contains_focused(window, cx) {
                let now = window.focused(cx);
                if seen.contains(&now) {
                    // No stop inside. The focus goes to what last had it in
                    // there: where it was (gpui-base's trap leaves it on
                    // the last stop it reached, outside), or, if it was
                    // behind the sheet, what reads the sheet's keys.
                    let inside = from
                        .iter()
                        .cloned()
                        .chain(self.tab.recent.iter().rev().filter_map(|r| r.upgrade()))
                        .find(|h| trap.contains(h, window));
                    window.focus(&inside.unwrap_or(trap), cx);
                    break;
                }
                seen.push(now);
                step(window, cx);
            }
        }
        self.reader_pane_follows_focus(window, cx);
        // Into the editor from a search that matches nothing: no note yet
        // (the omnibar's create runs when the editor gains the focus in
        // `Mode::Search`; a click makes one, ⇥ doesn't). A new post is
        // started instead, as ⌘N starts one: the first keystroke makes it.
        if self.mode == Mode::Search && self.editor.read(cx).focus_handle(cx).is_focused(window) {
            if self.settle_search(window, cx).list.wants_create() {
                self.start_new_post(window, cx);
            } else {
                self.mode = Mode::Edit;
            }
        }
        cx.notify();
    }

    /// Whether `h`'s ring shows this frame ([`crate::a11y::focus_ring`]).
    pub(crate) fn ring_shown(&self, h: &FocusHandle) -> bool {
        self.tab.ring.as_ref() == Some(h)
    }

    /// A pane that had the keys (its stop, or a field in it) left the
    /// window (GPUI's focus-lost listener: nothing drawn has the focus).
    /// The keys go where the view has them, to the first of these that is
    /// drawn: the reading body; on Posts, the editor with a post open, the
    /// omnibar, the editor; at last the window's own handle, under which
    /// `Main`'s keys work. Anything else losing the focus is left to its
    /// own code.
    fn tab_focus_lost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = window.focused(cx) else {
            return;
        };
        if !self.tab.in_pane && !self.tab.panes().contains(&&f) {
            return;
        }
        let editor = self.editor.read(cx).focus_handle(cx);
        let omni = self.omni.read(cx).focus_handle(cx);
        let drawn = |h: &FocusHandle| h.is_rendered(window);
        if self.reading.view != reading::View::Posts && drawn(&self.reading.focus) {
            window.focus(&self.reading.focus, cx);
        } else if drawn(&editor)
            && (self.current.is_some() || self.new_post.is_some() || !drawn(&omni))
        {
            // Edit first, so the editor's focus never runs the omnibar's create.
            self.mode = Mode::Edit;
            self.editor.update(cx, |s, cx| s.focus(window, cx));
        } else if drawn(&omni) {
            self.omni.update(cx, |s, cx| s.focus(window, cx));
        } else {
            window.focus(&self.focus, cx);
        }
        // This runs inside the window's draw, where neither the focus nor a
        // `notify` asks for a frame: without one, no caret, ring or screen
        // reader's focus shows until something else redraws.
        window.defer(cx, |window, _| window.refresh());
    }

    /// While a Reader pane has the keys, it is the pane they act on: ←/→
    /// (⏎, esc) chose another since the last frame → the keys go to it;
    /// else a click focused a pane (GPUI focuses a stop on a mouse-down)
    /// → it becomes the pane, unless it's the post's with nothing open: ↑/↓
    /// have nothing to act on there, so the keys go back to the pane they
    /// were in. A pane's field (the list's search) keeps the keys: only a
    /// stop itself is moved.
    fn reader_pane_sync(&mut self, window: &mut Window, cx: &mut App) {
        if !self.reader_has_panes() {
            self.tab.pane = None;
            return;
        }
        let pane = self.reading.pane;
        let chosen = self.tab.pane.is_some_and(|was| was != pane);
        let held = self
            .reader_panes()
            .into_iter()
            .find(|(_, h)| h.is_focused(window))
            .map(|(p, _)| p);
        match held {
            Some(held) if held != pane && (chosen || !self.pane_takes_keys(held)) => {
                let to = self
                    .reader_panes()
                    .into_iter()
                    .find(|(p, _)| *p == pane)
                    .map(|(_, h)| h.clone());
                if let Some(to) = to.filter(|h| h.is_rendered(window)) {
                    window.focus(&to, cx);
                }
            }
            Some(held) if held != pane => self.reading.pane = held,
            _ => {}
        }
        self.tab.pane = Some(self.reading.pane);
    }

    /// Whether the Reader's keys can act on `pane`: the post's needs a post.
    fn pane_takes_keys(&self, pane: Pane) -> bool {
        pane != Pane::Post || self.reading.opened.is_some()
    }

    /// The sheet or dialog ⇥ stays in: the innermost that has the focus,
    /// else (the focus is behind it: a click beside a sheet) the topmost
    /// that is drawn.
    fn tab_trap(&self, window: &Window, cx: &App) -> Option<FocusHandle> {
        let t = &self.tab;
        // In the order the window paints them (`MainView::render`).
        let mut traps = vec![t.sheet.clone()];
        traps.extend([t.ai.clone(), t.ext.clone(), t.palette.clone()]);
        traps.extend(self.ext.slots.sheet.as_ref().map(|s| s.focus.clone()));
        traps.push(t.reading_sheet.clone());
        traps.extend(
            self.reading
                .trails
                .publish
                .as_ref()
                .map(|s| s.focus.clone()),
        );
        traps.extend(self.site.sheet.as_ref().map(|s| s.focus.clone()));
        traps.extend(self.profiles.focus.clone());
        traps.push(self.onboarding.focus.clone());
        let mut active: Option<FocusHandle> = None;
        for trap in &traps {
            if trap.contains_focused(window, cx)
                && active.as_ref().is_none_or(|a| a.contains(trap, window))
            {
                active = Some(trap.clone());
            }
        }
        active.or_else(|| traps.into_iter().rev().find(|t| t.is_rendered(window)))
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
            .map(|(p, _)| p)
            .filter(|p| self.pane_takes_keys(*p));
        if let Some(pane) = reached {
            self.set_pane(pane, cx);
        }
    }

    /// The Posts list's keys while it has the focus (⇥ from the omnibar):
    /// ↑/↓ move the selection, ⏎ opens the selected post in the editor,
    /// esc goes back to the omnibar.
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
            "escape" => self.omni.update(cx, |s, cx| s.focus(window, cx)),
            _ => return,
        }
        cx.stop_propagation();
    }
}
