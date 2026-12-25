//! HIG plan 01:A1: the `a11y` helpers give each control the role, name,
//! state, key and AX identifier a screen reader reads, and 01:A13's hit
//! area grows a glyph's click box without moving anything or firing twice.
//!
//! Two ways in: the node a built element writes (`Element::write_a11y_info`,
//! no window: the only place the AX identifier shows), and the tree a test
//! window builds once accessibility is switched on
//! (`simulate_accessibility_activation`, then `debug_a11y_tree_json`), which
//! is what VoiceOver would be sent. The tree names a node's element only in
//! debug builds, so the window tests are left out of a `--release` run.

use gpui_kit::{
    Context, Element, InteractiveElement, IntoElement, Modifiers, ParentElement, Render, Role,
    StatefulInteractiveElement, Styled, TestAppContext, Window, accesskit, div, point, px,
};
// The window tests' (debug builds only: see above).
#[cfg(debug_assertions)]
use gpui_kit::{ElementId, Entity, FocusHandle, VisualTestContext};
#[cfg(debug_assertions)]
use serde_json::Value;
use std::cell::Cell;
use std::rc::Rc;

use crate::a11y::{self, A11y, Ax, HitTarget};
use crate::platform_text::{Platform, spelled_as};

/// The AccessKit node `el` writes, as the window would build it.
fn node_of<E: Element>(el: &E) -> accesskit::Node {
    let mut node = accesskit::Node::new(el.a11y_role().unwrap_or(Role::Unknown));
    el.write_a11y_info(&mut node);
    node
}

#[cfg(debug_assertions)]
/// The literal a platform spells a key as, by the spelling this test runs
/// in (`scripts/check.sh wording` runs the suite in Windows' spelling).
fn spelled(mac: &str, windows: &str) -> String {
    match Platform::spelling() {
        Platform::Mac => mac.into(),
        Platform::Windows => windows.into(),
    }
}

#[test]
fn button_has_its_role_name_and_ax_identifier() {
    let el = a11y::button("split.close", "Close the split");
    assert_eq!(el.a11y_role(), Some(Role::Button));
    let n = node_of(&el);
    assert_eq!(n.label(), Some("Close the split"));
    assert_eq!(n.author_id(), Some("split.close"));
    assert_eq!(n.keyboard_shortcut(), None);
    // No handler yet, so nothing to press: GPUI adds Click with on_click.
    assert!(!n.supports_action(accesskit::Action::Click));
    let n = node_of(&a11y::button("x.go", "Go").on_click(|_, _, _| {}));
    assert!(n.supports_action(accesskit::Action::Click));
}

#[test]
fn an_entitys_id_is_its_ax_identifier_too() {
    let n = node_of(&a11y::row(("posts.row", 3usize), "Open", false));
    assert_eq!(n.author_id(), Some("posts.row-3"));
}

#[test]
#[should_panic(expected = "no name for an AX identifier")]
fn a_bare_number_is_no_ax_identifier() {
    let _ = a11y::button(5usize, "Five");
}

#[test]
fn action_button_says_its_key_as_each_platform_spells_it() {
    let keys = |action: &str| {
        node_of(&a11y::action_button("x.b", "X", action))
            .keyboard_shortcut()
            .map(str::to_string)
    };
    // A Windows build binds and spells only Windows keys (`keymap::glyphs`
    // is per-platform there), so the Mac spelling is checked on macOS.
    #[cfg(not(target_os = "windows"))]
    spelled_as(Platform::Mac, || {
        assert_eq!(keys("ToggleNotes").as_deref(), Some("⇧⌘N"));
        assert_eq!(keys("Publish").as_deref(), Some("⌘⏎"));
        assert_eq!(keys("DiscardChanges").as_deref(), Some("⌥⌘Z"));
    });
    spelled_as(Platform::Windows, || {
        assert_eq!(keys("ToggleNotes").as_deref(), Some("Ctrl+Shift+N"));
        assert_eq!(keys("Publish").as_deref(), Some("Ctrl+Enter"));
        // No key on Windows (`keymap::WINDOWS_KEYLESS`): it says none.
        assert_eq!(keys("DiscardChanges"), None);
    });
}

