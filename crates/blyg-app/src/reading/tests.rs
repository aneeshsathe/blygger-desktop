//! Headless GPUI tests of the reading & management screens and the version
//! UI, through real keystrokes and actions on a zero-latency FakeBackend.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, Kind, LocalId, SubId};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::list::EditedBlock;
use super::{Load, RSheet, View};
use crate::app::MainView;
use crate::fake::reading_seed::*;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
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
    let fake = Arc::new(
        FakeBackend::with_timing(Timing::instant())
            .chronological() // the list these tests read is newest first
            .without_media_cache(),
    );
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
    // These tests are about the list + post layout (Reader); the stream,
    // the default, has its own in `stream_tests.rs`.
    view.update(cx, |v, _| {
        v.reading.mode = super::stream_vm::ReadMode::Reader
    });
    (view, fake, cx)
}

use crate::test_wait::settle;

fn open_row(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) {
    let key = view.read_with(cx, |v, _| {
        v.reading_rows()
            .iter()
            .find(|r| r.remote_id == id)
            .map(super::vm::key)
            .expect("row shown")
    });
    view.update_in(cx, |v, window, cx| v.open_reading(key, window, cx));
    settle(cx);
}

fn open_post(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| v.open(&LocalId(id.into()), window, cx));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn cmd_r_shows_reading_edited_on_top_tombstones_hidden(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert_eq!(v.reading.view, View::Reading);
        let ids: Vec<&str> = v
            .reading_rows()
            .iter()
            .map(|r| r.remote_id.as_str())
            .collect();
        // Edited last (the sample's newest dates), on top: nothing floats.
        assert_eq!(&ids[..2], &[RUE_TRUST, LIN_GARDENS], "{ids:?}");
        // --- background --- withdrawn posts are held (for the Background
        // feed) but the stream never shows them.
        let shown = v.reading_shown_ids();
        assert!(
            !shown.contains(&ADA_GONE.to_string()),
            "an unsignalled tombstone is hidden"
        );
        assert!(
            !shown.contains(&RUE_KEPT.to_string()),
            "a thumbed tombstone is background too"
        );
        for gone in [ADA_GONE, RUE_KEPT] {
            assert!(ids.contains(&gone), "{gone} held: {ids:?}");
        }
        assert_eq!(
            super::vm::badge(&v.reading_rows()[0]).as_deref(),
            Some("edited · v5")
        );
    });
    // Again: back to posts.
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.reading.view), View::Posts);
    // ⌘⇧M / ⌘⇧S switch too, and esc returns.
    cx.simulate_keystrokes(&crate::keymap::keys("ctrl-shift-cmd-s"));
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.reading.view),
        View::Subscriptions
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.reading.view), View::Posts);
}

#[gpui_kit::test]
fn opening_marks_read_and_arrows_move(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    settle(cx);
    let read = |fake: &FakeBackend, id: &str| {
        fake.reading()
            .into_iter()
            .find(|r| r.remote_id == id)
            .unwrap()
            .read_version
    };
    assert_eq!(read(&fake, RUE_TRUST), Some(5), "opened → read");
    view.read_with(cx, |v, _| {
        let o = v.reading.opened.as_ref().unwrap();
        assert_eq!(o.item.remote_id, RUE_TRUST);
        assert_eq!(
            o.item.read_version,
            Some(3),
            "the open view keeps what you read before"
        );
        // The row stays put (order is stable while the screen is open).
        assert_eq!(v.reading_rows()[0].remote_id, RUE_TRUST);
    });
    cx.simulate_keystrokes("down");
    settle(cx);
    assert_eq!(read(&fake, LIN_GARDENS), Some(4));
    assert_eq!(read(&fake, ADA_FINISHED), None, "not opened yet");
}

