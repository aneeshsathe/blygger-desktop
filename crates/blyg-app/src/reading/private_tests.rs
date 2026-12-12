//! --- private items --- Notebook mode: the `private` source, its count,
//! the cards it lists (marked, with no public link and no stub), raising one
//! to public, the publish surface's label, and the refusals.
//!
//! The pure rules are tested without a window; the screen tests run on a
//! zero-latency `FakeBackend` and publish privately through the backend, so
//! the sample list keeps the length the rest of blyg-app's tests count on.

use std::sync::Arc;

use blyg_core::api::wire::ItemHopper;
use blyg_core::backend::DirectiveRefusal;
use blyg_core::config::MemoryTokenStore;
use blyg_core::{
    Backend, ConfigStore, CoreError, Item, Kind, LocalId, PrivateState, RemoteId, ServerId, Status,
    SubId, Visibility,
};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::private;
use super::sources_vm::{Entry, Source};
use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";
const ORIGIN: &str = "https://blyg.example.com";

// ------------------------------------------------------------------ pure

fn item(status: Status, version: u32) -> Item {
    Item {
        local_id: LocalId("local-1".into()),
        server_id: Some(ServerId("01J9PRIVATEABCDEFGHJKMN".into())),
        kind: Kind::Fragment,
        status,
        version,
        dirty: false,
        content_md: "Three things I only half believe\n\nKept here while they are wrong.".into(),
        created: "2026-11-20T09:00:00Z".into(),
        updated: "2026-11-21T09:00:00Z".into(),
        server_updated: None,
        // A stale permalink is possible: `Store::after_private_publish`
        // changes the status and the counter and leaves this column alone,
        // so clearing the link is `private::row`'s job, not the store's.
        permalink: Some(format!("{ORIGIN}/f/01J9PRIVATEABCDEFGHJKMN")),
        stub_of: None,
        forked_from: None,
        show_responses: true,
        responses_mode: None,
        pending_sync: false,
        conflict: false,
        highlight: false,
        highlight_mode: None,
    }
}

/// A private card has no public URL to offer: no declared page, no item
/// document, and nothing that could be read as a version anyone can see.
#[test]
fn a_private_row_carries_no_public_link_and_no_version() {
    let r = private::row(&item(Status::Private, 0), ORIGIN).expect("a private row");
    assert_eq!(r.page, None, "a private row must declare no page");
    assert_eq!(r.source_url, None, "a private row must carry no source URL");
    assert_eq!(r.version, 0, "no public version serves a private post");
    assert_eq!(r.read_version, Some(0), "your own rows are never unread");
    assert!(!r.is_unread());
    assert!(!r.edited_since_read());
    assert!(!r.is_background(), "private is a source, never a placement");
    assert!(
        super::vm::web_url(&r).is_some(),
        "web_url still synthesizes one from the origin, which is why the \
         screen gates on the row being private and not on these fields"
    );
    // Anything the blyg doesn't call private is not a notebook row.
    assert!(private::row(&item(Status::Draft, 0), ORIGIN).is_none());
    assert!(private::row(&item(Status::Public, 2), ORIGIN).is_none());
    assert!(private::row(&item(Status::Withdrawn, 2), ORIGIN).is_none());
}

/// The publish surface's verb is the blyg's rule, not the client's: the
/// studio's `defaultVisibility === 'private' && version === 0 ? 'add
/// version' : status === 'private' ? 'publish publicly' : 'publish'`.
#[test]
fn the_publish_button_says_what_this_blyg_will_do() {
    use Visibility::{Private, Public};
    assert_eq!(private::publish_verb(Public, Status::Draft, 0), "publish");
    assert_eq!(private::publish_verb(Public, Status::Public, 2), "publish");
    assert_eq!(
        private::publish_verb(Private, Status::Draft, 0),
        "add version",
        "a notebook's publish keeps the version private"
    );
    assert_eq!(
        private::publish_verb(Private, Status::Public, 2),
        "publish",
        "a post already public is published publicly, default or not"
    );
    assert_eq!(
        private::publish_verb(Public, Status::Private, 0),
        "publish publicly",
        "on a public-by-default blyg, a private post's publish raises it"
    );
    assert_eq!(
        private::publish_button(Private, Status::Draft, 0),
        "Add version"
    );
    assert_eq!(
        private::publish_button(Public, Status::Private, 0),
        "Publish publicly"
    );
    assert_eq!(private::publish_button(Public, Status::Draft, 0), "Publish");
    // "Publish privately" is the other choice, and only where it exists.
    assert!(private::offers_publish_privately(Public, Status::Draft, 0));
    assert!(!private::offers_publish_privately(
        Private,
        Status::Draft,
        0
    ));
    assert!(!private::offers_publish_privately(
        Public,
        Status::Public,
        1
    ));
    assert!(!private::offers_publish_privately(
        Public,
        Status::Private,
        0
    ));
}