#[test]
#[should_panic(expected = "no keymap row")]
fn an_action_the_keymap_doesnt_know_is_a_bug() {
    let _ = a11y::action_button("x.y", "Y", "NoSuchAction");
}

#[test]
fn toggles_checkboxes_switches_and_disclosures_carry_their_state() {
    let on = node_of(&a11y::toggle("x.t", "Notes", true));
    assert_eq!(on.role(), Role::Button);
    assert_eq!(on.toggled(), Some(accesskit::Toggled::True));
    let off = node_of(&a11y::toggle("x.t", "Notes", false));
    assert_eq!(off.toggled(), Some(accesskit::Toggled::False));
    let c = node_of(&a11y::checkbox("x.c", "Spellcheck", true));
    assert_eq!(c.role(), Role::CheckBox);
    assert_eq!(c.toggled(), Some(accesskit::Toggled::True));
    let s = node_of(&a11y::switch("x.s", "Sync", false));
    assert_eq!(s.role(), Role::Switch);
    assert_eq!(s.toggled(), Some(accesskit::Toggled::False));

    let open = node_of(&a11y::disclosure("x.d", "Friends", true));
    assert_eq!(open.role(), Role::DisclosureTriangle);
    assert_eq!(open.is_expanded(), Some(true));
    // macOS doesn't publish `expanded`: the description says it.
    assert_eq!(open.description(), Some("expanded"));
    let shut = node_of(&a11y::disclosure("x.d", "Friends", false));
    assert_eq!(shut.is_expanded(), Some(false));
    assert_eq!(shut.description(), Some("collapsed"));
}

#[test]
fn rows_tabs_and_tree_items_say_selected_and_where_they_are() {
    let l = node_of(&a11y::list("posts.list", "Posts"));
    assert_eq!(l.role(), Role::ListBox);
    // Index 2 of 20 is "3 of 20".
    let r = node_of(&a11y::row(("posts.row", 7usize), "Tide log", true).in_set(2, 20));
    assert_eq!(r.role(), Role::ListBoxOption);
    assert_eq!(r.is_selected(), Some(true));
    assert_eq!(r.position_in_set(), Some(3));
    assert_eq!(r.size_of_set(), Some(20));
    let t = node_of(&a11y::tab("reading.tab-posts", "Posts", false).in_set(0, 4));
    assert_eq!(t.role(), Role::Tab);
    assert_eq!(t.is_selected(), Some(false));
    assert_eq!(t.position_in_set(), Some(1));
    assert_eq!(
        node_of(&a11y::tab_list("reading.tabs", "Screens")).role(),
        Role::TabList
    );
    let folder = node_of(&a11y::tree_item(
        ("sources.folder", 1usize),
        "Friends",
        false,
        1,
        Some(true),
    ));
    assert_eq!(folder.role(), Role::TreeItem);
    assert_eq!(folder.level(), Some(1));
    assert_eq!(folder.is_expanded(), Some(true));
    let leaf = node_of(&a11y::tree_item(
        ("sources.sub", 2usize),
        "A blyg",
        true,
        2,
        None,
    ));
    assert_eq!(leaf.is_expanded(), None);
    assert_eq!(leaf.is_selected(), Some(true));
    assert_eq!(
        node_of(&a11y::tree("sources.tree", "Sources")).role(),
        Role::Tree
    );
}

/// The role a heading has here (`a11y_spoken_tests` says why).
const HEADING: Role = if cfg!(target_os = "macos") {
    Role::DocSubtitle
} else {
    Role::Heading
};

