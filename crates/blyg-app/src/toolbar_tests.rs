//! The toolbar (`show-buttons`): its rules without a window, then clicks,
//! tooltips and the show-buttons = false no-op in a headless GPUI window
//! against a zero-latency FakeBackend.

use std::sync::Arc;

use blyg_core::config::{MemoryTokenStore, NewNote};
use blyg_core::{Backend, ConfigStore, Item, Kind, LocalId, Status};
use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};

use super::{
    ALREADY_WITHDRAWN, Button, CLOSE_SHEET, Facts, Fit, LEFT, NEED_AI, NEED_POST, NEED_POSTS,
    NOT_SCRATCH, PROMINENT, Screen, TOO_LONG, ViewMode, buttons, fit, rule, split_shown, visible,
};
use crate::app::MainView;
use crate::app::bars::TITLEBAR_H;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn item(id: &str) -> Item {
    FakeBackend::with_timing(Timing::instant())
        .item(&LocalId(id.into()))
        .expect("seeded")
}

fn facts(current: Option<&Item>) -> Facts<'_> {
    Facts {
        default_private: false, // --- private items ---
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

fn reason(action: &str, f: &Facts) -> Option<String> {
    rule(action, f).0
}

// ------------------------------------------------------------ rules

#[test]
fn publish_on_an_over_limit_fragment_says_thread() {
    let mut long = item("01J9QK3"); // a draft fragment
    long.content_md = "x".repeat(1200);
    assert!(long.over_limit());
    assert_eq!(
        reason("Publish", &facts(Some(&long))).as_deref(),
        Some(TOO_LONG.get())
    );
    // The same text as a thread publishes.
    long.kind = Kind::Thread;
    assert_eq!(reason("Publish", &facts(Some(&long))), None);
    // A scratch note's length never blocks (promotion picks the kind).
    long.kind = Kind::Fragment;
    long.status = Status::Scratch;
    assert_eq!(reason("Publish", &facts(Some(&long))), None);
    // Nothing selected, published with no edits, empty.
    assert_eq!(reason("Publish", &facts(None)).as_deref(), Some(NEED_POST));
    let public = item("01J9PX1");
    assert!(
        reason("Publish", &facts(Some(&public)))
            .unwrap()
            .starts_with("Already published as v1")
    );
    let mut empty = item("01J9QK3");
    empty.content_md = "  ".into();
    assert_eq!(
        reason("Publish", &facts(Some(&empty))).as_deref(),
        Some("Nothing to publish yet")
    );
}

#[test]
fn make_draft_only_for_scratch_notes() {
    let draft = item("01J9QK3");
    // What the post is, then what the button is for (0.37's user test read
    // "Make draft is for scratch notes. Already a draft" as two halves).
    let r = reason("MakeDraft", &facts(Some(&draft))).unwrap();
    assert_eq!(
        r,
        "Already a draft: Make draft turns a scratch note into one"
    );
    assert!(r.ends_with(NOT_SCRATCH), "{r}");
    let public = item("01J9PX1");
    let r = reason("MakeDraft", &facts(Some(&public))).unwrap();
    assert_eq!(
        r,
        "Already on your blyg: Make draft turns a scratch note into one"
    );
    let mut scratch = item("01J9QK3");
    scratch.status = Status::Scratch;
    assert_eq!(reason("MakeDraft", &facts(Some(&scratch))), None);
    scratch.content_md.clear();
    assert_eq!(
        reason("MakeDraft", &facts(Some(&scratch))).as_deref(),
        Some("Nothing to save as a draft yet")
    );
    assert_eq!(
        reason("MakeDraft", &facts(None)).as_deref(),
        Some(NEED_POST)
    );
}

#[test]
fn versions_need_a_published_post() {
    assert_eq!(
        reason("ShowVersions", &facts(None)).as_deref(),
        Some(NEED_POST)
    );
    let draft = item("01J9QK3");
    assert_eq!(
        reason("ShowVersions", &facts(Some(&draft))).as_deref(),
        Some("Not published yet, so there's no history")
    );
    let public = item("01J9M2A");
    assert_eq!(reason("ShowVersions", &facts(Some(&public))), None);
    // Open: active, and clicking closes it.
    let f = Facts {
        versions_open: true,
        ..facts(Some(&public))
    };
    assert_eq!(rule("ShowVersions", &f), (None, true));
    // Reading screen: the open post's version list.
    let f = Facts {
        screen: Screen::Reading,
        ..facts(None)
    };
    assert!(reason("ShowVersions", &f).is_some());
    let f = Facts {
        reading_opened: true,
        ..f
    };
    assert_eq!(reason("ShowVersions", &f), None);
}

#[test]
fn delete_and_withdraw_share_a_slot() {
    let draft = item("01J9QK3");
    let mut scratch = item("01J9QK3");
    scratch.status = Status::Scratch;
    for i in [&draft, &scratch] {
        let f = facts(Some(i));
        assert!(visible("DeleteDraft", &f) && !visible("Withdraw", &f));
        assert_eq!(reason("DeleteDraft", &f), None);
    }
    // A published post shows Withdraw, never Discard.
    let public = item("01J9PX1");
    let f = facts(Some(&public));
    assert!(!visible("DeleteDraft", &f) && visible("Withdraw", &f));
    assert_eq!(reason("Withdraw", &f), None);
    let labels: Vec<&str> = buttons(&f, "").iter().map(|b| b.label).collect();
    assert!(labels.contains(&"Withdraw") && !labels.contains(&"Discard"));
    let tip = buttons(&f, "")
        .into_iter()
        .find(|b| b.action == "Withdraw")
        .unwrap()
        .tooltip;
    assert_eq!(tip, "Withdraw…", "no key: it's permanent");
    let mut withdrawn = public.clone();
    withdrawn.status = Status::Withdrawn;
    let f = facts(Some(&withdrawn));
    assert!(visible("Withdraw", &f));
    assert_eq!(reason("Withdraw", &f).as_deref(), Some(ALREADY_WITHDRAWN));
    // Nothing selected: Delete, disabled.
    let f = facts(None);
    assert!(visible("DeleteDraft", &f) && !visible("Withdraw", &f));
    assert_eq!(reason("DeleteDraft", &f).as_deref(), Some(NEED_POST));
    let sheet = Facts {
        sheet_open: true,
        ..facts(Some(&draft))
    };
    assert_eq!(reason("DeleteDraft", &sheet).as_deref(), Some(CLOSE_SHEET));
}

#[test]
fn generate_needs_an_enabled_provider() {
    let draft = item("01J9QK3");
    let off = Facts {
        ai_enabled: false,
        ..facts(Some(&draft))
    };
    assert_eq!(reason("AiGenerate", &off).as_deref(), Some(NEED_AI));
    assert_eq!(reason("AiGenerate", &facts(Some(&draft))), None);
}

#[test]
fn screens_sheets_views_and_capture() {
    let draft = item("01J9QK3");
    let reading = Facts {
        screen: Screen::Mentions,
        ..facts(Some(&draft))
    };
    for a in ["NewDraft", "Publish", "ViewWrite", "AiGenerate"] {
        assert_eq!(
            reason(a, &reading).as_deref(),
            Some(NEED_POSTS.get()),
            "{a}"
        );
    }
    assert_eq!(
        reason("ShowCapture", &reading),
        None,
        "capture works anywhere"
    );
    let sheet = Facts {
        sheet_open: true,
        ..facts(Some(&draft))
    };
    assert_eq!(reason("Publish", &sheet).as_deref(), Some(CLOSE_SHEET));
    // Search, under a sheet, says so instead of doing nothing (0.37's user
    // test pressed it under the publish sheet: silence).
    assert_eq!(reason("FocusSearch", &sheet).as_deref(), Some(CLOSE_SHEET));
    assert_eq!(reason("FocusSearch", &facts(Some(&draft))), None);
    let f = Facts {
        view: ViewMode::Focus,
        ..facts(Some(&draft))
    };
    assert!(
        rule("ViewStudio", &f).1,
        "⌃⌘E from the full editor is still it"
    );
    assert!(!rule("ViewWrite", &f).1);
}

#[test]
fn buttons_come_from_the_keymap_with_keys_in_tooltips() {
    let draft = item("01J9QK3");
    let b = buttons(&facts(Some(&draft)), "ctrl+alt+b");
    let labels: Vec<&str> = b.iter().map(|b| b.label).collect();
    assert_eq!(
        labels,
        [
            "Write",
            "Preview",
            "Full editor",
            "New",
            "Make draft",
            "Generate",
            "Discard",
            "Capture",
            "Search",
            "Versions",
            "Publish"
        ]
    );
    let tip = |a: &str| b.iter().find(|b| b.action == a).unwrap().tooltip.clone();
    // The key as this platform shows it (⌘⏎ on macOS, Ctrl+Enter on Windows).
    let key = |k: &str| crate::keymap::glyphs(&crate::keymap::keys(k));
    assert_eq!(tip("Publish"), format!("Publish  {}", key("cmd-enter")));
    assert_eq!(tip("NewDraft"), format!("New draft  {}", key("cmd-n")));
    assert_eq!(
        tip("ViewStudio"),
        format!("Full editor: editor + preview  {}", key("cmd-3"))
    );
    let hotkey = crate::prefs::hotkey_glyphs;
    assert_eq!(
        tip("ShowCapture"),
        format!("Quick capture  {}", hotkey("ctrl+alt+b"))
    );
    assert_eq!(
        tip("DeleteDraft"),
        format!(
            "Discard draft or scratch note…  {}",
            key("cmd-shift-backspace")
        )
    );
    let scratchy = Facts {
        new_note: NewNote::Scratch,
        ..facts(Some(&draft))
    };
    let b = buttons(&scratchy, "cmd+shift+space");
    let tip = |a: &str| b.iter().find(|b| b.action == a).unwrap().tooltip.clone();
    assert_eq!(
        tip("NewDraft"),
        format!("New scratch note  {}", key("cmd-n"))
    );
    assert_eq!(
        tip("ShowCapture"),
        format!("Quick capture  {}", hotkey("cmd+shift+space"))
    );
}

#[test]
fn the_row_fits_or_drops_labels() {
    // Labels and title; icons with the title before labels without it;
    // labels only when the icons can't keep the title either; icons only.
    assert_eq!(
        fit(1600., 678., 318., 300., 170.),
        Fit::Labels { title: true }
    );
    assert_eq!(
        fit(1100., 678., 318., 300., 170.),
        Fit::Icons { title: true }
    );
    assert_eq!(
        fit(900., 678., 318., 300., 170.),
        Fit::Icons { title: true }
    );
    assert_eq!(
        fit(1000., 600., 500., 300., 170.),
        Fit::Labels { title: false }
    );
    assert_eq!(
        fit(640., 678., 318., 300., 170.),
        Fit::Icons { title: false }
    );
}

/// The title (and the blyg switcher, drawn with it) never goes as the
/// window widens: 0.37's user test widened a window from 1280 to 1440 and
/// lost it, the row having chosen labels without the title over icons
/// with it.
#[test]
fn widening_the_window_never_hides_the_title() {
    for (labels, icons, switcher, title) in [
        (678., 318., 300., 170.),
        (900., 420., 320., 240.),
        (1100., 500., 280., 300.),
    ] {
        let mut shown = false;
        for w in (500..3200).step_by(10) {
            let now = fit(w as f32, labels, icons, switcher, title).title();
            assert!(
                now || !shown,
                "the title went at {w} wide ({labels}, {icons}, {switcher}, {title})"
            );
            shown = now;
        }
        assert!(shown, "the title never showed");
    }
}

/// The one prominent action is the last tool to fold into "»" (HIG 03:L-B,
/// `toolbars § Actions`): cutting from the end would put Publish there
/// first. For every count the row keeps, Publish is in it while any tool
/// shows, the others are the first ones, and both halves keep their order.
#[test]
fn publish_is_the_last_tool_to_fold() {
    let draft = item("01J9QK3");
    let all = buttons(&facts(Some(&draft)), "");
    let names = |b: &[Button]| b.iter().map(|b| b.action).collect::<Vec<_>>();
    let every = names(&all);
    assert!(every.contains(&PROMINENT), "{every:?}");
    let others: Vec<_> = every.iter().copied().filter(|a| *a != PROMINENT).collect();
    for n in 1..all.len() {
        let (shown, hidden) = split_shown(all.clone(), n);
        let (shown, hidden) = (names(&shown), names(&hidden));
        assert_eq!(shown.len(), n);
        assert!(shown.contains(&PROMINENT), "{n}: {shown:?}");
        let kept: Vec<_> = shown.iter().copied().filter(|a| *a != PROMINENT).collect();
        assert_eq!(kept, others[..n - 1], "{n}");
        assert_eq!(hidden, others[n - 1..], "{n}");
        let in_order = |part: &[&str]| {
            let at: Vec<_> = part
                .iter()
                .map(|a| every.iter().position(|b| b == a))
                .collect();
            at.windows(2).all(|w| w[0] < w[1])
        };
        assert!(
            in_order(&shown) && in_order(&hidden),
            "{shown:?} {hidden:?}"
        );
    }
    // None kept: everything is in "»".
    let (shown, hidden) = split_shown(all.clone(), 0);
    assert!(shown.is_empty());
    assert_eq!(names(&hidden), every);
}

// ------------------------------------------------------------ in a window

fn setup<'a>(
    cx: &'a mut TestAppContext,
    config: &str,
) -> (
    Entity<MainView>,
    Arc<FakeBackend>,
    &'a mut VisualTestContext,
) {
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
    let f2 = fake.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(
            backend,
            Some(f2),
            prefs,
            std::time::Instant::now(),
            window,
            cx,
        )
    });
    cx.run_until_parked();
    (view, fake, cx)
}

