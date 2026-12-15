//! HIG oracle 01 O8, keyboard reachability (HIG 01:A9, R8, R9).
//!
//! The law (HIG *keyboards* › Best practices, "Support Full Keyboard
//! Access"; *focus-and-selection* › Best practices): from launch, Tab and
//! Shift-Tab reach every pane's primary focus target and come back round,
//! on the Posts screen (the omnibar, the Posts list, the editor) and on the
//! Reading screen (the sources pane, the reading list, the open post). The
//! editor keeps Tab for itself (a literal tab), so the walk leaves it with
//! ⌃Tab and ⌃⇧Tab, the Mac's way out of a text view, which Windows reads
//! alike. A sheet keeps Tab inside itself.
//!
//! Where the focus is, is read as a screen reader reads it: the node the
//! accessibility tree names as focused (`gpui_focus`), at the target's node
//! or under it (`has_observed_focus`). The tree names a node's element only
//! in debug builds, so this is left out of a `--release` run.
//!
//! Red before A9: Tab moved nothing (no binding took it outside the
//! editor), so the walk never left the omnibar, the reading body or the
//! Connect sheet's first field.

#![cfg(debug_assertions)]

use gpui_kit::{Entity, Focusable as _, TestAppContext, VisualTestContext};
use serde_json::Value;

use crate::a11y_support_tests::*;
use crate::app::MainView;
use crate::app::reading::stream_vm::ReadMode;
use crate::fake::{FakeBackend, Timing};
use crate::test_wait::settle;

/// A pane's primary focus target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Omnibar,
    PostsList,
    Editor,
    Sources,
    ReadingList,
    ReadingPost,
    /// The whole reading screen (a fallback, never a pane's stop).
    ReadingBody,
}

const POSTS: &[Target] = &[Target::Omnibar, Target::PostsList, Target::Editor];
const READING: &[Target] = &[Target::Sources, Target::ReadingList, Target::ReadingPost];

impl Target {
    /// The node the target makes in the accessibility tree.
    fn key(self, t: &Value) -> Option<String> {
        let named = |role: &str, label: &str| {
            ax_with_role(t, role)
                .into_iter()
                .find(|(_, a)| a["label"] == label)
                .map(|(k, _)| k.to_string())
        };
        match self {
            Target::Omnibar => named("TextInput", "Search or start writing"),
            Target::Editor => named("MultilineTextInput", "Post"),
            Target::PostsList => ax_key(t, "posts.list"),
            Target::Sources => ax_key(t, "sources.tree"),
            Target::ReadingList => ax_key(t, "reading.list-pane"),
            Target::ReadingPost => ax_key(t, "reading.post-pane"),
            Target::ReadingBody => ax_key(t, "reading.body"),
        }
    }
}

/// Whether the tree's keyboard focus is at `target`'s node or inside it.
pub(crate) fn has_observed_focus(t: &Value, target: Target) -> bool {
    let Some(focus) = t["gpui_focus"].as_str() else {
        return false;
    };
    let Some(key) = target.key(t) else {
        return false;
    };
    // (The body holds every pane: only the body itself is the body.)
    key == focus
        || (target != Target::ReadingBody && ax_descendants(t, &key).iter().any(|k| k == focus))
}

/// Which of `targets` has the focus now.
fn focused(cx: &mut VisualTestContext, targets: &[Target]) -> Option<Target> {
    let t = ax_tree(cx);
    targets.iter().copied().find(|&x| has_observed_focus(&t, x))
}

/// Presses Tab (or Shift-Tab) `presses` times, ⌃Tab (⌃⇧Tab) while the
/// editor has the keys, and says which target had the focus after each.
fn walk(
    cx: &mut VisualTestContext,
    forward: bool,
    targets: &[Target],
    presses: usize,
) -> Vec<Option<Target>> {
    let mut seen = Vec::new();
    for _ in 0..presses {
        let in_editor = focused(cx, targets) == Some(Target::Editor);
        let key = match (forward, in_editor) {
            (true, false) => "tab",
            (true, true) => "ctrl-tab",
            (false, false) => "shift-tab",
            (false, true) => "ctrl-shift-tab",
        };
        cx.simulate_keystrokes(key);
        settle(cx);
        seen.push(focused(cx, targets));
    }
    seen
}

/// Every target is reached, and the walk comes back to where it began
/// after reaching the others.
fn assert_round(seen: &[Option<Target>], start: Target, targets: &[Target], what: &str) {
    for t in targets {
        assert!(
            seen.contains(&Some(*t)),
            "{what}: never reached {t:?}: {seen:?}"
        );
    }
    // Where the last of the others was first reached.
    let others_by = targets
        .iter()
        .filter(|t| **t != start)
        .filter_map(|t| seen.iter().position(|s| *s == Some(*t)))
        .max()
        .unwrap_or(0);
    assert!(
        seen.iter().skip(others_by + 1).any(|s| *s == Some(start)),
        "{what}: never came back round to {start:?}: {seen:?}"
    );
}

fn reading_window(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    let (view, cx) = ax_main_window_with(
        cx,
        FakeBackend::with_timing(Timing::instant()).chronological(),
    );
    view.update_in(cx, |v, window, cx| {
        v.reading.sources_open = true;
        v.set_read_mode(ReadMode::Reader, window, cx)
    });
    settle(cx);
    view.update_in(cx, |v, window, cx| {
        use crate::app::reading::View;
        if v.reading.view != View::Reading {
            v.show_view(View::Reading, window, cx);
        }
    });
    settle(cx);
    // A post open in the reading pane, as after reading one.
    view.update_in(cx, |v, window, cx| {
        let key = v
            .reading
            .shown_rows()
            .next()
            .map(crate::app::reading::vm::key)
            .expect("a post to read");
        v.open_reading(key, window, cx);
        window.focus(&v.reading.focus, cx);
    });
    settle(cx);
    assert!(
        view.read_with(cx, |v, _| v.reading.opened.is_some()),
        "a post is open"
    );
    (view, cx)
}