#[test]
fn the_other_roles() {
    let cases: Vec<(accesskit::Node, Role, &str)> = vec![
        (
            node_of(&a11y::heading("x.h", "Reading", 2)),
            HEADING,
            "Reading",
        ),
        (
            node_of(&a11y::dialog("x.dlg", "Publish")),
            Role::Dialog,
            "Publish",
        ),
        (
            node_of(&a11y::link("x.a", "The tide log")),
            Role::Link,
            "The tide log",
        ),
        (node_of(&a11y::menu("x.m", "Post")), Role::Menu, "Post"),
        (
            node_of(&a11y::menu_item("x.mi", "Copy link")),
            Role::MenuItem,
            "Copy link",
        ),
        (
            node_of(&a11y::group("x.g", "Formatting")),
            Role::Group,
            "Formatting",
        ),
        (
            node_of(&a11y::toolbar("x.tb", "Toolbar")),
            Role::Toolbar,
            "Toolbar",
        ),
        (
            node_of(&a11y::image("x.img", "Lineage: 3 versions")),
            Role::Image,
            "Lineage: 3 versions",
        ),
        (
            node_of(&a11y::status("x.st", "Synced")),
            Role::Status,
            "Synced",
        ),
    ];
    for (n, role, label) in cases {
        assert_eq!((n.role(), n.label()), (role, Some(label)));
    }
    assert_eq!(node_of(&a11y::heading("x.h", "R", 2)).level(), Some(2));
    let s = node_of(&a11y::splitter(
        "x.edge",
        "Resize the notes drawer",
        accesskit::Orientation::Vertical,
    ));
    assert_eq!(s.role(), Role::Splitter);
    // No click handler of its own: nothing to press.
    assert!(!s.supports_action(accesskit::Action::Click));
    assert_eq!(s.orientation(), Some(accesskit::Orientation::Vertical));
}

#[test]
fn decorative_is_left_out_of_the_tree() {
    // No id and no role: GPUI emits no node for it.
    let d = a11y::decorative().child("❦");
    assert_eq!(d.a11y_role(), None);
    assert_eq!(Element::id(&d), None);
}

#[test]
fn a_developers_label_must_name_something() {
    assert!(a11y::names_something("Close"));
    // A control's label is words; an emoji alone is not one.
    for glyph in ["×", "≈", "✎", "…", "—", "🌊", "⚙", "★", "✅", "", "   "] {
        assert!(!a11y::names_something(glyph), "{glyph:?}");
    }
}

#[test]
#[should_panic(expected = "names nothing")]
fn a_glyph_is_no_label() {
    let _ = a11y::button("x.close", "×");
}

#[test]
#[should_panic(expected = "names nothing")]
fn a_blank_label_is_no_label() {
    let _ = a11y::toggle("x.t", "  ", false);
}

#[test]
fn a_name_from_data_is_never_refused() {
    // A post's title can be anything, and a blank one is "Untitled".
    for (title, reads) in [
        ("", "Untitled"),
        ("  ", "Untitled"),
        ("…", "…"),
        ("🌊", "🌊"),
    ] {
        let r = node_of(&a11y::row(("posts.row", 1usize), title, false));
        assert_eq!(r.label(), Some(reads), "{title:?}");
        let h = node_of(&a11y::heading("x.h", title, 1));
        assert_eq!(h.label(), Some(reads));
        let d = node_of(&a11y::dialog("x.d", title));
        assert_eq!(d.label(), Some(reads));
        // Tabs, menu items and disclosures name user-named things too
        // (profiles, vaults, trails, folders).
        let t = node_of(&a11y::tab("x.t", title, false));
        assert_eq!(t.label(), Some(reads));
        let m = node_of(&a11y::menu_item("x.m", title));
        assert_eq!(m.label(), Some(reads));
        let f = node_of(&a11y::disclosure("x.f", title, true));
        assert_eq!(f.label(), Some(reads));
    }
}