use crate::test_wait::still as settled_bounds;

/// Scroll the Settings page until `selector` is inside the window, so a
/// click lands on it whatever the runner's window height and font metrics.
pub(crate) fn scroll_into_view(cx: &mut VisualTestContext, selector: &'static str) {
    for _ in 0..40 {
        let b = settled_bounds(cx, selector);
        let view_h = cx.update(|window, _| window.viewport_size().height);
        if b.bottom() <= view_h - gpui_kit::px(8.) {
            return;
        }
        let sheet = cx.debug_bounds("settings-scroll").expect("settings sheet");
        // At the page's left margin, over no chip: a chip under the pointer
        // shows its hint, and the page under it moves.
        let at = gpui_kit::point(sheet.left() + gpui_kit::px(4.), sheet.center().y);
        cx.simulate_event(gpui_kit::ScrollEvent {
            position: at,
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                gpui_kit::px(0.),
                gpui_kit::px(-120.),
            )),
            ..Default::default()
        });
        // Bounds come from the last frame: draw one before reading them.
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    panic!("couldn't scroll {selector} into view");
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let b = settled_bounds(cx, selector);
    cx.simulate_click(b.center(), Modifiers::none());
    cx.run_until_parked();
}

fn button(view: &Entity<MainView>, action: &str, cx: &mut VisualTestContext) -> Button {
    view.read_with(cx, |v, cx| {
        v.toolbar_buttons(cx)
            .into_iter()
            .find(|b| b.action == action)
            .unwrap()
    })
}

