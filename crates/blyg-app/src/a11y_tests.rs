//! HIG plan 01:A1: the `a11y` helpers give each control the role, name,
//! state, key and AX identifier a screen reader reads, and 01:A13's hit
//! area grows a glyph's click box without moving anything.
//!
//! Two ways in: the node a built element writes (`Element::write_a11y_info`,
//! no window: the only place the AX identifier shows), and the tree a test
//! window builds once accessibility is switched on
//! (`simulate_accessibility_activation`, then `debug_a11y_tree_json`), which
//! is what VoiceOver would be sent.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{
    Context, Element, ElementId, Entity, InteractiveElement, IntoElement, Modifiers, ParentElement,
    Render, Role, StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window,
    accesskit, div, px, size,
};
use serde_json::Value;

use crate::a11y::{self, A11y, HitTarget};
use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::platform_text::{Platform, spelled_as};
use crate::prefs::Prefs;

/// The AccessKit node `el` writes, as the window would build it.
fn node_of<E: Element>(el: &E) -> accesskit::Node {
    let mut node = accesskit::Node::new(el.a11y_role().unwrap_or(Role::Unknown));
    el.write_a11y_info(&mut node);
    node
}

#[test]
fn button_has_its_role_name_and_ax_identifier() {
    let el = a11y::button("split-close", "Close the split");
    assert_eq!(el.a11y_role(), Some(Role::Button));
    let n = node_of(&el);
    assert_eq!(n.label(), Some("Close the split"));
    assert_eq!(n.author_id(), Some("split-close"));
    assert_eq!(n.keyboard_shortcut(), None);
    // No handler yet, so nothing to press: GPUI adds Click with on_click.
    assert!(!n.supports_action(accesskit::Action::Click));
    let n = node_of(&a11y::button("b", "Go").on_click(|_, _, _| {}));
    assert!(n.supports_action(accesskit::Action::Click));
}

#[test]
fn an_element_id_with_a_number_is_its_ax_identifier_too() {
    let n = node_of(&a11y::button(("post", 3usize), "Open"));
    assert_eq!(n.author_id(), Some("post-3"));
}

#[test]
fn icon_button_says_its_key_as_each_platform_spells_it() {
    let keys = |action: &str| {
        node_of(&a11y::icon_button("toolbar.x", "X", action))
            .keyboard_shortcut()
            .map(str::to_string)
    };
    spelled_as(Platform::Mac, || {
        assert_eq!(
            keys("ToggleNotes"),
            Some(crate::keymap::mac_glyphs("cmd-shift-n"))
        );
        assert_eq!(
            keys("DiscardChanges"),
            crate::keymap::action_glyphs("DiscardChanges")
        );
    });
    spelled_as(Platform::Windows, || {
        assert_eq!(keys("ToggleNotes").as_deref(), Some("Ctrl+Shift+N"));
        // No key on Windows (`keymap::WINDOWS_KEYLESS`): it says none.
        assert_eq!(keys("DiscardChanges"), None);
    });
    // An action with no row says none, and keeps its name.
    let n = node_of(&a11y::icon_button("toolbar.y", "Y", "NoSuchAction"));
    assert_eq!(n.keyboard_shortcut(), None);
    assert_eq!(n.label(), Some("Y"));
    assert_eq!(n.role(), Role::Button);
}

#[test]
fn toggle_and_disclosure_carry_their_state() {
    let on = node_of(&a11y::toggle("t", "Notes", true));
    assert_eq!(on.role(), Role::Button);
    assert_eq!(on.toggled(), Some(accesskit::Toggled::True));
    let off = node_of(&a11y::toggle("t", "Notes", false));
    assert_eq!(off.toggled(), Some(accesskit::Toggled::False));

    let open = node_of(&a11y::disclosure("d", "Friends", true));
    assert_eq!(open.role(), Role::DisclosureTriangle);
    assert_eq!(open.is_expanded(), Some(true));
    assert_eq!(open.label(), Some("Friends"));
    let shut = node_of(&a11y::disclosure("d", "Friends", false));
    assert_eq!(shut.is_expanded(), Some(false));
}

