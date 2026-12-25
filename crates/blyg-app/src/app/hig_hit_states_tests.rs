//! O3, hit targets: the states no demo scene reaches (a split, the quote
//! tray, a trail, a broken config, a blyg that is out of date or not
//! connected, …), built here and measured like the scenes. The law, the
//! measuring and the two reviewed lists are `hig_visual_tests/hit_walk_tests.rs`.

use std::sync::Arc;

use blyg_core::agentic::{DEFAULT_FEED, Present};
use blyg_core::agentic_write::{AgentInput, EditionInput, EntryInput, SectionInput};
use blyg_core::{Backend, LocalId, RemoteId, SubId};
use gpui_kit::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, px, size};

use crate::app::MainView;
use crate::app::browser::automation::runner::Confirm;
use crate::app::reading::View;
use crate::app::reading::stream_vm::ReadMode;
use crate::connection::{Connection, Disconnected, Mode, SwitchBackend, fake_verifier};
use crate::fake::FakeBackend;
use crate::hig_visual_tests::hit_walk_tests::{
    Target, demo, drawn, drawn_everywhere, init, part, window,
};
use crate::test_wait::settle;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";
const DRAFT: &str = "01J9QK3";
const PUBLIC: &str = "01J9PX1";
const LIN_GARDENS: &str = "01k211n0gardens00000000001";
/// Rue stubbed it and Ada quoted it, so its lineage strip has rows.
const FRICTION: &str = "01J9M2A";

type Main = Entity<MainView>;

/// Builds the state from the main window.
type Act = fn(&Main, &Arc<FakeBackend>, &mut VisualTestContext);

/// Each state: its name, the config file, how to reach it.
const STATES: &[(&str, &str, Act)] = &[
    ("split", CONNECTED, split),
    ("find bar", CONNECTED, find_bar),
    ("proofread", CONNECTED, proofread),
    ("tray", CONNECTED, tray),
    ("trail", CONNECTED, trail),
    (
        "config problems",
        "blyg-url = https://blyg.example.com\nno-such-option = 1\n",
        |_, _, _| {},
    ),
    ("outdated server", CONNECTED, outdated_server),
    ("studio update", CONNECTED, studio_update),
    ("new token", CONNECTED, new_token),
    ("macro post", CONNECTED, macro_post),
    ("clipboard offer", CONNECTED, clipboard_offer),
    ("lineage strip", CONNECTED, lineage_strip),
    ("note history", CONNECTED, note_history),
    ("notes selection", CONNECTED, notes_selection),
    ("grouped edition", CONNECTED, grouped_edition),
    ("retained pin", CONNECTED, retained_pin),
    ("failed read", CONNECTED, failed_read),
    ("front page picker", CONNECTED, front_page_picker),
    ("single palette", CONNECTED, single_palette),
    (
        "sign out",
        "blyg-url = https://blyg.example.com\nblyg = https://notes.example.com\n",
        sign_out,
    ),
    ("hover card", CONNECTED, hover_card),
    ("shelf", CONNECTED, shelf),
    ("pages read", CONNECTED, pages_read),
    (
        "notes folder",
        "blyg-url = https://blyg.example.com\nextension = markdown-notes\n\
         extension-setting = markdown-notes vault=/notes/Garden\n",
        |view, _, cx| demo(view, "settings-full", cx),
    ),
    ("tools menu", CONNECTED, |view, _, cx| {
        title_menu(view, 1.25, "tb-more", cx)
    }),
    ("views menu", CONNECTED, |view, _, cx| {
        title_menu(view, 2., "view-menu", cx)
    }),
    // --- video clips --- Settings › VIDEO CLIPS, on a blyg that takes them.
    ("clip settings", CONNECTED, |view, fake, cx| {
        fake.set_clip_settings(Some(blyg_core::video_clips::ClipSettings {
            mb: Some(7),
            max: Some(100),
            ceiling: Some(49),
        }));
        demo(view, "settings-full", cx)
    }),
    // --- parity WP12 --- Help › Error Log…, with an error in it.
    ("error log", CONNECTED, error_log),
    // --- parity WP6 --- an edition with a draft thread: Open as a Thread.
    ("edition thread", CONNECTED, edition_thread),
    // --- parity WP11 --- Blyg › Set Up Your Blyg…: a choice made (Mode,
    // with Keep it), the Writing step's picker, a what's-new walk with a
    // check flipped, Review, and the Read step after the save.
    ("blyg setup", CONNECTED, |view, fake, cx| {
        blyg_setup(view, fake, Some(1), cx)
    }),
    ("blyg setup writing", CONNECTED, |view, fake, cx| {
        blyg_setup(view, fake, Some(5), cx)
    }),
    ("blyg setup new", CONNECTED, blyg_setup_new),
    ("blyg setup review", CONNECTED, |view, fake, cx| {
        blyg_setup(view, fake, Some(7), cx)
    }),
    ("blyg setup done", CONNECTED, |view, fake, cx| {
        blyg_setup(view, fake, None, cx)
    }),
    // esc with a change: the walk asks before it discards it.
    ("blyg setup leaving", CONNECTED, |view, fake, cx| {
        blyg_setup(view, fake, Some(1), cx);
        view.update(cx, |v, cx| {
            if let Some(s) = v
                .sheet
                .get_mut::<crate::app::onboarding::blyg_setup::BlygSetupSheet>()
            {
                s.leaving = true;
            }
            cx.notify();
        });
        settle(cx);
    }),
    // Last: it connects the app, which later states would see.
    ("outdated server in About", CONNECTED, outdated_about),
];

