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
//! a11y::button("split.close", "Close the split")
//!     .flex_none()
//!     .child("×")
//!     .on_click(cx.listener(|this, _, window, cx| this.close_split(window, cx)))
//! ```
//!
//! Why constructors rather than an extension trait on `Div`:
//! - GPUI puts an element in the accessibility tree only when it has both
//!   an `.id()` and a `.role()` (`window/a11y.rs` in gpui-pre). A
//!   constructor sets both, so neither can be forgotten.
//! - The name is a required argument. A developer's label (a button's, a
//!   container's) is checked in debug builds: it needs a letter or a digit
//!   ("×" names nothing, nor does an emoji alone). A name that can come
//!   from data (a post's title, a folder's, a profile's: [`row`], [`tab`],
//!   [`menu_item`], [`disclosure`], [`heading`], [`dialog`], …) is never
//!   checked; a blank one reads "Untitled".
//! - The O1 oracle (`a11y_names_tests.rs`) reads the source, one method
//!   chain at a time, and accepts a click target whose chain is rooted at
//!   one of the *control* constructors listed in `CONTROLS` there (also
//!   through one same-file `let` closure or `fn` that returns such a
//!   chain). Containers ([`list`], [`group`], [`dialog`] …) and
//!   [`decorative`] are not click targets: a click on one is refused (a
//!   mouse-down alone, to swallow or focus, is allowed). The oracle knows
//!   a constructor by its `a11y::` path, so call them as `a11y::button(..)`
//!   (or `crate::a11y::…`), never imported bare (`use crate::a11y::button`).
//! - A styled builder that already exists (`toolbar::button_element`)
//!   takes the element to style, and the call site starts the chain here:
//!   `a11y::action_button(..).map(|d| button_element(d, ..)).on_click(..)`.
//!
//! # Names
//!
//! A name is words, and one of many says which. A control's label is said
//! without the marks it's drawn with ([`spoken`]); a button drawn in every
//! row of a list carries what its row is about ("Pause Ada"), starting
//! with the words drawn on it, so Voice Control finds it by them.
//! `a11y_spoken_tests.rs` reads both off the tree.
//!
//! # Identifiers
//!
//! The element id is also the AX identifier (`accessibility_id`:
//! `AXIdentifier` on macOS, UIA `AutomationId` on Windows), which an
//! outside audit (`burrow-verify`'s AX dump) finds a control by. One
//! convention: `area.thing` (`toolbar.Publish`, `side.notes`), and for one
//! of many, `(area.thing, <entity id>)`, which reads `area.thing-<id>`. Key
//! a row by its entity (a post's id), never by its index: an index names a
//! different post after the list changes. The id must be a name (a
//! `&str`, a `(name, number)` or a named child), checked in debug builds.
//! O1 refuses a literal id without a dot. The tree JSON doesn't carry the
//! AX identifier, so uniqueness isn't checked: GPUI's own ids are unique
//! per parent, and the convention keeps the AX ones unique per window.
//!
//! # Flags GPUI has no setter for
//!
//! Disabled, modal, live, hidden and multiselectable reach the element's
//! own AccessKit node through `a11y_synthetic_children` ([`Ax`],
//! [`A11y::ax`]). GPUI keeps **one** closure per element there, and its
//! slot is private, so a second call replaces the first: give an element
//! all its flags in one [`Ax`]. [`dialog`] ([`Ax::modal`]) uses the slot
//! itself.
//!
//! # What reaches each screen reader (accesskit_macos 0.27.3)
//!
//! The tree holds everything the helpers set; the macOS adapter publishes
//! less:
//! - `keyboard_shortcut` isn't published on macOS or Windows, so screen
//!   readers don't announce keys. Say a key in the description if it must
//!   be heard.
//! - [`toggle`] reads as a toggle button: `AXCheckBox` role with the
//!   `AXToggle` subrole.
//! - [`disclosure`]: macOS doesn't publish `expanded`, so a disclosure
//!   says its state in its description too.
//! - [`row`]: macOS doesn't publish position or set size ("3 of 20").
//! - A description (`aria_description`) is `AXHelp` on macOS, a hint
//!   VoiceOver reads after a delay (often unheard), and `FullDescription`
//!   on Windows, which Narrator doesn't read by default. So a row's state
//!   goes in its name ([`row_answering`]), not its description.
//! - [`heading`]: `AXHeading` through [`HEADING`]'s role, with its level as
//!   its value.
//! - [`dialog`]: `AXWindow` with the `AXDialog` subrole; modal only through
//!   [`Ax::modal`], which it sets.
//! - Live regions ([`Ax::live`]) are announced on both platforms, and
//!   from the same tree changes: when a live node with a name is added,
//!   when its name changes, or when it becomes live. macOS
//!   (accesskit_macos 0.27.3 `event.rs`) posts
//!   `NSAccessibilityAnnouncementRequestedNotification` on the window with
//!   the node's label, at `NSAccessibilityPriorityMedium` for polite and
//!   `High` for assertive; Windows (accesskit_windows 0.35.3 `adapter.rs`)
//!   raises UIA `LiveRegionChanged` on the node, and Narrator reads its
//!   name. So a live node speaks at *every* name change (a count that ticks
//!   speaks each tick), never for the same name twice in a row, and only
//!   while the window's tree is being built (a screen reader is on). That
//!   is why the toasts and the sync state aren't live regions: their news
//!   is said once through [`announce`] (see *Announcements* below).
//!
//! # Out of view
//!
//! A control in something that scrolls answers "scroll this into view",
//! and is shown before it is pressed (`a11y_scroll.rs`). For that, what
//! scrolls is made to with [`Scrolls::scrolls_y`], a virtual list is put in
//! [`in_list`], and each window calls [`frame`] as it renders.
//!
//! # Testing
//!
//! gpui-pre 0.3.16 can switch a test window's accessibility on
//! (`VisualTestContext::simulate_accessibility_activation`), after which
//! `Window::debug_a11y_tree_json` holds the whole tree a screen reader would
//! read: role, label, shortcut, toggled, expanded, selected, position and
//! actions for every node, and which node holds the accessibility focus.
//! So the helpers don't wrap elements in gpui-base's `.test_support()`: it
//! changes the element's type in test builds, and the tree says more. The
//! AX identifier and the [`Ax`] flags aren't in that JSON; tests read them
//! off the built element (`Element::write_a11y_info`) and [`Ax::apply`].
//!
//! # Hit targets
//!
//! [`HitTarget::min_hit_target`] grows a small glyph control's clickable
//! box to the 20×20 pt macOS minimum (HIG *accessibility § Mobility*)
//! without changing what is drawn or where its neighbours go (HIG
//! *gestures § macOS*: make the target bigger, not the control). Which
//! one:
//! - [`HitTarget::min_hit_target`] by default: the padded box blocks the
//!   mouse for what's painted under it, so it alone takes a click where
//!   it overlaps a neighbour. The block un-hovers its ancestors too.
//! - [`PadHitTarget::pad_hit_target`] for a glyph inside a row that needs
//!   the pointer itself while it's over the glyph (its hover, right-click,
//!   drag or drop: the sources pane's folder triangle). Same size, no
//!   block: the glyph's click must stop propagation, and an overlapping
//!   neighbour's click runs too.
//! - [`GrowHit::hit_tall`] for a line of text that is a control (a link, a
//!   word in the status bar): it is only a point or two short, and as wide
//!   as its words. [`GrowHit::hit_slop`] when the words can be one or two
//!   letters ("3d").

