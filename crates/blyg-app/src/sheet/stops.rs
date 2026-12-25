//! A sheet's controls that ⇥ reaches (HIG 01:A9; user test 0.38.0): the
//! setup walk's and Site Settings' buttons, checkboxes and radios, beside
//! their text fields, which gpui-base already makes stops.
//!
//! - **The order** is the order the sheet paints them, which is the order
//!   they read: GPUI's `focus_next` walks the painted stops, and the
//!   sheet's trap (`tab_order.rs`, `tab_trap`) keeps ⇥ inside.
//! - **A radio group is one stop**: its chosen radio (the first when none
//!   is chosen). ↑/↓ and ←/→ choose the next or previous one, and the keys
//!   go with the choice, as a Mac's radio group does (HIG *keyboards*).
//! - **space presses** the control that has the keys; a button takes ⏎ as
//!   well. A sheet's own ⏎ (Next, Save) is its own handler's, which a
//!   checkbox or a radio leaves to it.
//! - **The ring** is the control's own edge, in the focus ring's colour,
//!   while the keyboard put the keys there (`focus_visible`): a control
//!   reached with ⇥, not one clicked.
//!
//! What it doesn't do: make a stop of a control drawn by any other sheet;
//! those are reached through the accessibility tree (HIG 01:A1).

use std::cell::RefCell;
use std::collections::HashMap;

use gpui_kit::*;

/// The focus handles of one sheet's controls, by name, each made the first
/// time it is drawn and kept while the sheet is open.
#[derive(Default)]
pub(crate) struct Stops(RefCell<HashMap<SharedString, FocusHandle>>);

impl Stops {
    /// `name`'s handle: a tab stop.
    pub(crate) fn handle(&self, name: impl Into<SharedString>, cx: &App) -> FocusHandle {
        self.0
            .borrow_mut()
            .entry(name.into())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    /// The name of the control that has the keys, if one of these has.
    pub(crate) fn focused(&self, window: &Window) -> Option<SharedString> {
        self.0
            .borrow()
            .iter()
            .find(|(_, h)| h.is_focused(window))
            .map(|(n, _)| n.clone())
    }

    /// Give `name` the keys.
    pub(crate) fn focus(&self, name: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
        let h = self.handle(name, cx);
        window.focus(&h, cx);
    }
}

/// The keys a stop answers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keys {
    /// space (a checkbox, a radio: ⏎ is the sheet's).
    Space,
    /// space and ⏎ (a button, a link).
    SpaceAndEnter,
}

/// `d`, a control already drawn with its role, name and click, made a stop
/// on `h`: the ring while the keyboard put the keys there, and `keys`
/// press it (`press`, what its click does).
pub(crate) fn stop<V: 'static>(
    d: Stateful<Div>,
    h: &FocusHandle,
    ring: Hsla,
    keys: Keys,
    cx: &Context<V>,
    press: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    d.track_focus(h)
        .focus_visible(move |s| s.border_color(ring))
        .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
            let k = &ev.keystroke;
            if k.modifiers.modified() {
                return;
            }
            match k.key.as_str() {
                "space" => {}
                "enter" if keys == Keys::SpaceAndEnter => {}
                _ => return,
            }
            cx.stop_propagation();
            press(this, window, cx);
        }))
}

/// One radio of a group, made a stop when it is the group's (`is_stop`:
/// chosen, or the first with none chosen). ↑/← (`-1`) and ↓/→ (`1`) call
/// `step`, which chooses the next one and gives it the keys.
pub(crate) fn radio_stop<V: 'static>(
    d: Stateful<Div>,
    h: FocusHandle,
    is_stop: bool,
    ring: Hsla,
    cx: &Context<V>,
    press: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    step: impl Fn(&mut V, isize, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let h = h.tab_stop(is_stop);
    stop(d, &h, ring, Keys::Space, cx, press).on_key_down(cx.listener(
        move |this, ev: &KeyDownEvent, window, cx| {
            let k = &ev.keystroke;
            if k.modifiers.modified() {
                return;
            }
            let by = match k.key.as_str() {
                "up" | "left" => -1,
                "down" | "right" => 1,
                _ => return,
            };
            cx.stop_propagation();
            step(this, by, window, cx);
        },
    ))
}

/// The one `index` steps `by` from, round the `len` choices.
pub(crate) fn round(index: usize, by: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (index as isize + by).rem_euclid(len as isize) as usize
}

/// The edge a control without one of its own takes, so its ring has
/// somewhere to show: as wide as the ring, and clear until then.
pub(crate) fn edge(d: Stateful<Div>) -> Stateful<Div> {
    d.border(px(crate::a11y::RING_W))
        .border_color(gpui_kit::transparent_black())
}