#[gpui_kit::test]
fn clicking_publish_opens_the_publish_sheet(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx, CONNECTED);
    // The first post (a draft fragment) is selected on launch.
    assert!(button(&view, "Publish", cx).enabled());
    assert!(cx.debug_bounds("toolbar").is_some());
    click(cx, "tb-Publish");
    view.read_with(cx, |v, _| {
        assert!(
            matches!(
                v.sheet.get(),
                Some(crate::app::PublishSheet {
                    next_version: 1,
                    ..
                })
            ),
            "the publish sheet is open"
        );
    });
    // With the sheet up, the post buttons wait for it.
    assert_eq!(
        button(&view, "MakeDraft", cx).reason.as_deref(),
        Some(CLOSE_SHEET)
    );
}

#[gpui_kit::test]
fn clicking_views_and_new_does_what_the_keys_do(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx, CONNECTED);
    assert!(button(&view, "ViewWrite", cx).active);
    click(cx, "tb-ViewStudio");
    assert_eq!(view.read_with(cx, |v, _| v.studio.view), ViewMode::Studio);
    assert!(button(&view, "ViewStudio", cx).active);
    click(cx, "tb-ViewWrite");
    assert_eq!(view.read_with(cx, |v, _| v.studio.view), ViewMode::Write);
    // A disabled button does nothing: Versions on a never-published draft.
    let b = button(&view, "ShowVersions", cx);
    assert_eq!(
        b.reason.as_deref(),
        Some("Not published yet, so there's no history")
    );
    click(cx, "tb-ShowVersions");
    assert!(view.read_with(cx, |v, _| v.reading.own.is_none() && v.toast.is_none()));
}