#[test]
fn ax_writes_every_flag_into_the_node() {
    let mut n = accesskit::Node::new(Role::Button);
    Ax::default()
        .disabled(true)
        .modal()
        .hidden()
        .multiselectable()
        .live(accesskit::Live::Polite)
        .apply(&mut n);
    assert!(n.is_disabled());
    assert!(n.is_modal());
    assert!(n.is_hidden());
    assert!(n.is_multiselectable());
    assert_eq!(n.live(), Some(accesskit::Live::Polite));
    let mut plain = accesskit::Node::new(Role::Button);
    Ax::default().disabled(false).apply(&mut plain);
    assert!(!plain.is_disabled());
    assert!(!plain.is_modal());
    assert_eq!(plain.live(), None);
}

#[cfg(debug_assertions)]
/// One of each helper, a decorative ornament, a pressable button, and a
/// focused list whose cursor row is the accessibility focus.
struct Probe {
    presses: Rc<Cell<u32>>,
    focus: FocusHandle,
}

#[cfg(debug_assertions)]
impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let presses = self.presses.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .child(
                a11y::action_button("probe.Publish", "Publish", "Publish")
                    .debug_selector(|| "probe-publish".into())
                    .w(px(60.))
                    .h(px(22.))
                    .on_click(move |_, _, _| presses.set(presses.get() + 1)),
            )
            .child(a11y::toggle("probe.toggle", "Notes", true).shortcut_of("ToggleNotes"))
            .child(a11y::disclosure("probe.disclose", "Friends", false))
            .child(
                // Two rows selected, one the cursor: only the cursor claims
                // the accessibility focus.
                a11y::list("probe.list", "Posts")
                    .track_focus(&self.focus)
                    .child(a11y::row(("probe.row", 10usize), "Gauge", true).in_set(0, 3))
                    .child(
                        a11y::row(("probe.row", 11usize), "Tide log", true)
                            .in_set(1, 3)
                            .keyboard_cursor(true),
                    )
                    .child(a11y::row(("probe.row", 12usize), "", false).in_set(2, 3)),
            )
            .child(a11y::heading("probe.heading", "Reading", 1))
            .child(a11y::dialog("probe.dialog", "Publish sheet"))
            .child(a11y::decorative().id("probe.ornament").child("❦"))
    }
}

#[cfg(debug_assertions)]
/// The tree, after switching accessibility on and drawing a frame.
fn tree(cx: &mut VisualTestContext) -> Value {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let json = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .expect("accessibility is on, so the window built a tree");
    serde_json::from_str(&json).expect("the tree is JSON")
}

#[cfg(debug_assertions)]
/// The key of the node an element with GPUI id `id` made (the tree names
/// it by the id's `Debug`, in debug builds).
fn key_of(t: &Value, id: impl Into<ElementId>) -> Option<String> {
    let id = format!("{:?}", id.into());
    t["nodes"]
        .as_object()
        .expect("nodes")
        .iter()
        .find(|(_, n)| n["element_id"].as_str() == Some(id.as_str()))
        .map(|(k, _)| k.clone())
}

#[cfg(debug_assertions)]
fn aria(t: &Value, id: impl Into<ElementId>) -> &Value {
    let id = id.into();
    let key = key_of(t, id.clone()).unwrap_or_else(|| panic!("no node for {id} in {t:#}"));
    &t["nodes"][key]["aria"]
}

#[cfg(debug_assertions)]
fn has_click(a: &Value) -> bool {
    a["on_action"]
        .as_array()
        .is_some_and(|v| v.iter().any(|x| x == "Click"))
}