use crate::a11y_scroll::reachable;
pub use crate::a11y_scroll::{
    Answers, Scroller, Scrolls, frame, frame_walked, in_list, in_uniform_list, on_action,
    walk_field,
};
#[cfg(all(test, debug_assertions))]
pub(crate) use crate::a11y_scroll::{noted, stuck, unanswered};
use crate::type_scale::len;
use gpui_kit::accesskit::{Action, Live, Node, Orientation, Toggled};
use gpui_kit::{
    App, Div, ElementId, InteractiveElement, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, div, px,
};

/// The macOS minimum for a click target, in points (one GPUI pixel).
pub const MIN_HIT: f32 = 20.;

/// What a blank name from data reads.
pub const UNTITLED: &str = "Untitled";

/// Whether a developer's label names something: it has a letter or a
/// digit. Not blank, not only punctuation or symbols ("×", "≈", "…"), and
/// not an emoji alone: a control's label is words. (`a11y_names_tests`
/// applies the same rule to literal labels.)
pub fn names_something(name: &str) -> bool {
    name.chars().any(char::is_alphanumeric)
}

/// Whether a screen reader would say `c` as a picture's name ("white
/// bullet", "rightwards arrow"): arrows, shapes, dingbats, emoji. A
/// key's glyph isn't one: it has a spoken name, and keys are said.
fn is_glyph(c: char) -> bool {
    matches!(u32::from(c),
        0x2190..=0x21FF   // arrows
        | 0x2300..=0x23FF // technical
        | 0x2440..=0x245F // OCR (the fork mark)
        | 0x2500..=0x27BF // boxes, shapes, symbols, dingbats
        | 0x27F0..=0x27FF | 0x2900..=0x297F | 0x2B00..=0x2BFF // more arrows
        | 0x2248 | 0x2261 // almost equal, identical: drawn as icons
        | 0x22EE | 0x22EF // the "more" dots
        | 0x200D | 0xFE0F // joiners
        | 0x1F000..=0x1FAFF) // emoji
        // Command, Option, Shift, Control; Tab, Return, Delete, Escape.
        && !matches!(u32::from(c),
            0x2318 | 0x2325 | 0x21E7 | 0x2303 | 0x21E5 | 0x23CE | 0x232B | 0x238B)
}

/// `text`, which is drawn with marks, as it is said: the words only
/// ("Kind: ◦ fragment" is "Kind: fragment", "→ Notes" is "Notes"). A mark
/// on its own is dropped, and so is one at a word's edge; what stands
/// between two parts ("·", "›") becomes a comma, and "⇄" an "or". Marks
/// that carry a meaning (a pin) need it in words from the caller. Text
/// with no mark in it is returned as it is, and so is text with no words.
///
/// Every control built here is named through it; give it what else is
/// named after drawn text (a [`link`], a [`tab`], a [`row`], a
/// [`disclosure`], a [`dialog`]), not a title from data.
pub fn spoken(text: impl Into<SharedString>) -> SharedString {
    let text = text.into();
    let comma = |w: &str| matches!(w, "·" | "•" | "›" | "‹" | "|");
    // A sign is a mark only where it leads ("+ Save", not "640 × 480").
    let sign = |w: &str| matches!(w, "+" | "−" | "×" | "＋");
    let plain = |w: &str| !comma(w) && !w.starts_with(is_glyph) && !w.ends_with(is_glyph);
    if text.split_whitespace().all(plain) && !text.split_whitespace().next().is_some_and(sign) {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    let mut parted = false;
    for w in text.split_whitespace() {
        if comma(w) {
            parted = true;
            continue;
        }
        let w = match w {
            "⇄" => "or",
            _ if out.is_empty() && sign(w) => continue,
            _ => w.trim_matches(is_glyph),
        };
        if w.is_empty() {
            continue;
        }
        if !out.is_empty() {
            if parted && !out.ends_with([',', ':', ';', '.']) {
                out.push(',');
            }
            out.push(' ');
        }
        parted = false;
        out.push_str(w);
    }
    if names_something(&out) {
        out.into()
    } else {
        text
    }
}

/// A title cut to its first words, for a name that says which of many
/// something is ("Read more: Tide tables are a kind of promise the…"): a
/// post's title can be its whole text. A blank one reads [`UNTITLED`].
pub fn brief(title: &str) -> String {
    const WORDS: usize = 8;
    let mut words = title.split_whitespace();
    let mut out: Vec<&str> = words.by_ref().take(WORDS).collect();
    if out.is_empty() {
        return UNTITLED.to_string();
    }
    if words.next().is_some() {
        out.push("…");
    }
    out.join(" ").replace(" …", "…")
}

/// A name from data: as it is, or [`UNTITLED`] when blank.
fn data_name(name: impl Into<SharedString>) -> SharedString {
    let name = name.into();
    if name.trim().is_empty() {
        UNTITLED.into()
    } else {
        name
    }
}

/// An element in the tree: an id (also its AX identifier), a role and a
/// name. Every helper starts here.
#[cfg_attr(test, track_caller)]
fn node(id: impl Into<ElementId>, role: Role, name: SharedString) -> Stateful<Div> {
    let id = id.into();
    debug_assert!(
        matches!(
            id,
            ElementId::Name(_) | ElementId::NamedInteger(..) | ElementId::NamedChild(..)
        ),
        "a11y: {id:?} is no name for an AX identifier (use \"area.thing\" or (\"area.thing\", id))"
    );
    let ax_id = id.to_string();
    let el = div();
    #[cfg(test)]
    let el = hit_probe::built(el, &ax_id, role, std::panic::Location::caller());
    let el = el
        .id(id)
        .role(role)
        .aria_label(name)
        .accessibility_id(ax_id);
    #[cfg(test)]
    let el = el.a11y_synthetic_children(|b| hit_probe::see(b.parent_node()));
    el
}

/// Tests: the size of every click target the constructors above build, as
/// it is laid out, and the call that built it, for the hit-target oracle
/// (`hig_visual_tests/hit_walk_tests.rs`). The tree GPUI hands a test
/// (`debug_a11y_tree_json`) leaves the bounds out, so each element notes
/// its own node as it enters the tree: only while accessibility is on and
/// inside [`hit_probe::watch`]. (Test builds mark the constructors
/// `#[track_caller]` for this.) It also notes what the element is inside:
/// the constructors' elements around it, and the part of the window its
/// ancestors leave it to show in. And each line of text says which of them
/// it is in ([`hit_probe::words_of`]).
#[cfg(test)]
pub(crate) mod hit_probe {
    use gpui_kit::accesskit::{Action, Node, Rect, Role};
    use gpui_kit::{Bounds, Div, Hsla, Pixels, Styled as _, hsla};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::panic::Location;

    /// A node that can be pressed, as it was drawn.
    pub(crate) struct Seen {
        pub id: String,
        pub role: Role,
        /// In device pixels.
        pub bounds: Rect,
        /// The `a11y::` call that built it.
        pub built: &'static Location<'static>,
        pub place: Place,
    }

    /// Where an element is drawn, in its window's points.
    #[derive(Clone, Default)]
    pub(crate) struct Place {
        /// What its ancestors' clips leave of the window.
        pub clip: Bounds<Pixels>,
        /// The ids and roles of the constructors' elements it is in,
        /// outermost first.
        pub inside: Vec<(String, Role)>,
    }

    #[derive(Default)]
    struct Watch {
        built: HashMap<String, &'static Location<'static>>,
        places: HashMap<String, Place>,
        /// The elements being prepainted, outermost first.
        open: Vec<(String, Role)>,
        seen: Vec<Seen>,
        /// The ids of the elements built, in order ([`words_of`]).
        ids: Vec<String>,
    }

    /// The saturation and lightness of a mark, and its alpha at full
    /// opacity: unlike any theme's, and exact in `f32`.
    const MARK: (f32, f32, f32) = (0.515625, 0.328125, 0.015625);

    /// More children than any element has: GPUI asks for the order to
    /// prepaint them in, and skips the ones there aren't.
    const CHILDREN: usize = 4096;

    thread_local! {
        static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
        static IDS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// The element whose text was painted on `ground` in the last
    /// [`watch`]: while watching, GPUI fills each line of an element's text
    /// with a mark that counts the elements, and hands a test the fills
    /// (`Window::painted_quads`), though not the text.
    pub(crate) fn words_of(ground: Hsla) -> Option<String> {
        if (ground.s, ground.l) != (MARK.0, MARK.1) {
            return None;
        }
        let n = (ground.h * 65536.).round() as usize;
        IDS.with_borrow(|ids| ids.get(n).cloned())
    }

    /// Every pressable control drawn while `draw` runs.
    pub(crate) fn watch(draw: impl FnOnce()) -> Vec<Seen> {
        WATCH.set(Some(Watch::default()));
        draw();
        let watched = WATCH.take().expect("watching");
        IDS.set(watched.ids);
        watched.seen
    }

    /// Notes the call that built `id`, and has `el` note its place as its
    /// children are prepainted (in their own order).
    pub(super) fn built(el: Div, id: &str, role: Role, at: &'static Location<'static>) -> Div {
        let nth = WATCH.with_borrow_mut(|w| {
            let w = w.as_mut()?;
            w.built.insert(id.to_string(), at);
            w.ids.push(id.to_string());
            Some(w.ids.len() - 1)
        });
        let Some(nth) = nth else {
            return el;
        };
        assert!(nth < 65536, "more elements than marks");
        let mark = hsla(nth as f32 / 65536., MARK.0, MARK.1, MARK.2);
        let id = id.to_string();
        el.text_bg(mark)
            .with_dynamic_prepaint_order(move |window, _| {
                let clip = window.content_mask().bounds;
                WATCH.with_borrow_mut(|w| {
                    if let Some(w) = w {
                        let inside = w.open.clone();
                        w.places.insert(id.clone(), Place { clip, inside });
                        w.open.push((id.clone(), role));
                    }
                });
                (0..CHILDREN).collect()
            })
            .on_children_prepainted(|_, _, _| {
                WATCH.with_borrow_mut(|w| w.as_mut().map(|w| w.open.pop()));
            })
    }

    pub(super) fn see(node: &Node) {
        WATCH.with_borrow_mut(|w| {
            if let (Some(w), true, Some(id), Some(bounds)) = (
                w,
                node.supports_action(Action::Click),
                node.author_id(),
                node.bounds(),
            ) && let Some(&built) = w.built.get(id)
            {
                w.seen.push(Seen {
                    id: id.to_string(),
                    role: node.role(),
                    bounds,
                    built,
                    place: w.places.get(id).cloned().unwrap_or_default(),
                });
            }
        });
    }
}

/// [`node`] with a label a developer wrote: checked, and said without its
/// marks ([`spoken`]).
#[cfg_attr(test, track_caller)]
fn worded(id: impl Into<ElementId>, role: Role, label: impl Into<SharedString>) -> Stateful<Div> {
    let label = label.into();
    debug_assert!(
        names_something(&label),
        "a11y: the label {label:?} names nothing (it needs a letter or a digit: a glyph or an emoji alone names nothing)"
    );
    node(id, role, spoken(label))
}

/// [`worded`] for a control, which a screen reader can scroll to and press.
#[cfg_attr(test, track_caller)]
fn control(id: impl Into<ElementId>, role: Role, label: impl Into<SharedString>) -> Stateful<Div> {
    let answers = match role {
        // A divider has no click; one that answers a press says how.
        Role::Splitter => Answers::default().no_press(),
        _ => Answers::default(),
    };
    reachable(worded(id, role, label), answers)
}

/// [`node`] for a control named by data.
#[cfg_attr(test, track_caller)]
fn data_control(id: impl Into<ElementId>, role: Role, name: SharedString) -> Stateful<Div> {
    reachable(node(id, role, name), Answers::default())
}

fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

// --- Controls (click targets; O1 accepts these as a chain's root) ---

/// A push button.
#[cfg_attr(test, track_caller)]
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    control(id, Role::Button, label)
}

/// A [`button`] that only a screen reader presses, which `press` answers:
/// a click on it does nothing.
#[cfg_attr(test, track_caller)]
pub fn said_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    press: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    reachable(
        worded(id, Role::Button, label),
        Answers::default().press(press),
    )
}

