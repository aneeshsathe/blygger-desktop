//! --- private items --- The surface 0.29.2 deliberately left dark: publishing
//! privately, the private history (p1, p2, …), the refusals a private item
//! earns, the private taint, and the settings that carry a notebook's default.
//!
//! 0.29.2 made Burrow *compatible* with contract 7 (`tests/it/private_scope.rs`:
//! the scope is asked for, prunes are withheld without it, `status: "private"`
//! doesn't choke a pull). These are the tests of what Burrow now *does* with it.
//!
//! What a real studio answers is `e2e/private_items.rs`; these are the wire
//! shapes, the bodies Burrow sends and the decisions it takes without one.

use blyg_core::access_ai::PublishExtras;
use blyg_core::api::wire::{Published, WireItem, WireSettings, private_version_page};
use blyg_core::api::{
    PRIVATE_REFUSAL, private_publish_refusal, private_refusal, private_scope_refusal, publish_body,
    settings_body, taint_refusal,
};
use blyg_core::backend::CoreError;
use blyg_core::*;
use serde_json::json;

// ------------------------------------------------------- publishing privately

/// The design decision, in one test: `visibility` is **omitted** unless the
/// author chose it in that action, so the blyg's `defaultVisibility` — the one
/// setting a notebook owner set to protect themselves — decides. Always
/// sending `public` would silently override it.
#[test]
fn a_publish_names_a_visibility_only_when_the_author_chose_one() {
    let body = publish_body(3, None, &PublishExtras::default());
    assert_eq!(
        body.get("visibility"),
        None,
        "a plain publish names no visibility, so the blyg's defaultVisibility decides: {body}"
    );

    let chose = |v: Visibility| {
        publish_body(
            3,
            None,
            &PublishExtras {
                visibility: Some(v),
                ..Default::default()
            },
        )
    };
    assert_eq!(chose(Visibility::Public)["visibility"], json!("public"));
    assert_eq!(chose(Visibility::Private)["visibility"], json!("private"));
}

/// A private publish answers `privateVersion` and leaves `version` at the
/// public counter, 0 until the item first goes public.
#[test]
fn a_private_publish_answers_its_private_version_and_no_public_one() {
    let p: Published = serde_json::from_value(json!({
        "ok": true, "revision": 7, "version": 0, "privateVersion": 2
    }))
    .expect("the contract's publish answer");
    assert_eq!(p.private_version, Some(2));
    assert_eq!(p.version, 0, "the public counter stays where it was");

    let public: Published =
        serde_json::from_value(json!({ "ok": true, "revision": 8, "version": 3 }))
            .expect("an ordinary publish answer");
    assert_eq!(public.private_version, None);
    assert_eq!(public.version, 3);
}

// ------------------------------------------------------------ private history

/// `GET /items/{id}/private-versions`: its `items` and its `page`, as the
/// history panel reads them (p1, p2, …).
#[test]
fn the_private_history_pages_like_every_other_list() {
    let body = json!({
        "items": [
            { "itemId": "0123456789abcdefghjkmnpqrs", "version": 1,
              "contentMd": "first thoughts", "contentHtml": "<p>first thoughts</p>",
              "publishedAt": "2026-11-20T09:00:00Z", "note": null },
            { "itemId": "0123456789abcdefghjkmnpqrs", "version": 2,
              "contentMd": "second thoughts", "contentHtml": "<p>second thoughts</p>",
              "publishedAt": "2026-11-21T09:00:00Z", "note": "slept on it" },
        ],
        "page": { "limit": 50, "nextCursor": "opaque-cursor" }
    });
    let (rows, next) = private_version_page(&body).expect("a private-versions page");
    assert_eq!(next.as_deref(), Some("opaque-cursor"), "more to read");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].version, 1);
    assert_eq!(rows[1].note.as_deref(), Some("slept on it"));
    assert_eq!(rows[1].content_md, "second thoughts");
    assert_eq!(rows[1].content_html, "<p>second thoughts</p>");
    assert_eq!(rows[1].published_at, "2026-11-21T09:00:00Z");
    assert_eq!(rows[1].item_id, "0123456789abcdefghjkmnpqrs");

    // The last page says so.
    let last = json!({ "items": [], "page": { "limit": 50, "nextCursor": null } });
    assert_eq!(private_version_page(&last).expect("the last page").1, None);
}