#[test]
fn list_rows_say_selected_and_where_they_are() {
    let l = node_of(&a11y::list("posts", "Posts"));
    assert_eq!(l.role(), Role::ListBox);
    assert_eq!(l.label(), Some("Posts"));
    // Index 2 of 20 is "3 of 20".
    let r = node_of(&a11y::row(("post", 2usize), "Tide log", true, 2, 20));
    assert_eq!(r.role(), Role::ListBoxOption);
    assert_eq!(r.is_selected(), Some(true));
    assert_eq!(r.position_in_set(), Some(3));
    assert_eq!(r.size_of_set(), Some(20));
    let r = node_of(&a11y::row(("post", 0usize), "Gauge", false, 0, 20));
    assert_eq!(r.is_selected(), Some(false));
    assert_eq!(r.position_in_set(), Some(1));
}

#[test]
fn heading_and_dialog_are_named() {
    let h = node_of(&a11y::heading("h", "Reading", 2));
    assert_eq!(h.role(), Role::Heading);
    assert_eq!(h.label(), Some("Reading"));
    assert_eq!(h.level(), Some(2));
    let d = node_of(&a11y::dialog("publish-sheet", "Publish"));
    assert_eq!(d.role(), Role::Dialog);
    assert_eq!(d.label(), Some("Publish"));
    assert_eq!(d.author_id(), Some("publish-sheet"));
}

#[test]
fn decorative_is_left_out_of_the_tree() {
    // No id and no role: GPUI emits no node for it.
    let d = a11y::decorative().child("❦");
    assert_eq!(d.a11y_role(), None);
    assert_eq!(Element::id(&d), None);
}

#[test]
#[should_panic(expected = "names nothing")]
fn a_glyph_is_no_name() {
    let _ = a11y::button("x", "×");
}

#[test]
#[should_panic(expected = "names nothing")]
fn an_empty_name_is_no_name() {
    let _ = a11y::toggle("x", "  ", false);
}

/// One of each helper, a decorative ornament, and a pressable icon button.
struct Probe {
    presses: Rc<Cell<u32>>,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let presses = self.presses.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .child(
                a11y::icon_button("probe.Publish", "Publish", "Publish")
                    .debug_selector(|| "probe-publish".into())
                    .w(px(60.))
                    .h(px(22.))
                    .on_click(move |_, _, _| presses.set(presses.get() + 1)),
            )
            .child(a11y::toggle("probe-toggle", "Notes", true).shortcut_of("ToggleNotes"))
            .child(a11y::disclosure("probe-disclose", "Friends", false))
            .child(
                a11y::list("probe-list", "Posts")
                    .child(a11y::row(("probe-row", 0usize), "Gauge", false, 0, 2))
                    .child(a11y::row(("probe-row", 1usize), "Tide log", true, 1, 2)),
            )
            .child(a11y::heading("probe-heading", "Reading", 1))
            .child(a11y::dialog("probe-dialog", "Publish sheet"))
            .child(a11y::decorative().id("probe-ornament").child("❦"))
    }
}

/// The tree's nodes, after switching accessibility on and drawing a frame.
fn tree(cx: &mut VisualTestContext) -> Vec<Value> {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let json = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .expect("accessibility is on, so the window built a tree");
    let v: Value = serde_json::from_str(&json).expect("the tree is JSON");
    v["nodes"]
        .as_object()
        .expect("nodes")
        .values()
        .cloned()
        .collect()
}

/// The node an element with GPUI id `id` made (the tree names it by the
/// id's `Debug`, in debug builds).
fn by_id(nodes: &[Value], id: impl Into<ElementId>) -> Option<&Value> {
    let id = format!("{:?}", id.into());
    nodes
        .iter()
        .find(|n| n["element_id"].as_str() == Some(id.as_str()))
}