/// A private version is p1, p2, …; "v2" would name a version nobody can read.
#[test]
fn the_publish_sheet_counts_private_versions_in_ps() {
    let state = PrivateState {
        private: true,
        version: Some(1),
        tainted: false,
    };
    let c = private::SheetChoice::new(
        "Half-believed things",
        Visibility::Private,
        &state,
        Status::Private,
        0,
        1,
    );
    assert_eq!(
        c.heading,
        "Add a private version of “Half-believed things” (p2)"
    );
    assert_eq!(c.verb, "add version");
    assert!(
        c.note.is_some(),
        "a notebook publish says nothing goes public"
    );
    assert!(!c.offers_private);
    let raise = private::SheetChoice::new(
        "Half-believed things",
        Visibility::Public,
        &state,
        Status::Private,
        0,
        1,
    );
    assert_eq!(
        raise.heading,
        "Publish “Half-believed things” publicly as v1"
    );
    assert_eq!(raise.verb, "publish publicly");
    let plain = private::SheetChoice::new(
        "A draft",
        Visibility::Public,
        &PrivateState::default(),
        Status::Draft,
        0,
        1,
    );
    assert_eq!(plain.heading, "Publish “A draft” as v1");
    assert!(plain.offers_private);
}

/// Raising names the public collections it would show the post on: the part
/// an author cannot see coming (the studio's `confirmRaise`).
#[test]
fn a_raise_names_the_public_hoppers_it_would_join() {
    let h = |name: &str, public: bool| ItemHopper {
        id: name.to_lowercase(),
        name: name.into(),
        public,
    };
    let none = private::raise_question("Tide tables", &[]);
    assert_eq!(
        none,
        "Make “Tide tables” public? Anyone can read it once published, and it can never be \
         private again."
    );
    let one = private::raise_question("Tide tables", &[h("Slow reading", true)]);
    assert!(
        one.ends_with(" It will also appear in the public hopper Slow reading."),
        "one hopper, singular: {one}"
    );
    let two = private::raise_question(
        "Tide tables",
        &[h("Slow reading", true), h("Weather", true)],
    );
    assert!(
        two.ends_with(" It will also appear in the public hoppers Slow reading, Weather."),
        "two hoppers, plural: {two}"
    );
}

/// Every route that puts `![[id]]` in a post must refuse a private one: the
/// blyg does (`CoreError::NamesPrivate`), and a client that offers the
/// gesture anyway promises something the publish will refuse — while the
/// quote tray would keep the private id to hand in the picker afterwards.
#[gpui_kit::test]
async fn no_route_quotes_a_private_post(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let (_, server) = publish_one_privately(&fake);
    view.update(cx, |v, cx| v.reading_changed(cx));
    settle(cx);
    view.update(cx, |v, cx| v.select_source(Source::Private, cx));
    settle(cx);
    view.update_in(cx, |v, window, cx| v.open_reading(key(&server), window, cx));
    settle(cx);

    // The reading composer's quote chip: it writes nothing.
    view.update_in(cx, |v, window, cx| v.compose_quote_open(window, cx));
    settle(cx);
    let typed = view.read_with(cx, |v, cx| {
        v.reading
            .compose
            .editor
            .as_ref()
            .map(|e| e.read(cx).value().to_string())
            .unwrap_or_default()
    });
    assert!(
        !typed.contains("![["),
        "the quote chip must not put a private post's directive in the box: {typed:?}"
    );

    // The quote tray (`q`, the key and the menu item): refused, with a reason.
    view.update_in(cx, |v, window, cx| v.add_to_tray(window, cx));
    settle(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.tray.items.len()),
        0,
        "a private post must not go on the quote tray"
    );
    assert_eq!(toast_text(&view, cx), private::NO_PUBLIC_PAGE);

    // Dragging the row into a post: nothing to pick up.
    let drag = view.read_with(cx, |v, _| {
        let r = v
            .reading
            .rows
            .iter()
            .find(|r| r.remote_id == server)
            .cloned()
            .expect("the private row");
        v.row_quote_drag(&r, "Half-believed things".into())
    });
    assert!(drag.is_none(), "a private row is not a quote to drag");
    // An ordinary row of someone else's still is: the guard is about
    // privacy, not about dragging.
    view.update(cx, |v, cx| {
        v.select_source(Source::Smart(super::sources_vm::Smart::All), cx)
    });
    settle(cx);
    let theirs = view.read_with(cx, |v, _| {
        let r = v
            .reading
            .rows
            .iter()
            .find(|r| !super::own::is_own_row(r) && r.state != "tombstone")
            .cloned()
            .expect("a post of someone else's");
        v.row_quote_drag(&r, "Theirs".into()).is_some()
    });
    assert!(theirs, "a post anyone can read is still a quote to drag");
}