#[gpui_kit::test]
fn disabled_reasons_in_the_window(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx, CONNECTED);
    // No AI enabled in this config.
    assert_eq!(
        button(&view, "AiGenerate", cx).reason.as_deref(),
        Some(NEED_AI)
    );
    // The selected draft grows past 1000: Publish says ⌃⌘T.
    let id = LocalId("01J9QK3".into());
    fake.save(&id, &"word ".repeat(260)).unwrap();
    view.update_in(cx, |v, window, cx| v.refresh_from_backend(window, cx));
    cx.run_until_parked();
    assert_eq!(
        button(&view, "Publish", cx).reason.as_deref(),
        Some(TOO_LONG.get())
    );
    assert!(
        button(&view, "MakeDraft", cx)
            .reason
            .unwrap()
            .ends_with(NOT_SCRATCH)
    );
}

#[gpui_kit::test]
fn show_buttons_false_draws_no_toolbar(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx, &format!("{CONNECTED}show-buttons = false\n"));
    assert!(cx.debug_bounds("toolbar").is_none());
    assert!(cx.debug_bounds("tb-Publish").is_none());
    assert!(view.read_with(cx, |v, _| !v.prefs.show_buttons));
    let fitted = cx.update(|window, cx| view.read(cx).toolbar_fit(window, cx).is_none());
    assert!(fitted, "no toolbar layout at all");
}