#[cfg(debug_assertions)]
#[gpui_kit::test]
fn the_window_tree_holds_each_helper_as_built(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let presses = Rc::new(Cell::new(0));
    let p2 = presses.clone();
    let (_view, cx) = cx.add_window_view(move |_, cx| Probe {
        presses: p2,
        focus: cx.focus_handle(),
    });
    cx.run_until_parked();
    let t = tree(cx);

    let b = aria(&t, "probe.Publish");
    assert_eq!(b["role"], "Button");
    assert_eq!(b["label"], "Publish");
    assert_eq!(b["keyboard_shortcut"], spelled("⌘⏎", "Ctrl+Enter"));
    assert!(has_click(b), "a pressable button offers Click: {b}");

    let tg = aria(&t, "probe.toggle");
    assert_eq!(tg["role"], "Button");
    assert_eq!(tg["toggled"], "True");
    assert_eq!(tg["keyboard_shortcut"], spelled("⇧⌘N", "Ctrl+Shift+N"));
    let d = aria(&t, "probe.disclose");
    assert_eq!(d["role"], "DisclosureTriangle");
    assert_eq!(d["expanded"], false);
    assert_eq!(aria(&t, "probe.list")["role"], "ListBox");
    let r = aria(&t, ("probe.row", 11usize));
    assert_eq!(r["role"], "ListBoxOption");
    assert_eq!(r["selected"], true);
    assert_eq!(r["position_in_set"], 2);
    assert_eq!(r["size_of_set"], 3);
    assert_eq!(aria(&t, ("probe.row", 12usize))["label"], "Untitled");
    let h = aria(&t, "probe.heading");
    assert_eq!(h["role"], format!("{HEADING:?}"));
    assert_eq!(h["level"], 1);
    assert_eq!(aria(&t, "probe.dialog")["role"], "Dialog");
    // An id is not enough: without a role the ornament is not in the tree.
    assert!(key_of(&t, "probe.ornament").is_none());
    // The list doesn't hold the keyboard: nothing claims the focus.
    assert_eq!(t["active_descendant_focus"], Value::Null);

    // A screen reader's press on a node with no Click handler of its own is
    // a click at the node's centre (gpui-pre `Window::handle_a11y_action`);
    // a test can't send the AX action itself, so it sends that click.
    let at = cx.debug_bounds("probe-publish").expect("drawn").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(presses.get(), 1);
}

#[cfg(debug_assertions)]
#[gpui_kit::test]
fn the_focused_lists_cursor_row_is_the_accessibility_focus(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let focus = cx.update(|cx| cx.focus_handle());
    let f2 = focus.clone();
    let (_view, cx) = cx.add_window_view(move |_, _| Probe {
        presses: Rc::default(),
        focus: f2,
    });
    cx.update(|window, cx| window.focus(&focus, cx));
    cx.run_until_parked();
    // Two selected rows, one cursor: no "claimed by multiple nodes" panic.
    let t = tree(cx);
    assert_eq!(
        t["active_descendant_focus"].as_str(),
        key_of(&t, ("probe.row", 11usize)).as_deref(),
        "the cursor row, not the other selected one"
    );
}

/// Two rows: a lone small control, padded, and two padded controls side by
/// side whose grown boxes overlap. Each counts its clicks.
struct HitRows {
    clicks: [Rc<Cell<u32>>; 3],
}

const GLYPH_W: f32 = 10.;
const GLYPH_H: f32 = 16.;

fn glyph(sel: &'static str) -> gpui_kit::Div {
    div()
        .debug_selector(move || sel.into())
        .w(px(GLYPH_W))
        .h(px(GLYPH_H))
}

fn padded(
    id: &'static str,
    glyph_sel: &'static str,
    clicks: &Rc<Cell<u32>>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let c = clicks.clone();
    a11y::button(id, "Collapse")
        .child(glyph(glyph_sel))
        .min_hit_target(GLYPH_W, GLYPH_H)
        .on_click(move |_, _, _| c.set(c.get() + 1))
}

impl Render for HitRows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let [a, b, c] = &self.clicks;
        div()
            .p(px(40.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(40.))
            // Unpadded, for the layout to compare against.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(glyph("plain-left"))
                    .child(glyph("plain-glyph"))
                    .child(glyph("plain-right")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(glyph("padded-left"))
                    .child(
                        padded("hit.lone", "padded-glyph", a)
                            .debug_selector(|| "padded-mid".into()),
                    )
                    .child(glyph("padded-right")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(padded("hit.one", "pair-one", b))
                    .child(padded("hit.two", "pair-two", c)),
            )
    }
}