/// The notebook's actions: nothing that needs a public route, nothing that
/// writes a directive naming it, and "Make public" in their place.
#[test]
fn a_private_card_offers_no_quote_reply_or_web_page() {
    let ids = private::action_ids(super::vm::CURRENT_ACTIONS.to_vec());
    assert_eq!(ids.first(), Some(&private::RAISE));
    for gone in [
        "Quote",
        "Reply",
        "Link post",
        "Open on web",
        "AI reply",
        "Fork",
    ] {
        assert!(
            !ids.contains(&gone),
            "a private card must not offer {gone}: {ids:?}"
        );
    }
    for kept in ["Notes", "Hopper", "Shelf"] {
        assert!(ids.contains(&kept), "{kept} still works on a private post");
    }
}

/// Each refusal says what happened and what to do, and none of them offers
/// to publish publicly instead: that would defeat the one setting a
/// notebook's owner set to protect themselves.
#[test]
fn the_refusals_are_worded_for_a_person_and_never_offer_public() {
    let (head, sub) = private::refusal(&CoreError::PrivateWriteRefused { by_default: true })
        .expect("a wording for the 403");
    assert!(
        head.contains("publishes privately by default"),
        "the default's own doing is named: {head}"
    );
    let sub = sub.expect("what to do");
    assert!(sub.contains(blyg_core::private_permission!()));
    for text in [head.as_str(), sub.as_str()] {
        let lower = text.to_lowercase();
        assert!(
            !lower.contains("publicly instead") && !lower.contains("publish it publicly"),
            "a refused private publish must never be answered with a public one: {text}"
        );
    }
    let (chosen, _) = private::refusal(&CoreError::PrivateWriteRefused { by_default: false })
        .expect("a wording for the chosen case");
    assert!(
        chosen.contains("That publish was private"),
        "the author's own choice is named: {chosen}"
    );
    assert_ne!(chosen, head, "whose choice it was changes the wording");

    // The directive the author wrote is named, not one message for all.
    let (head, sub) = private::refusal(&CoreError::NamesPrivate {
        refusals: vec![DirectiveRefusal {
            directive: "![[01J9PRIVATE]]".into(),
            reason: "item is private".into(),
        }],
    })
    .expect("a wording for the 400");
    assert!(
        head.starts_with("![[01J9PRIVATE]]"),
        "names the directive: {head}"
    );
    assert!(head.contains("private"));
    assert!(
        sub.expect("what to do")
            .contains("make that post public first")
    );

    let (head, sub) =
        private::refusal(&CoreError::CannotMakePrivate).expect("a wording for the 409");
    assert!(head.contains("already public"), "{head}");
    assert!(sub.expect("what to do").contains("Withdraw"));

    let (head, sub) = private::refusal(&CoreError::PrivateTaint).expect("a wording for the taint");
    assert!(head.contains("drawn from a private post"), "{head}");
    assert!(sub.expect("what to do").contains("Publish it privately"));

    assert!(
        private::refusal(&CoreError::Offline).is_none(),
        "the notebook has nothing to add to an unrelated failure"
    );
}

/// `Status::Private` is not a draft to any surface that reads a status.
#[test]
fn a_private_post_reads_as_private_and_not_as_a_draft() {
    let it = item(Status::Private, 0);
    assert_eq!(crate::vm::pill(&it), ("private".into(), false));
    assert_eq!(crate::vm::version_label(&it), "private");
    assert_eq!(
        crate::vm::private_version_label(
            &it,
            &PrivateState {
                private: true,
                version: Some(2),
                tainted: false
            }
        ),
        "private · p2",
        "the p-number, never a vN nobody can read"
    );
    assert_eq!(crate::vm::discard_noun(&it), "private post");
    assert_eq!(
        crate::vm::discard_changes(&it, false),
        Err(crate::vm::DISCARD_PRIVATE),
        "there is no public version to go back to"
    );
    assert_eq!(
        blyg_core::api::wire::status_str(Status::Private),
        "private",
        "the blyg's own word"
    );
    assert_eq!(
        blyg_core::api::wire::parse_status("private"),
        Status::Private
    );
}