/// O8, the Posts screen: from launch (the omnibar has the keys), Tab goes
/// round the omnibar, the list and the editor, and Shift-Tab goes back.
#[gpui_kit::test]
fn tab_and_shift_tab_reach_every_pane_of_the_posts_screen(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    assert_eq!(focused(cx, POSTS), Some(Target::Omnibar), "launch");
    let seen = walk(cx, true, POSTS, 7);
    assert_round(&seen, Target::Omnibar, POSTS, "Tab");
    let seen = walk(cx, false, POSTS, 7);
    assert_round(&seen, Target::Omnibar, POSTS, "Shift-Tab");
}

/// O8, the Reading screen: Tab goes round the sources, the list and the
/// open post, and Shift-Tab goes back.
#[gpui_kit::test]
fn tab_and_shift_tab_reach_every_pane_of_the_reader(cx: &mut TestAppContext) {
    let (_view, cx) = reading_window(cx);
    let seen = walk(cx, true, READING, 9);
    // (The compose box is a stop too, between the post and the sources.)
    let start = *seen.iter().flatten().next().expect("Tab lands on a pane");
    assert_round(&seen, start, READING, "Tab");
    let seen = walk(cx, false, READING, 9);
    let start = *seen
        .iter()
        .flatten()
        .next()
        .expect("Shift-Tab lands on a pane");
    assert_round(&seen, start, READING, "Shift-Tab");
}

/// The editor keeps Tab (a tab in the text) and ⇧Tab; ⌃Tab leaves it.
#[gpui_kit::test]
fn the_editor_keeps_tab_and_control_tab_leaves_it(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    view.update_in(cx, |v, window, cx| {
        v.editor.update(cx, |s, cx| {
            s.set_value("word", window, cx);
            s.focus(window, cx);
        })
    });
    settle(cx);
    let before = view.read_with(cx, |v, cx| v.editor.read(cx).value().to_string());
    cx.simulate_keystrokes("tab");
    settle(cx);
    assert_eq!(focused(cx, POSTS), Some(Target::Editor), "Tab stays");
    let after = view.read_with(cx, |v, cx| v.editor.read(cx).value().to_string());
    assert_ne!(before, after, "Tab is typed into the post");
    cx.simulate_keystrokes("ctrl-tab");
    settle(cx);
    let now = focused(cx, POSTS);
    assert!(
        now.is_some() && now != Some(Target::Editor),
        "⌃Tab leaves the editor for another pane: {now:?}"
    );
}

/// A sheet keeps Tab inside itself: the Connect sheet's two fields (by
/// API token) take turns, and the omnibar behind it is never reached.
#[gpui_kit::test]
fn a_sheet_keeps_tab_inside_itself(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    view.update_in(cx, |v, window, cx| {
        v.open_connect(window, cx);
        // An API token: the address and the token, two fields.
        if let Some(s) = v.sheet.get_mut::<crate::app::ConnectSheet>() {
            s.way = crate::app::ConnectWay::Token;
        }
    });
    settle(cx);
    let field = |cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            let s = v
                .sheet
                .get::<crate::app::ConnectSheet>()
                .expect("the Connect sheet is open");
            if s.url.read(cx).focus_handle(cx).is_focused(window) {
                "url"
            } else if s.token.read(cx).focus_handle(cx).is_focused(window) {
                "token"
            } else {
                "elsewhere"
            }
        })
    };
    let mut seen = vec![field(cx)];
    for key in ["tab", "tab", "tab", "shift-tab", "shift-tab"] {
        cx.simulate_keystrokes(key);
        settle(cx);
        let t = ax_tree(cx);
        let dialog = ax_key(&t, "sheet.dialog").expect("the sheet is a dialog");
        let focus = t["gpui_focus"].as_str().unwrap_or_default().to_string();
        assert!(
            ax_descendants(&t, &dialog).contains(&focus),
            "{key} kept the focus in the sheet"
        );
        seen.push(field(cx));
    }
    assert!(seen.contains(&"url") && seen.contains(&"token"), "{seen:?}");
    assert!(!seen.contains(&"elsewhere"), "{seen:?}");
}

// ---------------------------------------------------------------- review fixes

/// The window in front, as the user's is (a test window starts in the
/// background: no focus events, no ring).
fn activate(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.activate_window());
    settle(cx);
    assert!(cx.update(|window, _| window.is_window_active()), "in front");
}

/// Presses Tab (⌃Tab out of the editor) until `target` has the focus.
fn tab_to(cx: &mut VisualTestContext, targets: &[Target], target: Target) {
    for _ in 0..12 {
        if focused(cx, targets) == Some(target) {
            return;
        }
        walk(cx, true, targets, 1);
    }
    panic!("Tab never reached {target:?}");
}

/// The tree the window last drew, without asking for another frame (as
/// [`ax_tree`] does): what a screen reader has if nothing else redraws.
fn ax_tree_as_drawn(cx: &mut VisualTestContext) -> Value {
    let json = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .expect("accessibility is on");
    serde_json::from_str(&json).expect("the tree is JSON")
}

/// The keys went to `to`, in a frame the app itself drew.
fn assert_keys_at(cx: &mut VisualTestContext, to: Target, what: &str) {
    let t = ax_tree_as_drawn(cx);
    assert!(
        has_observed_focus(&t, to),
        "{what}: drawn with the focus on {}, not {to:?}",
        t["gpui_focus"]
    );
}

/// The keys went to the omnibar, the only stop the window has left (no
/// editor drawn, so Tab has nowhere to go): what is typed lands in it.
fn assert_omnibar_alone_works(view: &Entity<MainView>, cx: &mut VisualTestContext, what: &str) {
    assert_keys_at(cx, Target::Omnibar, what);
    view.update_in(cx, |v, window, cx| {
        let editor = v.editor.read(cx).focus_handle(cx);
        assert!(!editor.is_rendered(window), "{what}: an editor is drawn");
    });
    cx.simulate_keystrokes("tab");
    settle(cx);
    assert_keys_at(cx, Target::Omnibar, what);
    cx.simulate_input("zq");
    settle(cx);
    let typed = view.read_with(cx, |v, cx| v.omni.read(cx).value().to_string());
    assert!(typed.ends_with("zq"), "{what}: typed into {typed:?}");
}

