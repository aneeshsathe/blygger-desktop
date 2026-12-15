//! HIG plan 01:A8 (infographics and images) and A16 (colour-only state):
//! what a screen reader is told about the marks and small pictures that
//! carry meaning (a row's unread bar or dot, the lineage glyph and its
//! counts, a Posts row's saved, edited and published marks, the status
//! bar's activity sparkline, focus mode's sync dot), and that the theme's
//! ornaments, which carry none, aren't in the tree at all.
//!
//! The words come from `crate::ax_marks` (checked here directly), and the
//! window tests read them off the tree (`debug_a11y_tree_json`), which
//! names a node's element only in debug builds.

use blyg_core::Status;

use crate::ax_marks;
use crate::vm::SyncDot;

// ------------------------------------------------------------ the words

/// A row's read state, in the order the row's own badge picks it: a post
/// withdrawn says so, then one edited since you read it, then unread.
#[test]
fn a_rows_read_state_is_said_in_words() {
    assert_eq!(ax_marks::read_state(false, false, false), None);
    assert_eq!(
        ax_marks::read_state(true, false, false),
        Some(ax_marks::UNREAD)
    );
    assert_eq!(
        ax_marks::read_state(false, true, false),
        Some(ax_marks::EDITED)
    );
    assert_eq!(
        ax_marks::read_state(true, false, true),
        Some(ax_marks::WITHDRAWN)
    );
    // The state goes in the name, before the title (a description is
    // a delayed hint on macOS and unread by default on Windows).
    assert_eq!(
        crate::a11y::stated_name(Some(ax_marks::UNREAD), "Tide tables").as_ref(),
        "Unread: Tide tables"
    );
    assert_eq!(
        crate::a11y::stated_name(None, "Tide tables").as_ref(),
        "Tide tables"
    );
    assert_eq!(
        crate::a11y::stated_name(Some(ax_marks::UNREAD), " ").as_ref(),
        "Unread: Untitled"
    );
    // State, not looks: no colour or shape words.
    for w in [ax_marks::UNREAD, ax_marks::EDITED, ax_marks::WITHDRAWN] {
        assert!(crate::a11y::names_something(w), "{w:?}");
        for looks in ["dot", "bar", "blue", "accent", "orange"] {
            assert!(!w.to_lowercase().contains(looks), "{w:?} says how it looks");
        }
    }
}

/// A Posts row: the marks beside its title (saved, unpublished edits, a
/// stale quote) are its state, said in its name; its status (a published
/// post's own tip) is its description.
#[test]
fn a_posts_rows_marks_are_said_in_words() {
    assert_eq!(ax_marks::post_state(false, false, false), None);
    assert_eq!(ax_marks::post_state(true, false, false), Some("Saved"));
    assert_eq!(
        ax_marks::post_state(false, true, false),
        Some("Unpublished edits")
    );
    let all = ax_marks::post_state(true, true, true).expect("marks");
    for part in ["Saved", "unpublished edits", "stale quote"] {
        assert!(all.contains(part), "{all:?} lacks {part:?}");
    }
    let draft = ax_marks::post_description(Status::Draft, None);
    assert_eq!(draft.as_ref(), "Draft");
    let tip: gpui_kit::SharedString = "Published: v2 is public on your blyg".into();
    let public = ax_marks::post_description(Status::Public, Some(&tip));
    assert_eq!(public, tip, "the published tip, as it is");
    for s in [
        Status::Draft,
        Status::Scratch,
        Status::Withdrawn,
        Status::Private,
    ] {
        let w = ax_marks::status_words(s);
        assert!(crate::a11y::names_something(w), "{s:?}: {w:?}");
    }
}

/// A16: focus mode's sync dot isn't colour alone. Each state has its own
/// shape, so two states that differ only in colour can still be told apart.
#[test]
fn every_sync_state_has_its_own_shape() {
    let dots = [
        SyncDot::Green,
        SyncDot::Amber,
        SyncDot::Busy,
        SyncDot::Grey,
        SyncDot::Red,
    ];
    let shapes: Vec<&str> = dots
        .iter()
        .map(|d| ax_marks::sync_shape(*d).selector())
        .collect();
    let mut unique = shapes.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(
        unique.len(),
        shapes.len(),
        "two states share a shape: {shapes:?}"
    );
}