fn aria(nodes: &[Value], id: impl Into<ElementId>) -> &Value {
    let id = id.into();
    &by_id(nodes, id.clone()).unwrap_or_else(|| panic!("no node for {id} in {nodes:#?}"))["aria"]
}

#[gpui_kit::test]
fn the_window_tree_holds_each_helper_as_built(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let presses = Rc::new(Cell::new(0));
    let p2 = presses.clone();
    let (_view, cx) = cx.add_window_view(move |_, _| Probe { presses: p2 });
    cx.run_until_parked();
    let nodes = tree(cx);

    let b = aria(&nodes, "probe.Publish");
    assert_eq!(b["role"], "Button");
    assert_eq!(b["label"], "Publish");
    assert_eq!(
        b["keyboard_shortcut"].as_str().map(str::to_string),
        a11y::shortcut("Publish")
    );
    assert!(
        b["on_action"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x == "Click")),
        "a pressable button offers Click: {b}"
    );

    let t = aria(&nodes, "probe-toggle");
    assert_eq!(t["role"], "Button");
    assert_eq!(t["toggled"], "True");
    assert_eq!(
        t["keyboard_shortcut"].as_str().map(str::to_string),
        crate::keymap::action_glyphs("ToggleNotes")
    );
    let d = aria(&nodes, "probe-disclose");
    assert_eq!(d["role"], "DisclosureTriangle");
    assert_eq!(d["expanded"], false);
    assert_eq!(aria(&nodes, "probe-list")["role"], "ListBox");
    let r = aria(&nodes, ("probe-row", 1usize));
    assert_eq!(r["role"], "ListBoxOption");
    assert_eq!(r["selected"], true);
    assert_eq!(r["position_in_set"], 2);
    assert_eq!(r["size_of_set"], 2);
    let h = aria(&nodes, "probe-heading");
    assert_eq!(h["role"], "Heading");
    assert_eq!(h["level"], 1);
    assert_eq!(aria(&nodes, "probe-dialog")["role"], "Dialog");
    // An id is not enough: without a role the ornament is not in the tree.
    assert!(by_id(&nodes, "probe-ornament").is_none());

    // A screen reader's press on a node with no Click handler of its own is
    // a click at the node's centre (gpui-pre `Window::handle_a11y_action`);
    // a test can't send the AX action itself, so it sends that click.
    let at = cx.debug_bounds("probe-publish").expect("drawn").center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(presses.get(), 1);
}

/// Two rows of three glyphs; the middle one is a small control, padded in
/// the second row only.
struct HitRows;

fn hit_row(prefix: &'static str, padded: bool) -> gpui_kit::Div {
    let sel = |name: &str| -> &'static str { format!("{prefix}-{name}").leak() };
    let glyph = |s: &'static str| div().debug_selector(move || s.into()).w(px(10.)).h(px(16.));
    let middle = a11y::button(sel("mid"), "Collapse").child(glyph(sel("glyph")));
    let middle = if padded {
        middle.min_hit_target(10., 16.)
    } else {
        middle.w(px(10.)).h(px(16.))
    };
    let mid = sel("mid");
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(glyph(sel("left")))
        .child(middle.debug_selector(move || mid.into()))
        .child(glyph(sel("right")))
}

impl Render for HitRows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(40.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(40.))
            .child(hit_row("plain", false))
            .child(hit_row("padded", true))
    }
}