/// A button that does a keymap action (a toolbar button): a [`button`]
/// that also says the action's key, as this platform spells it. `action`
/// is the keymap row's action name (`"Publish"`). The label is its name
/// even when only the icon shows.
#[cfg_attr(test, track_caller)]
pub fn action_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    action: &str,
) -> Stateful<Div> {
    button(id, label).shortcut_of(action)
}

/// A button that stays on or off (a drawer's tab, a view's button).
#[cfg_attr(test, track_caller)]
pub fn toggle(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    control(id, Role::Button, label).aria_toggled(toggled(on))
}

/// A checkbox in a form or a settings row.
#[cfg_attr(test, track_caller)]
pub fn checkbox(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    checked: bool,
) -> Stateful<Div> {
    control(id, Role::CheckBox, label).aria_toggled(toggled(checked))
}

/// A switch: a setting that takes effect at once.
#[cfg_attr(test, track_caller)]
pub fn switch(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    control(id, Role::Switch, label).aria_toggled(toggled(on))
}

/// A disclosure control (a folder's triangle): expanded or collapsed. Named
/// by data (a folder's name). macOS doesn't publish `expanded`, so the
/// state is in the description too.
#[cfg_attr(test, track_caller)]
pub fn disclosure(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    expanded: bool,
) -> Stateful<Div> {
    data_control(id, Role::DisclosureTriangle, data_name(label))
        .aria_expanded(expanded)
        .aria_description(if expanded { "expanded" } else { "collapsed" })
}

/// A link: it goes somewhere (a post, a blyg, a web page).
#[cfg_attr(test, track_caller)]
pub fn link(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    data_control(id, Role::Link, data_name(text))
}

/// A [`link`] with [`Answers`] of its own.
#[cfg_attr(test, track_caller)]
pub fn link_answering(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    answers: Answers,
) -> Stateful<Div> {
    reachable(node(id, Role::Link, data_name(text)), answers)
}

/// A row of a [`list`], named by its title (data: never checked; blank
/// reads [`UNTITLED`]). Say where it is with [`A11y::in_set`]; only the
/// list that holds the keyboard marks its cursor ([`A11y::keyboard_cursor`]).
/// Key it by its entity, `("posts.row", post_id)`, not by its index.
#[cfg_attr(test, track_caller)]
pub fn row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    data_control(id, Role::ListBoxOption, data_name(title)).aria_selected(selected)
}

/// A tab of a [`tab_list`], named by data (a profile's, a vault's name).
#[cfg_attr(test, track_caller)]
pub fn tab(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    data_control(id, Role::Tab, data_name(label)).aria_selected(selected)
}

