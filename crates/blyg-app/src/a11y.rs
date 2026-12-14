//! The accessibility primitives (HIG plan 01:A1): how a hand-built control
//! says what it is, what it's called and which key does what it does, to
//! VoiceOver, Voice Control, Switch Control and Full Keyboard Access on a
//! Mac and to Narrator on Windows (AccessKit, through GPUI).
//!
//! # Shape: constructors that start the chain
//!
//! Each control is a constructor, `a11y::button(id, label)`, that replaces
//! the `div().id(id)` a call site starts with, and returns the same
//! `Stateful<Div>`, so styling, children and handlers chain on as before:
//!
//! ```ignore
//! a11y::button("split-close", "Close the split")
//!     .flex_none()
//!     .child("×")
//!     .on_click(cx.listener(|this, _, window, cx| this.close_split(window, cx)))
//! ```
//!
//! Why constructors rather than an extension trait on `Div`:
//! - GPUI puts an element in the accessibility tree only when it has both
//!   an `.id()` and a `.role()` (`window/a11y.rs` in gpui-pre). A
//!   constructor sets both, so neither can be forgotten; a trait method
//!   on an already-identified div would leave `.id()` to the caller.
//! - The name is a required argument, never an afterthought, and it is
//!   checked (debug builds) to hold a letter or digit: "×" names nothing.
//! - The O1 oracle (`a11y_names_tests.rs`) reads the source, one method
//!   chain at a time, and accepts a chain whose root is an `a11y::` path.
//!   A constructor *is* the root, so a converted call site passes without
//!   the oracle having to know each helper's name.
//! - A styled builder that already exists (`toolbar::button_element`)
//!   takes the element to style, and the call site starts the chain here:
//!   `a11y::icon_button(..).map(|d| button_element(d, ..)).on_click(..)`.
//!   Keep the click handler on that chain: the oracle can't follow it into
//!   another function.
//!
//! What each sets:
//! - the GPUI element id, and the same text as the AX identifier
//!   (`accessibility_id`: `AXIdentifier` on macOS, UIA `AutomationId` on
//!   Windows), so an outside audit (`burrow-verify`'s AX dump) finds the
//!   control by a name that doesn't change with its label or language;
//! - the AccessKit role and name (`aria_label`; text children are no name:
//!   AccessKit names a control from its label, not from plain text);
//! - the state the role needs (toggled, expanded, selected, position);
//! - with [`A11y::shortcut_of`], the key the keymap binds to an action,
//!   spelled as this platform writes it (`keymap::action_glyphs`: "⇧⌘N" on
//!   a Mac, "Ctrl+Shift+N" on Windows), or nothing where it has none.
//!
//! # Testing
//!
//! gpui-pre 0.3.16 can switch a test window's accessibility on
//! (`VisualTestContext::simulate_accessibility_activation`), after which
//! `Window::debug_a11y_tree_json` holds the whole tree a screen reader would
//! read: role, label, shortcut, toggled, expanded, selected, position and
//! the actions, for every node, with no per-element opt-in. So the helpers
//! don't wrap elements in gpui-base's `.test_support()` (which the 01:A0
//! spike found before activation could be simulated): it changes the
//! element's type in test builds, and the tree says more. The AX identifier
//! isn't in that JSON; a test reads it off the built element
//! (`Element::write_a11y_info`). `a11y_tests.rs` does both.
//!
//! What GPUI 0.3.16 can't express yet, so no helper offers it: a disabled
//! state (no `aria_disabled`; say why in `aria_description` instead), a
//! hidden subtree (an element is simply left out of the tree: see
//! [`decorative`]), and live regions (no `aria_live`; HIG 01:A7). macOS's
//! and Windows' AccessKit adapters don't publish `keyboard_shortcut` yet,
//! so the shortcut reaches the tree (and the tests) but not VoiceOver.
//!
//! # Hit targets
//!
//! [`HitTarget::min_hit_target`] grows a small glyph control's clickable
//! box to the 20×20 pt macOS minimum (HIG *accessibility § Mobility*)
//! without changing what is drawn or where its neighbours go (HIG
//! *gestures § macOS*: make the target bigger, not the control).

// The area PRs (HIG 01:A2–A8, A13) take up the helpers the first slice
// doesn't use yet; this goes once every helper has a caller.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "helpers for the HIG 01:A2–A8 area PRs")
)]

use gpui_kit::accesskit::Toggled;
use gpui_kit::{
    Div, ElementId, InteractiveElement, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, div, px,
};

/// The macOS minimum for a click target, in points (one GPUI pixel).
pub const MIN_HIT: f32 = 20.;

/// Whether `name` names something: VoiceOver reads "×" or "≈" as a
/// symbol, not a name, so a name needs a letter or digit.
pub fn names_something(name: &str) -> bool {
    name.chars().any(char::is_alphanumeric)
}