/// The activity sparkline in words: how many posts over how many days,
/// and today's.
#[test]
fn the_activity_sparkline_is_said_in_words() {
    let mut days = vec![0u32; 14];
    days[3] = 2;
    days[13] = 1;
    assert_eq!(
        ax_marks::activity(&days),
        "3 posts in the last 14 days, 1 today"
    );
    assert_eq!(ax_marks::activity(&[0; 14]), "No posts in the last 14 days");
    assert_eq!(ax_marks::activity(&[1]), "1 post in the last day, 1 today");
}

/// The lineage glyph in words: what it draws on and what draws on it, by
/// kind, with no key hint (that's the tooltip's).
#[test]
fn the_lineage_glyph_is_said_in_words() {
    use crate::app::reading::lineage_vm::{Glyph, Kinds};
    use blyg_core::profile::Relation;
    assert_eq!(Glyph::default().words(), "No lineage");
    let mut up = Kinds::default();
    up.add(Relation::Stubs, false);
    let mut down = Kinds::default();
    down.add(Relation::Quotes, false);
    down.add(Relation::Quotes, true);
    down.add(Relation::Forks, false);
    let g = Glyph { up, down };
    assert_eq!(
        g.words(),
        "Draws on 1: 1 reply; 3 known here draw on it: 1 fork, 2 quotes"
    );
    // The tooltip says the same, then the key; the words have no key.
    assert!(!g.words().contains('J'), "{}", g.words());
    assert!(
        g.tip_and_words()
            .0
            .starts_with("Draws on 1: 1 reply\n3 known here draw on it")
    );
}

// ------------------------------------------------------------ the windows

#[cfg(debug_assertions)]
mod windows {
    use std::sync::Arc;

    use blyg_core::config::MemoryTokenStore;
    use blyg_core::{Backend, ConfigStore};
    use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
    use serde_json::Value;

    use crate::a11y_support_tests::*;
    use crate::app::MainView;
    use crate::app::reading::stream_vm::ReadMode;
    use crate::fake::{FakeBackend, Timing};
    use crate::prefs::Prefs;
    use crate::test_wait::settle;