/// The private counter is its own: `p2` is never version 2 of the public item,
/// and a label that said "v2" would name a version no one can read.
#[test]
fn a_private_version_is_labelled_by_its_own_counter() {
    let v = PrivateVersion {
        item_id: "0123456789abcdefghjkmnpqrs".into(),
        version: 2,
        note: None,
        published_at: "2026-11-21T09:00:00Z".into(),
        content_md: "x".into(),
        content_html: "<p>x</p>".into(),
    };
    assert_eq!(v.label(), "p2");
}

// ------------------------------------------------------------------- refusals

/// 400 `invalid-input` with `details.errors[{directive, reason}]`: the UI has
/// to be able to say *which* directive and *why*, so the refusal is carried
/// whole rather than flattened into one message.
#[test]
fn a_publish_that_names_a_private_item_carries_the_directive_and_the_reason() {
    let body = json!({
        "code": "invalid-input",
        "message": "unresolvable reference: item is private",
        "details": { "errors": [
            { "directive": "![[0123456789abcdefghjkmnpqrs]]", "reason": "item is private" },
            { "directive": "[[9876543210srqpnmkjhgfedc]]", "reason": "item is private" },
        ]}
    });
    match private_refusal(400, &body) {
        Some(CoreError::NamesPrivate { refusals }) => {
            assert_eq!(refusals.len(), 2, "both of them, not just the first");
            assert_eq!(refusals[0].directive, "![[0123456789abcdefghjkmnpqrs]]");
            assert_eq!(refusals[0].reason, PRIVATE_REFUSAL);
            assert_eq!(refusals[1].directive, "[[9876543210srqpnmkjhgfedc]]");
        }
        other => panic!("the private refusal reads as itself, not {other:?}"),
    }

    // Another 400 with directives, for another reason, is not this: it keeps
    // the ordinary refusal, so nothing that reads a 400 today changes.
    let draft = json!({
        "code": "invalid-input",
        "message": "unresolvable reference",
        "details": { "errors": [
            { "directive": "![[0123456789abcdefghjkmnpqrs]]",
              "reason": "item is a draft, not published" },
        ]}
    });
    assert!(private_refusal(400, &draft).is_none());
    assert!(private_refusal(409, &body).is_none(), "400 only");
}

/// A public item cannot be made private (the studio answers 409). Burrow knows
/// the item's version, so it refuses before anything is sent — one fewer round
/// trip, and the same answer offline.
#[test]
fn making_a_published_item_private_is_refused_before_it_is_sent() {
    assert!(
        private_publish_refusal(0).is_none(),
        "an item that was never public may go private"
    );
    let e = private_publish_refusal(1).expect("a published item may not");
    assert!(matches!(e, CoreError::CannotMakePrivate));
    assert!(
        e.to_string().contains("withdraw"),
        "and says what to do instead: {e}"
    );
}

/// The 403 a private publish earns from a sign-in without the scope. The
/// message has to name the *reason* the publish was private, because an owner
/// who never chose "private" would otherwise have nothing to act on — and
/// Burrow must never answer it by publishing publicly instead.
#[test]
fn a_private_publish_this_sign_in_cannot_make_says_which_it_was() {
    let chosen = private_scope_refusal(false);
    assert!(
        chosen
            .to_string()
            .contains(blyg_core::private_permission!()),
        "it names the permission to tick: {chosen}"
    );
    let by_default = private_scope_refusal(true);
    let said = by_default.to_string();
    assert!(
        said.contains("privately by default"),
        "an owner who chose nothing is told why it was private at all: {said}"
    );
    assert!(
        said.contains(blyg_core::private_permission!()),
        "and which permission is missing: {said}"
    );
}