// ---------------------------------------------------------------- the screen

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
    view.update_in(cx, |v, window, cx| {
        v.set_read_mode(super::stream_vm::ReadMode::Reader, window, cx)
    });
    settle(cx);
    (view, fake, cx)
}

/// One private post, published through the backend as the app does, so the
/// sample list keeps its length. Returns the post's local and server ids.
fn publish_one_privately(fake: &FakeBackend) -> (LocalId, String) {
    let id = fake
        .create_draft(
            Kind::Fragment,
            "Half-believed things\n\nKept here while wrong.",
        )
        .expect("a draft");
    fake.publish_privately(&id, Some("first pass"))
        .expect("a private publish");
    let server = fake
        .item(&id)
        .and_then(|i| i.server_id)
        .expect("a server id")
        .0;
    (id, server)
}

fn key(server: &str) -> (SubId, RemoteId) {
    (SubId::from(super::own::OWN), RemoteId::from(server))
}

fn toast_text(view: &Entity<MainView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, _| {
        v.toast
            .as_ref()
            .map(|t| t.text.to_string())
            .unwrap_or_default()
    })
}

/// The notebook is a source listing the owner's private posts, and its count
/// is the posts Burrow holds (never a number fetched from `/reading/summary`,
/// which Burrow does not call).
#[gpui_kit::test]
async fn the_private_source_lists_the_notebook_and_counts_it(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let before = view.read_with(cx, |v, _| v.source_entries().len());
    assert!(
        view.read_with(cx, |v, _| !v.lists_private_source()),
        "a blyg with no private post and a public default lists no notebook"
    );
    let (_, server) = publish_one_privately(&fake);
    view.update(cx, |v, cx| v.reading_changed(cx));
    settle(cx);

    let entries = view.read_with(cx, |v, _| v.source_entries());
    let listed: Vec<usize> = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Private { count } => Some(*count),
            _ => None,
        })
        .collect();
    assert_eq!(listed, vec![1], "one Private row, counting one post");
    assert_eq!(
        entries.len(),
        before + 1,
        "the notebook adds one row to the pane and moves nothing else"
    );
    assert_eq!(
        super::sources_vm::source_label(&Source::Private, &[], &[], &[]),
        "Private"
    );

    view.update(cx, |v, cx| v.select_source(Source::Private, cx));
    settle(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.reading_shown_ids()),
        vec![server.clone()],
        "the private source lists the private post and nothing else"
    );
    assert!(
        view.read_with(cx, |v, _| v.is_private_row(&key(&server))),
        "the row is marked private"
    );

    // And it is a foreground row everywhere else, as the studio has it.
    view.update(cx, |v, cx| {
        v.select_source(Source::Smart(super::sources_vm::Smart::All), cx)
    });
    settle(cx);
    assert!(
        view.read_with(cx, |v, _| v.reading_shown_ids())
            .contains(&server),
        "a private post is in the Feed too: nothing routes it to Background"
    );
    view.update(cx, |v, cx| {
        v.select_source(Source::Smart(super::sources_vm::Smart::Background), cx)
    });
    settle(cx);
    assert!(
        !view
            .read_with(cx, |v, _| v.reading_shown_ids())
            .contains(&server),
        "and never in Background"
    );
}

/// The card is marked private and offers no public link and no stub.
#[gpui_kit::test]
async fn a_private_card_is_marked_and_offers_no_public_link(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let (_, server) = publish_one_privately(&fake);
    view.update(cx, |v, cx| v.reading_changed(cx));
    settle(cx);
    view.update(cx, |v, cx| v.select_source(Source::Private, cx));
    settle(cx);
    view.update_in(cx, |v, window, cx| v.open_reading(key(&server), window, cx));
    settle(cx);

    let ids: Vec<&str> = view.read_with(cx, |v, _| {
        v.reading_action_chips().iter().map(|c| c.id).collect()
    });
    for gone in ["Open on web", "Quote", "Reply", "Link post"] {
        assert!(
            !ids.contains(&gone),
            "a private card offers no {gone}: {ids:?}"
        );
    }
    assert!(
        ids.contains(&private::RAISE),
        "it offers Make public: {ids:?}"
    );

    // And the one gate holds even when another surface asks anyway.
    view.update_in(cx, |v, window, cx| {
        let row = v
            .reading
            .rows
            .iter()
            .find(|r| r.remote_id == server)
            .cloned()
            .expect("the private row");
        v.item_action(row, "Open on web", window, cx)
    });
    settle(cx);
    assert_eq!(
        toast_text(&view, cx),
        private::NO_PUBLIC_PAGE,
        "asking for the page says why there isn't one"
    );
}