#[gpui_kit::test]
fn others_posts_show_only_current_and_pinned_versions(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    open_row(&view, RUE_TRUST, cx);
    let strings = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            super::vm::pill_strings(&v.pill_model().expect("pill"))
        })
    };
    // Rue's changelog has v1 📌, v2, v3 📌, v4, v5 (current).
    let pm = view.read_with(cx, |v, _| v.pill_model().unwrap());
    assert_eq!(pm.label, "v5 · current ▾");
    let listed: Vec<&str> = pm.entries.iter().map(|(l, ..)| l.as_str()).collect();
    assert_eq!(listed, ["v5 · current", "📌 v3", "📌 v1"]);
    assert_eq!(
        pm.actions,
        [
            "Quote",
            "Reply",
            "AI reply",
            "Fork",
            "Link post",
            "Open on web",
            "Notes",
            "Hopper",
            "Shelf" // --- shelf sync ---
        ]
    );
    // Step through every version the pill allows; unpinned never render.
    for _ in 0..4 {
        for s in strings(&view, cx) {
            assert!(
                !s.contains("v2") && !s.contains("v4"),
                "unpinned leaked: {s}"
            );
        }
        // --- reader folders --- [ steps back (←/→ now move between panes).
        cx.simulate_keystrokes("[");
        settle(cx);
    }
    view.read_with(cx, |v, _| {
        let pm = v.pill_model().unwrap();
        assert!(pm.label.starts_with("📌 v1"), "{}", pm.label);
        assert!(!pm.can_older);
        assert_eq!(
            pm.actions,
            [
                "Quote this version",
                "Fork this pin",
                "Diff vs now",
                "Back to current"
            ]
        );
        let o = v.reading.opened.as_ref().unwrap();
        assert!(matches!(o.pins.get(&1), Some(Load::Ready(p)) if p.content_md.contains("litle")));
        assert!(
            o.pins.keys().all(|v| [1, 3].contains(v)),
            "only pins are fetched"
        );
    });
    // ⌘Y opens the dropdown here; picking the current version goes back.
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-y"));
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.reading.opened.as_ref().unwrap().dropdown));
    view.update_in(cx, |v, window, cx| {
        v.reading_action_for_test("Back to current", window, cx)
    });
    assert_eq!(
        view.read_with(cx, |v, _| v.pill_model().unwrap().label),
        "v5 · current ▾"
    );
}

#[gpui_kit::test]
fn diff_only_when_the_read_version_was_pinned(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    // Read at v3, which is pinned → a real diff.
    open_row(&view, RUE_TRUST, cx);
    match view.read_with(cx, |v, _| v.edited_block()) {
        Some(EditedBlock::Diff { heading, runs }) => {
            assert!(heading.contains("📌 v3"), "{heading}");
            assert!(runs.iter().any(|(op, _)| *op == crate::vm::DiffOp::Insert));
        }
        other => panic!("expected a diff, got {other:?}"),
    }
    // Read at v2, not pinned → notes only, never a diff.
    open_row(&view, LIN_GARDENS, cx);
    match view.read_with(cx, |v, _| v.edited_block()) {
        Some(EditedBlock::Notes { notes, .. }) => {
            assert_eq!(
                notes,
                ["v3 “new section on pruning”", "v4 “linked the reply”"]
            );
        }
        other => panic!("expected notes only, got {other:?}"),
    }
    // Not edited since read → nothing.
    open_row(&view, OMAR_YEAR, cx);
    assert_eq!(view.read_with(cx, |v, _| v.edited_block()), None);
}

#[gpui_kit::test]
fn pinning_needs_the_typed_word(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open_post(&view, "01J9M2A", cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-y"));
    settle(cx);
    view.read_with(cx, |v, _| {
        let own = v.reading.own.as_ref().expect("history open");
        assert_eq!(own.list.ready().map(|l| l.len()), Some(3), "every version");
        assert_eq!(own.sel, Some(3));
    });
    view.update_in(cx, |v, window, cx| v.ask_pin(window, cx));
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| matches!(
        v.reading.sheet,
        Some(RSheet::Pin { version: 3, .. })
    )));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("pi");
    cx.simulate_keystrokes("enter");
    settle(cx);
    view.read_with(cx, |v, _| match &v.reading.sheet {
        Some(RSheet::Pin { error, .. }) => assert!(error.as_deref().unwrap().contains("pin")),
        _ => panic!("the sheet stays until the word is typed"),
    });
    let pinned = |fake: &FakeBackend| {
        fake.versions(&LocalId("01J9M2A".into()))
            .unwrap()
            .iter()
            .find(|v| v.version == 3)
            .unwrap()
            .pinned
    };
    assert!(!pinned(&fake));
    cx.simulate_input("n");
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert!(pinned(&fake), "pinned once “pin” was typed");
    assert!(view.read_with(cx, |v, _| v.reading.sheet.is_none()));
}

#[gpui_kit::test]
fn restore_loads_a_version_into_the_editor(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open_post(&view, "01J9M2A", cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-y"));
    settle(cx);
    view.update_in(cx, |v, window, cx| {
        v.reading.own.as_mut().unwrap().sel = Some(1);
        v.ask_restore(window, cx);
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| matches!(
        v.reading.sheet,
        Some(RSheet::Restore {
            version: 1,
            next: 4,
            ..
        })
    )));
    cx.simulate_keystrokes("enter");
    settle(cx);
    let text = view.read_with(cx, |v, cx| v.editor.read(cx).value().to_string());
    assert_eq!(text, "Friction kills posts.");
    let it = fake.item(&LocalId("01J9M2A".into())).unwrap();
    assert_eq!(it.version, 3, "restoring never publishes");
    assert!(view.read_with(cx, |v, _| v.reading.own.is_none()));
}

#[gpui_kit::test]
fn a_post_can_hand_its_responses_back_to_the_site_setting(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-m"));
    settle(cx);
    let first = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let (_, id, r, _) = v.mention_groups().into_iter().next().unwrap();
            (id.unwrap(), r)
        })
    };
    let (id, r) = first(&view, cx);
    assert_eq!(r.mode, Some(blyg_core::ResponsesMode::Show));
    assert!(r.show);
    view.update(cx, |v, cx| {
        v.set_responses(id.clone(), blyg_core::ResponsesMode::Default, cx)
    });
    settle(cx);
    // The fake's site default is off, so following it hides them.
    let it = fake.item(&id).unwrap();
    assert_eq!(it.responses_mode, Some(blyg_core::ResponsesMode::Default));
    assert!(!it.show_responses);
    let (_, r) = first(&view, cx);
    assert!(!r.show);
    assert_eq!(r.mode, Some(blyg_core::ResponsesMode::Default));
    let strings = view.read_with(cx, |v, _| v.mentions_screen_strings());
    assert!(
        strings.contains(&"On the post's page: Site default (hidden)".to_string()),
        "{strings:?}"
    );
}