// --------------------------------------------------------------- private taint

/// `GenerationProvenance.private: true` — the blyg's mark that a generated
/// scope drew on a private item. Read as itself, and written back as the
/// contract spells it (the literal `true`, never `false`).
#[test]
fn a_generated_scopes_private_mark_is_read_and_written_back() {
    let served = json!({
        "model": "a-model",
        "sources": [{ "id": "0123456789abcdefghjkmnpqrs", "version": 1 }],
        "private": true
    });
    let p = ScopeProvenance::from_served(&served).expect("a served scope");
    assert!(p.private, "the mark is read as itself, not left in `extra`");
    assert_eq!(
        serde_json::to_value(&p).unwrap()["private"],
        json!(true),
        "and goes back as the contract spells it"
    );

    let plain = ScopeProvenance::from_served(&json!({ "model": "m", "sources": [] })).unwrap();
    assert!(!plain.private);
    assert_eq!(
        serde_json::to_value(&plain).unwrap().get("private"),
        None,
        "an unmarked scope writes no `private: false`: the contract's enum is [true]"
    );
}

/// A public publish is refused while any scope carries the mark. The studio
/// refuses it too, from a column a client cannot see; this is the answer
/// Burrow can give before the author has written a whole post.
#[test]
fn a_public_publish_is_refused_while_a_scope_is_marked_private() {
    let marked = ScopeProvenance {
        model: "m".into(),
        private: true,
        ..Default::default()
    };
    let plain = ScopeProvenance {
        model: "m".into(),
        ..Default::default()
    };
    assert!(taint_refusal(Visibility::Public, &[None, Some(plain.clone())]).is_none());
    let e = taint_refusal(Visibility::Public, &[Some(plain), Some(marked.clone())])
        .expect("tainted text may not go public");
    assert!(matches!(e, CoreError::PrivateTaint));
    assert!(
        taint_refusal(Visibility::Private, &[Some(marked)]).is_none(),
        "publishing it privately is exactly what the mark allows"
    );
}

// ------------------------------------------------- the blyg's own settings

/// `defaultVisibility` and `setupSeenVersion` round-trip: read from the blyg,
/// and sent back in a `PATCH` that names only the keys that changed.
/// `setupSeenVersion` is carried, never acted on — Burrow has its own tour.
#[test]
fn the_notebook_settings_round_trip_through_the_model() {
    let served = json!({
        "defaultVisibility": "private",
        "setupSeenVersion": "0.75.0",
        "siteTitle": "A notebook"
    });
    let s: Settings = serde_json::from_value::<WireSettings>(served)
        .expect("the settings the blyg serves")
        .into();
    assert_eq!(s.default_visibility, Some(Visibility::Private));
    assert_eq!(s.setup_seen_version.as_deref(), Some("0.75.0"));

    let body = settings_body(&s);
    assert_eq!(body["defaultVisibility"], json!("private"));
    assert_eq!(body["setupSeenVersion"], json!("0.75.0"));

    // Both unset: not in the body at all. A client that wrote the whole
    // document back would clear a key a newer studio added.
    let bare = settings_body(&Settings::default());
    assert_eq!(bare.get("defaultVisibility"), None);
    assert_eq!(bare.get("setupSeenVersion"), None);

    // A public default is sent as itself, so an owner can turn a notebook back.
    let public = Settings {
        default_visibility: Some(Visibility::Public),
        ..Default::default()
    };
    assert_eq!(settings_body(&public)["defaultVisibility"], json!("public"));
}