#[gpui_kit::test]
fn the_toolbar_stays_in_the_title_bar(cx: &mut TestAppContext) {
    let (_view, _fake, cx) = setup(cx, CONNECTED);
    let bar = cx.debug_bounds("toolbar").expect("toolbar");
    assert!(f32::from(bar.origin.y) >= 0. && f32::from(bar.size.height) <= TITLEBAR_H);
    // Every button sits inside it, clear of the traffic lights.
    let b = cx.debug_bounds("tb-ShowCapture").expect("capture button");
    assert!(f32::from(b.origin.x) >= LEFT);
    assert!(f32::from(b.origin.y + b.size.height) <= TITLEBAR_H);
}

#[gpui_kit::test]
fn settings_toggle_writes_show_buttons_and_reload_reads_it(cx: &mut TestAppContext) {
    let (view, _fake, main) = setup(cx, CONNECTED);
    main.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
    main.run_until_parked();
    // Settings is a window of its own (HIG 02:T10).
    let cx = &mut crate::app::settings_window::test_cx(main);
    // Let the page finish drawing, so the chip is where it'll be
    // clicked: step the animation until the chip stops moving. (A fixed
    // three steps was sometimes short, and always on Windows.)
    let mut last = None;
    for _ in 0..40 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(150));
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let now = cx.debug_bounds("show-buttons-off");
        if now.is_some() && now == last {
            break;
        }
        last = now;
    }
    scroll_into_view(cx, "show-buttons-off");
    click(cx, "show-buttons-off");
    assert!(view.read_with(cx, |v, _| !v.prefs.show_buttons));
    let text = cx.update(|_, cx| {
        crate::settings::get(cx)
            .store
            .text()
            .unwrap_or_default()
            .to_string()
    });
    assert!(text.contains("show-buttons = false"), "{text}");
    cx.simulate_keystrokes("escape");
    let cx = main;
    cx.run_until_parked();
    assert!(cx.debug_bounds("toolbar").is_none());

    // Edited in the file, then ⌘⇧, : picked up live.
    cx.update(|_, cx| {
        crate::settings::write(
            &[(
                "show-buttons",
                blyg_core::config::Change::Set("true".into()),
            )],
            cx,
        )
        .unwrap();
    });
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-,"));
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.prefs.show_buttons));
    assert!(cx.debug_bounds("toolbar").is_some());
}

// ------------------------------------------------------------ the Settings page

/// Every row of Settings, top to bottom.
const SETTINGS_ROWS: &[&str] = &[
    "WRITING FONT",
    "INTERFACE FONT",
    "WRITING SIZE",
    "INTERFACE SIZE",
    "THEME",
    "LAYOUT",
    "QUIET WRITING", // --- quiet ---
    "BUTTONS",
    "SERENDIPITY",
    "SOUNDS",
    "NEARBY",
    "READING",
    "CHANGELOG",
    "BACKGROUND",
    "QUICK CAPTURE",
    "AI",
    "NOTES FOLDERS",
    "CONFIG FILE",
    "HELP",
];