/// The keys went to `to` ([`assert_keys_at`]), and Tab (a `Main` binding,
/// under the root) still moves them.
fn assert_keys_work(cx: &mut VisualTestContext, to: Target, what: &str) {
    assert_keys_at(cx, to, what);
    // (The handles: the tree's keys count its nodes, so one node's can be
    // another's in the next frame.)
    let before = cx.update(|window, cx| window.focused(cx));
    cx.simulate_keystrokes(if to == Target::Editor {
        "ctrl-tab"
    } else {
        "tab"
    });
    settle(cx);
    let after = cx.update(|window, cx| window.focused(cx).filter(|f| f.is_rendered(window)));
    assert!(
        after.is_some(),
        "{what}: after Tab nothing drawn has the focus"
    );
    assert_ne!(after, before, "{what}: Tab went nowhere");
}

/// B1: ⌥⌘S hides the sources pane that had the keys.
#[gpui_kit::test]
fn hiding_the_sources_pane_that_has_the_keys_hands_them_on(cx: &mut TestAppContext) {
    let (_view, cx) = reading_window(cx);
    tab_to(cx, READING, Target::Sources);
    ax_run(cx, "ToggleSources");
    assert!(
        ax_key(&ax_tree_as_drawn(cx), "sources.tree").is_none(),
        "hidden"
    );
    assert_keys_work(cx, Target::ReadingList, "⌥⌘S");
}

/// B1: Full Editor hides the Posts list that had the keys; the open post's
/// editor takes them.
#[gpui_kit::test]
fn the_full_editor_hides_the_list_that_has_the_keys_and_hands_them_on(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    tab_to(cx, POSTS, Target::PostsList);
    assert!(
        view.read_with(cx, |v, _| v.current.is_some()),
        "a post is open"
    );
    ax_run(cx, "ViewStudio");
    assert!(
        ax_key(&ax_tree_as_drawn(cx), "posts.list").is_none(),
        "hidden"
    );
    assert_keys_work(cx, Target::Editor, "Full Editor");
}

/// B1: Focus mode with no post open hides the list that had the keys.
#[gpui_kit::test]
fn focus_mode_with_no_post_hides_the_list_and_hands_the_keys_on(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    tab_to(cx, POSTS, Target::PostsList);
    view.update(cx, |v, _| v.current = None);
    ax_run(cx, "ToggleFocus");
    assert!(
        ax_key(&ax_tree_as_drawn(cx), "posts.list").is_none(),
        "hidden"
    );
    assert_keys_work(cx, Target::Omnibar, "⌥⌘F with no post");
}

/// B1: a window too narrow for the Posts list.
#[gpui_kit::test]
fn a_narrow_window_hides_the_posts_list_and_hands_the_keys_on(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    tab_to(cx, POSTS, Target::PostsList);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(420.), gpui_kit::px(700.)));
    settle(cx);
    assert!(
        ax_key(&ax_tree_as_drawn(cx), "posts.list").is_none(),
        "hidden"
    );
    assert_keys_work(cx, Target::Editor, "narrow Posts");
}

/// B1: a window too narrow for the Reader's list beside the open post.
#[gpui_kit::test]
fn a_narrow_window_hides_the_reading_list_and_hands_the_keys_on(cx: &mut TestAppContext) {
    let (_view, cx) = reading_window(cx);
    tab_to(cx, READING, Target::ReadingList);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(640.), gpui_kit::px(700.)));
    settle(cx);
    assert!(
        ax_key(&ax_tree_as_drawn(cx), "reading.list-pane").is_none(),
        "hidden"
    );
    assert_keys_work(cx, Target::ReadingBody, "narrow Reader");
}

/// B1: the Posts list empties under the focus (a search matching nothing).
#[gpui_kit::test]
fn a_list_emptied_under_the_focus_hands_the_keys_on(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    tab_to(cx, POSTS, Target::PostsList);
    view.update_in(cx, |v, window, cx| {
        v.set_query_text("zqxj nothing matches this", window, cx)
    });
    settle(cx);
    assert!(
        ax_key(&ax_tree_as_drawn(cx), "posts.list").is_none(),
        "empty"
    );
    assert_keys_work(cx, Target::Omnibar, "emptied list");
}

/// B2: ←/→ move the keys with the pane, so the ring and the screen
/// reader's cursor are where the keys act.
#[gpui_kit::test]
fn the_arrows_move_the_keys_with_the_readers_pane(cx: &mut TestAppContext) {
    use crate::app::reading::sources_vm::Pane;
    let (view, cx) = reading_window(cx);
    tab_to(cx, READING, Target::Sources);
    cx.simulate_keystrokes("right");
    settle(cx);
    assert_eq!(view.read_with(cx, |v, _| v.reading.pane), Pane::List);
    let t = ax_tree(cx);
    assert!(has_observed_focus(&t, Target::ReadingList), "→: the list");
    let cursor = t["active_descendant_focus"]
        .as_str()
        .expect("the list's cursor row is told");
    assert_eq!(t["nodes"][cursor]["aria"]["role"], "ListBoxOption");
    cx.simulate_keystrokes("left");
    settle(cx);
    assert_eq!(view.read_with(cx, |v, _| v.reading.pane), Pane::Sources);
    assert!(has_observed_focus(&ax_tree(cx), Target::Sources), "←");
}