/// What each state is here to measure (the start of the AX identifier).
const HELD: &[(&str, &str)] = &[
    ("split", "split.close"),
    ("split", "split.divider"),
    ("find bar", "find."),
    ("tray", "tray.chip"),
    ("tray", "tray.drop"),
    ("trail", "trails.stop"),
    ("trail", "trails.remove-stop"),
    ("trail", "trails.next"),
    ("config problems", "problems.open"),
    ("config problems", "problems.dismiss"),
    ("outdated server", "status.server-help"),
    ("studio update", "studio.update-link"),
    ("studio update", "site.release-notes"),
    ("disconnected", "status.sync"),
    ("disconnected", "posts.empty-connect"),
    ("disconnected", "posts.empty-sample"),
    ("new token", "access.res"),
    ("macro post", "macro.myself"),
    ("clipboard offer", "capture.clip"),
    ("lineage strip", "lineage."),
    ("note history", "note.history"),
    ("notes selection", "notes.quote-selection"),
    ("grouped edition", "agentic.also"),
    ("retained pin", "reading.retained-pin"),
    ("failed read", "reading.retry"),
    ("front page picker", "site.pick-cancel"),
    ("single palette", "site.palette-dark"),
    ("sign out", "switcher.signout-cancel"),
    ("hover card", "hover."),
    ("shelf", "shelf.row"),
    ("pages read", "tk.read-url"),
    ("notes folder", "ext.vault-remove"),
    ("tools menu", "toolbar.more"),
    ("tools menu", "more-tools."),
    ("views menu", "view.menu"),
    ("views menu", "views."),
    ("clip settings", "clips.mb-"),
    ("clip settings", "clips.max-"),
    ("outdated server in About", "about.server-help"),
    ("error log", "error-log."),
    ("edition thread", "agentic.open-thread"),
    ("blyg setup", "blyg-setup.step"),
    ("blyg setup", "blyg-setup.back"),
    ("blyg setup", "blyg-setup.next"),
    ("blyg setup", "blyg-setup.mode-"),
    ("blyg setup", "blyg-setup.keep"),
    ("blyg setup", "blyg-setup.skip"),
    ("blyg setup writing", "blyg-setup.picker-"),
    ("blyg setup new", "blyg-setup.everything"),
    ("blyg setup new", "blyg-setup.check"),
    ("blyg setup review", "blyg-setup.finish"),
    ("blyg setup done", "blyg-setup.discover"),
    ("blyg setup done", "blyg-setup.start-writing"),
    ("blyg setup leaving", "blyg-setup.discard"),
    ("blyg setup leaving", "blyg-setup.keep-editing"),
];