#[gpui_kit::test]
fn mentions_are_a_list_without_counts(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-m"));
    settle(cx);
    let strings = view.read_with(cx, |v, _| {
        assert_eq!(v.reading.view, View::Mentions);
        v.mentions_screen_strings()
    });
    // Timestamps ("2h", "Sep 20") aside, nothing on the screen is a number.
    let times: Vec<String> = view.read_with(cx, |v, _| {
        v.mention_groups()
            .into_iter()
            .flat_map(|(_, _, _, rows)| rows.into_iter().map(|r| r.when))
            .collect()
    });
    for s in &strings {
        if times.contains(s) {
            continue;
        }
        assert!(
            !s.chars().any(|c| c.is_ascii_digit()),
            "a count-like number on the mentions screen: {s:?}"
        );
    }
    for v in View::ALL {
        assert!(!v.label().chars().any(|c| c.is_ascii_digit()));
    }
    // Who, relation; hidden ones are left out; the newest is new (a dot).
    assert!(strings.contains(&"Rue".to_string()) && strings.contains(&"replied".to_string()));
    assert!(
        !strings.contains(&"Omar".to_string()),
        "hidden mention listed"
    );
    view.read_with(cx, |v, _| {
        let groups = v.mention_groups();
        let rue = groups
            .iter()
            .flat_map(|g| g.3.iter())
            .find(|r| r.who == "Rue")
            .unwrap();
        assert!(rue.new);
        assert!(groups.iter().any(|g| g.0.starts_with("On friction")));
    });
    // Leaving the screen clears "new".
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, cx| {
        let _ = cx;
        v.reading.has_new_mentions(v.now)
    }));
}

/// A mention opens the post that mentioned yours in the reader, not the
/// default browser; its group's "On “title”" opens your post in Posts.
#[gpui_kit::test]
fn a_mention_opens_its_post_in_burrow(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-m"));
    settle(cx);
    let (rue, own) = view.read_with(cx, |v, _| {
        let groups = v.mention_groups();
        let rue = groups
            .iter()
            .flat_map(|g| g.3.iter())
            .find(|r| r.who == "Rue")
            .cloned()
            .unwrap();
        let own = groups
            .iter()
            .find(|g| g.0.starts_with("On friction"))
            .and_then(|g| g.1.clone())
            .unwrap();
        (rue, own)
    });
    let (origin, id, version) = rue.post.clone().expect("the mention names its post");
    assert_eq!(
        (origin.as_str(), id.as_str(), version),
        (RUE, "01K2Mm1", Some(1))
    );
    view.update_in(cx, |v, window, cx| {
        v.open_mention(rue.source.clone(), rue.post.clone(), window, cx)
    });
    settle(cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.reading.view, View::Reading, "the reader, in Burrow");
        assert!(!v.browser.open, "not as a web page");
    });
    // Back to Mentions: "On “On friction…”" opens your post.
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-m"));
    settle(cx);
    view.update_in(cx, |v, window, cx| v.open_mentioned_post(&own, window, cx));
    settle(cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.reading.view, View::Posts);
        assert_eq!(
            v.current.as_ref().map(|c| c.local_id.clone()),
            Some(own.clone())
        );
    });
}