#[gpui_kit::test]
fn a_small_glyph_gets_a_twenty_point_target_and_nothing_moves(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let clicks: [Rc<Cell<u32>>; 3] = Default::default();
    let c2 = clicks.clone();
    let (_view, cx) = cx.add_window_view(move |_, _| HitRows { clicks: c2 });
    cx.run_until_parked();
    let mut at = |s: &'static str| cx.debug_bounds(s).unwrap_or_else(|| panic!("{s} drawn"));
    let [left, glyph, right] = ["plain-left", "plain-glyph", "plain-right"].map(&mut at);
    let [l2, glyph2, r2, mid2] =
        ["padded-left", "padded-glyph", "padded-right", "padded-mid"].map(&mut at);
    let [one, two] = ["pair-one", "pair-two"].map(&mut at);
    assert!(f32::from(mid2.size.width) >= a11y::MIN_HIT, "{mid2:?}");
    assert!(f32::from(mid2.size.height) >= a11y::MIN_HIT, "{mid2:?}");
    // What is drawn, and where its neighbours are, is unchanged: the same
    // sizes, at the same places relative to the row's first glyph.
    let rel = |b: gpui_kit::Bounds<gpui_kit::Pixels>, o: gpui_kit::Bounds<gpui_kit::Pixels>| {
        (b.origin - o.origin, b.size)
    };
    assert_eq!(rel(glyph2, l2), rel(glyph, left));
    assert_eq!(rel(r2, l2), rel(right, left));
    assert_eq!(
        mid2.center(),
        glyph2.center(),
        "the target is centred on it"
    );

    // A click in the grown margin, off the glyph, presses it once.
    let margin = point(glyph2.left() - px(3.), glyph2.center().y);
    cx.simulate_click(margin, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(clicks[0].get(), 1);
    // A click between two padded neighbours, where their boxes overlap,
    // presses exactly one of them.
    let between = point((one.right() + two.left()) / 2., one.center().y);
    cx.simulate_click(between, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(clicks[1].get() + clicks[2].get(), 1, "one press, not two");
}

/// The first slice (HIG 01:A2): the toolbar's buttons and the side tabs
/// are in the tree, named, pressable, with their keys, toggled state and
/// disabled reasons.
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn the_toolbar_and_side_tabs_are_named_in_the_tree(cx: &mut TestAppContext) {
    let (view, cx) = crate::a11y_support_tests::ax_main_window(cx);
    let buttons = view.read_with(cx, |v, cx| v.toolbar_buttons(cx));
    assert!(buttons.len() >= 8, "{buttons:?}");
    let t = tree(cx);
    assert_eq!(aria(&t, "toolbar.row")["role"], "Toolbar");
    for b in &buttons {
        let id = format!("toolbar.{}", b.action);
        let a = aria(&t, id.clone());
        assert_eq!(a["role"], "Button", "{id}");
        assert_eq!(a["label"], b.label, "{id}");
        assert_eq!(has_click(a), b.enabled(), "{id}: {a}");
        // A disabled button says why, and offers no press.
        assert_eq!(a["description"].as_str(), b.reason.as_deref(), "{id}");
        // A view's button is a toggle; the others aren't.
        let toggle = crate::app::toolbar::TOGGLES.contains(&b.action);
        assert_eq!(
            a["toggled"].as_str(),
            toggle.then_some(if b.active { "True" } else { "False" }),
            "{id}"
        );
    }
    let key = |action: &str| aria(&t, format!("toolbar.{action}"))["keyboard_shortcut"].clone();
    assert_eq!(key("Publish"), spelled("⌘⏎", "Ctrl+Enter"));
    assert_eq!(key("ViewSplit"), spelled("⌘2", "Ctrl+2"));
    assert_eq!(key("DeleteDraft"), spelled("⇧⌘⌫", "Ctrl+Shift+Backspace"));
    // Quick capture's key is the configurable hotkey, not a keymap row.
    assert_eq!(key("ShowCapture"), Value::Null);
    assert_eq!(aria(&t, "toolbar.ViewWrite")["toggled"], "True");

    let notes = aria(&t, "side.notes");
    assert_eq!(notes["role"], "Button");
    assert_eq!(notes["label"], "Notes");
    assert_eq!(notes["toggled"], "False");
    assert!(has_click(notes));
    assert_eq!(notes["keyboard_shortcut"], spelled("⇧⌘N", "Ctrl+Shift+N"));
    let nearby = aria(&t, "side.nearby");
    assert_eq!(nearby["label"], "Nearby");
    assert!(has_click(nearby));
    assert_eq!(nearby["keyboard_shortcut"], spelled("⌥⌘U", "Ctrl+Shift+U"));
}

/// A press where a screen reader's lands (the tab's centre) opens the
/// drawer, and the tab then reads as on.
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn a_press_on_a_side_tab_opens_its_drawer(cx: &mut TestAppContext) {
    let (_view, cx) = crate::a11y_support_tests::ax_main_window(cx);
    assert_eq!(aria(&tree(cx), "side.notes")["toggled"], "False");
    let at = crate::test_wait::still(cx, "side-tab-notes").center();
    cx.simulate_click(at, Modifiers::none());
    crate::test_wait::settle(cx);
    assert_eq!(aria(&tree(cx), "side.notes")["toggled"], "True");
}

/// The drawers' edges and the preview divider are splitters.
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn the_notes_drawers_edge_is_a_splitter(cx: &mut TestAppContext) {
    let (_view, cx) = crate::a11y_support_tests::ax_main_window(cx);
    let at = crate::test_wait::still(cx, "side-tab-notes").center();
    cx.simulate_click(at, Modifiers::none());
    crate::test_wait::settle(cx);
    let t = tree(cx);
    let key = t["nodes"]
        .as_object()
        .expect("nodes")
        .values()
        .find(|n| n["aria"]["label"] == "Resize the notes drawer")
        .unwrap_or_else(|| panic!("no notes edge in {t:#}"));
    assert_eq!(key["aria"]["role"], "Splitter");
    assert_eq!(key["aria"]["orientation"], "Vertical");
    // A press does what a double-click does (puts the default width back).
    assert!(has_click(&key["aria"]), "{key}");
}

// --- panels wave ---

#[test]
fn a_radio_is_a_toggled_radio_button_in_a_radio_group() {
    let on = a11y::radio("site.order-newest", "Newest first", true);
    assert_eq!(on.a11y_role(), Some(Role::RadioButton));
    let n = node_of(&on);
    assert_eq!(n.label(), Some("Newest first"));
    assert_eq!(n.author_id(), Some("site.order-newest"));
    assert_eq!(n.toggled(), Some(accesskit::Toggled::True));
    let off = node_of(&a11y::radio("site.order-oldest", "Oldest first", false));
    assert_eq!(off.toggled(), Some(accesskit::Toggled::False));
    let g = a11y::radio_group("site.order", "Order of your home page");
    assert_eq!(g.a11y_role(), Some(Role::RadioGroup));
    assert_eq!(node_of(&g).label(), Some("Order of your home page"));
}

#[cfg(debug_assertions)]
/// Two fields: an API key (masked) and a plain one, both named by
/// `a11y::text_field`.
struct Fields {
    key: Entity<gpui_kit::base::input::InputState>,
    plain: Entity<gpui_kit::base::input::InputState>,
}

#[cfg(debug_assertions)]
impl Render for Fields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(gpui_kit::base::input::Input::new(&self.key))
            .child(gpui_kit::base::input::Input::new(&self.plain))
    }
}