fn keys(cx: &mut VisualTestContext, k: &str) {
    cx.simulate_keystrokes(&crate::keymap::keys(k));
    settle(cx);
}

fn open(view: &Main, which: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| {
        v.open(&LocalId(which.into()), window, cx)
    });
    settle(cx);
}

/// A held post, selected and open in Reading.
fn read(view: &Main, mode: ReadMode, sub: &str, id: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| {
        v.set_read_mode(mode, window, cx);
        if v.reading.view != View::Reading {
            v.show_view(View::Reading, window, cx);
        }
        let key = (SubId::from(sub), RemoteId::from(id));
        v.reading.sel = Some(key.clone());
        v.open_reading(key, window, cx);
        window.focus(&v.reading.focus, cx);
    });
    settle(cx);
}

fn split(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    open(view, DRAFT, cx);
    open(view, PUBLIC, cx);
    keys(cx, "alt-cmd-enter");
}

/// The editor's find bar, open on a word the draft has.
fn find_bar(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    open(view, DRAFT, cx);
    keys(cx, "cmd-f");
    cx.simulate_input("the");
    settle(cx);
}

/// Proofread's list of fixes, each a checkbox, from a scripted provider
/// (never a real AI or CLI).
fn proofread(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    let reply = r#"[{"original":"teh","replacement":"the","reason":"typo"},
        {"original":"adn","replacement":"and","reason":"typo"}]"#;
    let empty = std::env::temp_dir().join("blygger-hit-states-no-cli");
    let _ = std::fs::create_dir_all(&empty);
    cx.update(|_, cx| {
        cx.set_global(crate::ai::AiGlobal {
            test_provider: Some(Arc::new(crate::ai::tests_support::FakeProvider::replying(
                &[reply],
            ))),
            timeout: Some(std::time::Duration::from_secs(60)),
            endpoints: Some(blyg_ai::Endpoints {
                cli: blyg_ai::cli::CliLocator::only(&empty),
                ..blyg_ai::Endpoints::default()
            }),
        })
    });
    open(view, DRAFT, cx);
    view.update_in(cx, |v, window, cx| {
        let old = v.editor.read(cx).value().to_string();
        v.splice_editor(&old, "teh harbour adn the fog.", Some(0), window, cx);
    });
    settle(cx);
    keys(cx, "ctrl-cmd-g");
    keys(cx, "5"); // Proofread
    crate::test_wait::settle_drawn(cx);
}

fn tray(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    read(view, ReadMode::Stream, "sub-lin", LIN_GARDENS, cx);
    keys(cx, "q");
}

fn trail(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    read(view, ReadMode::Stream, "sub-lin", LIN_GARDENS, cx);
    keys(cx, "t");
    cx.simulate_input("weeding");
    keys(cx, "enter");
    cx.simulate_input("gardens get weeded");
    keys(cx, "enter");
}

fn outdated_server(view: &Main, fake: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    fake.trigger_server_outdated();
    crate::test_wait::until(cx, "the notice", |cx| {
        view.read_with(cx, |v, _| v.render_server_notice().is_some())
    });
}

fn studio_update(view: &Main, fake: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    fake.set_studio_latest("0.99.0");
    demo(view, "site-updates", cx);
}

fn new_token(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    demo(view, "aa-access", cx);
    keys(cx, "n");
}

fn macro_post(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    let (reply, _answer) = async_channel::bounded(1);
    let info = Confirm {
        site: "Example".into(),
        payload: "Pools at dusk".into(),
        read_back: "Pools at dusk".into(),
        differs: false,
    };
    view.update_in(cx, |v, window, cx| {
        v.macro_show_post(info, reply, window, cx)
    });
    settle(cx);
}