/// An item of a [`tree`] (the sources sidebar): `level` counts from 1;
/// `expanded` is `None` for a leaf. Named by data.
#[cfg_attr(test, track_caller)]
pub fn tree_item(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    selected: bool,
    level: usize,
    expanded: Option<bool>,
) -> Stateful<Div> {
    debug_assert!(level >= 1, "a11y: tree levels count from 1");
    let item = data_control(id, Role::TreeItem, data_name(name))
        .aria_selected(selected)
        .aria_level(level);
    match expanded {
        Some(e) => item.aria_expanded(e),
        None => item,
    }
}

/// An item of a [`menu`], named by data (a trail's, a folder's name) or by
/// the label it's drawn with, said without its marks ([`spoken`]).
#[cfg_attr(test, track_caller)]
pub fn menu_item(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    data_control(id, Role::MenuItem, spoken(data_name(label)))
}

/// A draggable divider between panes, `Vertical` for one that runs top
/// to bottom. Offer a press (`on_action(d, Click, ..)`) only if it does
/// something without a drag, as a double-click does.
#[cfg_attr(test, track_caller)]
pub fn splitter(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    orientation: Orientation,
) -> Stateful<Div> {
    control(id, Role::Splitter, label).aria_orientation(orientation)
}

// --- Containers and content (not click targets) ---

/// A list whose rows can be selected (the posts list, the reading list):
/// a list box, so its [`row`]s' selection is the list's.
#[cfg_attr(test, track_caller)]
pub fn list(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    worded(id, Role::ListBox, label)
}

/// A row of [`tab`]s.
#[cfg_attr(test, track_caller)]
pub fn tab_list(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    worded(id, Role::TabList, label)
}

/// A tree of [`tree_item`]s (the sources sidebar).
#[cfg_attr(test, track_caller)]
pub fn tree(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    worded(id, Role::Tree, label)
}

/// A popover menu of [`menu_item`]s.
#[cfg_attr(test, track_caller)]
pub fn menu(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    worded(id, Role::Menu, label)
}

/// A named group of controls.
#[cfg_attr(test, track_caller)]
pub fn group(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    worded(id, Role::Group, label)
}

/// A toolbar: a row of buttons.
#[cfg_attr(test, track_caller)]
pub fn toolbar(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    worded(id, Role::Toolbar, label)
}

/// A heading's role. accesskit_macos (0.27.3, `node.rs`) gives
/// [`Role::Heading`] the AX role "Heading", which isn't one; VoiceOver's
/// headings are `AXHeading`, which it gives only [`Role::DocSubtitle`].
pub const HEADING: Role = if cfg!(target_os = "macos") {
    Role::DocSubtitle
} else {
    Role::Heading
};

/// A heading, `level` 1 for a screen's title, 2 for its sections, and so
/// on. Named by data. On macOS its value is its level, as an `AXHeading`'s
/// is.
#[cfg_attr(test, track_caller)]
pub fn heading(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    level: usize,
) -> Stateful<Div> {
    debug_assert!((1..=6).contains(&level), "a11y: heading level {level}");
    let el = node(id, HEADING, data_name(text)).aria_level(level);
    if cfg!(target_os = "macos") {
        el.aria_numeric_value(level as f64)
    } else {
        el
    }
}

/// A sheet or dialog, named by its title (data), and modal. It uses the
/// element's one [`Ax`]: don't call [`A11y::ax`] on it again.
#[cfg_attr(test, track_caller)]
pub fn dialog(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Stateful<Div> {
    node(id, Role::Dialog, data_name(title)).ax(Ax::default().modal())
}

/// A [`dialog`] whose focus handle `trap` only marks what ⇥ stays inside
/// (`app/tab_order.rs`); its keys are read by something within it (a field,
/// a confirm sheet's body). GPUI gives a tracked handle the focus on a
/// click anywhere in its element, which would take the keys from what reads
/// them and leave Enter and Esc dead, so a click that nothing inside took
/// (the padding, plain text) leaves the focus where it was. What's inside
/// sees the click first: fields, buttons and selectable text work as ever.
pub fn keeps_tab(d: Stateful<Div>, trap: &gpui_kit::FocusHandle) -> Stateful<Div> {
    d.track_focus(trap)
        .on_any_mouse_down(|_, window, _| window.prevent_default())
}

/// An image or chart, described in words (data: a blank one reads
/// [`UNTITLED`]).
#[cfg_attr(test, track_caller)]
pub fn image(id: impl Into<ElementId>, description: impl Into<SharedString>) -> Stateful<Div> {
    node(id, Role::Image, data_name(description))
}

/// Text that says a state (the sync state, a toast), read where it is.
/// Not a live region: what's news in it is said once, through
/// [`announce`], by the code that changes it (a live region would speak at
/// every change of its text: see the module docs).
#[cfg_attr(test, track_caller)]
pub fn status(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    node(id, Role::Status, data_name(text))
}

/// Text that isn't a control, to be read where it is (a count, a note
/// beside a control): static text. Nothing is announced when it changes.
pub fn text(id: impl Into<ElementId>, words: impl Into<SharedString>) -> Stateful<Div> {
    let id = id.into();
    let ax_id = id.to_string();
    // AccessKit reads a label's words from its value.
    div()
        .id(id)
        .role(Role::Label)
        .aria_value(words)
        .accessibility_id(ax_id)
}

/// An element that is only decoration (an ornament, a separator, a glyph
/// beside a label that already names it). It has no id and no role, which
/// is how GPUI leaves an element out of the tree. To hide a subtree whose
/// children have roles, use [`Ax::hidden`] on an element that is in it.
pub fn decorative() -> Div {
    div()
}

/// The key `action` has on this platform, as it is spelled here; `None`
/// when it has none here (`keymap::WINDOWS_KEYLESS`, or a row with no key).
/// An action the keymap doesn't know is a bug: debug builds panic.
pub fn shortcut(action: &str) -> Option<String> {
    use crate::platform_text::Platform;
    use std::collections::{HashMap, HashSet};
    use std::sync::OnceLock;
    static KNOWN: OnceLock<HashSet<&'static str>> = OnceLock::new();
    debug_assert!(
        KNOWN
            .get_or_init(|| crate::keymap::mac_table()
                .iter()
                .map(|k| k.action)
                .collect())
            .contains(action),
        "a11y: no keymap row for {action:?}"
    );
    let p = Platform::spelling();
    if crate::keymap::keyless_on(action, p) {
        return None;
    }
    // Each spelling's keys, read from the keymap once (the table is built
    // per call, and every toolbar button asks on every frame).
    static SPELLED: [OnceLock<HashMap<&'static str, String>>; 2] =
        [OnceLock::new(), OnceLock::new()];
    let keys = SPELLED[usize::from(p == Platform::Windows)].get_or_init(|| {
        let mut m = HashMap::new();
        for k in crate::keymap::table() {
            if !k.key.is_empty() {
                m.entry(k.action)
                    .or_insert_with(|| crate::keymap::glyphs(k.key));
            }
        }
        m
    });
    keys.get(action).cloned()
}

/// The flags GPUI has no setter for, written into the element's own
/// AccessKit node. All of an element's flags go in one `Ax` (see the
/// module docs).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ax {
    disabled: bool,
    modal: bool,
    hidden: bool,
    multiselectable: bool,
    without_press: bool,
    live: Option<Live>,
}

impl Ax {
    /// Can't be used now (say why in the description).
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// Keeps assistive technology inside it (a sheet).
    pub fn modal(mut self) -> Self {
        self.modal = true;
        self
    }
    /// Left out, with its subtree.
    pub fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }
    /// A list where more than one row can be selected.
    #[cfg_attr(not(test), expect(dead_code, reason = "for the lists (HIG 01:A3)"))]
    pub fn multiselectable(mut self) -> Self {
        self.multiselectable = true;
        self
    }
    /// A control that has no click of its own.
    pub fn without_press(mut self) -> Self {
        self.without_press = true;
        self
    }
    /// Its changes are announced.
    pub fn live(mut self, live: Live) -> Self {
        self.live = Some(live);
        self
    }
    /// Writes the flags into `node`.
    pub fn apply(self, node: &mut Node) {
        if self.disabled {
            node.set_disabled();
        }
        // (GPUI offers one for a click handler, usable or not.)
        if self.disabled || self.without_press {
            node.remove_action(Action::Click);
        }
        if self.modal {
            node.set_modal();
        }
        if self.hidden {
            node.set_hidden();
        }
        if self.multiselectable {
            node.set_multiselectable();
        }
        if let Some(live) = self.live {
            node.set_live(live);
        }
    }
}

