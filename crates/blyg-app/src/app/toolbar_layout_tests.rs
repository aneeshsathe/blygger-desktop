//! HIG 03:L-B, the toolbar as grouped clusters (G2, G3): at most three
//! groups (the views; the post's actions; search, the inspector and the
//! one prominent action, Publish), each on a ground of its own in a bar as
//! tall as macOS 27's unified toolbar (spike L0: 52 pt, 36 pt platters,
//! the traffic lights centred), with no band, hairline or fill behind the
//! whole row, and a scroll edge effect of one height where the panes'
//! content passes under the chrome.

use std::sync::Arc;

use blyg_core::config::NewNote;
use blyg_core::config::theme::{Registry, Slot};
use blyg_core::config::{ConfigStore, MemoryTokenStore};
use blyg_core::{Backend, Item, LocalId};
use gpui_kit::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, px, size};

use crate::app::MainView;
use crate::app::bars::{TITLEBAR_H, titlebar_h};
use crate::app::reading::View as Screen;
use crate::app::studio::ViewMode;
use crate::app::toolbar::{self, Facts};
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::theme::{builtins, contrast};
use crate::type_scale::UiScale;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

/// A draft, as the fake has it.
const DRAFT: &str = "01J9QK3";

fn item(id: &str) -> Item {
    FakeBackend::with_timing(Timing::instant())
        .item(&LocalId(id.into()))
        .expect("seeded")
}

fn facts(current: Option<&Item>) -> Facts<'_> {
    Facts {
        default_private: false,
        current,
        view: ViewMode::Write,
        screen: Screen::Posts,
        reading_opened: false,
        versions_open: false,
        ai_enabled: true,
        publishing: false,
        sheet_open: false,
        new_note: NewNote::Draft,
        offline: false,
        restoring: false,
    }
}

// ------------------------------------------------------------ the groups

/// Three groups, in the HIG's order: leading, the views (how the screen
/// is laid out); in the middle, what you do to a post; trailing, search,
/// the inspector (the post's versions) and the prominent action last.
#[test]
fn the_toolbar_has_three_groups_in_order() {
    let groups = crate::keymap::TOOLBAR;
    assert_eq!(
        groups.len(),
        3,
        "at most three groups, and all three: {groups:?}"
    );
    assert_eq!(groups[0], ["ViewWrite", "ViewSplit", "ViewStudio"]);
    assert_eq!(groups[2], ["FocusSearch", "ShowVersions", "Publish"]);
    // The middle is the post's actions: each is in the File or Post menu.
    for action in groups[1] {
        let row = crate::keymap::button_row(action).unwrap_or_else(|| panic!("{action}"));
        let menu = row.menu.unwrap_or_default();
        assert!(
            menu.starts_with("Post ›") || menu.starts_with("File ›"),
            "{action} ({menu}) isn't a post action"
        );
    }
    // Every item is still a key or a menu item, with its icon bundled.
    for action in groups.iter().flat_map(|g| g.iter()) {
        let row = crate::keymap::button_row(action).unwrap_or_else(|| panic!("{action}"));
        assert!(row.menu.is_some(), "{action} has no menu item");
        let icon = row.icon.unwrap_or_else(|| panic!("{action} has no icon"));
        assert!(toolbar::icon_svg(icon).is_some(), "{action}: {icon}");
    }
}

/// Exactly one item is prominent, Publish, at the toolbar's trailing end.
#[test]
fn exactly_one_action_is_prominent_and_it_is_publish() {
    let draft = item(DRAFT);
    let public = item("01J9PX1");
    for f in [facts(None), facts(Some(&draft)), facts(Some(&public))] {
        let b = toolbar::buttons(&f, "ctrl+alt+b");
        let prominent: Vec<&str> = b.iter().filter(|b| b.prominent).map(|b| b.action).collect();
        assert_eq!(prominent, [toolbar::PROMINENT]);
        assert_eq!(toolbar::PROMINENT, "Publish");
        assert_eq!(b.last().map(|b| b.action), Some("Publish"));
        assert_eq!(b.last().map(|b| b.group), Some(2));
    }
}