fn clipboard_offer(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let mut w = crate::capture_service::ClipWatch::default();
        let now = std::time::Instant::now();
        w.observe(Some("before".into()), now);
        w.observe(Some("Scarcity with a schedule.".into()), now);
        cx.set_global(w);
    });
    demo(view, "capture", cx);
}

fn lineage_strip(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    open(view, FRICTION, cx);
    view.update(cx, |v, cx| v.lineage_strip_toggle(cx));
    crate::test_wait::until(cx, "the strip's lists", |cx| {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.debug_bounds("lineage-strip-lists").is_some()
    });
}

fn note_history(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    demo(view, "aa-publish", cx);
    view.update(cx, |v, cx| {
        let s = v
            .sheet
            .get_mut::<crate::app::sheet::publish::PublishSheet>()
            .expect("the publish sheet");
        s.ai.history_offered = true;
        cx.notify();
    });
    settle(cx);
}

fn notes_selection(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    open(view, DRAFT, cx);
    view.update_in(cx, |v, window, cx| {
        v.open_notes(window, cx);
        let editor = v.notes.editor.clone().expect("the notes' editor");
        editor.update(cx, |e, cx| {
            e.replace("An idea to keep.".to_string(), window, cx);
        });
    });
    settle(cx);
    view.update(cx, |v, cx| {
        let editor = v.notes.editor.clone().expect("the notes' editor");
        let at = editor.read(cx).value().find("idea").expect("the note");
        editor.update(cx, |e, cx| e.set_selected_range(at..at + 4, cx));
        cx.notify();
    });
    settle(cx);
}

/// An edition with two posts on one story: the second is an "also" line.
fn grouped_edition(view: &Main, fake: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    let entries = fake
        .reading()
        .iter()
        .filter(|r| r.state != "tombstone")
        .take(2)
        .map(|r| EntryInput {
            sub: r.subscription_id.clone(),
            remote_id: r.remote_id.clone(),
            version: None,
            headline: None,
            summary: None,
            reason: None,
            present: Some(Present::Excerpt),
            group: Some("harbours".into()),
        })
        .collect();
    let edition = EditionInput {
        title: None,
        lede: None,
        agent: AgentInput {
            name: "resident".into(),
            model: None,
        },
        generated_at: None,
        sections: vec![SectionInput {
            title: "Worth your morning".into(),
            kind: None,
            note: None,
            entries,
        }],
    };
    fake.put_agentic_edition(DEFAULT_FEED, 7, &edition)
        .expect("written");
    demo(view, "rd-agentic", cx);
}

/// --- parity WP12 --- The error log, holding one failed message.
fn error_log(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| {
        v.show_toast("Couldn't save: HTTP 500", None, cx)
    });
    settle(cx);
    cx.dispatch_action(crate::app::edit::error_log::ShowErrorLog);
    settle(cx);
}

/// --- parity WP11 --- The setup walk on a blyg never set up, at `step`
/// (Mode with Notebook mode chosen, Writing, or Review), or saved (`None`).
fn blyg_setup(
    view: &Main,
    fake: &Arc<FakeBackend>,
    step: Option<usize>,
    cx: &mut VisualTestContext,
) {
    use crate::app::onboarding::blyg_setup::BlygSetupSheet;
    fake.save_settings(&blyg_core::Settings {
        setup: Some(blyg_core::SetupState::Pending),
        ..fake.saved_settings()
    })
    .expect("seed");
    cx.dispatch_action(crate::app::onboarding::blyg_setup::SetUpBlyg);
    settle(cx);
    view.update(cx, |v, cx| {
        let Some(s) = v.sheet.get_mut::<BlygSetupSheet>() else {
            return;
        };
        if let Some(d) = s.draft.as_mut() {
            d.default_visibility = Some(blyg_core::Visibility::Private);
        }
        cx.notify();
    });
    match step {
        Some(i) => view.update(cx, |v, cx| v.blyg_setup_go(i, cx)),
        None => view.update_in(cx, |v, window, cx| v.finish_blyg_setup(true, window, cx)),
    }
    settle(cx);
}