/// HIG 01:A5: a field is named, with its placeholder; a masked one (a key,
/// a token) never gives its value, not even once it's shown in the clear.
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn a_masked_field_is_named_and_never_gives_its_value(cx: &mut TestAppContext) {
    use crate::a11y_support_tests::{ax_tree, ax_with_role};
    use gpui_kit::AppContext as _;
    use gpui_kit::base::input::InputState;
    const SECRET: &str = "sk-test-0000aaaa1111";
    cx.update(gpui_kit::init);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let key = cx.new(|cx| {
            let mut s = InputState::new(window, cx)
                .masked(true)
                .placeholder("sk-ant-…");
            a11y::text_field(&mut s, "x.key", "API key");
            s
        });
        let plain = cx.new(|cx| {
            let mut s = InputState::new(window, cx);
            a11y::text_field(&mut s, "x.name", "Display name");
            s
        });
        Fields { key, plain }
    });
    view.update_in(cx, |f, window, cx| {
        f.key.update(cx, |s, cx| s.set_value(SECRET, window, cx));
        f.plain
            .update(cx, |s, cx| s.set_value("Lin Okafor", window, cx));
    });
    let field = |t: &Value, label: &str| -> Value {
        ax_with_role(t, "TextInput")
            .into_iter()
            .find(|(_, a)| a["label"] == label)
            .map(|(_, a)| a.clone())
            .unwrap_or_else(|| panic!("no field {label:?} in {t:#}"))
    };
    let t = ax_tree(cx);
    assert_eq!(field(&t, "API key")["placeholder"], "sk-ant-…");
    // The check isn't vacuous: a plain field does give its value.
    assert!(t.to_string().contains("Lin Okafor"), "{t:#}");
    assert!(!t.to_string().contains(SECRET), "the key leaked: {t:#}");
    // Shown in the clear on screen, it still isn't read out.
    view.update_in(cx, |f, window, cx| {
        f.key.update(cx, |s, cx| s.toggle_masked(window, cx))
    });
    let t = ax_tree(cx);
    let _ = field(&t, "API key");
    assert!(!t.to_string().contains(SECRET), "the key leaked: {t:#}");
}