/// The prominent action's label and symbol read on its accent ground in
/// every built-in theme, in front and behind another window, and under
/// Increase Contrast (7:1); the ground is the accent's hue, opaque, and the
/// symbol is one colour, not the accent. (The contrast oracle holds the
/// same pair, `prominent action ink`, with the rest.)
#[test]
fn the_prominent_action_reads_on_its_accent() {
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        let th = t.get(&id);
        let quiet = crate::theme_inactive::quiet(&th);
        let looks = [
            ("", (*th).clone()),
            (" (increased)", th.increased()),
            (" (inactive)", quiet.clone()),
            (
                " (inactive, increased)",
                crate::theme_inactive::quiet_increased(&quiet, &th),
            ),
        ];
        for (how, look) in looks {
            let p = look.palette.on_bar();
            let (ground, ink) = crate::theme_ext::prominent(&p);
            assert!(ground.a >= 1., "{id}{how}: a translucent ground");
            let c = contrast(ink, ground);
            if c < p.text_min() {
                bad.push(format!("{id}{how}: {c:.2} < {}", p.text_min()));
            }
            let accent = p.accent;
            if accent.s > 0.15 && accent.l > 0.05 && accent.l < 0.95 {
                let apart = (ground.h - accent.h).abs();
                assert!(
                    apart.min(1. - apart) < 0.03,
                    "{id}{how}: the ground {ground:?} isn't the accent {accent:?}"
                );
            }
            assert!(
                ink.s < 0.01,
                "{id}{how}: the symbol is tinted ({ink:?}); it stays monochrome"
            );
        }
    }
    assert!(bad.is_empty(), "the prominent action:\n{}", bad.join("\n"));
}

/// Publish's hover is a ground of its own, not its normal one (0.37's user
/// test: hovering it changed nothing), and its ink reads on it as well as
/// on the normal ground, in every built-in look.
#[test]
fn the_prominent_action_has_a_hover_of_its_own() {
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        let th = t.get(&id);
        for (how, look) in [("", (*th).clone()), (" (increased)", th.increased())] {
            let p = look.palette.on_bar();
            let (ground, ink) = crate::theme_ext::prominent(&p);
            let hover = crate::theme_ext::prominent_hover(&p);
            assert!(hover.a >= 1., "{id}{how}: a translucent hover");
            let apart = contrast(hover, ground);
            if apart < 1.1 {
                bad.push(format!("{id}{how}: the hover is the ground ({apart:.2}:1)"));
            }
            let c = contrast(ink, hover);
            if c < p.text_min() {
                bad.push(format!(
                    "{id}{how}: ink on the hover {c:.2} < {}",
                    p.text_min()
                ));
            }
        }
    }
    assert!(bad.is_empty(), "Publish's hover:\n{}", bad.join("\n"));
}

// ------------------------------------------------------------ the band

/// The themes' title-bar bands are retired (HIG plan, Decisions): the slot
/// is gone, and a theme file that still sets it loads without a word, the
/// line ignored, as a removed config key is. The built-ins that set it
/// load clean too.
#[test]
fn the_title_bar_band_is_retired() {
    assert_eq!(Slot::from_key("titlebar.band"), None);
    assert!(Slot::ALL.iter().all(|s| s.key() != "titlebar.band"));
    let mut r = Registry::builtin();
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    let dir = tempfile::tempdir().unwrap();
    r.add_user(
        "banded",
        "inherit = cutaway\nname = Banded\ntitlebar.band = gradient(#63803a #4f6a2b)\n",
        &dir.path().join("banded"),
    );
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    assert!(r.ids().iter().any(|id| id.as_str() == "banded"));
    // Nothing in the app draws one.
    for (path, src) in crate::platform_text::scan::crate_sources() {
        if path.ends_with("_tests.rs") {
            continue;
        }
        assert!(!src.contains("titlebar_band"), "src/{path} draws a band");
        assert!(!src.contains("title_plate"), "src/{path} plates the title");
    }
}

/// The title row paints nothing behind itself: no `p.bar` fill, no
/// hairline, no band. `p.bar` is the groups' ground only
/// (`theme_ext::bar_group`).
#[test]
fn the_title_row_has_no_fill_and_no_hairline() {
    let src = include_str!("chrome.rs");
    let start = src.find("fn render_titlebar(").expect("render_titlebar");
    let body = &src[start..];
    let end = body.find("\n    }\n").expect("its end");
    let body = &body[..end];
    for banned in [".bg(", "border_b", "bar_line", "titlebar_band"] {
        assert!(
            !body.contains(banned),
            "render_titlebar has {banned}:\n{body}"
        );
    }
    let ext = include_str!("../theme_ext.rs");
    let group = ext.find("pub fn bar_group").expect("theme_ext::bar_group");
    assert!(ext[group..].lines().take(20).any(|l| l.contains(".bar")));
}

// ------------------------------------------------------------ in a window

fn setup<'a>(
    cx: &'a mut TestAppContext,
    config: &str,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    let config = config.to_string();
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
    cx.run_until_parked();
    (view, cx)
}

fn lay_out(view: &Entity<MainView>, w: f32, h: f32, percent: f32, cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(w), px(h)));
    let scale = UiScale::from_percent(percent);
    view.update_in(cx, |v, window, cx| v.set_ui_scale(scale, window, cx));
    crate::test_wait::settle(cx);
}

