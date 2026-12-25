//! User testing of 0.35.0: what each of these was found doing is said on it.
//! (What depends on the interface's size is in `hig_visual_tests/`.)
//!
//! It reads the accessibility tree, so debug builds only.

#![cfg(debug_assertions)]

use gpui_kit::{TestAppContext, px, size};

use crate::hig_visual_tests::hit_walk_tests::{CONNECTED, demo, init, window};
use crate::platform_text::scan;
use crate::test_wait::settle;
use crate::type_scale::UiScale;

/// The command palette opened on "The next pane or field": the Tab rows are
/// the first of the key table, and a command that moves the keys is nothing
/// to run from a sheet that has them. It opens on Search Posts… (Find… in
/// Post until the menus took the HIG's order).
#[test]
fn the_palette_offers_no_tab_commands() {
    let rows =
        crate::app::command_palette::action_entries(&crate::keymap::table(), false, &|_| None);
    let first = rows.first().expect("a command");
    assert_eq!(
        (first.group, first.label.as_str()),
        ("Edit", "Search Posts…")
    );
    for action in ["FocusNext", "FocusPrevious"] {
        let id = format!("action:{action}");
        assert!(!rows.iter().any(|r| r.id == id), "{action} is listed");
    }
    // They are still keys, and still in the list of shortcuts.
    let keys = crate::keymap::table();
    assert!(keys.iter().any(|k| k.action == "FocusNext"));
}

/// Literals that say "this Mac" through a `const` respelled where it is
/// shown, or are the respelling itself.
const SPELLED_LATER: &[(&str, &str)] = &[
    ("keymap.rs", "the respelling's own table"),
    ("server_notice.rs", "`keymap::hint` where each is drawn"),
    ("nearby/mod.rs", "`embedder_note` respells what it returns"),
];

/// On Windows it is this PC: the conflict sheet's "ON THIS MAC", and "A post
/// not held on this Mac" on a hover card, were written past the respelling.
#[test]
fn text_naming_this_mac_is_respelled_on_windows() {
    let respelled = [
        "hint",
        "hint_owned",
        "ui_text",
        "ui_text_per_platform",
        "kb!",
        "menu_only!",
    ];
    let mut bad = Vec::new();
    for (path, src) in scan::crate_sources() {
        if SPELLED_LATER.iter().any(|(f, _)| path == *f) {
            continue;
        }
        for l in scan::literals(&src) {
            let text = l.text.to_lowercase();
            if !text.contains("this mac") || text.contains("this machine") {
                continue;
            }
            if !l.callers.iter().any(|c| respelled.contains(&c.as_str())) {
                bad.push(format!("src/{path}:{} {:?}", l.line, l.text));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "wrap these in crate::keymap::hint(\"…\") (hint_owned for built text):\n{}",
        bad.join("\n")
    );
    crate::platform_text::spelled_as(crate::platform_text::Platform::Windows, || {
        assert_eq!(crate::keymap::hint("ON THIS MAC"), "ON THIS PC");
    });
}

/// Settings named a theme "Light" that its own preview called "Paper", and
/// explained the choice as what it "writes".
#[gpui_kit::test]
fn settings_calls_a_theme_by_its_name(cx: &mut TestAppContext) {
    let source = include_str!("settings_page.rs");
    assert!(
        !source.contains("Writes theme"),
        "the file's words, not ours"
    );
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    demo(&view, "settings-full", cx);
    // Settings' own window (HIG 02:T10), tall enough for the whole page.
    let cx = &mut crate::app::settings_window::test_cx(cx);
    cx.simulate_resize(size(px(1600.), px(3000.)));
    crate::test_wait::settle_drawn(cx);
    let tree = crate::a11y_support_tests::ax_tree(cx);
    let radios = crate::a11y_support_tests::ax_with_role(&tree, "RadioButton");
    let names: Vec<String> = radios
        .iter()
        .filter_map(|(_, n)| Some(n["label"].as_str()?.to_string()))
        .collect();
    for name in ["Paper", "Ink"] {
        assert!(names.iter().any(|n| n == name), "no {name} in {names:?}");
    }
    for id in ["Light", "Dark"] {
        assert!(!names.iter().any(|n| n == id), "{id} in {names:?}");
    }
}

/// Larger text left "." of the reading header's first hint. A hint with no
/// room is left out whole, the first too.
#[gpui_kit::test]
fn a_header_hint_with_no_room_is_left_out(cx: &mut TestAppContext) {
    let mut cut = Vec::new();
    for scene in ["rd-stream", "rd-feed"] {
        let (fake, prefs) = init(CONNECTED, cx);
        let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
        demo(&view, scene, cx);
        for percent in [100., 150., 200.] {
            let mut lay_out = |w: f32, h: f32| {
                cx.simulate_resize(size(px(w), px(h)));
                let scale = UiScale::from_percent(percent);
                view.update_in(cx, |v, window, cx| v.set_ui_scale(scale, window, cx));
                settle(cx);
                let all = cx.debug_bounds("screen-hint").expect("the hints");
                let hints = (0..12)
                    .map_while(|i| cx.debug_bounds(format!("screen-hint-{i}").leak()))
                    .collect::<Vec<_>>();
                (all, hints)
            };
            // As long as each is with room for all of them.
            let (_, long) = lay_out(3000., 1000.);
            for (w, h) in [(800., 600.), (1100., 720.)] {
                let (all, hints) = lay_out(w, h);
                for (i, (at, long)) in hints.iter().zip(&long).enumerate() {
                    let shown = at.top() < all.bottom() - px(0.5);
                    let whole = at.right() <= all.right() + px(0.5)
                        && at.size.width >= long.size.width - px(0.5);
                    if shown && !whole {
                        cut.push(format!(
                            "{scene} {w} at {percent}%: hint {i} {at:?} in {all:?}"
                        ));
                    }
                }
            }
        }
        drop(view);
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
    }
    assert!(cut.is_empty(), "{}", cut.join("\n"));
}