/// An element in the tree: an id (also its AX identifier), a role and a
/// name. Every helper starts here.
fn node(id: impl Into<ElementId>, role: Role, name: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    let name = name.into();
    debug_assert!(
        names_something(&name),
        "a11y: {id}'s name {name:?} names nothing (it needs a letter or digit)"
    );
    let ax_id = id.to_string();
    div()
        .id(id)
        .role(role)
        .aria_label(name)
        .accessibility_id(ax_id)
}

/// A push button.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    node(id, Role::Button, label)
}

/// A button whose action has a key in the keymap (a toolbar button): a
/// [`button`] that also says the key, as this platform spells it. `action`
/// is the keymap row's action name (`"Publish"`). The label is its name
/// even when only the icon shows.
pub fn icon_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    action: &str,
) -> Stateful<Div> {
    button(id, label).shortcut_of(action)
}

/// A button that stays on or off (a drawer's tab, a show/hide control).
/// macOS reads it as a toggle button (`AXButton`, subrole `AXToggle`).
pub fn toggle(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    node(id, Role::Button, label).aria_toggled(if on { Toggled::True } else { Toggled::False })
}

/// A disclosure control (a folder's triangle): expanded or collapsed.
pub fn disclosure(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    expanded: bool,
) -> Stateful<Div> {
    node(id, Role::DisclosureTriangle, label).aria_expanded(expanded)
}

/// A list whose rows can be selected (the posts list, the reading list).
/// A list box, so assistive technology treats its [`row`]s' selection as
/// the list's (AccessKit's `ListBox`; `AXList` on macOS).
pub fn list(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    node(id, Role::ListBox, label)
}

/// A row of a [`list`]. `index` counts from 0, as list code does, and
/// `count` is the number of rows in the whole list (not only those drawn):
/// VoiceOver says "3 of 20". A selected row also claims the accessibility
/// focus while the list holds the keyboard (`aria_active_descendant`,
/// which GPUI ignores unless an ancestor is focused).
pub fn row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    index: usize,
    count: usize,
) -> Stateful<Div> {
    debug_assert!(index < count, "a11y: row {index} of a list of {count}");
    let r = node(id, Role::ListBoxOption, label)
        .aria_selected(selected)
        .aria_position_in_set(index + 1)
        .aria_size_of_set(count);
    if selected {
        r.aria_active_descendant()
    } else {
        r
    }
}

/// A heading, `level` 1 for a screen's title, 2 for its sections, and so
/// on. VoiceOver's rotor lists them.
pub fn heading(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    level: usize,
) -> Stateful<Div> {
    debug_assert!((1..=6).contains(&level), "a11y: heading level {level}");
    node(id, Role::Heading, text).aria_level(level)
}

/// A sheet or dialog, named by its title.
pub fn dialog(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Stateful<Div> {
    node(id, Role::Dialog, title)
}

/// An element that is only decoration (an ornament, a separator, a glyph
/// beside a label that already names it). It has no id and no role, which
/// is how GPUI leaves an element out of the tree; GPUI has no "hidden"
/// flag for a subtree, so don't give its children roles either.
pub fn decorative() -> Div {
    div()
}

/// The key `action` has on this platform, as it is spelled here; `None`
/// when it has none (no row, or no key here: `keymap::WINDOWS_KEYLESS`).
pub fn shortcut(action: &str) -> Option<String> {
    if crate::keymap::keyless_on(action, crate::platform_text::Platform::spelling()) {
        return None;
    }
    crate::keymap::action_glyphs(action)
}

/// What the helpers add to an element they built.
pub trait A11y: StatefulInteractiveElement + Sized {
    /// Says the key that does what this control does: `action`'s key in
    /// the keymap (see [`shortcut`]). Nothing when the action has none.
    fn shortcut_of(self, action: &str) -> Self {
        match shortcut(action) {
            Some(keys) => self.aria_keyshortcuts(keys),
            None => self,
        }
    }
}

impl<E: StatefulInteractiveElement> A11y for E {}

/// A click target at least [`MIN_HIT`] points each way.
pub trait HitTarget: Styled + Sized {
    /// For a glyph control drawn `w`×`h` points: its box becomes at least
    /// 20×20, centred on the glyph, and negative margins give back the
    /// extra, so the glyph and its neighbours stay where they were. Call it
    /// last among the element's sizes (it sets the width and height). Where
    /// the grown box overlaps a neighbour painted after it, the neighbour
    /// still takes the click there.
    fn min_hit_target(self, w: f32, h: f32) -> Self {
        let (tw, th) = (w.max(MIN_HIT), h.max(MIN_HIT));
        self.flex_none()
            .flex()
            .items_center()
            .justify_center()
            .w(px(tw))
            .h(px(th))
            .mx(px(-(tw - w) / 2.))
            .my(px(-(th - h) / 2.))
    }
}

impl<E: Styled> HitTarget for E {}