/// What the helpers add to an element they built.
pub trait A11y: StatefulInteractiveElement + Sized {
    /// Says the key that does what this control does: `action`'s key in
    /// the keymap (see [`shortcut`]). Nothing when it has none here.
    fn shortcut_of(self, action: &str) -> Self {
        match shortcut(action) {
            Some(keys) => self.aria_keyshortcuts(keys),
            None => self,
        }
    }

    /// The element's flags. GPUI keeps one per element: a second call
    /// replaces the first, so pass them all at once.
    fn ax(self, ax: Ax) -> Self {
        if ax == Ax::default() {
            return self;
        }
        self.a11y_synthetic_children(move |b| {
            // (One that can't be used now is still a target.)
            #[cfg(test)]
            if !ax.without_press {
                hit_probe::see(b.parent_node());
            }
            ax.apply(b.parent_node());
        })
    }

    /// `ax(Ax::default().disabled(on))`: the element's only flag. (Not
    /// `disabled`, which gpui-kit's widgets have.)
    fn ax_disabled(self, on: bool) -> Self {
        self.ax(Ax::default().disabled(on))
    }

    /// A control with no click handler of its own: a row whose buttons do
    /// it all, the chosen one of a choice. It offers no press; every other
    /// control does (`a11y_names_tests.rs` holds both). The element's only
    /// flag, as [`A11y::ax_disabled`].
    fn without_press(self) -> Self {
        self.ax(Ax::default().without_press())
    }

    /// Where a row, a tab or a tree item is: `index` counts from 0, as
    /// list code does; `count` is the whole set, not only what's drawn.
    fn in_set(self, index: usize, count: usize) -> Self {
        debug_assert!(index < count, "a11y: item {index} of a set of {count}");
        self.aria_position_in_set(index + 1).aria_size_of_set(count)
    }

    /// The keyboard's place in a list (its cursor row), set only by the
    /// list that holds the keyboard. It becomes the accessibility focus
    /// while a strict ancestor holds the keyboard focus, and that ancestor
    /// needs an id and a role (it must be in the tree). One per frame:
    /// GPUI panics in debug builds when two claim it. (Named so, not
    /// `cursor`, which is `Styled`'s pointer.)
    fn keyboard_cursor(self, on: bool) -> Self {
        if on {
            self.aria_active_descendant()
        } else {
            self
        }
    }
}

impl<E: StatefulInteractiveElement> A11y for E {}

/// A click target at least [`MIN_HIT`] points each way.
pub trait HitTarget: Styled + InteractiveElement + Sized {
    /// For a glyph control drawn `w`×`h` points: its box becomes at least
    /// 20×20, centred on the glyph, and negative margins give back the
    /// extra, so nothing moves. All of it grows with the text.
    ///
    /// - `w`×`h` must be the control's natural size (what it lays out at
    ///   without this), or its neighbours shift. Call it last among its
    ///   sizes: it sets the width and height.
    /// - Its background, hover and border grow with it, so it's for
    ///   controls without a ground of their own (a glyph, a "×").
    /// - An `overflow_hidden` ancestor clips the grown box back.
    /// - Where the box overlaps a neighbour, it blocks the clicks for the
    ///   hitboxes painted before it (GPUI otherwise fires every hovered
    ///   hitbox's click). A neighbour painted after it takes the overlap
    ///   only if it blocks too: give each small control in a row this.
    /// - The block covers its ancestors too (`block_mouse_except_scroll`):
    ///   while the pointer is over it, every ancestor reads as not hovered,
    ///   so their hover ground, tooltip and `on_hover` go off, and their
    ///   right-click, drag and drop don't reach them. HIG 01:A13 checks this
    ///   where it's applied; where the parent needs them, use
    ///   [`PadHitTarget::pad_hit_target`].
    fn min_hit_target(self, w: f32, h: f32) -> Self {
        let (tw, th) = (w.max(MIN_HIT), h.max(MIN_HIT));
        self.flex_none()
            .flex()
            .items_center()
            .justify_center()
            .w(len(tw))
            .h(len(th))
            .mx(len(-(tw - w) / 2.))
            .my(len(-(th - h) / 2.))
            .block_mouse_except_scroll()
    }
}

impl<E: Styled + InteractiveElement> HitTarget for E {}

// --- reading wave ---

/// A click target at least [`MIN_HIT`] points each way that still lets its
/// ancestors see the pointer. Use [`HitTarget::min_hit_target`] unless the
/// parent needs the pointer (see the module docs, *Hit targets*).
pub trait PadHitTarget: Styled + Sized {
    /// [`HitTarget::min_hit_target`]'s size and margins without its mouse
    /// block: for a glyph inside a row that has its own right-click, drop
    /// target, drag or hover (the sources pane's folder triangle). The row
    /// stays hovered over the padded box, so those still reach it; the
    /// glyph's own click must stop propagation, or the row's click runs too.
    /// Without the block, a neighbour the box overlaps takes the click as
    /// well: leave room, or use `min_hit_target` there.
    fn pad_hit_target(self, w: f32, h: f32) -> Self {
        let (tw, th) = (w.max(MIN_HIT), h.max(MIN_HIT));
        self.flex_none()
            .flex()
            .items_center()
            .justify_center()
            .w(len(tw))
            .h(len(th))
            .mx(len(-(tw - w) / 2.))
            .my(len(-(th - h) / 2.))
    }
}

impl<E: Styled> PadHitTarget for E {}

/// A text control at least [`MIN_HIT`] points tall with nothing moved:
/// padding above and below the words, given back by negative margins.
pub trait GrowHit: Styled + Sized {
    /// For a control laid out `h` points tall without this (a line of text
    /// is its size × 1.618, rounded down to the half point).
    ///
    /// - It sets the vertical padding and margins: call it before a margin
    ///   of the control's own, and take the growth, half of `20 - h` rounded up, off it.
    /// - Its own hover ground, if it has one, grows with it.
    /// - It doesn't block the mouse (a row keeps its hover): where two
    ///   such controls would stack closer than they grow, give the rows
    ///   that much gap, or both clicks run in the overlap.
    /// - An `overflow_hidden` parent clips the growth: call it on the
    ///   parent too.
    fn hit_tall(self, h: f32) -> Self {
        // Whole half points: a padding and a margin GPUI rounds to
        // different device pixels would move the words by one.
        let d = (MIN_HIT - h).max(0.).ceil() / 2.;
        self.min_h(px(MIN_HIT)).py(px(d)).my(px(-d))
    }