/// --- parity WP11 --- What's new since 0.75.0 (Others), a check flipped.
fn blyg_setup_new(view: &Main, fake: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    use crate::app::onboarding::blyg_setup::BlygSetupSheet;
    fake.save_settings(&blyg_core::Settings {
        setup: Some(blyg_core::SetupState::Done),
        setup_seen_version: Some("0.75.0".into()),
        ..fake.saved_settings()
    })
    .expect("seed");
    cx.dispatch_action(crate::app::onboarding::blyg_setup::SetUpBlyg);
    settle(cx);
    view.update(cx, |v, cx| {
        if let Some(d) = v
            .sheet
            .get_mut::<BlygSetupSheet>()
            .and_then(|s| s.draft.as_mut())
        {
            d.accept_mentions = d.accept_mentions.map(|b| !b);
        }
        cx.notify();
    });
    settle(cx);
}

/// --- parity WP6 --- The Agentic edition, composed as a draft thread too.
fn edition_thread(view: &Main, fake: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    demo(view, "rd-agentic", cx);
    let draft = Backend::items(&**fake)
        .into_iter()
        .find_map(|i| i.server_id)
        .map(|s| s.0);
    view.update(cx, |v, cx| {
        if let Some(mut e) = v.reading.agentic.edition().cloned() {
            e.draft = draft;
            v.reading.agentic.set_edition(Some(e));
        }
        cx.notify();
    });
    settle(cx);
}

/// A withdrawn post whose pinned version its author still serves.
fn retained_pin(view: &Main, fake: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    let (sub, id) = fake
        .reading()
        .iter()
        .find(|r| r.state == "tombstone" && r.pin_url().is_some())
        .map(|r| (r.subscription_id.clone(), r.remote_id.clone()))
        .expect("the sample holds one");
    read(view, ReadMode::Reader, sub.as_str(), id.as_str(), cx);
}

fn failed_read(view: &Main, fake: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    fake.set_offline(true);
    view.update_in(cx, |v, window, cx| v.show_view(View::Mentions, window, cx));
    settle(cx);
}

fn front_page_picker(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    demo(view, "site-home", cx);
    view.update(cx, |v, cx| {
        let s = v.site.sheet.as_mut().expect("the site sheet");
        s.picking = Some(crate::app::site::Pick::FrontPage);
        cx.notify();
    });
    settle(cx);
}

fn single_palette(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    demo(view, "site-custom", cx);
    view.update_in(cx, |v, window, cx| v.site_toggle_dark_companion(window, cx));
    settle(cx);
}

/// The narrowest window at larger text, where the title row's menus are
/// (`title_menu.rs`), and the one `button` opens.
fn title_menu(view: &Main, scale: f32, button: &'static str, cx: &mut VisualTestContext) {
    let (w, h) = crate::window_frame::MIN_SIZE;
    cx.simulate_resize(size(px(w), px(h)));
    let scale = crate::type_scale::UiScale::from_percent(scale * 100.);
    view.update_in(cx, |v, window, cx| {
        v.set_ui_scale(scale, window, cx);
        window.activate_window(); // behind another one its menus close
    });
    settle(cx);
    let at = cx.debug_bounds(button).expect("the menu's button").center();
    cx.simulate_click(at, gpui_kit::Modifiers::none());
    settle(cx);
}

fn sign_out(_: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    cx.dispatch_action(crate::app::switcher::ManageBlygs);
    settle(cx);
    keys(cx, "enter");
}

fn hover_card(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    open(view, DRAFT, cx);
    view.update_in(cx, |v, window, cx| {
        let text = format!("Pools\n\n[[{}]]\n", crate::fake::SAMPLE_QUOTE_ID);
        v.set_editor_text(&text, window, cx);
        v.after_edit(cx);
        let d = crate::app::hover_card::directives(&text).remove(0);
        v.hover_show(d, cx);
    });
    cx.run_until_parked();
}