/// A settings write names exactly the keys Burrow carries and no others: a
/// half-carried setting is worse than one plainly not carried at all, and a
/// key that crept in would be written back as Burrow's idea of it.
///
/// The whole key set is asserted rather than a list of keys that must be
/// absent, so the test cannot fall behind what `settings_body` sends, and so
/// it names no key belonging to a work package that isn't this one (naming
/// one read to `contract_coverage.rs` as a test *of* that key).
#[test]
fn a_settings_write_names_exactly_the_keys_burrow_carries() {
    let all = Settings {
        site_title: Some("A notebook".into()),
        author_name: Some("A".into()),
        author_bio: Some("B".into()),
        site_url: Some("https://blyg.example.com".into()),
        theme: Some("ink".into()),
        avatar_media_id: Some("m1".into()),
        timezone: Some("Europe/London".into()),
        accept_mentions: Some(true),
        show_responses_default: Some(true),
        highlight_generated_default: Some(true),
        picker_typing: Some(blyg_core::PickerTyping::Editor),
        default_visibility: Some(Visibility::Private),
        setup_seen_version: Some("0.75.0".into()),
        setup: Some(blyg_core::SetupState::Done), // --- parity WP11 ---
        author_links: Some(vec![]),
    };
    let body = settings_body(&all);
    let mut keys: Vec<&str> = body
        .as_object()
        .expect("an object body")
        .keys()
        .map(String::as_str)
        .collect();
    // The set, not the order: the body's order is the writer's.
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "acceptMentions",
            "authorBio",
            "authorLinks",
            "authorName",
            "avatarMediaId",
            "defaultVisibility",
            "highlightGeneratedDefault",
            "pickerTyping",
            "setup",
            "setupSeenVersion",
            "showResponsesDefault",
            "siteTitle",
            "siteUrl",
            "theme",
            "timezone",
        ],
        "every key Burrow carries, and nothing a later work package owns"
    );
}

// ------------------------------------------------ the read side of the surface

/// A private item is never offered as a link or a quote target: publishing
/// text that names one is refused by the blyg (`PRIVATE_REFUSAL`), so offering
/// it would walk the author into that refusal. The notebook's own search asks
/// for them by name, and marks them as the blyg's own search does.
#[test]
fn the_picker_never_offers_a_private_item_but_the_notebook_search_does() {
    use blyg_core::pick::{PickQuery, notebook, search_in, words};
    let q = PickQuery {
        text: "notebook".into(),
        ..Default::default()
    };
    let w = words(&q.text);
    let private = item_at("0123456789abcdefghjkmnpqrs", "a notebook thought", true);
    let public = item_at("9876543210srqpnmkjhgfedc", "a notebook post", false);

    let offered = search_in(&[private.clone(), public.clone()], &[], &[], &q);
    assert_eq!(
        offered.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["9876543210srqpnmkjhgfedc"],
        "the private one is not a target a publish would accept"
    );
    assert!(offered.iter().all(|p| !p.private()));

    let found = notebook(&private, &q, &w).expect("the notebook finds its own");
    assert!(
        found.private(),
        "and marks it, as the blyg's own search does"
    );
    assert_eq!(found.id, "0123456789abcdefghjkmnpqrs");
    assert_eq!(found.version, 0, "it has no public version to quote");
    assert!(
        notebook(
            &private,
            &PickQuery {
                text: "elsewhere".into(),
                ..Default::default()
            },
            &words("elsewhere")
        )
        .is_none(),
        "the query still has to match"
    );
}