/// B2: a click on the sources pane (outside its rows) gives it the keys
/// and makes it the pane the keys act on.
#[gpui_kit::test]
fn a_click_on_the_sources_pane_makes_it_the_readers_pane(cx: &mut TestAppContext) {
    use crate::app::reading::sources_vm::Pane;
    let (view, cx) = reading_window(cx);
    view.update(cx, |v, cx| v.set_pane(Pane::List, cx));
    settle(cx);
    let b = cx.debug_bounds("sources-pane").expect("the sources pane");
    let at = gpui_kit::point(
        b.origin.x + b.size.width / 2.,
        b.origin.y + b.size.height - gpui_kit::px(8.),
    );
    cx.simulate_click(at, gpui_kit::Modifiers::none());
    settle(cx);
    assert_eq!(view.read_with(cx, |v, _| v.reading.pane), Pane::Sources);
}

/// S1: Tab into the editor with a search that matches nothing makes no
/// note; typing there does.
#[gpui_kit::test]
fn tab_into_the_editor_creates_nothing(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    activate(cx);
    let count = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.backend.items().len());
    let before = count(cx);
    cx.simulate_input("zqxj");
    settle(cx);
    tab_to(cx, POSTS, Target::Editor);
    settle(cx);
    assert_eq!(count(cx), before, "Tab made a note");
    cx.simulate_input("w");
    settle(cx);
    assert_eq!(count(cx), before + 1, "typing makes one");
}

/// S2: while the Posts list has the keys, ↓ isn't announced as well (the
/// screen reader follows the focused row itself); from the omnibar it is.
#[gpui_kit::test]
fn posts_rows_are_said_once_while_the_list_has_the_keys(cx: &mut TestAppContext) {
    use crate::a11y::announce_tests::Recorder;
    let (_view, cx) = ax_main_window(cx);
    let r = cx.update(|_, cx| Recorder::install(cx));
    cx.simulate_keystrokes("down");
    settle(cx);
    assert!(
        r.texts().iter().any(|s| s.contains(" of ")),
        "from the omnibar ↓ says the row: {:?}",
        r.texts()
    );
    tab_to(cx, POSTS, Target::PostsList);
    r.clear();
    cx.simulate_keystrokes("down");
    settle(cx);
    assert!(
        !r.texts().iter().any(|s| s.contains(" of ")),
        "said twice: {:?}",
        r.texts()
    );
}

/// The Posts list: esc goes back to the omnibar.
#[gpui_kit::test]
fn esc_in_the_posts_list_goes_back_to_the_omnibar(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    tab_to(cx, POSTS, Target::PostsList);
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert_eq!(focused(cx, POSTS), Some(Target::Omnibar));
}

/// S4, S8: each pane stop draws its ring when it has the keys from the
/// keyboard, and only then: not after a click, not in a window in the
/// background.
#[gpui_kit::test]
fn each_pane_stop_rings_when_the_keyboard_reaches_it(cx: &mut TestAppContext) {
    const RINGS: [(Target, &str); 3] = [
        (Target::Sources, "focus-ring sources.tree"),
        (Target::ReadingList, "focus-ring reading.list-pane"),
        (Target::ReadingPost, "focus-ring reading.post-pane"),
    ];
    let (_view, cx) = reading_window(cx);
    activate(cx);
    for (target, ring) in RINGS {
        tab_to(cx, READING, target);
        for (_, other) in RINGS {
            assert_eq!(
                cx.debug_bounds(other).is_some(),
                other == ring,
                "{target:?} has the keys: {other}"
            );
        }
    }
    cx.deactivate_window();
    settle(cx);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert!(
        RINGS.iter().all(|(_, r)| cx.debug_bounds(r).is_none()),
        "no ring in a window in the background"
    );
}

/// S8: the Posts list rings from the keyboard, not from a click.
#[gpui_kit::test]
fn the_posts_list_rings_from_the_keyboard_not_a_click(cx: &mut TestAppContext) {
    const RING: &str = "focus-ring posts.list";
    let (_view, cx) = ax_main_window(cx);
    activate(cx);
    assert!(cx.debug_bounds(RING).is_none(), "launch: the omnibar");
    tab_to(cx, POSTS, Target::PostsList);
    let b = cx.debug_bounds(RING).expect("Tab: the ring");
    cx.simulate_keystrokes("shift-tab");
    settle(cx);
    assert!(cx.debug_bounds(RING).is_none(), "gone with the keys");
    // A click on the list (its bottom edge, below the rows or on one).
    let at = gpui_kit::point(
        b.origin.x + b.size.width / 2.,
        b.origin.y + b.size.height - gpui_kit::px(4.),
    );
    cx.simulate_click(at, gpui_kit::Modifiers::none());
    settle(cx);
    assert!(cx.debug_bounds(RING).is_none(), "a click shows no ring");
}

/// S5: a confirm sheet with no field of its own keeps Tab: the focus
/// stays in it.
#[gpui_kit::test]
fn a_sheet_with_no_fields_keeps_tab(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    ax_run(cx, "Disconnect");
    for key in ["tab", "tab", "shift-tab"] {
        cx.simulate_keystrokes(key);
        settle(cx);
        let t = ax_tree(cx);
        let dialog = ax_key(&t, "sheet.dialog").expect("the confirm sheet is open");
        let focus = t["gpui_focus"].as_str().unwrap_or_default().to_string();
        assert!(
            focus == dialog || ax_descendants(&t, &dialog).contains(&focus),
            "{key} left the sheet"
        );
    }
}

/// S5: the command palette keeps Tab.
#[gpui_kit::test]
fn the_palette_keeps_tab(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    ax_run(cx, "ShowPalette");
    for key in ["tab", "tab", "shift-tab", "tab"] {
        cx.simulate_keystrokes(key);
        settle(cx);
        let t = ax_tree(cx);
        let dialog = ax_key(&t, "palette.dialog").expect("the palette is open");
        let focus = t["gpui_focus"].as_str().unwrap_or_default().to_string();
        assert!(
            focus == dialog || ax_descendants(&t, &dialog).contains(&focus),
            "{key} left the palette"
        );
    }
}