/// Make public asks first, names the public hopper it would join, and then
/// publishes publicly — never by editing a status.
#[gpui_kit::test]
async fn make_public_asks_first_then_publishes_publicly(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let (local, server) = publish_one_privately(&fake);
    let hopper = fake.create_hopper("Slow reading").expect("a hopper").id;
    fake.update_hopper(
        &hopper,
        &blyg_core::HopperEdit {
            public: Some(true),
            ..Default::default()
        },
    )
    .expect("a public hopper");
    fake.set_in_hopper(
        &hopper,
        &SubId::from(super::own::OWN),
        &RemoteId::from(server.as_str()),
        true,
    )
    .expect("the post in it");
    view.update(cx, |v, cx| v.reading_changed(cx));
    settle(cx);
    view.update(cx, |v, cx| v.select_source(Source::Private, cx));
    settle(cx);
    view.update_in(cx, |v, window, cx| v.open_reading(key(&server), window, cx));
    settle(cx);

    view.update_in(cx, |v, window, cx| {
        v.reading_action(private::RAISE, window, cx)
    });
    settle(cx);
    let question = view.read_with(cx, |v, _| match v.reading.sheet.as_ref() {
        Some(super::RSheet::RaisePublic { title, hoppers, .. }) => Some(private::raise_question(
            title,
            hoppers.ready().map(Vec::as_slice).unwrap_or(&[]),
        )),
        _ => None,
    });
    let question = question.expect("the raise sheet is up");
    assert!(
        question.contains("it can never be private again"),
        "the question says what cannot be undone: {question}"
    );
    assert!(
        question.contains("public hopper Slow reading"),
        "the question names the public hopper it would join: {question}"
    );

    view.update_in(cx, |v, window, cx| v.confirm_raise_private(window, cx));
    settle(cx);
    let it = fake.item(&local).expect("the post");
    assert_eq!(it.status, Status::Public, "a raise is a public publish");
    assert_eq!(it.version, 1, "published as v1");
    assert!(
        !fake.private_state(&local).is_private(),
        "it is no longer in the notebook"
    );
    assert_eq!(
        fake.private_state(&local).version,
        Some(1),
        "its p-numbers stay: the history is a fact"
    );
    assert!(
        fake.private_items().is_empty(),
        "the notebook's list is empty again"
    );
}

/// The publish button reads the blyg's cached `defaultVisibility`, and ⏎
/// sends no `visibility` at all, so the blyg's own default decides.
#[gpui_kit::test]
async fn a_notebook_blyg_labels_the_publish_button_and_names_no_visibility(
    cx: &mut TestAppContext,
) {
    let (view, fake, cx) = setup(cx);
    let id = fake
        .create_draft(Kind::Fragment, "A note to myself, for now.")
        .expect("a draft");
    view.update_in(cx, |v, window, cx| v.open(&id, window, cx));
    settle(cx);
    let label = |v: &MainView, cx: &gpui_kit::App| {
        v.toolbar_buttons(cx)
            .into_iter()
            .find(|b| b.action == "Publish")
            .map(|b| b.label)
    };
    assert_eq!(
        view.read_with(cx, |v, cx| label(v, cx)),
        Some("Publish"),
        "a public-by-default blyg says Publish"
    );
    fake.set_default_visibility(Visibility::Private);
    assert_eq!(
        view.read_with(cx, |v, cx| label(v, cx)),
        Some("Add version"),
        "a notebook says Add version"
    );

    view.update_in(cx, |v, window, cx| v.publish(window, cx));
    settle(cx);
    view.update_in(cx, |v, window, cx| v.do_publish(String::new(), window, cx));
    settle(cx);
    assert_eq!(
        fake.last_publish_extras().and_then(|e| e.visibility),
        None,
        "⏎ names no visibility: the blyg's default decides"
    );
    assert!(
        fake.private_state(&id).is_private(),
        "so the notebook's default made it private"
    );
    assert_eq!(fake.item(&id).map(|i| i.status), Some(Status::Private));
}