fn at(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    crate::test_wait::still(cx, selector)
}

fn inside(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    let e = px(0.5);
    inner.left() >= outer.left() - e
        && inner.right() <= outer.right() + e
        && inner.top() >= outer.top() - e
        && inner.bottom() <= outer.bottom() + e
}

/// On a Mac the bar is the unified toolbar's 52 pt, the traffic lights on
/// its centre line (spike L0: close at (19, 19)). Windows draws the row
/// under its own caption, where nothing asks for macOS's height: there it
/// is a group (a 28 pt item and its padding) with 4 pt above and below,
/// 44 pt. Both platforms' figures are checked on both.
#[test]
fn the_bar_is_the_unified_toolbars_height() {
    use crate::app::bars::{TITLEBAR_H_MAC, TITLEBAR_H_WINDOWS};
    assert_eq!(TITLEBAR_H_MAC, 52.);
    let group = toolbar::ITEM_H + 2. * crate::theme::BAR_GROUP_PAD;
    assert_eq!(group, 36.);
    assert_eq!(TITLEBAR_H_WINDOWS, group + 2. * 4.);
    const { assert!(TITLEBAR_H_WINDOWS <= 44.) };
    let here = if cfg!(target_os = "windows") {
        TITLEBAR_H_WINDOWS
    } else {
        TITLEBAR_H_MAC
    };
    assert_eq!(TITLEBAR_H, here);
    assert_eq!(titlebar_h(UiScale::DEFAULT), here);
    if cfg!(target_os = "macos") {
        let lights = crate::app::bars::traffic_lights(UiScale::DEFAULT);
        assert_eq!((lights.x, lights.y), (px(19.), px(19.)));
        // 14 pt lights: centre 26, the bar's middle.
        assert_eq!(f32::from(lights.y) + 7., titlebar_h(UiScale::DEFAULT) / 2.);
    }
}

/// Each group is drawn on a ground of its own, 36 pt high and centred in
/// the bar, its items 28 pt high inside it, in order and apart; there is
/// no fourth.
#[gpui_kit::test]
fn the_groups_sit_on_their_grounds(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, CONNECTED);
    view.update_in(cx, |v, window, cx| {
        v.open(&LocalId(DRAFT.into()), window, cx)
    });
    lay_out(&view, 1600., 900., 100., cx);
    let bar = at(cx, "titlebar");
    assert_eq!(bar.size.height, px(TITLEBAR_H));
    let groups: Vec<Bounds<Pixels>> = ["tb-group-0", "tb-group-1", "tb-group-2"]
        .into_iter()
        .map(|g| at(cx, g))
        .collect();
    assert!(cx.debug_bounds("tb-group-3").is_none(), "a fourth group");
    for (n, g) in groups.iter().enumerate() {
        assert_eq!(g.size.height, px(36.), "group {n}: {g:?}");
        let gap = (TITLEBAR_H - 36.) / 2.;
        assert_eq!(g.top() - bar.top(), px(gap), "group {n} is centred: {g:?}");
        if n > 0 {
            assert!(
                g.left() > groups[n - 1].right(),
                "group {n} meets the one before"
            );
        }
    }
    let buttons = view.read_with(cx, |v, cx| v.toolbar_buttons(cx));
    for b in &buttons {
        let sel: &'static str = Box::leak(format!("tb-{}", b.action).into_boxed_str());
        let it = at(cx, sel);
        assert_eq!(it.size.height, px(28.), "{}: {it:?}", b.action);
        assert!(
            inside(it, groups[b.group]),
            "{} isn't on its group's ground",
            b.action
        );
    }
}

/// The scroll edge effect: where a pane's content passes under the chrome,
/// one edge per pane, all one height (a consistent height across the
/// panes side by side), growing with the interface's text.
#[gpui_kit::test]
fn the_scroll_edges_are_one_height_across_the_panes(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, CONNECTED);
    view.update_in(cx, |v, window, cx| {
        v.open(&LocalId(DRAFT.into()), window, cx)
    });
    // A short window, so the posts list has rows under its top to scroll.
    for percent in [100., 150.] {
        lay_out(&view, 1300., 320., percent, cx);
        view.update_in(cx, |v, _, cx| {
            let n = v.list.results().len();
            assert!(n > 4, "too few posts to scroll: {n}");
            v.list_scroll
                .scroll_to_item(n - 1, gpui_kit::ScrollStrategy::Top);
            cx.notify();
        });
        crate::test_wait::settle(cx);
        let posts = at(cx, "scroll-edge-posts");
        let editor = at(cx, "scroll-edge-editor");
        let want = crate::app::chrome::scroll_edge::edge_h(UiScale::from_percent(percent));
        assert_eq!(posts.size.height, px(want), "{percent}%: {posts:?}");
        assert_eq!(editor.size.height, posts.size.height, "{percent}%");
        let omnibar = at(cx, "omnibar");
        assert!(posts.top() >= omnibar.bottom() && editor.top() >= omnibar.bottom());
        assert!(inside(posts, at(cx, "posts-pane")), "{percent}%: {posts:?}");
        assert!(
            inside(editor, at(cx, "editor-pane")),
            "{percent}%: {editor:?}"
        );
    }
    assert!(want_grows());
}