/// S7: the Reader's compose box (gpui-base's AutoGrow, which doesn't
/// indent) passes Tab on: nothing is typed and the focus leaves it.
#[gpui_kit::test]
fn the_compose_box_passes_tab_on(cx: &mut TestAppContext) {
    let (view, cx) = reading_window(cx);
    view.update_in(cx, |v, window, cx| v.focus_compose(window, cx));
    cx.simulate_input("hi");
    settle(cx);
    let text = |cx: &mut VisualTestContext| view.read_with(cx, |v, cx| v.reading.compose.text(cx));
    assert_eq!(text(cx), "hi");
    cx.simulate_keystrokes("tab");
    settle(cx);
    assert_eq!(text(cx), "hi", "Tab typed nothing");
    let has = view.update_in(cx, |v, window, cx| {
        v.reading.compose.has_keyboard(window, cx)
    });
    assert!(!has, "Tab left the compose box");
}

/// Distinct targets in the order a walk reached them.
fn distinct(seen: Vec<Option<Target>>) -> Vec<Target> {
    let mut out: Vec<Target> = Vec::new();
    for t in seen.into_iter().flatten() {
        if out.last() != Some(&t) {
            out.push(t);
        }
    }
    out
}

/// Each target reached is the one after the last, round `order`.
fn assert_in_order(seen: &[Target], order: &[Target], what: &str) {
    assert!(seen.len() > order.len(), "{what}: {seen:?}");
    for w in seen.windows(2) {
        let at = order.iter().position(|x| *x == w[0]).expect("a target");
        assert_eq!(w[1], order[(at + 1) % order.len()], "{what}: {seen:?}");
    }
}

/// S9: the order is stable: the omnibar, the Posts list, the editor,
/// round again.
#[gpui_kit::test]
fn the_posts_screens_tab_order_is_its_panes_order(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    let seen = distinct(walk(cx, true, POSTS, 7));
    assert_in_order(&seen, POSTS, "Posts");
}

/// S9: in the Reader, the sources, the list, the open post, round again
/// (the list's search field and the compose box come between).
#[gpui_kit::test]
fn the_readers_tab_order_is_its_panes_order(cx: &mut TestAppContext) {
    let (_view, cx) = reading_window(cx);
    let seen = distinct(walk(cx, true, READING, 12));
    assert_in_order(&seen, READING, "Reader");
}

/// Each dialog (by its `a11y::dialog` id): the handle its own chain
/// tracks, as written there, and how `MainView::tab_trap` lists that
/// handle. `keeps_tab` is `track_focus` for a handle that is only a trap
/// (`a11y::keeps_tab`): the dialogs whose keys are read inside them.
const TRAPS: &[(&str, &str, &str)] = &[
    ("sheet.dialog", "keeps_tab &self.tab.sheet", "t.sheet"),
    (
        "reading.sheet",
        "keeps_tab &self.tab.reading_sheet",
        "t.reading_sheet",
    ),
    ("palette.dialog", "keeps_tab &self.tab.palette", "t.palette"),
    ("ext.sheet", "keeps_tab &self.tab.ext", "t.ext"),
    ("ai.sheet", "keeps_tab &self.tab.ai", "t.ai"),
    (
        "onboarding.card",
        "track_focus &self.onboarding.focus",
        "self.onboarding.focus",
    ),
    (
        "whats.new",
        "track_focus &self.onboarding.focus",
        "self.onboarding.focus",
    ),
    (
        "tour.chooser",
        "track_focus &self.onboarding.focus",
        "self.onboarding.focus",
    ),
    (
        "settings.dialog",
        "track_focus focus",
        "SettingsSheet>().map(|s| s.focus",
    ),
    ("profile.sheet", "track_focus &focus", "self.profiles.focus"),
    ("site.sheet", "track_focus &s.focus", "self.site.sheet"),
    ("slot.sheet", "track_focus &s.focus", "self.ext.slots.sheet"),
];

/// The first handle a chain tracks: `track_focus(X)` or `keeps_tab(d, X)`.
fn tracked(chain: &str) -> Option<String> {
    let at = |how: &str, open: &str| {
        chain
            .find(open)
            .map(|i| (i, how.to_string(), i + open.len()))
    };
    let (_, how, from) = [
        at("track_focus", ".track_focus("),
        at("keeps_tab", "keeps_tab(d, "),
    ]
    .into_iter()
    .flatten()
    .min()?;
    let handle = chain[from..].split(')').next()?.trim();
    Some(format!("{how} {handle}"))
}

fn rust_sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).expect("read src").flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs")
            && !p.to_string_lossy().ends_with("_tests.rs")
        {
            out.push(p);
        }
    }
}

/// S5: every dialog keeps Tab inside it. Each `a11y::dialog` site is
/// listed in [`TRAPS`], the first handle its chain tracks is the one
/// listed (not a later element's), and `tab_trap` names that handle, so a
/// new dialog can't leak Tab to the window behind it unnoticed. (A reading of the source: a dialog built another way
/// than `a11y::dialog` isn't seen.)
#[test]
fn every_dialog_is_a_tab_trap() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_sources(&src, &mut files);
    let mut sites = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).expect("read");
        let lines: Vec<&str> = text.lines().collect();
        for (i, l) in lines.iter().enumerate() {
            let Some(at) = l.find("a11y::dialog(\"") else {
                continue;
            };
            let rest = &l[at + "a11y::dialog(\"".len()..];
            let id = rest.split('"').next().unwrap_or_default().to_string();
            let chain = lines[i..(i + 16).min(lines.len())].join("\n");
            let Some((_, want, _)) = TRAPS.iter().find(|(d, _, _)| *d == id) else {
                panic!("the dialog `{id}` isn't in TRAPS: list it, and its handle in tab_trap");
            };
            assert_eq!(
                tracked(&chain).as_deref(),
                Some(*want),
                "{}:{}: the handle the dialog `{id}` tracks",
                f.display(),
                i + 1
            );
            sites.push(id);
        }
    }
    let tab_order = std::fs::read_to_string(src.join("app/tab_order.rs")).expect("read");
    let body = tab_order
        .split("fn tab_trap(")
        .nth(1)
        .and_then(|s| s.split("\n    fn ").next())
        .expect("tab_trap's body");
    for (id, _, handle) in TRAPS {
        assert!(
            sites.iter().any(|s| s == id),
            "TRAPS lists `{id}`, no dialog is"
        );
        assert!(
            body.contains(handle),
            "tab_trap doesn't list `{handle}` (the dialog `{id}`)"
        );
    }
}