fn shelf(view: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    open(view, PUBLIC, cx);
    keys(cx, "alt-cmd-b");
    view.update_in(cx, |v, window, cx| v.toggle_shelf_sheet(window, cx));
    settle(cx);
}

/// The publish sheet's list of the pages a generated passage read.
fn pages_read(view: &Main, fake: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    let text = "[TK]sum up the news[=]A summary.[/TK]";
    open(view, DRAFT, cx);
    view.update_in(cx, |v, window, cx| {
        let old = v.editor.read(cx).value().to_string();
        v.splice_editor(&old, text, Some(text.len()), window, cx);
    });
    settle(cx);
    let pages: Vec<serde_json::Value> = (0..3)
        .map(|i| {
            let url = format!("https://site{i}.example.org/tides");
            serde_json::json!({ "url": url, "cited": { "url": url, "retrieved": "2030-01-01" } })
        })
        .collect();
    let scope = serde_json::from_value(serde_json::json!({ "model": "m", "sources": pages }))
        .expect("a provenance");
    fake.save_with_provenance(&LocalId(DRAFT.into()), text, &[Some(scope)])
        .expect("saved");
    settle(cx);
    keys(cx, "cmd-enter");
}

fn outdated_about(view: &Main, fake: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    outdated_server(view, fake, cx);
    // About asks the connection, not the window.
    let switch = SwitchBackend::new(fake.clone(), Mode::Fake);
    cx.update(|_, cx| {
        cx.set_global(Connection {
            switch,
            data_dir: std::env::temp_dir(),
            verify: fake_verifier,
        });
    });
    demo(view, "about", cx);
}

/// No blyg connected, and nothing to list.
fn disconnected(cx: &mut TestAppContext) -> (Main, &mut VisualTestContext) {
    let (_, prefs) = init("# fresh\n", cx);
    let switch = SwitchBackend::new(Arc::new(Disconnected), Mode::Disconnected);
    let backend: Arc<dyn Backend> = switch.clone();
    cx.update(|cx| {
        cx.set_global(Connection {
            switch,
            data_dir: std::env::temp_dir(),
            verify: fake_verifier,
        });
    });
    let (view, cx) = window(backend, None, prefs, cx);
    view.update_in(cx, |v, window, cx| {
        v.close_sheet(window, cx);
        v.show_view(View::Posts, window, cx);
    });
    settle(cx);
    (view, cx)
}

#[gpui_kit::test]
fn the_other_states_targets_are_20_pt(cx: &mut TestAppContext) {
    let mut all: Vec<(&str, Vec<Target>)> = Vec::new();
    for (name, config, act) in STATES {
        let (fake, prefs) = init(config, cx);
        let (view, cx) = window(fake.clone(), Some(fake.clone()), prefs, cx);
        act(&view, &fake, cx);
        drop(view);
        all.push((name, drawn_everywhere(cx)));
    }
    let (view, cx) = disconnected(cx);
    drop(view);
    all.push(("disconnected", drawn_everywhere(cx)));
    part("states", &all, HELD);
}

// ------------------------------------------------- what clips, what overlaps

fn bounds(cx: &mut VisualTestContext, of: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(of)
        .unwrap_or_else(|| panic!("{of} isn't drawn"))
}

/// The targets whose identifier starts with one of `ids`, in this window.
fn targets(cx: &mut VisualTestContext, ids: &[&str]) -> Vec<Target> {
    let mut all = drawn(cx);
    all.retain(|t| ids.iter().any(|id| t.id.starts_with(id)));
    all
}

fn assert_inside(outer: Bounds<Pixels>, t: &Target) {
    assert!(
        outer.top() <= t.at.top() && t.at.bottom() <= outer.bottom(),
        "{} at {:?} is cut by {outer:?}",
        t.id,
        t.at
    );
}