    /// The main window in theme `theme` (its ornaments drawn), on sample
    /// data, connected.
    fn themed<'a>(
        cx: &'a mut TestAppContext,
        theme: &str,
    ) -> (Entity<MainView>, &'a mut VisualTestContext) {
        let config =
            format!("# test config\nblyg-url = https://blyg.example.com\ntheme = {theme}\n");
        let prefs = Prefs::from_config(ConfigStore::in_memory(&config).config());
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::bind_keys(cx);
            crate::settings::init(
                ConfigStore::in_memory(&config),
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
        cx.simulate_resize(size(px(1600.), px(1000.)));
        settle(cx);
        (view, cx)
    }

    fn nodes(t: &Value) -> impl Iterator<Item = &Value> {
        t["nodes"].as_object().expect("nodes").values()
    }

    /// The Reader's rows say their read state: an unread row is described
    /// "Unread", a read one isn't; the lineage glyph is a button whose
    /// name says the post and its counts by kind in words.
    #[gpui_kit::test]
    fn a_reading_rows_unread_mark_and_lineage_glyph_reach_the_tree(cx: &mut TestAppContext) {
        let (view, cx) = ax_main_window_with(
            cx,
            FakeBackend::with_timing(Timing::instant()).chronological(),
        );
        view.update_in(cx, |v, window, cx| {
            v.set_read_mode(ReadMode::Reader, window, cx)
        });
        settle(cx);
        let (unread, read, glyphs) = view.read_with(cx, |v, _| {
            let rows: Vec<_> = v.reading.shown_rows().collect();
            let unread: Vec<String> = rows
                .iter()
                .filter(|r| r.is_unread() && r.state != "tombstone")
                .map(|r| crate::app::reading::vm::row_title(r))
                .collect();
            let read: Vec<String> = rows
                .iter()
                .filter(|r| !r.is_unread() && !r.edited_since_read() && r.state != "tombstone")
                .map(|r| crate::app::reading::vm::row_title(r))
                .collect();
            let glyphs: Vec<(gpui_kit::ElementId, String)> = rows
                .iter()
                .map(|r| (r, v.lineage_glyph_of(r)))
                .filter(|(_, g)| !g.is_empty())
                .map(|(r, g)| {
                    let id = crate::a11y::keyed(
                        "lineage.glyph",
                        format_args!("{}-{}", r.origin, r.remote_id),
                    );
                    (id, g.words().replacen("Draws on", "draws on", 1))
                })
                .collect();
            (unread, read, glyphs)
        });
        assert!(!unread.is_empty(), "the sample has unread posts");
        let t = ax_tree(cx);
        let rows = ax_under(&t, "reading.list", "ListBoxOption");
        assert!(!rows.is_empty());
        let (mut seen_unread, mut seen_read) = (0, 0);
        for (_, r) in &rows {
            let label = r["label"].as_str().unwrap_or_default();
            if unread
                .iter()
                .any(|u| label == format!("{}: {u}", crate::ax_marks::UNREAD))
            {
                seen_unread += 1;
            } else {
                assert!(
                    !label.starts_with(crate::ax_marks::UNREAD),
                    "only an unread row says so: {r}"
                );
            }
            if read.iter().any(|u| u == label) {
                seen_read += 1;
            }
        }
        assert!(seen_unread > 0, "an unread row is drawn: {rows:?}");
        assert!(
            seen_read > 0,
            "a read row is named by its title alone: {rows:?}"
        );

        assert!(!glyphs.is_empty(), "the sample has lineage");
        let mut drawn = 0;
        for (id, said) in &glyphs {
            let Some(key) = ax_key(&t, id.clone()) else {
                continue; // a row out of view isn't drawn
            };
            drawn += 1;
            let b = &t["nodes"][key]["aria"];
            assert_eq!(b["role"], "Button", "{b}");
            let name = b["label"].as_str().unwrap_or_default();
            assert!(
                name.starts_with("Lineage of ") && name.ends_with(&format!(": {said}")),
                "the glyph says whose it is and its own counts, and no key: {b}"
            );
        }
        assert!(drawn > 0, "a glyph is drawn");
    }

    /// The Stream's posts say their read state too (its unread dot).
    #[gpui_kit::test]
    fn a_stream_posts_unread_dot_reaches_the_tree(cx: &mut TestAppContext) {
        let (view, cx) = ax_main_window_with(
            cx,
            FakeBackend::with_timing(Timing::instant()).chronological(),
        );
        view.update_in(cx, |v, window, cx| {
            v.set_read_mode(ReadMode::Stream, window, cx)
        });
        settle(cx);
        let t = ax_tree(cx);
        let rows = ax_under(&t, "stream.list", "ListBoxOption");
        assert!(!rows.is_empty());
        assert!(
            rows.iter().any(|(_, r)| {
                r["label"]
                    .as_str()
                    .is_some_and(|l| l.starts_with("Unread: "))
            }),
            "an unread post says so: {rows:?}"
        );
    }

    /// A Posts row says its status (its description) and its marks (in
    /// its name): a published post edited since, then saved, says both.
    #[gpui_kit::test]
    fn a_posts_rows_marks_reach_the_tree(cx: &mut TestAppContext) {
        let (view, cx) = ax_main_window(cx);
        let t = ax_tree(cx);
        let rows = ax_under(&t, "posts.list", "ListBoxOption");
        assert!(!rows.is_empty());
        for (_, r) in &rows {
            let d = r["description"].as_str().unwrap_or_default();
            assert!(crate::a11y::names_something(d), "{r}");
        }
        // 01J9PX1 is published: edit it, then save it to the shelf.
        let id = blyg_core::LocalId("01J9PX1".into());
        view.update_in(cx, |v, window, cx| v.open(&id, window, cx));
        settle(cx);
        view.update_in(cx, |v, window, cx| {
            v.editor.update(cx, |s, cx| {
                let end = s.value().len();
                s.focus(window, cx);
                s.set_selected_range(end..end, cx);
            })
        });
        cx.simulate_input(" Nobody noticed.");
        settle(cx);
        ax_run(cx, "ToggleShelf");
        let (title, edited, saved) = view.read_with(cx, |v, _| {
            let item = v
                .list
                .results()
                .iter()
                .find(|i| i.local_id == id)
                .expect("listed")
                .clone();
            (
                crate::vm::item_title(&item),
                crate::vm::has_unpublished_edits(&item),
                v.list.is_on_shelf(&id),
            )
        });
        assert!(edited && saved, "edited {edited}, saved {saved}");
        let t = ax_tree(cx);
        let row = ax(&t, crate::a11y::keyed("posts.row", "01J9PX1"));
        let label = row["label"].as_str().unwrap_or_default();
        assert_eq!(label, format!("Saved, unpublished edits: {title}"), "{row}");
        assert!(
            row["description"]
                .as_str()
                .is_some_and(|d| d.starts_with("Published")),
            "{row}"
        );
    }

    /// The lineage line under the editor: the disclosure's name says the
    /// glyph's kinds and counts (the glyph itself is a drawing in it), and
    /// its open lists are groups named by their titles.
    #[gpui_kit::test]
    fn the_lineage_strip_says_its_glyph_and_names_its_columns(cx: &mut TestAppContext) {
        use crate::app::lineage_strip::{Entry, Strip};
        use crate::app::reading::lineage_vm::{Glyph, Kinds};
        use blyg_core::profile::Relation;
        let (view, cx) = ax_main_window(cx);
        view.update_in(cx, |v, window, cx| {
            v.open(&blyg_core::LocalId("01J9M2A".into()), window, cx)
        });
        settle(cx);
        let mut up = Kinds::default();
        up.add(Relation::Stubs, false);
        let glyph = Glyph {
            up,
            down: Kinds::default(),
        };
        let strip = Strip {
            glyph,
            draws_on: vec![Entry {
                origin: "https://news.example/story".into(),
                id: String::new(),
                title: "A page on news.example".into(),
                who: "news.example".into(),
                relation: Some(Relation::Stubs),
                partial: false,
                own: false,
            }],
            ..Strip::default()
        };
        view.update(cx, |v, cx| {
            v.lineage_strip_pin(strip, cx);
            v.lineage_strip.open = true;
            cx.notify();
        });
        let t = ax_tree(cx);
        let line = ax(&t, "lineage.strip");
        let label = line["label"].as_str().unwrap_or_default();
        assert!(label.contains(&glyph.words()), "{line}");
        assert!(
            ax_key(&t, "lineage.strip-glyph").is_none(),
            "the drawing is no node of its own"
        );
        let group = ax(&t, "lineage.list-draws-on");
        assert_eq!(group["role"], "Group");
        assert_eq!(group["label"], "Draws on");
    }

    /// The theme's ornaments (empty art, dividers, grounds, row shapes,
    /// markers) aren't in the tree, and a status sparkline, which shows
    /// something, is an image described in words.
    fn ornaments_are_absent_and_the_sparkline_is_described(cx: &mut TestAppContext, theme: &str) {
        let (_view, cx) = themed(cx, theme);
        let t = ax_tree(cx);
        let spark = ax(&t, "status.activity");
        assert_eq!(spark["role"], "Image");
        let d = spark["label"].as_str().unwrap_or_default();
        assert!(d.contains("in the last 14 days"), "{theme}: {d:?}");
        for n in nodes(&t) {
            let id = n["element_id"].as_str().unwrap_or_default();
            assert!(
                !id.contains("empty-art"),
                "{theme}: an ornament in the tree: {n}"
            );
        }
    }

    /// Konkan: the tide sparkline, contours and a compass rose.
    #[gpui_kit::test]
    fn konkans_ornaments_are_absent_and_its_tide_is_described(cx: &mut TestAppContext) {
        ornaments_are_absent_and_the_sparkline_is_described(cx, "konkan");
    }

    /// Fortress: the block sparkline and glyph markers.
    #[gpui_kit::test]
    fn fortresss_ornaments_are_absent_and_its_blocks_are_described(cx: &mut TestAppContext) {
        ornaments_are_absent_and_the_sparkline_is_described(cx, "fortress");
    }

    /// A16: in focus mode the sync dot is an image named by the sync
    /// state (the status bar, which says it, is folded away).
    #[gpui_kit::test]
    fn the_focus_modes_sync_dot_is_named_by_its_state(cx: &mut TestAppContext) {
        let (view, cx) = ax_main_window(cx);
        cx.simulate_keystrokes("down");
        settle(cx);
        ax_run(cx, "ToggleFocus");
        assert!(view.read_with(cx, |v, _| v.focus_on()), "in focus mode");
        let t = ax_tree(cx);
        let dot = ax(&t, "focus.sync");
        assert_eq!(dot["role"], "Image");
        let label = dot["label"].as_str().unwrap_or_default();
        assert!(
            crate::a11y::names_something(label) && label != crate::a11y::UNTITLED,
            "{dot}"
        );
        // A16: the state's own shape is drawn, in a fixed box.
        let shape = view.read_with(cx, |v, _| {
            crate::ax_marks::sync_shape(crate::vm::sync_label(v.sync, v.publishing).1)
        });
        let b = cx
            .debug_bounds(shape.selector())
            .unwrap_or_else(|| panic!("no {shape:?} shape drawn"));
        assert_eq!(b.size.width, b.size.height, "{b:?}");
        assert!(b.size.width >= px(6.) && b.size.width <= px(8.), "{b:?}");
    }
}
