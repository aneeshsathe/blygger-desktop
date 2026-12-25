//! HIG 01, what controls are called: the law over the scenes, and the
//! names themselves.
//!
//! # The law
//!
//! It plays the demo scenes of [`WALK`] (`scenes.rs`) in a headless window
//! with accessibility on, and reads the tree a screen reader is sent:
//! - **A name is words.** No arrow, dingbat, emoji or other mark that only
//!   decorates ([`marks`]): VoiceOver says "Kind: ◦ fragment" as "Kind,
//!   white bullet, fragment". What is *drawn* keeps its glyph.
//! - **One of many says which.** Two controls made by the same line of
//!   code (the ids `("subscriptions.pause", id)`) have different names: a
//!   list of five buttons all named "Pause" can't be told apart in VoiceOver's
//!   item chooser or pressed by name with Voice Control. Those that do the
//!   same thing wherever they're drawn are [`SAME_PLACE`], with the reason.
//! - **A radio is in a group**, and the group has a name.
//!
//! # What it doesn't see
//!
//! - Only what the scenes draw, with the sample data's words. A source scan
//!   can't say more: most names are expressions (a chip's label, a title),
//!   and whether two rows get one name is a question about the data.
//! - A choice of one built from [`crate::a11y::toggle`]s: a row of toggles
//!   with one on looks like any other row of toggles, so nothing here says
//!   "these should be radios" (Settings' housekeeping rows were that).
//! - Two controls with one name from two places in the code: a sheet's
//!   "Discard" over the toolbar's "Discard" is right.
//! - [`Role::Status`](gpui_kit::Role::Status) and text fields: running text.

#![cfg(debug_assertions)]

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::{TestAppContext, VisualTestContext};
use serde_json::Value;

use crate::a11y_support_tests::*;
use crate::scenes::Scene;
use crate::test_wait::settle;

/// The scenes played, a test each group: those that repeat a control per
/// row, or name one after a glyph.
const WALK: [&[&str]; 3] = [
    // Writing, settings, the blyg.
    &[
        "aa-access",
        "aa-ai",
        "aa-dictionary",
        "ai-settings",
        "conflict",
        "ct-book",
        "ct-sent",
        "ext-manage",
        "ob-ai",
        "publish",
        "settings-full",
        "site-links",
        "tb-format-row",
        "upkeep-housekeeping",
        "upkeep-signals",
        "upkeep-stale-refs",
    ],
    // The Reader, the sheets over it, profiles.
    &[
        "pf-blogroll",
        "pf-connections",
        "rd-agentic",
        "rd-background",
        "rd-discover",
        "rd-folder-menu",
        "rd-in-response",
        "rd-mentions",
        "rd-more-menu",
        "rd-pill",
        "rd-site",
        "rd-sub-menu",
        "rd-subs",
        "rd-versions",
        "tut-history+",
        "tut-more-menu",
        "tut-palette+",
        "tut-publish",
        "tut-trash",
    ],
    // The Stream.
    &[
        "rd-browse-history",
        "rd-burst",
        "rd-stream",
        "rd-stream-catchup",
        "rd-stream-lineage",
        "rd-stream-lineage-ring",
        "rd-stream-pane",
        "rd-stub-passage",
    ],
];

/// Controls drawn once per row that may share a name: the ids' start, and
/// why (they do the same thing from every row, mostly).
const SAME_PLACE: &[(&str, &str)] = &[
    ("stream.author", "opens that blyg's profile"),
    ("stream.quote-origin", "opens that blyg's profile"),
    (
        "stream.quote",
        "named by the words it quotes: two posts can quote the same ones \
         (two quotes by one author: `reading/a11y_body_tests.rs`)",
    ),
    ("responses.profile", "opens that blyg's profile"),
    (
        "pf.row",
        "a blyg listed for two relations: its profile, its Follow",
    ),
    ("discover.client", "opens that studio's page"),
    ("browse.crumb", "a post walked through twice: opens it"),
    ("browse.here", "a post walked through twice: opens it"),
    ("browse.step", "a post walked through twice: opens it"),
    (
        "posts.row",
        "a row is named by its post, and two posts can share a title",
    ),
    (
        "reading.text",
        "a link in a post's text: the author's words, which two posts can share",
    ),
    (
        "reading.article-part",
        "a link in a post's text: the author's words, as they wrote them twice",
    ),
];

/// Roles whose name is running text, not a control's.
const TEXT: &[&str] = &["Status", "TextInput", "MultilineTextInput", "TextRun"];

