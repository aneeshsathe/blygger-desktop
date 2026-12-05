//! --- agentic driver --- Studio 0.75's Agentic driver in Reading's Agentic
//! feed tab: the digest's mention and remote cards (the receipt's author,
//! the site's `listed`), "Regenerate now" while the built-in digest writes
//! the feed, what the tab says while the feed is off, and the tab hidden
//! when the owner chose that. Studio sources (blygger-studio v0.75.0, other
//! repo: blygger-studio): `src/ui/agentic.tsx:69-123` (the outside cards),
//! `:206-221` (Regenerate), `:228-245` (off, and the digest's empty
//! edition), `src/ui/reading.tsx:1618` (the hidden tab).

use std::sync::Arc;

use blyg_core::agentic::{Driver, Edition, Target, parse_edition};
use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::agentic::{
    Agentic, Opens, REGENERATE, REGENERATING, card, empty_note_resident, off_note,
    regenerate_failed_words,
};
use super::sources_vm::{Entry, Smart, Source};
use crate::app::MainView;
use crate::app::reading::View;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle_drawn as settle;

fn edition_of(entries: Vec<Value>) -> Edition {
    parse_edition(&json!({
        "revision": 1, "updatedAt": "2026-11-28T07:00:00Z", "mode": "sections", "draft": null,
        "layout": {
            "title": "Morning edition", "lede": null,
            "agent": { "name": "resident" }, "generatedAt": "2026-11-28T07:00:00Z",
            "sections": [{ "title": "From outside", "kind": "section", "note": null, "entries": entries }]
        }
    }))
    .unwrap()
}

fn mention(author: Option<&str>, relation: &str, headline: Option<&str>) -> Value {
    let mut v = json!({
        "mention": "mr-1",
        "receipt": {
            "sourcePage": "https://ada.blyg.example.com/f/abc",
            "sourceOrigin": "https://ada.blyg.example.com",
            "sourceId": "abc", "sourceKind": "fragment", "relation": relation,
            "author": author, "verifiedAt": "2026-11-27T12:00:00.000Z",
            "targetItemId": "own-9"
        }
    });
    if let Some(h) = headline {
        v["headline"] = json!(h);
    }
    v
}

fn remote(title: Option<&str>, listed: bool) -> Value {
    json!({
        "remote": { "origin": "https://bea.blyg.example.com", "id": "x1" },
        "summary": "Notes on tide tables.",
        "site": { "title": title, "listed": listed }
    })
}

/// A mention's card: the assistant's headline, else who answered how; its
/// byline is the far side's host, the day it was verified and "your post";
/// it opens the page that mentioned you (`agentic.tsx:69-91`).
#[test]
fn a_mention_card_names_its_author_and_opens_their_page() {
    let e = edition_of(vec![mention(Some("Ada"), "transclusion", None)]);
    let p = &e.layout.as_ref().unwrap().sections[0].entries[0];
    let c = card(p, None);
    assert_eq!(c.headline, "Ada quoted your post");
    assert!(!c.headline_generated);
    assert_eq!(
        c.byline, "ada.blyg.example.com · 27 Nov 2026 · your post",
        "the receipt's host and day"
    );
    assert_eq!(
        c.opens,
        Opens::Page("https://ada.blyg.example.com/f/abc".into())
    );
    assert!(!c.held, "not a post on this computer");
    assert_eq!(c.subscribe, None);
    // No author: its host.
    let e = edition_of(vec![mention(None, "stub", None)]);
    let p = &e.layout.as_ref().unwrap().sections[0].entries[0];
    assert_eq!(
        card(p, None).headline,
        "ada.blyg.example.com answered your post"
    );
    // The assistant's headline is its own, marked.
    let e = edition_of(vec![mention(
        Some("Ada"),
        "fork",
        Some("Ada forks the harbour post"),
    )]);
    let p = &e.layout.as_ref().unwrap().sections[0].entries[0];
    let c = card(p, None);
    assert_eq!(c.headline, "Ada forks the harbour post");
    assert!(c.headline_generated);
}

/// A remote card: "The latest from <site>", its site's name and whether the
/// blygger.com directory lists it, and a Subscribe… (`agentic.tsx:110-123`).
/// Its headline opens the post itself, read live from its blyg (the
/// studio's `/peek?origin&id`; Burrow's `open_original`), not the site's
/// front page.
#[test]
fn a_remote_card_names_its_site_and_says_where_it_was_met() {
    let e = edition_of(vec![remote(Some("Bea's notes"), true), remote(None, false)]);
    let entries = &e.layout.as_ref().unwrap().sections[0].entries;
    let c = card(&entries[0], None);
    assert_eq!(c.headline, "The latest from Bea's notes");
    assert_eq!(c.byline, "Bea's notes · in the blygger.com directory");
    assert_eq!(c.summary.as_deref(), Some("Notes on tide tables."));
    assert_eq!(
        c.opens,
        Opens::Original {
            origin: "https://bea.blyg.example.com".into(),
            id: "x1".into()
        }
    );
    assert_eq!(c.subscribe.as_deref(), Some("https://bea.blyg.example.com"));
    let c = card(&entries[1], None);
    assert_eq!(c.headline, "The latest from bea.blyg.example.com");
    assert_eq!(c.byline, "bea.blyg.example.com · met in your reading");
}