    /// [`GrowHit::hit_tall`], and `x` points wider on each side, for words
    /// that can be narrower than [`MIN_HIT`]. Leave at least `x` of room
    /// beside it.
    fn hit_slop(self, x: f32, h: f32) -> Self {
        self.hit_tall(h).min_w(px(MIN_HIT)).px(px(x)).mx(px(-x))
    }
}

impl<E: Styled> GrowHit for E {}

/// A sheet's keyboard root inside its [`dialog`]: a group with an id and a
/// role, so the focus it takes is a node in the tree and a list's cursor
/// row inside it can be the accessibility focus. No name of its own: the
/// dialog around it has the sheet's title, and a second one would be said
/// twice.
#[cfg_attr(test, track_caller)]
pub fn sheet_body(id: impl Into<ElementId>) -> Stateful<Div> {
    let id = id.into();
    let ax_id = id.to_string();
    div().id(id).role(Role::Group).accessibility_id(ax_id)
}

// --- core wave ---
//
// Where the keyboard is, for a list's cursor (`A11y::keyboard_cursor`):
// GPUI makes a row the accessibility focus only while a *strict ancestor*
// of it holds the keyboard focus and is in the tree (an id and a role).
// - A list that takes the keys itself (the switcher) tracks its focus
//   handle on an `a11y::list` (or a `group` around it), and its cursor row
//   claims `keyboard_cursor(true)` unconditionally: GPUI ignores the claim
//   while that handle isn't focused.
// - A list driven from a text field (the palette's rows from its field)
//   has no such ancestor: the field holds the keyboard, and a field is no
//   ancestor of the list. GPUI 0.3.16 has no field-to-row relation
//   (`aria-activedescendant` across the tree), so those lists mark only
//   `selected`, and a screen reader follows the field.
// - The Posts list is both. From the omnibar it is driven from a field
//   (↑/↓ there say the row: `FieldList::POSTS.cursor`); with its own
//   focus (⇥, `tab_order.rs`) it takes the keys itself, and its selected
//   row claims `keyboard_cursor`, honoured only then. While it has the
//   keys the row isn't announced as well: the screen reader follows the
//   focused row (`posts_rows_are_said_once_while_the_list_has_the_keys`). Don't give the window's root (`div().id("blygger")`, which
//   holds the keyboard when no field does) a role to fix this: every list
//   under it would then claim at once, and GPUI panics in debug builds
//   when two rows claim the focus in one frame.

/// The id of one of many, keyed by its entity (a post's local id, a
/// blyg's address, a folder's id): `("area.thing", key)`, which reads
/// `area.thing-<key>` as the AX identifier. Never key by a place in a list.
pub fn keyed(name: &'static str, key: impl std::fmt::Display) -> ElementId {
    ElementId::NamedChild(
        std::sync::Arc::new(ElementId::Name(name.into())),
        SharedString::from(key.to_string()),
    )
}

// --- panels wave ---

/// Names a text field (HIG 01:A5) on the editor's own node: its role (a
/// one-line or a multi-line text input), its label (the visible caption,
/// or what the field is for), its placeholder and its AX id
/// (`area.thing`). The one helper for fields: gpui-base puts a field in
/// the tree only once it has these.
///
/// Call it once, where the field's state is made (in the `cx.new` closure,
/// or [`text_field_in`] just after), and after `.masked(..)` and
/// `.placeholder(..)`: it reads both then. A field masked at that moment (a
/// key, a token, a password) never gives its value (`value_exposed(false)`),
/// even after its eye shows it in the clear. A field whose caption or
/// placeholder changes (the Connect sheet's token, the post's editor) is
/// named again when it does.
pub fn text_field<M: gpui_kit::base::input::InputModeKind>(
    state: &mut gpui_kit::base::input::InputBaseState<M>,
    id: &str,
    label: impl Into<SharedString>,
) {
    let label = label.into();
    debug_assert!(
        names_something(&label),
        "a11y: the field label {label:?} names nothing"
    );
    let role = if state.is_multi_line() {
        Role::MultilineTextInput
    } else {
        Role::TextInput
    };
    let presentation = state.presentation();
    // Set once, here: a field masked now (a key, a token) stays unread even
    // after its eye shows it in the clear.
    let masked = presentation.is_masked();
    let placeholder = Some(presentation.placeholder().clone()).filter(|p| !p.is_empty());
    state.set_accessibility(
        gpui_kit::base::input::InputAccessibility::new(Some(role))
            .with_label(Some(label))
            .with_placeholder(placeholder)
            .with_accessibility_id(Some(SharedString::from(id.to_string())))
            .with_value_exposed(!masked),
    );
}

/// [`text_field`] on a field whose state was made elsewhere (`cx.new(..)`
/// just above): the same, through its entity. Cheap (no notify), but call
/// it where the field is made, not where it's drawn.
pub fn text_field_in<M: gpui_kit::base::input::InputModeKind>(
    field: &gpui_kit::Entity<gpui_kit::base::input::InputBaseState<M>>,
    id: &str,
    label: impl Into<SharedString>,
    cx: &mut gpui_kit::App,
) {
    field.update(cx, |s, _| text_field(s, id, label));
}

/// A radio button: one of a [`radio_group`]'s choices (a theme, an order),
/// chosen or not.
#[cfg_attr(test, track_caller)]
pub fn radio(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    control(id, Role::RadioButton, label).aria_toggled(toggled(on))
}

/// The [`radio`] buttons of one choice, named for what they choose.
#[cfg_attr(test, track_caller)]
pub fn radio_group(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    worded(id, Role::RadioGroup, label)
}

// --- images ---

/// A name that carries a state before the title: "Unread: Tide tables"
/// (HIG 01:A8). The title alone without a state; a blank title reads
/// [`UNTITLED`]. Formats only when there's a state. Public so whatever
/// else says a row (an announcement of the cursor's post) says it alike.
pub fn stated_name(state: Option<&str>, title: impl Into<SharedString>) -> SharedString {
    let title = data_name(title);
    match state {
        Some(state) => format!("{state}: {title}").into(),
        None => title,
    }
}

/// A [`row`] with [`Answers`] of its own: one of a virtual list, which
/// shows itself, and one full of links, which is pressed itself. Its name
/// carries its state ([`stated_name`]): what an unread bar or a saved mark
/// shows, said first, where a screen reader reads it at once.
#[cfg_attr(test, track_caller)]
pub fn row_answering(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    state: Option<&str>,
    selected: bool,
    answers: Answers,
) -> Stateful<Div> {
    reachable(
        node(id, Role::ListBoxOption, stated_name(state, title)),
        answers,
    )
    .aria_selected(selected)
}

// --- tab order --- the keyboard focus ring (HIG 01:A9, R9).

/// The focus ring's width, in points.
pub const RING_W: f32 = 2.;

/// The least contrast a focus ring has with what it is drawn on (WCAG 2.2
/// 1.4.11, as any edge that carries meaning).
const RING_CONTRAST: f32 = 3.0;

/// The focus ring's colour on a palette's ground: the accent, unless it
/// reads under 3:1 there (a focus indicator's floor, WCAG 2.2 1.4.11),
/// then the ground's own ink. Only existing tokens: no theme is retuned.
pub fn ring_colour(p: &crate::theme::Palette) -> gpui_kit::Hsla {
    ring_colour_on(p, &[])
}