/// Plays `name` in a new window; the tree of each window it drew.
fn play(name: &str, cx: &mut TestAppContext) -> Vec<Value> {
    let scene = Scene::parse(name).unwrap_or_else(|e| panic!("{e}"));
    let before = cx.update(|cx| cx.windows());
    let (view, cx) = ax_main_window(cx);
    for n in 0..3 {
        view.update_in(cx, |v, window, cx| v.demo_step(scene, n, window, cx));
        settle(cx);
    }
    let mut out = Vec::new();
    for w in cx.update(|_, cx| cx.windows()) {
        if !before.contains(&w) {
            out.push(ax_tree(&mut VisualTestContext::from_window(w, cx)));
        }
    }
    drop(view);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    out
}

/// The marks in `name` that aren't words or their punctuation. A key's
/// glyph (⌘ ⌥ ⇧ ⌃ ⏎) has a spoken name, so it may stay; "+" may too, but not
/// to lead ("+ Save").
fn marks(name: &str) -> Vec<char> {
    let lead = name.trim_start().starts_with("+ ").then_some('+');
    name.chars()
        .filter(|c| {
            !(c.is_alphanumeric()
                || c.is_whitespace()
                || c.is_ascii_punctuation()
                || "’‘“”–—…⌘⌥⇧⌃⏎".contains(*c))
        })
        .chain(lead)
        .collect()
}

/// The code that made an element, from its id: `("subscriptions.pause",
/// id)`, `"pf.row-3-follow"` and `"ai.toggle-codex"` are one line each.
fn made_by(element_id: &str) -> String {
    let name = id_name(element_id);
    name.split('-').next().unwrap_or(name).to_string()
}

/// An id's name as the code writes it, or the whole id.
fn id_name(element_id: &str) -> &str {
    element_id.split('"').nth(1).unwrap_or(element_id)
}

/// What breaks the law in one tree.
fn faults(t: &Value) -> BTreeSet<String> {
    let nodes = t["nodes"].as_object().expect("nodes");
    let parent: BTreeMap<&str, &str> = nodes
        .iter()
        .flat_map(|(k, n)| {
            n["children"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| c.as_str())
                .map(move |c| (c, k.as_str()))
        })
        .collect();
    let group_of = |key: &str| {
        let mut at = parent.get(key).copied();
        while let Some(k) = at {
            if nodes[k]["aria"]["role"] == "RadioGroup" {
                return Some(k);
            }
            at = parent.get(k).copied();
        }
        None
    };
    let mut out = BTreeSet::new();
    let mut named: BTreeMap<(String, &str, &str, Option<&str>), BTreeSet<&str>> = BTreeMap::new();
    for (key, n) in nodes {
        let a = &n["aria"];
        let (role, name) = (
            a["role"].as_str().unwrap_or_default(),
            a["label"].as_str().unwrap_or_default(),
        );
        let id = n["element_id"].as_str().unwrap_or_default();
        if TEXT.contains(&role) {
            continue;
        }
        let m = marks(name);
        if !m.is_empty() {
            out.insert(format!("{role} {name:?} has {m:?} ({})", made_by(id)));
        }
        let group = (role == "RadioButton").then(|| group_of(key)).flatten();
        if role == "RadioButton"
            && !group.is_some_and(|g| {
                nodes[g]["aria"]["label"]
                    .as_str()
                    .is_some_and(crate::a11y::names_something)
            })
        {
            out.insert(format!("RadioButton {name:?} is in no named group ({id})"));
        }
        if ax_pressable(a) {
            named
                .entry((made_by(id), role, name, group))
                .or_default()
                .insert(id);
        }
    }
    for ((by, role, name, _), ids) in named {
        if ids.len() > 1
            && !SAME_PLACE
                .iter()
                .any(|(s, _)| ids.iter().all(|id| id_name(id).starts_with(s)))
        {
            out.insert(format!("{} {role}s named {name:?} ({by})", ids.len()));
        }
    }
    out
}

fn walk(names: &[&str], cx: &mut TestAppContext) {
    let mut found: BTreeMap<String, &str> = BTreeMap::new();
    for &name in names {
        let trees = play(name, cx);
        assert!(!trees.is_empty(), "{name} drew no window");
        for t in &trees {
            for f in faults(t) {
                found.entry(f).or_insert(name);
            }
        }
    }
    assert!(
        found.is_empty(),
        "{} names a screen reader can't use. Name a control in words \
         (`a11y::spoken` drops the marks), and one of many by what it's for \
         (\"Pause Ada\"): {found:#?}",
        found.len()
    );
}

#[gpui_kit::test]
fn the_writing_and_settings_scenes_names_are_words(cx: &mut TestAppContext) {
    walk(WALK[0], cx);
}

#[gpui_kit::test]
fn the_reader_scenes_names_are_words(cx: &mut TestAppContext) {
    walk(WALK[1], cx);
}

#[gpui_kit::test]
fn the_stream_scenes_names_are_words(cx: &mut TestAppContext) {
    walk(WALK[2], cx);
}