#[gpui_kit::test]
fn quote_picker_offers_only_held_items_and_only_in_threads(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    // A fragment can't take a quote.
    open_post(&view, "01J9QK3", cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-k"));
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(v.reading.sheet.is_none());
        assert!(v.toast.as_ref().is_some_and(|t| t.text.contains("threads")));
    });
    // A draft thread can.
    open_post(&view, "01J9H4C", cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-k"));
    cx.run_until_parked();
    let ids: Vec<String> = view.read_with(cx, |v, cx| {
        assert!(matches!(v.reading.sheet, Some(RSheet::Quote { .. })));
        v.quote_candidates(cx).into_iter().map(|q| q.id).collect()
    });
    for own in ["01J9PX1", "01J9M2A", "01J9K7T", "01J9E8B"] {
        assert!(
            ids.iter().any(|i| i.starts_with(own)),
            "own public post {own} offered"
        );
    }
    assert!(
        !ids.iter().any(|i| i.starts_with("01J9QK3")),
        "drafts aren't quotable"
    );
    for held in [RUE_TRUST, ADA_FINISHED, LIN_GARDENS, ADA_TIDES] {
        assert!(ids.contains(&held.to_string()), "{held} offered");
    }
    assert!(
        !ids.contains(&OMAR_YEAR.to_string()),
        "RSS items aren't transcludable"
    );
    // A withdrawn post only through its retained pin (studio 0.29's search
    // offers what publish accepts: current, or a pinned version kept).
    assert!(!ids.contains(&ADA_GONE.to_string()));
    assert!(ids.contains(&RUE_KEPT.to_string()));
    // Filter, then ⏎ inserts ![[id]] on its own line.
    cx.simulate_input("hyperlink");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let text = view.read_with(cx, |v, cx| v.editor.read(cx).value().to_string());
    assert!(
        // The long form, labelled as the link would read (studio 0.47).
        text.lines()
            .any(|l| l.starts_with(&format!("![[{RUE_TRUST} | ")) && l.ends_with("]]")),
        "{text}"
    );
}

#[gpui_kit::test]
fn reply_makes_a_stub_and_fork_needs_a_pin(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    open_row(&view, RUE_TRUST, cx);
    view.update_in(cx, |v, window, cx| {
        v.reading_action_for_test("Reply", window, cx)
    });
    settle(cx);
    let stub = fake
        .items()
        .into_iter()
        .find(|i| i.stub_of.is_some())
        .expect("a stub");
    assert_eq!(stub.kind, Kind::Thread);
    assert_eq!(stub.stub_of.as_ref().unwrap().id, RUE_TRUST);
    assert!(stub.content_md.starts_with(&format!("![[{RUE_TRUST}]]")));
    assert_eq!(view.read_with(cx, |v, _| v.reading.view), View::Posts);
    // The caret waits below the quote, where the hint says the reply goes.
    let (text, caret) = view.read_with(cx, |v, cx| {
        let e = v.editor.read(cx);
        (e.value().to_string(), e.cursor())
    });
    let quote_end = text.find("]]").expect("the quote") + 2;
    assert!(
        caret > quote_end && caret == text.len(),
        "{caret} in {text:?}"
    );

    // Fork is offered on pins only.
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    open_row(&view, RUE_TRUST, cx);
    assert!(!view.read_with(cx, |v, _| {
        v.pill_model().unwrap().actions.contains(&"Fork this pin")
    }));
    cx.simulate_keystrokes("["); // --- reader folders --- (was ←)
    settle(cx);
    view.update_in(cx, |v, window, cx| {
        v.reading_action_for_test("Fork this pin", window, cx)
    });
    settle(cx);
    let fork = fake
        .items()
        .into_iter()
        .find(|i| i.forked_from.is_some())
        .expect("a fork");
    assert_eq!(fork.forked_from.as_ref().unwrap().version, 3);
    assert_eq!(fork.content_md, "A hyperlink is a small unit of trust.");
}

#[gpui_kit::test]
fn subscribe_previews_first(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let before = fake.subscriptions().len();
    cx.simulate_keystrokes(&crate::keymap::keys("ctrl-shift-cmd-s"));
    cx.dispatch_action(super::SubscribeTo);
    cx.run_until_parked();
    cx.simulate_input("https://kit.blyg.example.com/");
    cx.simulate_keystrokes("enter");
    settle(cx);
    view.read_with(cx, |v, _| match &v.reading.sheet {
        Some(RSheet::Subscribe {
            previewed: Some((_, p)),
            ..
        }) => assert_eq!(p.title, "Kit"),
        _ => panic!("preview first"),
    });
    assert_eq!(fake.subscriptions().len(), before, "nothing subscribed yet");
    cx.simulate_keystrokes("enter");
    settle(cx);
    assert_eq!(fake.subscriptions().len(), before + 1);
    // Pause, blogroll and unsubscribe go through the backend.
    fake.pause_subscription(&SubId::from("sub-rue"), true)
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| {
            v.reading
                .subs
                .iter()
                .find(|s| s.id == "sub-rue")
                .unwrap()
                .status
                .clone()
        }),
        "paused"
    );
}