// ---------------------------------------------------------------- second review

/// Every ring the app draws, where it shows: the string at each
/// `a11y::focus_ring` call.
const ALL_RINGS: [&str; 5] = [
    "focus-ring posts.list",
    "focus-ring sources.tree",
    "focus-ring reading.list-pane",
    "focus-ring reading.post-pane",
    "focus-ring reading.body",
];

/// The ring `selector` is painted over everything else in its pane: no
/// quad that overlaps one of its four edges is drawn after it. (GPUI
/// paints a plain border as one strip per edge, and gives a quad a higher
/// `order` than whatever it overlaps that was painted before.)
fn assert_ring_on_top(
    view: &Entity<MainView>,
    cx: &mut VisualTestContext,
    selector: &'static str,
    what: &str,
) {
    let b = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{what}: no `{selector}`"));
    let ring = view.read_with(cx, |v, _| {
        if selector == ALL_RINGS[0] || selector == ALL_RINGS[1] {
            crate::a11y::sidebar_ring(&v.theme)
        } else {
            crate::a11y::ring_colour(&v.palette.on_page())
        }
    });
    let (quads, scale) = cx.update(|window, _| (window.painted_quads(), window.scale_factor()));
    let b = b.scale(scale);
    let w = gpui_kit::px(crate::a11y::RING_W).scale(scale).as_f32();
    let drawn: Vec<_> = quads
        .iter()
        .map(|q| (q, q.bounds.intersect(&q.content_mask.bounds)))
        .collect();
    // (GPUI snaps a quad to whole device pixels.)
    let near = |x: f32, y: f32| (x - y).abs() <= 1.;
    let edges: Vec<_> = drawn
        .iter()
        .filter(|(q, r)| {
            let (width, height) = (r.size.width.as_f32(), r.size.height.as_f32());
            let wide =
                near(width, b.size.width.as_f32()) || near(width, b.size.width.as_f32() - 2. * w);
            let tall = near(height, b.size.height.as_f32())
                || near(height, b.size.height.as_f32() - 2. * w);
            let at_top = near(r.top().as_f32(), b.top().as_f32());
            let at_foot = near(r.bottom().as_f32(), b.bottom().as_f32());
            let at_left = near(r.left().as_f32(), b.left().as_f32());
            let at_right = near(r.right().as_f32(), b.right().as_f32());
            q.background == ring.into()
                && ((height == w && wide && (at_top || at_foot))
                    || (width == w && tall && (at_left || at_right)))
        })
        .collect();
    assert_eq!(edges.len(), 4, "{what}: `{selector}`'s edges");
    for (edge, e) in edges {
        let over: Vec<_> = drawn
            .iter()
            .filter(|(q, r)| q.order > edge.order && r.intersects(e))
            .map(|(q, r)| (q.order, *r))
            .collect();
        assert!(
            over.is_empty(),
            "{what}: painted over `{selector}`'s edge {e:?} (order {}): {over:?}",
            edge.order
        );
    }
}

/// The keys on the reading body, from the keyboard.
fn focus_body(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("tab");
    view.update_in(cx, |v, window, cx| window.focus(&v.reading.focus, cx));
    settle(cx);
}

/// S1: each ring is over its pane's children, in the plain look and on a
/// theme whose sidebar has a ground and a mist along its foot. Every
/// `focus_ring` call in the source is one of [`ALL_RINGS`].
#[gpui_kit::test]
fn every_ring_is_painted_over_its_pane(cx: &mut TestAppContext) {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_sources(&src, &mut files);
    let mut named: Vec<String> = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).expect("read");
        named.extend(
            text.split("\"focus-ring ")
                .skip(1)
                .map(|s| format!("focus-ring {}", s.split('"').next().unwrap_or_default())),
        );
    }
    named.sort();
    let mut want = ALL_RINGS.to_vec();
    want.sort();
    assert_eq!(named, want, "a ring this test doesn't draw");

    let (view, cx) = reading_window(cx);
    activate(cx);
    for theme in ["light", "shola"] {
        view.update_in(cx, |v, window, cx| {
            use crate::app::reading::View;
            v.prefs.theme = theme.into();
            v.apply_prefs_live(window, cx);
            if v.reading.view != View::Reading {
                v.show_view(View::Reading, window, cx);
            }
        });
        settle(cx);
        for (target, ring) in [
            (Target::Sources, ALL_RINGS[1]),
            (Target::ReadingList, ALL_RINGS[2]),
            (Target::ReadingPost, ALL_RINGS[3]),
        ] {
            tab_to(cx, READING, target);
            assert_ring_on_top(&view, cx, ring, theme);
        }
        view.update_in(cx, |v, window, cx| {
            v.show_view(crate::app::reading::View::Mentions, window, cx)
        });
        settle(cx);
        focus_body(&view, cx);
        assert_ring_on_top(&view, cx, ALL_RINGS[4], theme);
        view.update_in(cx, |v, window, cx| {
            v.show_view(crate::app::reading::View::Posts, window, cx)
        });
        settle(cx);
        tab_to(cx, POSTS, Target::PostsList);
        assert_ring_on_top(&view, cx, ALL_RINGS[0], theme);
    }
}