/// Every demo scene that needs no real blyg.
#[gpui_kit::test]
#[ignore = "plays every scene, minutes: run by hand after adding a scene"]
fn every_demo_scenes_names_are_words(cx: &mut TestAppContext) {
    let all = Scene::all();
    let names: Vec<&str> = all
        .iter()
        .map(String::as_str)
        // These start a real sign-in, or a panel with a window of its own.
        .filter(|n| {
            !n.starts_with("live") && !["connect-check", "capture", "tb-capture"].contains(n)
        })
        .collect();
    walk(&names, cx);
}

/// The law on the names it was written for, as the app had them.
#[test]
fn the_old_names_are_caught() {
    let button = |id: &str, name: &str| {
        serde_json::json!({
            "element_id": id, "children": [],
            "aria": {"role": "Button", "label": name, "on_action": ["Click"]},
        })
    };
    let tree = |list: Vec<Value>| {
        let nodes: serde_json::Map<String, Value> = list
            .into_iter()
            .enumerate()
            .map(|(i, n)| (i.to_string(), n))
            .collect();
        serde_json::json!({ "nodes": nodes })
    };
    for old in [
        "Kind: ◦ fragment",
        "→ Notes",
        "⇊ Blyg to Background",
        "⤳ Add to trail",
        "+ Save",
        "Version v5 · current ▾",
    ] {
        let t = tree(vec![button("Name(\"x.y\")", old)]);
        assert_eq!(faults(&t).len(), 1, "{old}: {:?}", faults(&t));
    }
    let pause = |sub: &str, name: &str| {
        button(
            &format!("NamedChild(Name(\"subscriptions.pause\"), \"{sub}\")"),
            name,
        )
    };
    let same = tree(vec![pause("sub-ada", "Pause"), pause("sub-rue", "Pause")]);
    assert_eq!(faults(&same).len(), 1, "{:?}", faults(&same));
    let told = tree(vec![
        pause("sub-ada", "Pause Ada"),
        pause("sub-rue", "Pause Rue"),
    ]);
    assert!(faults(&told).is_empty(), "{:?}", faults(&told));
    // From two places in the code, one name is fine.
    let two = tree(vec![
        button("Name(\"sheet.delete\")", "Discard"),
        button("Name(\"toolbar.DeleteDraft\")", "Discard"),
    ]);
    assert!(faults(&two).is_empty(), "{:?}", faults(&two));
}

/// Drawn text as it is said.
#[test]
fn spoken_keeps_the_words_and_drops_the_marks() {
    use crate::a11y::spoken;
    for (drawn, said) in [
        ("Kind: ◦ fragment", "Kind: fragment"),
        ("Kind: ≡ thread", "Kind: thread"),
        ("→ Notes", "Notes"),
        ("⇊ Blyg to Background", "Blyg to Background"),
        ("⤳ Add to trail", "Add to trail"),
        ("⋯ More for this post", "More for this post"),
        ("+ Save", "Save"),
        ("Hopper ›", "Hopper"),
        ("📌 Pin v3…", "Pin v3…"),
        ("v5 · current ▾", "v5, current"),
        ("Settings › AI accounts…", "Settings, AI accounts…"),
        ("Fragment ⇄ Thread", "Fragment or Thread"),
        ("Last run: 10 Dec · run now", "Last run: 10 Dec, run now"),
        (" · “Tide tables”", "“Tide tables”"),
        ("Draft: ☑ on", "Draft: on"),
        ("☑on", "on"),
        // Words, their punctuation, sums and keys stay.
        ("Subscribe…", "Subscribe…"),
        ("C++ & C — “a”", "C++ & C — “a”"),
        ("1 + 1", "1 + 1"),
        ("Image · 640 × 480", "Image, 640 × 480"),
        ("Publish \u{2318}\u{23CE}", "Publish \u{2318}\u{23CE}"),
        // Nothing but marks: as it is.
        ("▾", "▾"),
    ] {
        assert_eq!(spoken(drawn).as_ref(), said, "{drawn}");
    }
    // Saying it twice changes nothing.
    assert_eq!(
        spoken(spoken("📌 v3 · Dec 10 ▾")),
        spoken("📌 v3 · Dec 10 ▾")
    );
}

/// Which of many, in a few words.
#[test]
fn a_brief_title_is_its_first_words() {
    use crate::a11y::brief;
    assert_eq!(brief("On friction"), "On friction");
    assert_eq!(
        brief("Tide tables are a kind of promise the sea never signed."),
        "Tide tables are a kind of promise the…"
    );
    assert_eq!(brief("  "), crate::a11y::UNTITLED);
}