#[gpui_kit::test]
fn site_settings_load_and_save(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    cx.dispatch_action(super::SiteSettings);
    settle(cx);
    view.update_in(cx, |v, window, cx| {
        let Some(RSheet::Site {
            title,
            links,
            timezone,
            load,
            ..
        }) = &v.reading.sheet
        else {
            panic!("sheet");
        };
        assert!(matches!(load, Load::Ready(_)));
        assert_eq!(title.read(cx).value().as_ref(), "Harbour notes");
        assert_eq!(timezone.read(cx).value().as_ref(), "Europe/Lisbon");
        title.update(cx, |s, cx| s.set_value("Harbour notebook", window, cx));
        links.update(cx, |s, cx| {
            s.set_value(
                "Feed | https://blyg.example.com/feed.json\nHome | https://example.com",
                window,
                cx,
            )
        });
        timezone.update(cx, |s, cx| s.set_value("Asia/Tokyo", window, cx));
        v.toggle_accept_mentions(cx);
        v.toggle_responses_default(cx);
        v.save_site_settings(window, cx);
    });
    settle(cx);
    let s = fake.saved_settings();
    assert_eq!(s.timezone.as_deref(), Some("Asia/Tokyo"));
    assert_eq!(s.show_responses_default, Some(true));
    assert_eq!(s.site_title.as_deref(), Some("Harbour notebook"));
    assert_eq!(s.accept_mentions, Some(false));
    assert_eq!(s.author_links.as_ref().map(Vec::len), Some(2));
    assert_eq!(
        s.author_bio.as_deref(),
        Some("Small notes from a harbour town.")
    );
    assert!(view.read_with(cx, |v, _| v.reading.sheet.is_none()));
}

#[gpui_kit::test]
fn without_read_extensions_screens_say_not_available(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.set_read_extensions(false);
    cx.run_until_parked();
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    assert!(!view.read_with(cx, |v, _| v.reading.available));
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-shift-m"));
    settle(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.reading.mentions.clone()),
        Load::Unavailable
    );
    cx.dispatch_action(super::SiteSettings);
    settle(cx);
    assert!(view.read_with(cx, |v, _| matches!(
        v.reading.sheet,
        Some(RSheet::Site {
            load: Load::Unavailable,
            ..
        })
    )));
    // The window still draws every state.
    cx.run_until_parked();
}

// ---------------------------------------------------------------- search (#6)

fn query(view: &Entity<MainView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, _| v.reading.query.clone())
}

fn shown(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |v, _| v.reading_shown_ids())
}

fn search_focused(view: &Entity<MainView>, cx: &mut VisualTestContext) -> bool {
    view.update_in(cx, |v, window, cx| v.reading_search_focused(window, cx))
}

fn opened(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| {
        v.reading
            .opened
            .as_ref()
            .map(|o| o.item.remote_id.to_string())
    })
}

#[gpui_kit::test]
fn cmd_f_searches_titles_authors_and_text_held_locally(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    assert!(shown(&view, cx).len() > 3);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-f"));
    cx.run_until_parked();
    assert!(search_focused(&view, cx), "⌘F focuses the search field");

    // A title (Lin's "Gardens, not streams") and body text (Omar's "a
    // garden that finally got…"), in list order, whatever the case.
    cx.simulate_input("GARDEN");
    cx.run_until_parked();
    assert_eq!(query(&view, cx), "GARDEN");
    // --- own posts --- and your own "…Small Gardens", by date.
    assert_eq!(shown(&view, cx), [LIN_GARDENS, OMAR_YEAR, OWN_GARDENS]);
    // Nothing was opened (so nothing marked read) just by typing.
    assert_eq!(opened(&view, cx), None);

    // ↓ from the field opens the first match; ↑/↓ stay in the matches.
    cx.simulate_keystrokes("down");
    settle(cx);
    assert_eq!(opened(&view, cx).as_deref(), Some(LIN_GARDENS));
    cx.simulate_keystrokes("down");
    settle(cx);
    assert_eq!(opened(&view, cx).as_deref(), Some(OMAR_YEAR));
    cx.simulate_keystrokes("down");
    settle(cx);
    assert_eq!(opened(&view, cx).as_deref(), Some(OWN_GARDENS));
    cx.simulate_keystrokes("down");
    settle(cx);
    assert_eq!(
        opened(&view, cx).as_deref(),
        Some(OWN_GARDENS),
        "stops at the end"
    );
    assert!(search_focused(&view, cx), "the caret stays in the field");

    // An author / subscription name.
    view.update_in(cx, |v, window, cx| {
        v.set_reading_query("omar's", window, cx)
    });
    assert_eq!(shown(&view, cx), [OMAR_YEAR]);
    // The origin's host.
    view.update_in(cx, |v, window, cx| {
        v.set_reading_query("rue.blyg.example", window, cx)
    });
    let rue = shown(&view, cx);
    assert!(rue.contains(&RUE_TRUST.to_string()), "{rue:?}");
    assert!(
        rue.iter()
            .all(|id| [RUE_TRUST, RUE_KEPT, TALK_A, TALK_D].contains(&id.as_str())),
        "{rue:?}"
    );
    // Held rows only: the hidden tombstone never turns up.
    view.update_in(cx, |v, window, cx| v.set_reading_query("ada", window, cx));
    assert!(!shown(&view, cx).contains(&ADA_GONE.to_string()));
    view.update_in(cx, |v, window, cx| {
        v.set_reading_query("tide tables", window, cx)
    });
    assert_eq!(shown(&view, cx), [ADA_TIDES]);
}