#[gpui_kit::test]
fn a_small_glyph_gets_a_twenty_point_target_and_nothing_moves(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (_view, cx) = cx.add_window_view(|_, _| HitRows);
    cx.run_until_parked();
    let mut at = |s: String| {
        let s: &'static str = s.leak();
        cx.debug_bounds(s).unwrap_or_else(|| panic!("{s} drawn"))
    };
    let [left, mid, glyph, right] =
        ["left", "mid", "glyph", "right"].map(|n| at(format!("plain-{n}")));
    let [l2, mid2, glyph2, r2] =
        ["left", "mid", "glyph", "right"].map(|n| at(format!("padded-{n}")));
    assert!(
        f32::from(mid.size.width) < a11y::MIN_HIT,
        "too small before"
    );
    assert!(f32::from(mid2.size.width) >= a11y::MIN_HIT, "{mid2:?}");
    assert!(f32::from(mid2.size.height) >= a11y::MIN_HIT, "{mid2:?}");
    // What is drawn, and where its neighbours are, is unchanged: the same
    // sizes, at the same places relative to the row's first glyph.
    let rel = |b: gpui_kit::Bounds<gpui_kit::Pixels>, o: gpui_kit::Bounds<gpui_kit::Pixels>| {
        (b.origin - o.origin, b.size)
    };
    assert_eq!(rel(glyph2, l2), rel(glyph, left));
    assert_eq!(rel(r2, l2), rel(right, left));
    assert_eq!(l2.size, left.size);
    assert_eq!(
        mid2.center(),
        glyph2.center(),
        "the target is centred on it"
    );
}

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn main_window(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(CONNECTED),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
    });
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let backend: Arc<dyn Backend> = fake.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(
            backend,
            Some(fake),
            prefs,
            std::time::Instant::now(),
            window,
            cx,
        )
    });
    // Wide enough that the toolbar draws every button.
    cx.simulate_resize(size(px(1600.), px(1000.)));
    crate::test_wait::settle(cx);
    (view, cx)
}

/// The first slice (HIG 01:A2): the toolbar's buttons and the side tabs
/// are in the tree, named, with their keys and AX identifiers.
#[gpui_kit::test]
fn the_toolbar_and_side_tabs_are_named_in_the_tree(cx: &mut TestAppContext) {
    let (view, cx) = main_window(cx);
    let buttons = view.read_with(cx, |v, cx| v.toolbar_buttons(cx));
    assert!(buttons.len() >= 8, "{buttons:?}");
    let nodes = tree(cx);
    for b in &buttons {
        let id = format!("toolbar.{}", b.action);
        let a = aria(&nodes, id.clone());
        assert_eq!(a["role"], "Button", "{id}");
        assert_eq!(a["label"], b.label, "{id}");
        assert_eq!(
            a["keyboard_shortcut"].as_str().map(str::to_string),
            a11y::shortcut(b.action),
            "{id}"
        );
        // A disabled button says why (GPUI has no disabled flag yet).
        assert_eq!(
            a["description"].as_str(),
            b.reason.as_deref(),
            "{id}'s description is its disabled reason"
        );
    }
    let notes = aria(&nodes, "side-tab-notes");
    assert_eq!(notes["role"], "Button");
    assert_eq!(notes["label"], "Notes");
    assert_eq!(notes["toggled"], "False");
    assert_eq!(
        notes["keyboard_shortcut"].as_str().map(str::to_string),
        crate::keymap::action_glyphs("ToggleNotes")
    );
    let nearby = aria(&nodes, "side-tab-nearby");
    assert_eq!(nearby["label"], "Nearby");
    assert_eq!(
        nearby["keyboard_shortcut"].as_str().map(str::to_string),
        crate::keymap::action_glyphs("ToggleNearby")
    );
}

/// The toolbar's buttons still answer a click where a screen reader's
/// press lands (their centre), and the side tab opens its drawer.
#[gpui_kit::test]
fn a_press_on_a_side_tab_opens_its_drawer(cx: &mut TestAppContext) {
    let (_view, cx) = main_window(cx);
    assert_eq!(aria(&tree(cx), "side-tab-notes")["toggled"], "False");
    let at = crate::test_wait::still(cx, "side-tab-notes").center();
    cx.simulate_click(at, Modifiers::none());
    crate::test_wait::settle(cx);
    let nodes = tree(cx);
    assert_eq!(aria(&nodes, "side-tab-notes")["toggled"], "True");
}