/// [`ring_colour`], read against `also` as well as the palette's ground
/// (an ornament's colours under the ring): the accent, else the ink, else
/// black or white, the first at 3:1 on every one; with none, the one that
/// reads best on the worst of them.
pub fn ring_colour_on(p: &crate::theme::Palette, also: &[gpui_kit::Hsla]) -> gpui_kit::Hsla {
    use crate::theme::contrast;
    let worst = |c: gpui_kit::Hsla| {
        also.iter()
            .fold(contrast(c, p.bg), |m, g| m.min(contrast(c, *g)))
    };
    let picks = [p.accent, p.ink, gpui_kit::black(), gpui_kit::white()];
    picks
        .iter()
        .copied()
        .find(|c| worst(*c) >= RING_CONTRAST)
        .unwrap_or_else(|| {
            picks
                .iter()
                .copied()
                .max_by(|a, b| worst(*a).total_cmp(&worst(*b)))
                .unwrap_or(p.ink)
        })
}

/// The ring on the sidebar (the Posts list, the sources pane), which may
/// lie over the theme's sidebar ornament (`ornament::sidebar_ground`):
/// [`ring_colour_on`] the sidebar palette and each ornament colour, laid
/// over the sidebar at the ornament's opacity.
pub fn sidebar_ring(t: &crate::theme::Theme) -> gpui_kit::Hsla {
    use blyg_core::config::theme::Slot;
    let side = t.palette.on_side();
    let mut grounds = Vec::new();
    for slot in [Slot::SidebarGround, Slot::SidebarTop] {
        let o = t.slot(slot);
        let alpha = o.opacity.unwrap_or(1.0);
        for c in &o.colors {
            grounds.push(crate::theme::mix(side.bg, crate::theme::hsla(*c), alpha));
        }
    }
    ring_colour_on(&side, &grounds)
}

/// The keyboard focus ring round a pane, while `shown`
/// (`MainView::ring_shown`: the pane has the focus *from the keyboard*, in
/// the active window; a click doesn't show it, and a window in the
/// background shows none, as macOS draws its own). It is a border
/// [`RING_W`] wide in `ring` ([`ring_colour`] on the ground under it,
/// [`sidebar_ring`] on the sidebar), on an overlay over the pane, which is
/// made `relative` to hold it.
///
/// GPUI paints children in the order they were added, so the overlay is
/// above only what `el` already has. Call this **last**, once the pane is
/// whole: the result is an [`AnyElement`], so nothing can be added after it.
///
/// The overlay has no listeners, so clicks go through to what is under it.
/// A native view (the post's WebView) still draws over anything GPUI
/// paints: such a pane keeps a [`RING_W`] margin round it. `selector` names
/// the overlay for tests (`debug_bounds`). A text field has its own caret
/// and border, and a list row its own highlight: this is for what has
/// neither.
pub fn focus_ring<E: gpui_kit::ParentElement + Styled + gpui_kit::IntoElement>(
    el: E,
    shown: bool,
    selector: &'static str,
    ring: gpui_kit::Hsla,
) -> gpui_kit::AnyElement {
    el.relative()
        .children(shown.then(|| {
            div()
                .absolute()
                .inset_0()
                .border(px(RING_W))
                .border_color(ring)
                .debug_selector(move || selector.to_string())
        }))
        .into_any_element()
}

// --- announce wave (HIG 01:A7) ---
//
// # Announcements
//
// What a screen reader should hear without the focus moving there: a
// toast, the sync state turning to news, the publish result, an AI helper
// done or failed, and a field-driven list's cursor and count.
// [`announce`] says one message at a priority:
// - **macOS**: `NSAccessibilityAnnouncementRequestedNotification` on the
//   main window, with the text and `NSAccessibilityPriorityMedium` (polite)
//   or `High` (assertive): what accesskit_macos posts for a live region,
//   without a node to keep (`platform::announce`).
// - **Windows**: a live status node per message (a new node is announced
//   as it's added, so the same words twice are said twice), drawn with the
//   toasts ([`announcer_region`]) as an empty 1×1 point box in the window's
//   corner: nothing shows, but it's in the tree. Each leaves the tree after
//   [`REGION_LIFE`], so a scan of the window (Narrator's scan mode) doesn't
//   find stale news; two said in one frame are both drawn. Not
//   `UiaRaiseNotificationEvent`: blyg-app has no `windows` crate with the
//   UIA features, and the AccessKit adapter's providers aren't reachable to
//   raise it on.
// - **Tests**: nothing is said unless a test installs a recorder
//   ([`set_sink`]); every call goes through one [`Sink`].
//
// It never floods: the same words again within [`COALESCE`] are dropped
// (an assertive message never is: a second failure is news),
// and a list's count waits [`COUNT_PAUSE`] for typing to stop
// ([`FieldList`]). Anything that already speaks (a live region: the
// tutorial's card) isn't announced again. Say polite unless it's urgent: a
// failure that loses what the writer meant to happen (a publish that
// failed) is assertive.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How urgent an announcement is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// Said when the screen reader is next quiet.
    Polite,
    /// Said at once, interrupting.
    Assertive,
}

impl Priority {
    /// The live setting a region says it with.
    pub fn live(self) -> Live {
        match self {
            Priority::Polite => Live::Polite,
            Priority::Assertive => Live::Assertive,
        }
    }
}

/// One announcement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    pub priority: Priority,
}

/// Where announcements go: the platform, or a test's recorder.
pub trait Sink: 'static {
    fn say(&mut self, said: &Said);
    /// The live nodes this sink speaks through, if it uses them: each
    /// message's number (a new one per message) and what it says.
    fn regions(&self) -> &[(u64, Said)] {
        &[]
    }
    /// Message `n`'s time is up: its node leaves the tree.
    fn expire(&mut self, _n: u64) {}
}

/// The same words again within this are dropped.
pub const COALESCE: Duration = Duration::from_millis(1500);
/// How long a list's count waits for typing to stop.
pub const COUNT_PAUSE: Duration = Duration::from_millis(500);
/// How long a message's live node stays in the tree (off macOS).
pub const REGION_LIFE: Duration = Duration::from_secs(8);

/// The app's one announcer (a GPUI global).
struct Announcer {
    sink: Box<dyn Sink>,
    /// The last words said, and when (the executor's clock).
    last: Option<(String, Instant)>,
    /// A delayed announcement per key, by its generation.
    pending: HashMap<&'static str, u64>,
    generation: u64,
    /// Each field-driven list's count as last said (or as it opened).
    counts: HashMap<&'static str, usize>,
}

impl gpui_kit::Global for Announcer {}

impl Default for Announcer {
    fn default() -> Self {
        Announcer {
            sink: default_sink(),
            last: None,
            pending: HashMap::new(),
            generation: 0,
            counts: HashMap::new(),
        }
    }
}

fn default_sink() -> Box<dyn Sink> {
    #[cfg(test)]
    return Box::new(Silent);
    #[cfg(all(not(test), target_os = "macos"))]
    return Box::new(MacAnnouncement);
    #[cfg(all(not(test), not(target_os = "macos")))]
    return Box::new(LiveRegion::default());
}

/// Tests: says nothing until a test installs its own sink.
#[cfg(test)]
struct Silent;

#[cfg(test)]
impl Sink for Silent {
    fn say(&mut self, _: &Said) {}
}

/// macOS: AppKit's announcement request.
#[cfg(all(not(test), target_os = "macos"))]
struct MacAnnouncement;

#[cfg(all(not(test), target_os = "macos"))]
impl Sink for MacAnnouncement {
    fn say(&mut self, said: &Said) {
        // AppKit only on the main thread, where GPUI updates run.
        if let Some(on_main) = objc2::MainThreadMarker::new() {
            crate::platform::announce(on_main, &said.text, said.priority == Priority::Assertive);
        }
    }
}