#[gpui_kit::test]
fn slash_focuses_search_and_esc_clears_it(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    let all = shown(&view, cx);
    cx.simulate_keystrokes("/");
    cx.run_until_parked();
    assert!(search_focused(&view, cx), "/ focuses the search field");
    cx.simulate_input("trust");
    cx.run_until_parked();
    assert_eq!(shown(&view, cx), [RUE_TRUST]);
    // esc in the field clears the search (and stays on Reading).
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(query(&view, cx), "");
    assert_eq!(shown(&view, cx), all);
    assert_eq!(view.read_with(cx, |v, _| v.reading.view), View::Reading);
    // esc on an empty field hands the keys back to the list…
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!search_focused(&view, cx));
    assert_eq!(view.read_with(cx, |v, _| v.reading.view), View::Reading);
    // …where j moves again (in the field it would be text).
    cx.simulate_keystrokes("j");
    settle(cx);
    assert!(opened(&view, cx).is_some());

    // From the list, esc clears a search before it leaves the screen.
    view.update_in(cx, |v, window, cx| v.set_reading_query("trust", window, cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(query(&view, cx), "");
    assert_eq!(view.read_with(cx, |v, _| v.reading.view), View::Reading);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.reading.view), View::Posts);
}

#[gpui_kit::test]
fn search_keeps_a_matching_post_open_and_says_when_nothing_matches(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    open_row(&view, RUE_TRUST, cx);
    // Still a match: the open post and the selection stay.
    view.update_in(cx, |v, window, cx| {
        v.set_reading_query("unit of trust", window, cx)
    });
    assert_eq!(opened(&view, cx).as_deref(), Some(RUE_TRUST));
    assert!(view.read_with(cx, |v, _| v.reading.sel.is_some()));
    // No longer a match: the reader and the selection clear.
    view.update_in(cx, |v, window, cx| {
        v.set_reading_query("garden", window, cx)
    });
    assert_eq!(opened(&view, cx), None);
    assert!(view.read_with(cx, |v, _| v.reading.sel.is_none()));
    // Nothing matches: an empty list and the empty state.
    view.update_in(cx, |v, window, cx| {
        v.set_reading_query("  Zeppelin ", window, cx)
    });
    cx.run_until_parked();
    assert!(shown(&view, cx).is_empty());
    assert_eq!(
        super::vm::no_match(&query(&view, cx)),
        "No posts match “Zeppelin”"
    );
    // ↓ does nothing on an empty result.
    view.update_in(cx, |v, window, cx| v.move_reading(1, window, cx));
    assert_eq!(opened(&view, cx), None);
    // The search stays when you leave and come back (it's in the field).
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    cx.run_until_parked();
    assert_eq!(query(&view, cx), "  Zeppelin ");
    assert!(shown(&view, cx).is_empty());
}

// ---------------------------------------------------------------- actions (#3)