/// The tab lists only the posts held here; the outside cards are built
/// with the rest, once per change.
#[test]
fn outside_cards_are_built_with_the_rest_but_not_listed() {
    let mut a = Agentic::default();
    a.set_edition(Some(edition_of(vec![
        json!({ "sub": "sub-a", "remoteId": "r1", "entry": {} }),
        mention(Some("Ada"), "transclusion", None),
        remote(None, true),
    ])));
    a.refresh_cards(&[]);
    assert_eq!(a.cards_built(), 3);
    assert_eq!(a.keys().len(), 1);
    let entries = &a.edition().unwrap().layout.as_ref().unwrap().sections[0].entries;
    assert!(matches!(entries[1].target, Target::Mention(_)));
}

/// "Regenerate now" shows only while the built-in digest writes the feed
/// (`agentic.tsx:236,254,262`); off says so and where to turn it on.
#[test]
fn regenerate_shows_only_while_the_digest_writes_it() {
    let mut a = Agentic::default();
    assert!(!a.regenerates(), "an older studio");
    for (d, shown) in [
        (Driver::Resident, true),
        (Driver::External, false),
        (Driver::Off, false),
    ] {
        a.driver = Some(d);
        assert_eq!(a.regenerates(), shown, "{d:?}");
    }
    assert_eq!(REGENERATE, "Regenerate now");
    assert_eq!(REGENERATING, "Regenerating…");
    let off = off_note();
    assert!(off.starts_with("The Agentic feed is off."), "{off}");
    assert!(off.contains("Blyg › AI on Your Blyg…"), "{off}");
    assert!(empty_note_resident().starts_with(
        "No edition yet. The built-in digest finds nothing to put in it yet: no long new \
             posts, conversations, mentions or newly active blygs."
    ));
    assert!(
        regenerate_failed_words(&blyg_core::agentic::Regenerate::NotResident)
            .contains("Blyg › AI on Your Blyg…")
    );
}

/// The studio's other empty edition (`agentic.tsx:256`): an outside agent
/// writes it, or the owner chooses the digest; Burrow's own AI is one such
/// agent, so its key stays.
#[test]
fn the_empty_tab_says_who_can_write_it() {
    let mut a = Agentic::default();
    a.driver = Some(Driver::External);
    let note = super::agentic::empty_words(&a);
    assert!(
        note.contains("An external agent with a token writes it (PUT /api/agentic/default)"),
        "{note}"
    );
    assert!(note.contains("the built-in digest"), "{note}");
    a.driver = Some(Driver::Resident);
    assert_eq!(super::agentic::empty_words(&a), empty_note_resident());
}

/// Regenerate now and Subscribe are commands with keys (so in the menus
/// and the palette, and spelled for Windows), not only buttons.
#[test]
fn regenerate_and_subscribe_have_keys() {
    let table = crate::keymap::mac_table();
    let row = |a: &str| {
        table
            .iter()
            .find(|k| k.action == a)
            .unwrap_or_else(|| panic!("{a} in the keymap"))
    };
    let regen = row("RegenerateAgentic");
    assert_eq!(regen.key, "cmd-shift-e");
    assert!(regen.label.starts_with("Regenerate now"), "{}", regen.label);
    assert!(regen.menu.is_some());
    assert_eq!(
        crate::keymap::respell_for_windows("cmd-shift-e"),
        "ctrl-shift-x",
        "Ctrl+Shift+E is drafting a change note there"
    );
    let sub = row("SubscribeToThisBlyg");
    assert_eq!(sub.key, "cmd-shift-u");
    assert!(sub.menu.is_some());
    assert_eq!(crate::keymap::respell_for_windows("cmd-shift-u"), "alt-u");
}

/// The key subscribes to the blyg of the remote card chosen last, else the
/// first remote card whose blyg isn't followed.
#[test]
fn the_subscribe_key_finds_its_blyg() {
    let mut a = Agentic::default();
    a.set_edition(Some(edition_of(vec![
        mention(Some("Ada"), "transclusion", None),
        json!({ "remote": { "origin": "https://followed.blyg.example.com", "id": "f1" },
                "site": { "title": null, "listed": false } }),
        remote(None, true),
    ])));
    let followed = |o: &str| o.contains("followed");
    assert_eq!(
        a.subscribe_target(followed).as_deref(),
        Some("https://bea.blyg.example.com")
    );
    a.choose_outside(0, 1);
    assert_eq!(
        a.subscribe_target(followed).as_deref(),
        Some("https://followed.blyg.example.com"),
        "the card chosen"
    );
    a.choose_outside(0, 0);
    assert_eq!(
        a.subscribe_target(followed).as_deref(),
        Some("https://bea.blyg.example.com"),
        "a mention card has no blyg to follow"
    );
}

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

