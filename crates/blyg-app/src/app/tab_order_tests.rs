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
    key == focus || ax_descendants(t, &key).iter().any(|k| k == focus)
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

/// The keyboard still works: the focus is on a node the window drew, and
/// Tab (a `Main` binding, under the root) still moves it.
fn assert_keys_work(cx: &mut VisualTestContext, what: &str) {
    let t = ax_tree(cx);
    let before = t["gpui_focus"].as_str().map(str::to_string);
    assert!(
        before.is_some(),
        "{what}: the focus is on nothing the window drew"
    );
    cx.simulate_keystrokes("tab");
    settle(cx);
    let t = ax_tree(cx);
    let after = t["gpui_focus"].as_str().map(str::to_string);
    assert!(after.is_some(), "{what}: after Tab the focus is on nothing");
}

/// B1: ⌥⌘S hides the sources pane that had the keys.
#[gpui_kit::test]
fn hiding_the_sources_pane_that_has_the_keys_hands_them_on(cx: &mut TestAppContext) {
    let (_view, cx) = reading_window(cx);
    tab_to(cx, READING, Target::Sources);
    ax_run(cx, "ToggleSources");
    assert!(ax_key(&ax_tree(cx), "sources.tree").is_none(), "hidden");
    assert_keys_work(cx, "⌥⌘S");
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
    assert!(ax_key(&ax_tree(cx), "posts.list").is_none(), "hidden");
    assert_eq!(focused(cx, POSTS), Some(Target::Editor), "the editor");
    assert_keys_work(cx, "Full Editor");
}

/// B1: Focus mode with no post open hides the list that had the keys.
#[gpui_kit::test]
fn focus_mode_with_no_post_hides_the_list_and_hands_the_keys_on(cx: &mut TestAppContext) {
    let (view, cx) = ax_main_window(cx);
    tab_to(cx, POSTS, Target::PostsList);
    view.update(cx, |v, _| v.current = None);
    ax_run(cx, "ToggleFocus");
    assert!(ax_key(&ax_tree(cx), "posts.list").is_none(), "hidden");
    assert_keys_work(cx, "⌥⌘F with no post");
}

/// B1: a window too narrow for the Posts list.
#[gpui_kit::test]
fn a_narrow_window_hides_the_posts_list_and_hands_the_keys_on(cx: &mut TestAppContext) {
    let (_view, cx) = ax_main_window(cx);
    tab_to(cx, POSTS, Target::PostsList);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(420.), gpui_kit::px(700.)));
    settle(cx);
    assert!(ax_key(&ax_tree(cx), "posts.list").is_none(), "hidden");
    assert_keys_work(cx, "narrow Posts");
}

/// B1: a window too narrow for the Reader's list beside the open post.
#[gpui_kit::test]
fn a_narrow_window_hides_the_reading_list_and_hands_the_keys_on(cx: &mut TestAppContext) {
    let (_view, cx) = reading_window(cx);
    tab_to(cx, READING, Target::ReadingList);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(640.), gpui_kit::px(700.)));
    settle(cx);
    assert!(
        ax_key(&ax_tree(cx), "reading.list-pane").is_none(),
        "hidden"
    );
    assert_keys_work(cx, "narrow Reader");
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
    assert!(ax_key(&ax_tree(cx), "posts.list").is_none(), "empty");
    assert_keys_work(cx, "emptied list");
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

/// Each dialog (by its `a11y::dialog` id) and the text by which
/// `MainView::tab_trap` lists the handle it tracks.
const TRAPS: &[(&str, &str)] = &[
    ("sheet.dialog", "t.sheet"),
    ("reading.sheet", "t.reading_sheet"),
    ("palette.dialog", "t.palette"),
    ("ext.sheet", "t.ext"),
    ("ai.sheet", "t.ai"),
    ("onboarding.card", "self.onboarding.focus"),
    ("whats.new", "self.onboarding.focus"),
    ("tour.chooser", "self.onboarding.focus"),
    ("settings.dialog", "SettingsSheet>().map(|s| s.focus"),
    ("profile.sheet", "self.profiles.focus"),
    ("site.sheet", "self.site.sheet"),
    ("slot.sheet", "self.ext.slots.sheet"),
];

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

/// S5: every dialog keeps Tab inside it. Each `a11y::dialog` site tracks a
/// focus handle within its chain, is listed in [`TRAPS`], and `tab_trap`
/// names the handle, so a new dialog can't leak Tab to the window behind
/// it unnoticed. (A reading of the source: a dialog built another way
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
            assert!(
                chain.contains(".track_focus("),
                "{}:{}: the dialog `{id}` tracks no focus handle",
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
    for id in &sites {
        let Some((_, handle)) = TRAPS.iter().find(|(d, _)| d == id) else {
            panic!("the dialog `{id}` isn't in TRAPS: list it, and its handle in tab_trap");
        };
        assert!(
            body.contains(handle),
            "tab_trap doesn't list `{handle}` (the dialog `{id}`)"
        );
    }
    for (id, _) in TRAPS {
        assert!(
            sites.iter().any(|s| s == id),
            "TRAPS lists `{id}`, no dialog is"
        );
    }
}