fn chips(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Vec<super::vm::ActionChip> {
    view.read_with(cx, |v, _| v.reading_action_chips())
}

fn tip(row: &[super::vm::ActionChip], id: &str) -> String {
    row.iter().find(|c| c.id == id).expect(id).tip.clone()
}

#[gpui_kit::test]
fn actions_name_the_primitive_and_fork_waits_for_a_pin(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    // Rue's post has 📌 v1 and 📌 v3; the current version is v5.
    open_row(&view, RUE_TRUST, cx);
    let row = chips(&view, cx);
    let labels: Vec<&str> = row.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Quote into a thread",
            "Reply",
            "AI reply",
            "Fork",
            "Link post · new fragment",
            "Open Public Permalink",
            "→ Notes",        // --- notes ---
            "Add to Hopper…", // --- hoppers ---
            "+ Save",         // --- shelf sync --- (studio 0.68's "+ save")
            "↓ Background",   // --- background --- (the sample blyg serves it)
            "⇊ Blyg to Background"
        ]
    );
    // One row of the common ones; the rest behind ⋯ More (keys unchanged).
    let (shown, more) = view.read_with(cx, |v, _| {
        let (row, _) = v.reading_chip_rows();
        let shown: Vec<String> = row.into_iter().map(|c| c.label).collect();
        let more: Vec<String> = v.post_more_items().into_iter().map(|i| i.0).collect();
        (shown, more)
    });
    assert_eq!(shown, ["Quote into a thread", "Reply", "↓ Background"]);
    assert_eq!(
        more,
        [
            "AI reply",
            "Fork · needs a pinned version",
            "Link post · new fragment",
            "Open Public Permalink",
            "→ Notes",
            "Add to Hopper…",
            "+ Save",
            "⇊ Blyg to Background",
            // The studio's entry menu (reading.tsx:674, 680, 717).
            "Copy [[id]]",
            "Copy URL",
            "Add Author to Address Book…",
            "⤳ Add to trail"
        ]
    );
    // ⋯ More shows each item's key, as a menu bar would.
    {
        use super::sources::{MenuCmd, menu_key};
        let key = |id| menu_key(&MenuCmd::PostAction(id));
        assert_eq!(key("Hopper").as_deref(), Some("h"));
        assert_eq!(menu_key(&MenuCmd::AddToTrail).as_deref(), Some("t"));
        assert_eq!(
            key("Shelf"),
            crate::keymap::action_glyphs("ToggleShelf"),
            "the shelf's key"
        );
        assert!(key("Shelf").is_some() && key("Link post").is_some());
        assert_eq!(key("Open on web"), None);
    }
    assert!(tip(&row, "Link post").contains("not a reply"));
    // Plain words: no protocol field names or "stub" jargon in a label or tip.
    for c in &row {
        let text = format!("{} {}", c.label, c.tip);
        assert!(!text.contains("stub"), "{text}");
    }
    for c in &row {
        assert!(!c.tip.is_empty(), "{} has a tooltip", c.label);
        assert_eq!(c.enabled, c.id != "Fork", "{}", c.label);
    }
    assert!(tip(&row, "Reply").contains("replies to this post"));
    assert!(tip(&row, "Quote").contains("![[…]]"));
    let fork = tip(&row, "Fork");
    assert!(
        fork.contains("📌 v3") && fork.contains("‹ v5 ▾ ›"),
        "points to the newest pin: {fork}"
    );
    assert!(!fork.contains("v2") && !fork.contains("v4"), "{fork}");
    // The greyed Fork makes nothing.
    view.update_in(cx, |v, window, cx| {
        v.reading_action_for_test("Fork", window, cx)
    });
    settle(cx);
    assert!(fake.items().iter().all(|i| i.forked_from.is_none()));

    // On a pin, Fork this pin is live and says what it makes.
    cx.simulate_keystrokes("["); // --- reader folders --- (was ←)
    settle(cx);
    let row = chips(&view, cx);
    assert!(row.iter().all(|c| c.enabled));
    let f = tip(&row, "Fork this pin");
    assert!(f.contains("📌 v3") && f.contains("forked_from"), "{f}");

    // A post with no pins: Fork says so.
    open_row(&view, ADA_FINISHED, cx);
    assert!(tip(&chips(&view, cx), "Fork").contains("has none"));
    // A feed post can't be transcluded: Quote says what it does instead.
    open_row(&view, OMAR_YEAR, cx);
    assert!(tip(&chips(&view, cx), "Quote").contains("feed posts"));
    // ...and has no id to link, so no Link post.
    assert!(!chips(&view, cx).iter().any(|c| c.id == "Link post"));
}

/// A post whose current version is pinned has no separate 📌 entry in
/// the pill to step to, so Fork works on the current version itself
/// (before, it stayed greyed with nowhere to go).
#[gpui_kit::test]
fn a_pinned_current_version_forks_from_the_current_view(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    // Ada's tide tables: 📌 v1, and v2 current, now pinned as well.
    fake.pin_current("sub-ada", ADA_TIDES);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    open_row(&view, ADA_TIDES, cx);
    let pill = view.read_with(cx, |v, _| v.pill_model()).expect("a pill");
    assert!(pill.label.starts_with("📌 v2 · current"), "{}", pill.label);
    let row = chips(&view, cx);
    let fork = row.iter().find(|c| c.id == "Fork").expect("Fork");
    assert!(fork.enabled, "a pinned current version forks");
    assert_eq!(fork.label, "Fork this pin");
    assert!(
        fork.tip.contains("📌 v2") && fork.tip.contains("forked_from"),
        "{}",
        fork.tip
    );
    // It sits behind ⋯ More, under its live label, and choosing it forks.
    let more: Vec<String> = view.read_with(cx, |v, _| {
        v.post_more_items().into_iter().map(|i| i.0).collect()
    });
    assert!(more.contains(&"Fork this pin".to_string()), "{more:?}");
    view.update_in(cx, |v, window, cx| {
        v.run_menu_cmd(super::sources::MenuCmd::PostAction("Fork"), window, cx)
    });
    settle(cx);
    let forked: Vec<_> = fake
        .items()
        .into_iter()
        .filter_map(|i| i.forked_from)
        .collect();
    assert_eq!(forked.len(), 1, "one fork");
    assert_eq!(
        (forked[0].id.as_str(), forked[0].version),
        (ADA_TIDES, 2),
        "it forks the current pin"
    );
}