/// Two lines of text controls and a narrow one, plain or grown.
struct Grown(bool);

impl Render for Grown {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use crate::a11y::GrowHit as _;
        use crate::type_scale::{TextSize, UiText as _};
        use gpui_kit::prelude::FluentBuilder as _;
        let on = self.0;
        div()
            .flex()
            .flex_col()
            .items_start()
            .p(px(30.))
            .gap(px(6.))
            .ui_text(TextSize::Label)
            .child(
                a11y::link("grown.tall", "Open the post")
                    .debug_selector(|| "grown-tall".into())
                    .when(on, |d| d.hit_tall(18.5))
                    .child(div().debug_selector(|| "grown-words".into()).child("Open")),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(
                        a11y::link("grown.slop", "3 days ago")
                            .debug_selector(|| "grown-slop".into())
                            .when(on, |d| d.hit_slop(5., 18.5))
                            .child(div().debug_selector(|| "grown-date".into()).child("3d")),
                    )
                    .child(div().debug_selector(|| "grown-next".into()).child("thread")),
            )
    }
}

/// HIG 03:M-C: `hit_tall` and `hit_slop` bring a line of text to 20 pt
/// each way, and neither its words nor its neighbours move.
#[gpui_kit::test]
fn growing_a_text_control_moves_nothing(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (view, cx) = cx.add_window_view(|_, _| Grown(false));
    cx.run_until_parked();
    const STAY: [&str; 3] = ["grown-words", "grown-date", "grown-next"];
    let before = STAY.map(|s| cx.debug_bounds(s).expect("drawn"));
    let plain = cx.debug_bounds("grown-slop").expect("drawn").size;
    assert!(
        plain.width < px(20.) && plain.height < px(20.),
        "the plain one is too small to start with: {plain:?}"
    );
    view.update(cx, |v, cx| {
        v.0 = true;
        cx.notify();
    });
    cx.run_until_parked();
    for s in ["grown-tall", "grown-slop"] {
        let b = cx.debug_bounds(s).expect("drawn").size;
        assert!(b.width >= px(20.) && b.height >= px(20.), "{s}: {b:?}");
    }
    assert_eq!(STAY.map(|s| cx.debug_bounds(s).expect("drawn")), before);
}