/// The status bar's two notices cut what runs out of them
/// (`overflow_hidden`), so each holds the whole of its link.
#[gpui_kit::test]
fn the_status_bars_notices_dont_clip_their_links(cx: &mut TestAppContext) {
    let notices: [(Act, &str, &str); 2] = [
        (outdated_server, "server-notice", "status.server-help"),
        (studio_update, "studio-update-notice", "studio.update-link"),
    ];
    for (act, outer, link) in notices {
        let (fake, prefs) = init(CONNECTED, cx);
        let (view, cx) = window(fake.clone(), Some(fake.clone()), prefs, cx);
        act(&view, &fake, cx);
        let links = targets(cx, &[link]);
        assert_eq!(links.len(), 1, "{link}");
        assert_inside(bounds(cx, outer), &links[0]);
        drop(view);
        drawn_everywhere(cx);
    }
}

/// What a generated passage read is a list that scrolls, so the last link's
/// growth needs room inside it.
#[gpui_kit::test]
fn the_last_page_read_isnt_clipped(cx: &mut TestAppContext) {
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake.clone()), prefs, cx);
    pages_read(&view, &fake, cx);
    let links = targets(cx, &["tk.read-url"]);
    assert!(!links.is_empty(), "the list has a link");
    let list = bounds(cx, "tk-read-list");
    for l in &links {
        assert_inside(list, l);
    }
}

/// Where a row of small links wraps, a link's growth stops short of the
/// next line's: both would take a click on the overlap.
fn assert_wrapped_links_dont_overlap(scene: &str, ids: &[&str], cx: &mut TestAppContext) {
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    demo(&view, scene, cx);
    let mut wrapped = false;
    for w in (320..1200).step_by(40) {
        cx.simulate_resize(size(px(w as f32), px(1000.)));
        settle(cx);
        let links = targets(cx, ids);
        for (i, a) in links.iter().enumerate() {
            for b in &links[i + 1..] {
                // Two links of one row (the identifier ends in its row).
                let row = |t: &Target| t.id.split_once('-').map(|(_, r)| r.to_string());
                if row(a) != row(b) {
                    continue;
                }
                wrapped |= b.at.top() > a.at.top() + px(10.);
                assert!(
                    !a.at.intersects(&b.at),
                    "{w} pt wide: {} {:?} and {} {:?} overlap",
                    a.id,
                    a.at,
                    b.id,
                    b.at
                );
            }
        }
    }
    assert!(wrapped, "no row of {ids:?} wrapped at any width");
}

#[gpui_kit::test]
fn discovers_wrapped_links_dont_overlap(cx: &mut TestAppContext) {
    assert_wrapped_links_dont_overlap("rd-discover", &["discover.author", "discover.client"], cx);
}

#[gpui_kit::test]
fn the_streams_wrapped_meta_row_doesnt_overlap(cx: &mut TestAppContext) {
    assert_wrapped_links_dont_overlap("rd-stream-fetch", &["stream.author", "stream.date"], cx);
}

/// The name in a post's "Quotes Ada's …" line is underlined, so it grows
/// up only: grown down as well, the rule would leave the words.
#[gpui_kit::test]
fn the_lineage_lines_rule_stays_under_the_name(cx: &mut TestAppContext) {
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    demo(&view, "rd-stream-burst", cx);
    let links = targets(cx, &["stream.lineage"]);
    let mut pairs = 0;
    for lead in &links {
        let Some(id) = lead.id.strip_suffix("-lead") else {
            continue;
        };
        let name = links.iter().find(|t| t.id == id).expect("the name");
        assert!(
            name.at.bottom() < lead.at.bottom(),
            "{id}: the name ends at {:?}, as low as the grown lead, {:?}",
            name.at.bottom(),
            lead.at.bottom()
        );
        pairs += 1;
    }
    assert!(pairs > 0, "a lineage line with a lead that opens its post");
}