/// The edge grows with the interface's text.
fn want_grows() -> bool {
    use crate::app::chrome::scroll_edge::edge_h;
    edge_h(UiScale::from_percent(150.)) > edge_h(UiScale::DEFAULT)
}

/// At rest, the list's edge is gone: nothing lies under it, so nothing is
/// faded (its first row starts 6 pt from the top).
#[gpui_kit::test]
fn the_posts_lists_edge_shows_only_while_it_is_scrolled(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, CONNECTED);
    lay_out(&view, 1300., 320., 100., cx);
    assert!(cx.debug_bounds("scroll-edge-posts").is_none());
}

// ------------------------------------------------------------ 0.37's user test

/// The title and the blyg switcher show at the widths people use, and never
/// go as the window widens (they went at 1440 to 1920 with a draft open:
/// the row chose labels without the title over icons with it).
#[gpui_kit::test]
fn the_title_shows_at_common_widths_and_never_goes_wider(cx: &mut TestAppContext) {
    let (view, cx) = setup(cx, CONNECTED);
    view.update_in(cx, |v, window, cx| {
        v.open(&LocalId(DRAFT.into()), window, cx)
    });
    let mut was = false;
    for w in [1100., 1280., 1440., 1600., 1920., 2560.] {
        lay_out(&view, w, 800., 100., cx);
        let shown = view.update_in(cx, |v, window, cx| {
            let fit = v.toolbar_fit(window, cx);
            v.title_shown(fit.as_ref(), window, cx)
        });
        assert!(
            shown || !was,
            "the title went when the window widened to {w}"
        );
        if w >= 1440. {
            assert!(shown, "no title at {w} wide");
        }
        was = shown;
    }
}

/// What a screen reader is told about the toolbar (the tree names
/// elements in debug builds only).
#[cfg(debug_assertions)]
mod spoken {
    use blyg_core::LocalId;
    use gpui_kit::TestAppContext;
    use gpui_kit::accesskit::Action;

    use crate::a11y_support_tests::{ax, ax_main_window, ax_run, ax_send, ax_tree};
    use crate::app::reading::View as Screen;

    /// The three groups are named groups, so VoiceOver says which one a
    /// button is in (they were bare grounds, invisible to it).
    #[gpui_kit::test]
    fn the_toolbars_groups_are_named(cx: &mut TestAppContext) {
        let (view, cx) = ax_main_window(cx);
        view.update_in(cx, |v, window, cx| {
            v.open(&LocalId("01J9QK3".into()), window, cx)
        });
        crate::test_wait::settle(cx);
        let t = ax_tree(cx);
        for (id, name) in [
            ("toolbar.views", "Views"),
            ("toolbar.post", "Post"),
            ("toolbar.search-publish", "Search and Publish"),
        ] {
            let g = ax(&t, id);
            assert_eq!(g["role"], "Group", "{id}: {g}");
            assert_eq!(g["label"], name, "{id}: {g}");
        }
    }

    /// Quick capture's button is named as its tooltip and the menu name
    /// it, and Search says where it searches: Reading's own list there,
    /// which it searches, rather than jumping to Posts without a word.
    #[gpui_kit::test]
    fn search_and_capture_say_what_they_do(cx: &mut TestAppContext) {
        let (view, cx) = ax_main_window(cx);
        let t = ax_tree(cx);
        assert_eq!(ax(&t, "toolbar.ShowCapture")["label"], "Quick capture");
        assert_eq!(ax(&t, "toolbar.FocusSearch")["label"], "Search posts");
        ax_run(cx, "ShowReading");
        let t = ax_tree(cx);
        assert_eq!(ax(&t, "toolbar.FocusSearch")["label"], "Search reading");
        ax_send(cx, "toolbar.FocusSearch", Action::Click);
        crate::test_wait::settle(cx);
        assert_eq!(
            view.read_with(cx, |v, _| v.reading.view),
            Screen::Reading,
            "Search on Reading stays on Reading"
        );
        let t = ax_tree(cx);
        let focus = t["gpui_focus"].as_str().expect("something has the keys");
        assert_eq!(
            t["nodes"][focus]["aria"]["label"], "Search reading",
            "Reading's search field has the keys"
        );
    }
}