/// S3: a click on the post pane with nothing open leaves the Reader's pane
/// alone, and ↑/↓ still move the list.
#[gpui_kit::test]
fn a_click_on_an_empty_post_pane_leaves_the_list_its_keys(cx: &mut TestAppContext) {
    use crate::app::reading::sources_vm::Pane;
    let (view, cx) = reading_window(cx);
    view.update(cx, |v, cx| {
        v.reading.opened = None;
        v.set_pane(Pane::List, cx);
    });
    settle(cx);
    let list = cx.debug_bounds("reader-list-pane").expect("the list");
    let at = gpui_kit::point(
        list.right() + gpui_kit::px(60.),
        list.bottom() - gpui_kit::px(60.),
    );
    cx.simulate_click(at, gpui_kit::Modifiers::none());
    settle(cx);
    assert_eq!(view.read_with(cx, |v, _| v.reading.pane), Pane::List);
    let sel = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.reading.sel.clone());
    let before = sel(cx);
    cx.simulate_keystrokes("down");
    settle(cx);
    assert_ne!(sel(cx), before, "↓ moves the list");
}

/// The rings the last frame drew.
fn rings_drawn(cx: &mut VisualTestContext) -> Vec<&'static str> {
    ALL_RINGS
        .into_iter()
        .filter(|r| cx.debug_bounds(r).is_some())
        .collect()
}

/// S4: with the keys on the reading body (a click on a row puts them
/// there), the ring is on the pane they act on, and follows ←/→. A screen
/// without panes rings the body.
#[gpui_kit::test]
fn the_bodys_ring_is_on_the_pane_the_keys_act_on(cx: &mut TestAppContext) {
    use crate::app::reading::sources_vm::Pane;
    let (view, cx) = reading_window(cx);
    activate(cx);
    view.update(cx, |v, cx| v.set_pane(Pane::List, cx));
    focus_body(&view, cx);
    view.update(cx, |v, cx| v.set_pane(Pane::List, cx));
    settle(cx);
    assert_eq!(rings_drawn(cx), ["focus-ring reading.list-pane"]);
    cx.simulate_keystrokes("left");
    settle(cx);
    assert_eq!(rings_drawn(cx), ["focus-ring sources.tree"], "←");
    cx.simulate_keystrokes("right right");
    settle(cx);
    assert_eq!(rings_drawn(cx), ["focus-ring reading.post-pane"], "→ →");
    view.update_in(cx, |v, window, cx| {
        v.show_view(crate::app::reading::View::Mentions, window, cx)
    });
    settle(cx);
    focus_body(&view, cx);
    assert_eq!(rings_drawn(cx), ["focus-ring reading.body"], "no panes");
}

/// S4: the Agentic feed with no post open is a page, with no list column:
/// the keys on the body still show one ring, the body's. Picking a feed
/// with a list puts it on the list, in the frame that draws the list.
#[gpui_kit::test]
fn a_reader_page_with_no_list_still_shows_a_ring(cx: &mut TestAppContext) {
    use crate::app::reading::sources_vm::{Pane, Smart, Source};
    let (view, cx) = reading_window(cx);
    activate(cx);
    view.update(cx, |v, cx| {
        v.select_source(Source::Smart(Smart::Agentic), cx);
        v.reading.opened = None;
        v.set_pane(Pane::List, cx);
    });
    settle(cx);
    focus_body(&view, cx);
    view.update(cx, |v, cx| v.set_pane(Pane::List, cx));
    settle(cx);
    assert!(cx.debug_bounds("reader-list-pane").is_none(), "no list");
    assert_eq!(rings_drawn(cx), ["focus-ring reading.body"]);
    view.update(cx, |v, cx| {
        v.select_source(Source::Smart(Smart::All), cx);
        v.set_pane(Pane::List, cx);
    });
    settle(cx);
    assert!(cx.debug_bounds("reader-list-pane").is_some(), "a list");
    assert_eq!(rings_drawn(cx), ["focus-ring reading.list-pane"]);
}

/// A click in the padding of the sheet drawn at `selector`.
fn click_padding(cx: &mut VisualTestContext, selector: &'static str) {
    // (Once it has slid in.)
    let b = crate::test_wait::still(cx, selector);
    let at = gpui_kit::point(
        b.origin.x + gpui_kit::px(5.),
        b.origin.y + b.size.height / 2.,
    );
    cx.simulate_click(at, gpui_kit::Modifiers::none());
    settle(cx);
}

/// S5: a click in a confirm sheet's padding leaves it its keys: Esc
/// cancels, and Enter confirms.
#[gpui_kit::test]
fn a_click_in_a_confirm_sheets_padding_keeps_its_keys(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    let items = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.backend.items().len());
    view.update_in(cx, |v, window, cx| v.start_new_post(window, cx));
    cx.simulate_input("w");
    settle(cx);
    let held = items(cx);
    for (key, left) in [("escape", held), ("enter", held - 1)] {
        ax_run(cx, "DeleteDraft");
        assert!(view.read_with(cx, |v, _| v.sheet.is_open()), "asked");
        click_padding(cx, "sheet");
        cx.simulate_keystrokes(key);
        settle(cx);
        assert!(!view.read_with(cx, |v, _| v.sheet.is_open()), "{key}");
        assert_eq!(items(cx), left, "{key}");
    }
}

/// S5: a click in the padding of a sheet with fields leaves the field its
/// caret; a click on another field still moves it there.
#[gpui_kit::test]
fn a_click_in_a_sheets_padding_leaves_its_field_the_keys(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    view.update_in(cx, |v, window, cx| {
        v.open_connect(window, cx);
        if let Some(s) = v.sheet.get_mut::<crate::app::ConnectSheet>() {
            s.way = crate::app::ConnectWay::Token;
            s.url.update(cx, |f, cx| f.set_value("", window, cx));
        }
    });
    settle(cx);
    let text = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            let s = v.sheet.get::<crate::app::ConnectSheet>().expect("open");
            (
                s.url.read(cx).value().to_string(),
                s.token.read(cx).value().to_string(),
            )
        })
    };
    click_padding(cx, "sheet");
    cx.simulate_input("ab");
    settle(cx);
    assert_eq!(text(cx), ("ab".into(), String::new()), "the field kept it");
    let token = view
        .read_with(cx, |v, cx| {
            let s = v.sheet.get::<crate::app::ConnectSheet>().expect("open");
            s.token.read(cx).range_to_bounds(&(0..0))
        })
        .expect("the token field is drawn");
    cx.simulate_click(token.center(), gpui_kit::Modifiers::none());
    settle(cx);
    cx.simulate_input("cd");
    settle(cx);
    assert_eq!(text(cx), ("ab".into(), "cd".into()), "the other field");
    click_padding(cx, "sheet");
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(!view.read_with(cx, |v, _| v.sheet.is_open()), "Esc closes");
}