/// Studio 0.8.0's `link post`: a new fragment holding `[[id]]`, a plain
/// link, never a stub.
#[gpui_kit::test]
fn link_post_starts_a_fragment_that_is_not_a_reply(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    open_row(&view, RUE_TRUST, cx);
    let before = fake.items().len();
    view.update_in(cx, |v, window, cx| {
        v.reading_action_for_test("Link post", window, cx)
    });
    settle(cx);
    let items = fake.items();
    assert_eq!(items.len(), before + 1);
    let post = items
        .iter()
        .find(|i| i.content_md == format!("[[{RUE_TRUST}]]\n\n"))
        .expect("a link post");
    assert_eq!(post.kind, Kind::Fragment);
    assert!(post.stub_of.is_none() && post.forked_from.is_none());
    assert_eq!(view.read_with(cx, |v, _| v.reading.view), View::Posts);
}

/// Studio 0.31: a reply quotes the whole post however long it is, the
/// caret below the quote (0.8.1 prefilled an empty quote line for a long one).
#[gpui_kit::test]
fn reply_quotes_the_whole_post_however_long(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    // The seeded posts are all short: one is made long for this test.
    let long_html = format!("<p>{}</p>", "The tide comes in. ".repeat(40));
    for (id, want_quote) in [(LIN_BENCH, true), (ADA_FINISHED, false)] {
        cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
        open_row(&view, id, cx);
        view.update_in(cx, |v, window, cx| {
            if want_quote {
                v.reading.opened.as_mut().unwrap().item.content_html = long_html.clone();
            }
            v.reading_action_for_test("Reply", window, cx)
        });
        settle(cx);
        let stub = fake
            .items()
            .into_iter()
            .find(|i| i.stub_of.as_ref().is_some_and(|s| s.id == id))
            .expect("a stub");
        let (text, cursor) = view.read_with(cx, |v, cx| {
            let e = v.editor.read(cx);
            (e.value().to_string(), e.cursor())
        });
        assert_eq!(text, stub.content_md);
        // Studio 0.31: long or short, the stub quotes the whole post, the
        // caret below it (a passage is chosen in the stub editor).
        let _ = want_quote;
        assert_eq!(stub.content_md, format!("![[{id}]]\n\n"));
        assert_eq!(cursor, text.len());
    }
}

/// B5 (user test 0.38.0): a link takes the schemes the studio follows
/// (`isFollowableUrl`, `src/util.ts:102`, other repo: blygger-studio:
/// `http:`, `https:` and `mailto:`, in any case), and no others. Red: a
/// `mailto:` link was refused, so a blyg with one couldn't save its
/// settings at all.
#[test]
fn links_take_the_schemes_the_studio_follows() {
    use super::vm::parse_links;
    let ok = parse_links(
        "Mail | mailto:writer@blyg.example.com\nHome | https://blyg.example.com\nOld | http://blyg.example.com/x\nShout | HTTPS://blyg.example.com",
    )
    .expect("all four read");
    assert_eq!(ok.len(), 4);
    assert_eq!(ok[0].url, "mailto:writer@blyg.example.com");
    for bad in [
        "Run | javascript:alert(1)",
        "Files | ftp://blyg.example.com",
        "Data | data:text/html,hi",
        "Bare | https://",
        "Relative | /about",
        "None | blyg.example.com",
    ] {
        assert!(parse_links(bad).is_err(), "{bad} is refused");
    }
}

/// W3: the entry's ⋯ More has the studio's Copy [[id]], Copy URL and Add
/// Author to Address Book… (`reading.tsx:674, 680, 717`), each doing what
/// its Post menu item does.
#[gpui_kit::test]
fn more_copies_the_entrys_link_and_url_and_adds_its_author(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx);
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
    open_row(&view, RUE_TRUST, cx);
    let run = |label: &str, view: &Entity<MainView>, cx: &mut VisualTestContext| {
        let cmd = view
            .read_with(cx, |v, _| {
                v.post_more_items()
                    .into_iter()
                    .find(|(l, _, _)| l == label)
                    .and_then(|(_, c, _)| c)
            })
            .unwrap_or_else(|| panic!("⋯ More has no {label}"));
        view.update_in(cx, |v, window, cx| v.run_menu_cmd(cmd, window, cx));
        settle(cx);
    };
    run("Copy [[id]]", &view, cx);
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert!(
        copied
            .as_deref()
            .is_some_and(|c| c.starts_with(&format!("[[{RUE_TRUST}"))),
        "{copied:?}"
    );
    run("Copy URL", &view, cx);
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert!(
        copied.as_deref().is_some_and(|c| c.starts_with("https://")),
        "{copied:?}"
    );
    run("Add Author to Address Book…", &view, cx);
    assert!(view.read_with(cx, |v, _| {
        v.sheet.is::<crate::app::reading::contacts::ContactsSheet>()
    }));
}