/// The count's element: static text, its words the value, not live.
#[test]
fn text_is_static_and_not_live() {
    let n = ax_node_of(&crate::a11y::text("x.count", "3 of 10 characters"));
    assert_eq!(n.role(), gpui_kit::Role::Label);
    assert_eq!(n.value(), Some("3 of 10 characters"));
    assert_eq!((n.live(), n.author_id()), (None, Some("x.count")));
}

fn one(name: &str, cx: &mut TestAppContext) -> Value {
    play(name, cx).into_iter().next().expect("the main window")
}

/// Settings › Housekeeping: each choice is a radio in a group whose name
/// starts with the words drawn beside it.
#[gpui_kit::test]
fn quote_refreshs_choices_are_named_radio_groups(cx: &mut TestAppContext) {
    // Settings is a window of its own (HIG 02:T10): its tree is that window's.
    let t = play("upkeep-housekeeping", cx)
        .into_iter()
        .find(|t| t.to_string().contains("settings.qr-schedule"))
        .expect("the Settings window");
    for (group, label, chosen, n) in [
        (
            "settings.qr-schedule",
            "How often quote refresh runs",
            "Daily at 07:00",
            5,
        ),
        ("settings.qr-limit", "Re-bakes per run", "25 threads", 5),
    ] {
        ax_one_chosen_radio(&t, group);
        assert_eq!(ax(&t, group)["label"], label);
        let radios = ax_under(&t, group, "RadioButton");
        assert_eq!(radios.len(), n, "{radios:?}");
        let on: Vec<_> = radios
            .iter()
            .filter(|(_, r)| r["toggled"] == "True")
            .map(|(_, r)| r["label"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(on, [chosen]);
    }
}

/// A subscription's buttons say whose they are, starting with the words
/// drawn on them.
#[gpui_kit::test]
fn a_subscriptions_buttons_name_the_blyg(cx: &mut TestAppContext) {
    let t = one("rd-subs", cx);
    let at = |what: &'static str| ax(&t, crate::a11y::keyed(what, "sub-ada"))["label"].clone();
    assert_eq!(at("subscriptions.row"), "Ada");
    assert_eq!(at("subscriptions.folder"), "Folder for Ada: Friends");
    assert_eq!(at("subscriptions.blogroll"), "Blogroll: Ada");
    assert_eq!(at("subscriptions.pause"), "Pause Ada");
    assert_eq!(at("subscriptions.unsubscribe"), "Unsubscribe from Ada");
}

/// Glyphs stay on the screen and out of the names.
#[gpui_kit::test]
fn glyphs_are_drawn_and_not_said(cx: &mut TestAppContext) {
    let t = one("rd-more-menu", cx);
    for name in [
        "Notes",
        "Blyg to Background",
        "Add to trail",
        "Add to Hopper…",
    ] {
        ax_named(&t, "MenuItem", name);
    }
    let t = one("rd-pill", cx);
    let pill = ax(&t, "versions.pill")["label"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(pill.starts_with("Version 3, pinned, "), "{pill}");
    let items: Vec<String> = ax_with_role(&t, "MenuItem")
        .into_iter()
        .map(|(_, a)| a["label"].as_str().unwrap_or_default().to_string())
        .collect();
    assert!(
        items.iter().any(|i| i.starts_with("Version 5, current, "))
            && items.iter().any(|i| i.starts_with("Version 1, pinned, ")),
        "{items:?}"
    );
}

/// A post's lineage button says whose lineage, and what it holds.
#[gpui_kit::test]
fn a_lineage_button_says_whose_and_what(cx: &mut TestAppContext) {
    let t = one("rd-stream", cx);
    let names: Vec<&str> = ax_with_role(&t, "Button")
        .into_iter()
        .filter_map(|(_, a)| a["label"].as_str())
        .filter(|l| l.starts_with("Lineage"))
        .collect();
    assert!(names.len() > 1, "{names:?}");
    for n in names {
        assert!(n.starts_with("Lineage of "), "{n}");
        assert!(n.contains("draws on ") || n.contains("draw on it"), "{n}");
    }
}

/// A heading is the AX role VoiceOver's headings rotor looks for:
/// accesskit_macos 0.27.3 gives `AXHeading` only to `Role::DocSubtitle`
/// (`Role::Heading` becomes "Heading", which is no AX role). Elsewhere it's
/// a heading.
#[gpui_kit::test]
fn a_heading_is_one_to_the_platform(cx: &mut TestAppContext) {
    let t = one("rd-pill", cx);
    let role = if cfg!(target_os = "macos") {
        "DocSubtitle"
    } else {
        "Heading"
    };
    let a = ax(&t, crate::a11y::keyed("sources.heading", "Subscriptions"));
    assert_eq!(a["role"], role, "{a}");
    assert_eq!(a["level"], 2, "{a}");
}