fn show_agentic(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| {
        v.show_view(View::Reading, window, cx);
        v.reading.mode = super::stream_vm::ReadMode::Reader;
        v.select_source(Source::Smart(Smart::Agentic), cx);
    });
    settle(cx);
}

/// While the built-in digest writes the feed, the masthead has "Regenerate
/// now": a click asks the blyg once, and the tab shows what it wrote.
/// While an outside agent writes it, there's no button.
#[gpui_kit::test]
fn regenerate_now_asks_the_blyg_once_and_shows_its_edition(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.set_server_ai(|s| s.agentic_driver = Some(Driver::Resident));
    show_agentic(&view, cx);
    crate::test_wait::until(cx, "the driver read", |cx| {
        view.read_with(cx, |v, _| v.reading.agentic.regenerates())
    });
    settle(cx);
    let b = cx
        .debug_bounds("agentic-regenerate")
        .expect("Regenerate now is drawn");
    cx.simulate_click(b.center(), Modifiers::none());
    crate::test_wait::until(cx, "the regenerated edition", |cx| {
        fake.agentic_regenerations() == 1
            && view.read_with(cx, |v, _| v.reading.agentic.regen_idle())
    });
    assert_eq!(fake.agentic_regenerations(), 1, "asked once");
    let agent = view.read_with(cx, |v, _| {
        v.reading
            .agentic
            .edition()
            .and_then(|e| e.layout.as_ref())
            .map(|l| l.agent.name.clone())
    });
    assert_eq!(agent.as_deref(), Some("resident"));

    // An outside agent writes it now: no button.
    fake.set_server_ai(|s| s.agentic_driver = Some(Driver::External));
    view.update(cx, |v, cx| v.agentic_refresh(true, cx));
    crate::test_wait::until(cx, "the driver read again", |cx| {
        view.read_with(cx, |v, _| {
            v.reading.agentic.driver == Some(Driver::External)
        })
    });
    settle(cx);
    assert!(cx.debug_bounds("agentic-regenerate").is_none());
}

/// Off: the tab says so. Off and hidden: the sources pane doesn't list it
/// (`reading.tsx:1618`).
#[gpui_kit::test]
fn the_tab_says_off_and_hides_when_asked(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.set_server_ai(|s| {
        s.agentic_driver = Some(Driver::Off);
        s.agentic_hidden = Some(false);
    });
    show_agentic(&view, cx);
    crate::test_wait::until(cx, "the driver read", |cx| {
        view.read_with(cx, |v, _| v.reading.agentic.driver == Some(Driver::Off))
    });
    settle(cx);
    assert!(
        cx.debug_bounds("agentic-off").is_some(),
        "the tab says it's off"
    );
    assert!(cx.debug_bounds("agentic-edition").is_none());
    let listed = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            v.source_entries().iter().any(|e| {
                matches!(
                    e,
                    Entry::Smart {
                        smart: Smart::Agentic,
                        ..
                    }
                )
            })
        })
    };
    assert!(listed(&view, cx), "off, but not hidden");
    fake.set_server_ai(|s| s.agentic_hidden = Some(true));
    view.update(cx, |v, cx| v.agentic_refresh(true, cx));
    crate::test_wait::until(cx, "hidden read", |cx| {
        view.read_with(cx, |v, _| v.reading.agentic.hidden == Some(true))
    });
    assert!(!listed(&view, cx), "off and hidden: not listed");
}

/// The fake blyg's sample edition has a mention and a remote entry: their
/// cards are drawn beside the held posts', and a remote one offers
/// Subscribe….
#[gpui_kit::test]
fn the_outside_cards_are_drawn(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    show_agentic(&view, cx);
    crate::test_wait::until(cx, "the edition", |cx| {
        view.read_with(cx, |v, _| v.reading.agentic.edition().is_some())
    });
    settle(cx);
    let kinds = view.read_with(cx, |v, _| {
        let e = v.reading.agentic.edition().unwrap();
        let l = e.layout.as_ref().unwrap();
        let all: Vec<&Target> = l
            .sections
            .iter()
            .flat_map(|s| &s.entries)
            .map(|p| &p.target)
            .collect();
        (
            all.iter().any(|t| matches!(t, Target::Mention(_))),
            all.iter().any(|t| matches!(t, Target::Remote(_))),
        )
    });
    assert_eq!(kinds, (true, true), "the sample has both kinds");
    assert!(cx.debug_bounds("agentic-subscribe").is_some());
}
