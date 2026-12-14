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