/// Chips with long labels, or in long rows, that once ran off the edge.
const SETTINGS_CHIPS: &[&str] = &[
    "usz-200",
    "th-aizome",
    "show-buttons-off",
    "sounds-quiet",
    "nearby-local",
    "nearby-rerank",
    "author-site-on",
    "changelog-reader-summary",
    "changelog-page-summary",
    "bg-rule-minor",
    "bg-rule-burst", // studio 0.64's longest rule
    "ai-open-settings",
    "ext-vault",
];

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// Settings fills the window below the title bar, and in a narrow window
/// with the biggest text size and a wide interface font, every row and
/// every chip stays inside the content column: chips and prose wrap.
#[gpui_kit::test]
fn settings_is_a_page_and_nothing_runs_past_its_edge(cx: &mut TestAppContext) {
    let config = format!(
        "{CONNECTED}font-size = {}\nfont-family-ui = menlo\n",
        crate::prefs::MAX_SIZE
    );
    let (view, _fake, main) = setup(cx, &config);
    main.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
    main.run_until_parked();
    assert!(view.read_with(main, |v, _| v.settings.is_some()));
    // Settings is a window of its own (HIG 02:T10), here a small one.
    let cx = &mut crate::app::settings_window::test_cx(main);
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(800.), gpui_kit::px(600.)));
    // The blyg's changelog choices, as a studio 0.58 or later has them.
    view.update(cx, |v, cx| {
        v.reading.changelogs.settings = crate::app::reading::Load::Ready(Default::default());
        cx.notify();
    });
    cx.run_until_parked();

    let win = cx.update(|window, _| window.viewport_size());
    let page = settled_bounds(cx, "settings-page");
    assert_eq!(page.left(), gpui_kit::px(0.));
    assert_eq!(page.right(), win.width);
    assert_eq!(
        page.top(),
        gpui_kit::px(0.),
        "under the window's own title bar"
    );
    assert_eq!(page.bottom(), win.height);
    let content = settled_bounds(cx, "settings-content");
    assert!(content.left() >= page.left() && content.right() <= page.right());

    let inside = |cx: &mut VisualTestContext, sel: &'static str| {
        let b = cx
            .debug_bounds(sel)
            .unwrap_or_else(|| panic!("{sel} isn't in Settings"));
        let pad = gpui_kit::px(crate::app::settings_page::CONTENT_PAD);
        assert!(
            b.left() >= content.left() + pad
                && b.right() <= content.right() - pad + gpui_kit::px(0.5),
            "{sel} {b:?} runs past the content column {content:?}"
        );
    };
    for label in SETTINGS_ROWS {
        inside(cx, leak(format!("settings-row-{label}")));
        inside(cx, leak(format!("settings-cell-{label}")));
    }
    for chip in SETTINGS_CHIPS {
        inside(cx, chip);
    }

    // A wide window: the column stops at a readable width, centred.
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1600.), gpui_kit::px(900.)));
    let content = settled_bounds(cx, "settings-content");
    assert!(content.size.width <= gpui_kit::px(crate::app::settings_page::CONTENT_MAX_W));
    let page = settled_bounds(cx, "settings-page");
    let (l, r) = (content.left() - page.left(), page.right() - content.right());
    assert!((l - r).abs() <= gpui_kit::px(1.), "centred: {l:?} / {r:?}");

    // esc closes it, and ⌘, opens it again.
    cx.simulate_keystrokes("escape");
    main.run_until_parked();
    assert!(view.read_with(main, |v, _| v.settings.is_none()));
    assert!(main.debug_bounds("settings-page").is_none());
    main.simulate_keystrokes(&crate::keymap::keys("cmd-,"));
    main.run_until_parked();
    let cx = &mut crate::app::settings_window::test_cx(main);
    assert!(cx.debug_bounds("settings-page").is_some());
}

/// --- ux 0.29 --- The toolbar's icons read on the title bar in every
/// built-in theme: an enabled icon is drawn in a colour of at least 4.5:1
/// on the bar, so its thin, antialiased strokes still clear the 3:1 that
/// icons need (the pass measured 1.6–2.8:1 from pixels when they were drawn
/// in the bar's muted colour).
#[test]
fn toolbar_icons_read_on_the_bar_in_every_theme() {
    let t = crate::theme::builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        let full = t.get(&id).palette;
        let p = full.on_bar();
        let ratio = crate::theme::contrast(super::icon_color(&p, true, false), full.bar);
        if ratio < 4.5 {
            bad.push(format!("{id}: {ratio:.2}:1"));
        }
    }
    assert!(
        bad.is_empty(),
        "toolbar icons under 4.5:1 on the bar:\n{}",
        bad.join("\n")
    );
}