/// Off macOS: an offscreen live node per message ([`announcer_region`]).
#[derive(Default)]
#[cfg_attr(
    all(not(test), target_os = "macos"),
    expect(dead_code, reason = "Windows' announcements (macOS asks AppKit)")
)]
pub struct LiveRegion {
    /// The messages still in the tree, oldest first.
    live: Vec<(u64, Said)>,
    next: u64,
}

impl Sink for LiveRegion {
    fn say(&mut self, said: &Said) {
        // At most this many are drawn at once (the oldest go first).
        const MAX: usize = 4;
        if self.live.len() == MAX {
            self.live.remove(0);
        }
        self.live.push((self.next, said.clone()));
        self.next += 1;
    }
    fn regions(&self) -> &[(u64, Said)] {
        &self.live
    }
    fn expire(&mut self, n: u64) {
        self.live.retain(|(m, _)| *m != n);
    }
}

/// Tests: send every announcement to `sink` from now on.
#[cfg(test)]
pub fn set_sink(sink: impl Sink, cx: &mut gpui_kit::App) {
    cx.default_global::<Announcer>().sink = Box::new(sink);
}

/// Say `text` once, at `priority`, to whatever screen reader is running.
/// For news with no element of its own to change, or whose element the
/// focus isn't near. The same words within [`COALESCE`] are dropped; a
/// blank or a glyph alone says nothing.
pub fn announce(text: impl Into<String>, priority: Priority, cx: &mut gpui_kit::App) {
    let text = text.into();
    let text = text.trim();
    if !names_something(text) {
        return;
    }
    let now = cx.background_executor().now();
    let a = cx.default_global::<Announcer>();
    if let Some((last, at)) = &a.last
        && priority == Priority::Polite
        && last == text
        && now.saturating_duration_since(*at) < COALESCE
    {
        return;
    }
    a.last = Some((text.to_string(), now));
    a.sink.say(&Said {
        text: text.to_string(),
        priority,
    });
    let Some(&(n, _)) = a.sink.regions().last() else {
        return;
    };
    cx.refresh_windows();
    cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
        cx.background_executor().timer(REGION_LIFE).await;
        cx.update(|cx| {
            cx.default_global::<Announcer>().sink.expire(n);
            cx.refresh_windows();
        });
    })
    .detach();
}

/// [`announce`] after `delay`, unless another delayed message for `key`
/// comes first or [`cancel`] drops it.
pub fn announce_after(
    key: &'static str,
    delay: Duration,
    text: impl Into<String>,
    priority: Priority,
    cx: &mut gpui_kit::App,
) {
    let text = text.into();
    after(key, delay, cx, move |cx| announce(text, priority, cx));
}

/// Run `then` after `delay` unless another delayed call for `key` comes
/// first, or [`cancel`] does.
fn after(
    key: &'static str,
    delay: Duration,
    cx: &mut gpui_kit::App,
    then: impl FnOnce(&mut gpui_kit::App) + 'static,
) {
    let a = cx.default_global::<Announcer>();
    a.generation += 1;
    let generation = a.generation;
    a.pending.insert(key, generation);
    cx.spawn(async move |cx: &mut gpui_kit::AsyncApp| {
        cx.background_executor().timer(delay).await;
        cx.update(|cx| {
            let a = cx.default_global::<Announcer>();
            if a.pending.get(key) == Some(&generation) {
                a.pending.remove(key);
                then(cx);
            }
        });
    })
    .detach();
}

/// Drop `key`'s delayed announcement, if one waits.
pub fn cancel(key: &'static str, cx: &mut gpui_kit::App) {
    cx.default_global::<Announcer>().pending.remove(key);
}

/// The live nodes off-macOS announcements speak through, one per message
/// still in its [`REGION_LIFE`], to draw anywhere in the main window (with
/// the toasts): an empty 1×1 point box in the window's corner, so nothing
/// shows. `None` on macOS, in tests, and with nothing to say.
pub fn announcer_region(cx: &gpui_kit::App) -> Option<gpui_kit::AnyElement> {
    use gpui_kit::{IntoElement as _, ParentElement as _};
    let live = cx.try_global::<Announcer>()?.sink.regions();
    if live.is_empty() {
        return None;
    }
    let nodes = live.iter().map(|(n, said)| {
        node(
            keyed("a11y.announce", n),
            Role::Status,
            said.text.clone().into(),
        )
        .ax(Ax::default().live(said.priority.live()))
        .absolute()
        .top_0()
        .left_0()
        .size(px(1.))
    });
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .size(px(1.))
            .children(nodes)
            .into_any_element(),
    )
}

/// A list driven from a text field (the Posts list from the omnibar, the
/// palette, the mention popup, the link picker). GPUI can't relate the
/// field to the row it highlights (`aria-activedescendant`; see the core
/// wave above), so a screen reader following the field hears nothing as
/// ↑/↓ move: this says the row, and what typing did to the count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldList {
    key: &'static str,
    one: &'static str,
    many: &'static str,
}

impl FieldList {
    pub const POSTS: FieldList = FieldList {
        key: "posts",
        one: "post",
        many: "posts",
    };
    pub const PALETTE: FieldList = FieldList {
        key: "palette",
        one: "command",
        many: "commands",
    };
    pub const MENTIONS: FieldList = FieldList {
        key: "mentions",
        one: "match",
        many: "matches",
    };
    pub const PICKER: FieldList = FieldList {
        key: "picker",
        one: "match",
        many: "matches",
    };

    /// "12 posts", "1 post", "No posts".
    pub fn count_text(self, n: usize) -> String {
        match n {
            0 => format!("No {}", self.many),
            1 => format!("1 {}", self.one),
            n => format!("{n} {}", self.many),
        }
    }

    /// The list opened with `count` rows: that is what it says, so nothing
    /// is announced until typing changes it.
    pub fn opened(self, count: usize, cx: &mut gpui_kit::App) {
        cancel(self.key, cx);
        cx.default_global::<Announcer>()
            .counts
            .insert(self.key, count);
    }

    /// The cursor moved by ↑/↓ to row `index` (from 0) of `count`, titled
    /// `title`: "<title>, 3 of 20", politely. Only for a cursor the keys
    /// moved, never for one typing reset. A count still waiting is dropped:
    /// this says the count too.
    pub fn cursor(
        self,
        title: impl Into<SharedString>,
        index: usize,
        count: usize,
        cx: &mut gpui_kit::App,
    ) {
        cancel(self.key, cx);
        cx.default_global::<Announcer>()
            .counts
            .insert(self.key, count);
        let title = data_name(title);
        announce(
            format!("{title}, {} of {count}", index + 1),
            Priority::Polite,
            cx,
        );
    }

    /// Typing changed what the list shows to `count` rows: "12 posts",
    /// politely, once typing has paused for [`COUNT_PAUSE`], and only if
    /// it differs from the count last said.
    pub fn count(self, count: usize, cx: &mut gpui_kit::App) {
        if cx.default_global::<Announcer>().counts.get(self.key) == Some(&count) {
            cancel(self.key, cx);
            return;
        }
        after(self.key, COUNT_PAUSE, cx, move |cx| {
            cx.default_global::<Announcer>()
                .counts
                .insert(self.key, count);
            announce(self.count_text(count), Priority::Polite, cx);
        });
    }

    /// The list closed: nothing it waited to say is said.
    pub fn closed(self, cx: &mut gpui_kit::App) {
        cancel(self.key, cx);
        cx.default_global::<Announcer>().counts.remove(self.key);
    }
}

#[cfg(test)]
#[path = "a11y_announce_tests.rs"]
pub(crate) mod announce_tests;