/// S5: and the command palette's.
#[gpui_kit::test]
fn a_click_in_the_palettes_padding_leaves_its_field_the_keys(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    ax_run(cx, "ShowPalette");
    click_padding(cx, "palette");
    cx.simulate_keystrokes("escape");
    settle(cx);
    assert!(
        ax_key(&ax_tree(cx), "palette.dialog").is_none(),
        "Esc closes it"
    );
}

/// M1: with a sheet up and the focus behind it, Tab goes into the sheet:
/// to its field, or, in one with none, to what had its keys.
#[gpui_kit::test]
fn tab_behind_a_sheet_goes_into_it(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    for confirm in [false, true] {
        if confirm {
            ax_run(cx, "Disconnect");
        } else {
            view.update_in(cx, |v, window, cx| v.open_connect(window, cx));
            settle(cx);
        }
        view.update_in(cx, |v, window, cx| {
            v.omni.update(cx, |s, cx| s.focus(window, cx))
        });
        settle(cx);
        cx.simulate_keystrokes("tab");
        settle(cx);
        let t = ax_tree(cx);
        let dialog = ax_key(&t, "sheet.dialog").expect("the sheet is open");
        let focus = t["gpui_focus"].as_str().unwrap_or_default().to_string();
        assert!(
            ax_descendants(&t, &dialog).contains(&focus),
            "confirm {confirm}: the focus is at {focus}"
        );
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert!(
            !view.read_with(cx, |v, _| v.sheet.is_open()),
            "confirm {confirm}: Esc closes it"
        );
    }
}

/// M2: the editor isn't drawn while a post's history is (⌘Y), so a list
/// emptied under the focus hands the keys past it, to the omnibar.
#[gpui_kit::test]
fn a_fallback_that_isnt_drawn_is_passed_over(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    view.update_in(cx, |v, window, cx| {
        let id = v
            .backend
            .items()
            .into_iter()
            .find(|i| i.version > 0 && i.server_id.is_some())
            .expect("a published post")
            .local_id;
        v.open(&id, window, cx);
    });
    settle(cx);
    ax_run(cx, "ShowVersions");
    assert!(view.read_with(cx, |v, _| v.reading.own.is_some()), "⌘Y");
    tab_to(cx, &[Target::Omnibar, Target::PostsList], Target::PostsList);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(420.), gpui_kit::px(700.)));
    settle(cx);
    assert!(
        ax_key(&ax_tree_as_drawn(cx), "posts.list").is_none(),
        "hidden"
    );
    assert!(
        view.read_with(cx, |v, _| v.current.is_some() && v.reading.own.is_some()),
        "a post is open, its history in the editor's place"
    );
    assert_omnibar_alone_works(&view, cx, "history, narrow");
}

/// Presses `key`; whether it moved the focus.
fn moves_focus(cx: &mut VisualTestContext, key: &str) -> bool {
    let before = cx.update(|window, cx| window.focused(cx));
    cx.simulate_keystrokes(key);
    settle(cx);
    cx.update(|window, cx| window.focused(cx)) != before
}

/// M3: Tab doesn't move the focus underneath an open menu, which keeps its
/// Esc; and once it's closed, Tab moves again.
#[gpui_kit::test]
fn tab_stays_put_under_an_open_menu(cx: &mut TestAppContext) {
    use crate::app::reading::sources::MenuTarget;
    let (view, cx) = reading_window(cx);
    for menu in ["sources.menu", "versions.menu"] {
        tab_to(cx, READING, Target::Sources);
        view.update(cx, |v, cx| {
            if menu == "sources.menu" {
                let at = gpui_kit::point(gpui_kit::px(80.), gpui_kit::px(200.));
                v.open_source_menu(MenuTarget::Pane, at, false, cx);
            } else if let Some(o) = v.reading.opened.as_mut() {
                o.dropdown = true;
            }
            cx.notify();
        });
        settle(cx);
        assert!(ax_key(&ax_tree(cx), menu).is_some(), "{menu} is open");
        for key in ["tab", "shift-tab", "shift-tab"] {
            assert!(!moves_focus(cx, key), "{menu}: {key}");
        }
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert!(ax_key(&ax_tree(cx), menu).is_none(), "{menu}: Esc");
        assert!(moves_focus(cx, "tab"), "{menu} closed");
    }
}

/// M3: a menu Esc can't close from where the focus is (the list's search
/// field keeps its own Esc) doesn't hold Tab: the keyboard is never stuck.
#[gpui_kit::test]
fn a_menu_beside_a_field_doesnt_hold_tab(cx: &mut TestAppContext) {
    let (view, cx) = reading_window(cx);
    tab_to(cx, READING, Target::ReadingList);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-f"));
    settle(cx);
    view.update_in(cx, |v, window, cx| {
        assert!(
            !v.tab.reading_list.is_focused(window),
            "the search field has the keys"
        );
        if let Some(o) = v.reading.opened.as_mut() {
            o.dropdown = true;
        }
        cx.notify();
    });
    settle(cx);
    assert!(
        ax_key(&ax_tree(cx), "versions.menu").is_some(),
        "the menu is open"
    );
    assert!(moves_focus(cx, "tab"), "Tab leaves the field");
}