/// HIG plan 01, O2: `burrow-verify.sh ax` checks the running window's AX
/// tree for the toolbar's buttons by identifier and name, reading this
/// build's `blygger +toolbar` (`ax_expectations`). Every button is listed
/// once: its action, when it shows, the `AXIdentifier` it is to carry
/// (`ax_id`: `toolbar.<Action>`), and the names it may go by. The "when"
/// agrees with `visible` for no post, a draft and a published post.
#[test]
fn the_ax_expectations_name_every_button_and_say_when_it_shows() {
    let out = super::ax_expectations();
    let rows: Vec<Vec<&str>> = out
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split('\t').collect())
        .collect();
    let all: Vec<&str> = crate::keymap::TOOLBAR
        .iter()
        .flat_map(|g| g.iter().copied())
        .collect();
    assert_eq!(
        rows.iter().map(|r| r[0]).collect::<Vec<_>>(),
        all,
        "one row per toolbar button, in order:\n{out}"
    );
    let draft = item("01J9QK3");
    let public = item("01J9PX1");
    let states = [facts(None), facts(Some(&draft)), facts(Some(&public))];
    for r in &rows {
        assert_eq!(r.len(), 4, "action, presence, identifier, names: {r:?}");
        assert_eq!(r[2], super::ax_id(r[0]), "{r:?}");
        assert_eq!(r[2], format!("toolbar.{}", r[0]), "the id scheme: {r:?}");
        let names: Vec<&str> = r[3].split('|').collect();
        assert!(
            names.iter().all(|n| n.chars().any(char::is_alphanumeric)),
            "a name needs a letter or digit: {r:?}"
        );
        let label = crate::keymap::button_row(r[0])
            .and_then(|k| k.button)
            .unwrap();
        assert!(names.contains(&label), "{r:?} lacks its label {label}");
        match r[1] {
            "always" => assert!(states.iter().all(|f| visible(r[0], f)), "{r:?}"),
            "one-of" | "if-shown" => {}
            other => panic!("unknown presence {other} in {r:?}"),
        }
    }
    // The Delete/Withdraw slot: exactly one of its buttons shows.
    for f in &states {
        let shown = rows
            .iter()
            .filter(|r| r[1] == "one-of" && visible(r[0], f))
            .count();
        assert_eq!(shown, 1, "{out}");
    }
    // Publish goes by every label the blyg's settings can give it, read
    // from `publish_button` itself rather than a copy of its words.
    let publish = rows.iter().find(|r| r[0] == "Publish").unwrap();
    for default in [
        blyg_core::Visibility::Public,
        blyg_core::Visibility::Private,
    ] {
        for status in [
            Status::Draft,
            Status::Scratch,
            Status::Public,
            Status::Private,
            Status::Withdrawn,
        ] {
            for version in [0, 1, 2] {
                let label = crate::app::reading::private::publish_button(default, status, version);
                assert!(
                    publish[3].split('|').any(|n| n == label),
                    "{publish:?} lacks {label}"
                );
            }
        }
    }
}

/// `blygger +toolbar` reads the config it would run with: with
/// `show-buttons = false` no toolbar is drawn, so it refuses (exit 1, and
/// says why) rather than list buttons the window can't have.
#[test]
fn the_toolbar_list_refuses_when_show_buttons_is_off() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config");
    let mut load =
        || blyg_core::ConfigStore::open(blyg_core::config::ConfigFiles::single(file.clone()));
    std::fs::write(&file, "").unwrap();
    let on = crate::cli::exec("+toolbar", &[], &mut load);
    assert_eq!(on.code, 0, "{}", on.stderr);
    assert!(on.stdout.contains("\ttoolbar.Publish\t"), "{}", on.stdout);
    std::fs::write(&file, "show-buttons = false\n").unwrap();
    let off = crate::cli::exec("+toolbar", &[], &mut load);
    assert_eq!(off.code, 1, "{}", off.stdout);
    assert!(off.stdout.is_empty(), "{}", off.stdout);
    assert!(
        off.stderr.contains("show-buttons = false"),
        "{}",
        off.stderr
    );
}