/// The premise `Pickable::private` is derived from: the `[[` / `![[` picker
/// offers only a *published* post of yours, whose version is 1 or more. If
/// `pick::mine` ever offered an unpublished one, `private()` would start
/// calling it private — so the premise is held here rather than assumed.
#[test]
fn a_pick_of_your_own_has_a_version_unless_it_is_private() {
    use blyg_core::pick::{PickQuery, mine, words};
    let q = PickQuery {
        text: "post".into(),
        ..Default::default()
    };
    let w = words(&q.text);
    for (status, version) in [
        (Status::Draft, 0),
        (Status::Withdrawn, 2),
        (Status::Scratch, 0),
        // --- private items --- the picker never offers one: a publish
        // naming it is refused (`CoreError::NamesPrivate`).
        (Status::Private, 0),
    ] {
        let mut it = item_at("9876543210srqpnmkjhgfedc", "a post", false);
        it.status = status;
        it.version = version;
        assert!(
            mine(&it, &q, &w).is_none(),
            "{status:?} is not a target a publish would accept"
        );
    }
    let public = item_at("9876543210srqpnmkjhgfedc", "a post", false);
    let row = mine(&public, &q, &w).expect("a published post is");
    assert!(row.version >= 1, "and carries the version a quote takes");
    assert!(!row.private());
}

/// An item that is private, how far its private history has got, and whether
/// its working copy is marked — one structure, so no caller assembles the
/// answer from two booleans.
#[test]
fn an_items_private_state_answers_in_one_place() {
    let none = PrivateState::default();
    assert!(!none.is_private() && !none.tainted && none.version.is_none());
    assert!(none.publishes_publicly());
    let p = PrivateState {
        private: true,
        version: Some(2),
        tainted: false,
    };
    assert!(p.is_private());
    assert_eq!(p.latest_label().as_deref(), Some("p2"));
    assert!(
        p.publishes_publicly(),
        "a private item can be raised to public: that is the whole point"
    );
    assert!(
        !PrivateState {
            tainted: true,
            ..Default::default()
        }
        .publishes_publicly(),
        "tainted text can only go privately"
    );
}

/// `GET /items/{id}`'s `hoppers`: the collections the item is in, with
/// whether each is public — what a raise-to-public would put it on.
#[test]
fn an_items_hoppers_say_which_are_public() {
    let w: WireItem = serde_json::from_value(json!({
        "id": "0123456789abcdefghjkmnpqrs", "kind": "fragment", "status": "private",
        "hoppers": [
            { "id": "h1", "name": "Reading notes", "public": true },
            { "id": "h2", "name": "Half-thoughts", "public": false },
        ]
    }))
    .expect("an item with its hoppers");
    assert!(w.is_private(), "the blyg's own word for it");
    let public: Vec<&str> = w.public_hoppers().map(|h| h.name.as_str()).collect();
    assert_eq!(
        public,
        ["Reading notes"],
        "a raise-to-public shows the item on these"
    );
    assert_eq!(w.hoppers.len(), 2);

    // An item from a studio that doesn't serve the member: not an empty list,
    // which would say "on no collections" and is a different answer.
    let old: WireItem = serde_json::from_value(json!({
        "id": "0123456789abcdefghjkmnpqrs", "kind": "fragment", "status": "public"
    }))
    .unwrap();
    assert!(old.hoppers.is_empty() && !old.is_private());
}

/// An `Item` as the store builds one. A private item's `status` is
/// `Status::Private`, the blyg's own word; how far its private history has
/// got and whether its working copy drew on a private item are asked for
/// separately — `Backend::private_state`, tested on a real store in
/// `store/private_tests.rs`.
fn item_at(server_id: &str, md: &str, private: bool) -> Item {
    Item {
        local_id: LocalId(format!("L-{server_id}")),
        server_id: Some(ServerId(server_id.into())),
        kind: Kind::Fragment,
        status: if private {
            Status::Private
        } else {
            Status::Public
        },
        version: if private { 0 } else { 1 },
        dirty: false,
        content_md: md.into(),
        created: "2026-11-20T09:00:00Z".into(),
        updated: "2026-11-20T09:00:00Z".into(),
        server_updated: None,
        permalink: None,
        stub_of: None,
        forked_from: None,
        show_responses: false,
        responses_mode: None,
        pending_sync: false,
        conflict: false,
        highlight: false,
        highlight_mode: None,
    }
}
