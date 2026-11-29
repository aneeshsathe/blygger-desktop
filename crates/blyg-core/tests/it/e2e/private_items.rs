//! --- private items --- Studio 0.75 / contract 7.3.0 e2e: publishing
//! privately, the private history, and the refusals a private item earns.
//!
//! Every assertion here is what the *studio* answers, observed. Where the
//! spec is silent — §10.2 step 3 does not name the private case, and a
//! ruling was asked for — these tests pin the studio's behaviour and say so,
//! so a later ruling shows up as a failure rather than as a surprise.
//!
//! The suite's token holds `owner:private` (`scripts/e2e-wrangler.sh`
//! mint-token asks for it first); a studio that refuses the scope leaves the
//! ladder's next rung, and these tests say so rather than failing obscurely.

use super::*;
use blyg_core::access_ai::PublishExtras;
use blyg_core::{PrivateVersion, Visibility};

fn privately() -> PublishExtras {
    PublishExtras {
        visibility: Some(Visibility::Private),
        ..Default::default()
    }
}

fn publicly() -> PublishExtras {
    PublishExtras {
        visibility: Some(Visibility::Public),
        ..Default::default()
    }
}

/// The scopes this sign-in holds, as the blyg itself reports them
/// (`GET /api/capabilities`, contract 7.0.0).
fn holds_private() -> bool {
    let e = e2e();
    conforms("GET", &e.url, "/api/capabilities")["scopes"]
        .as_array()
        .is_some_and(|a| a.iter().any(|s| s == "owner:private"))
}

/// The blyg's `defaultVisibility`, and a guard that puts it back.
fn set_default_visibility(to: &str) {
    let e = e2e();
    let (st, v) = owner(
        "PATCH",
        &e.url,
        "/api/settings",
        Some(json!({ "defaultVisibility": to })),
    );
    assert_eq!(st, 200, "setting defaultVisibility to {to}: {v}");
}

/// A never-published fragment on the server.
fn drafted(b: &LiveBackend, text: &str) -> (LocalId, String) {
    drafted_as(b, Kind::Fragment, text)
}

/// A never-published draft on the server. A thread, when the text quotes
/// something: only a thread may transclude (decision #102).
fn drafted_as(b: &LiveBackend, kind: Kind, text: &str) -> (LocalId, String) {
    let id = b.create_draft(kind, text).unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(b, &id);
    (id, sid)
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_private_publish_keeps_the_item_off_every_public_route() {
    assert!(holds_private(), "the e2e token must hold owner:private");
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("private");
    let (id, sid) = drafted(&b, &format!("{t}\n\nA thought kept to myself."));

    let out = b
        .publish_with(&id, Some("first"), &privately())
        .expect("a private publish");
    assert_eq!(
        out.private_version,
        Some(1),
        "the private counter starts at p1"
    );
    assert_eq!(
        out.version, 0,
        "and the public counter stays 0: `version` is the public one"
    );
    assert!(
        out.permalink.is_empty(),
        "a private item has no public address: {:?}",
        out.permalink
    );

    // The blyg's own word for it.
    let item = server_item(&sid);
    assert_eq!(item["status"], "private");
    assert_eq!(item["version"], 0);

    // No public route serves it.
    let (doc, _) = public_get(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc, 404, "the item document is not served");
    let (page, _) = public_get(&format!("{}/f/{sid}", e.url));
    assert_eq!(page, 404, "nor is a public page");
    let feed = public_get(&format!("{}/feed.xml", e.url)).1;
    assert!(!feed.contains(&t), "nor the feed");

    // Held here as private, with its private version.
    let st = b.private_state(&id);
    assert!(st.is_private(), "the item Burrow holds is private");
    assert_eq!(st.version, Some(1));
    assert_eq!(b.item(&id).expect("held").version, 0);
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_second_private_publish_is_p2_and_the_history_lists_both() {
    assert!(holds_private(), "the e2e token must hold owner:private");
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("private-history");
    let (id, sid) = drafted(&b, &format!("{t}\n\nFirst thoughts."));

    b.publish_with(&id, None, &privately()).expect("p1");
    b.save(&id, &format!("{t}\n\nSecond thoughts, slept on."))
        .unwrap();
    b.sync_now().unwrap();
    let out = b
        .publish_with(&id, Some("slept on it"), &privately())
        .expect("p2");
    assert_eq!(out.private_version, Some(2));

    // `GET /items/{id}/private-versions`, as the history panel reads it.
    let listed: Vec<PrivateVersion> = b.private_versions(&id).expect("the private history");
    assert_eq!(
        listed.iter().map(|v| v.version).collect::<Vec<_>>(),
        [1, 2],
        "oldest first, p1 then p2"
    );
    assert_eq!(listed[0].item_id, sid);
    assert_eq!(listed[1].note.as_deref(), Some("slept on it"));
    assert!(listed[0].content_md.contains("First thoughts"));
    assert!(listed[1].content_md.contains("Second thoughts"));
    assert!(
        listed[1].content_html.contains("Second thoughts"),
        "rendered for the owner's reader: {}",
        listed[1].content_html
    );
    assert_eq!(listed[1].label(), "p2");

    // The blyg's own answer, checked against the contract.
    let e = e2e();
    let served = conforms("GET", &e.url, &format!("/api/items/{sid}/private-versions"));
    assert_eq!(served["items"].as_array().map(Vec::len), Some(2));
    assert!(served["page"]["nextCursor"].is_null(), "{served}");
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_public_item_cannot_be_made_private() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("private-409");
    let (id, sid) = published(
        &b,
        Kind::Fragment,
        &format!("{t}\n\nOut in the world."),
        None,
    );

    // Burrow refuses it before anything is sent: it knows the item's version.
    match b.publish_with(&id, None, &privately()) {
        Err(CoreError::CannotMakePrivate) => {}
        other => panic!(
            "expected the local refusal, got {:?}",
            other.map(|o| o.version)
        ),
    }

    // And the studio answers 409 `conflict` for the same request, which is
    // what Burrow's local rule is a copy of.
    let e = e2e();
    let rev = server_rev(&sid);
    let (st, v) = owner(
        "POST",
        &e.url,
        &format!("/api/items/{sid}/publish"),
        Some(json!({ "expectedRevision": rev, "visibility": "private" })),
    );
    assert_eq!(st, 409, "{v}");
    assert_eq!(v["code"], "conflict");
    assert!(
        v["message"]
            .as_str()
            .is_some_and(|m| m.contains("withdraw")),
        "the studio says what to do instead: {v}"
    );
    assert_eq!(
        server_item(&sid)["status"],
        "public",
        "and nothing was written"
    );
}

/// A private item may be raised to public, which is the whole point of a
/// notebook that shares deliberately: the first public version is v1.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_private_item_can_be_raised_to_public_as_v1() {
    assert!(holds_private(), "the e2e token must hold owner:private");
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("private-raise");
    let (id, sid) = drafted(&b, &format!("{t}\n\nReady after all."));
    b.publish_with(&id, None, &privately()).expect("p1");

    // What a raise-to-public would put the item on: the public hoppers it
    // is in (`getItem.hoppers`), which is why Burrow reads them.
    let hoppers = b.item_hoppers(&id).expect("the item's collections");
    assert!(
        hoppers.iter().all(|h| !h.name.is_empty()),
        "each has a name to show: {hoppers:?}"
    );

    let out = b.publish_with(&id, None, &publicly()).expect("raised");
    assert_eq!(out.version, 1, "the first public version is v1");
    assert_eq!(out.private_version, None);
    assert!(!out.permalink.is_empty());
    assert_eq!(server_item(&sid)["status"], "public");
    assert!(!b.private_state(&id).is_private());
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc["version"], 1, "{doc}");
}

/// Publishing text that names a private item: 400 `invalid-input` with
/// `details.errors[{directive, reason}]`, reason `"item is private"`.
///
/// **Where a private id sorts in `[[id]]` resolution is unsettled upstream**
/// (spec §10.2 step 3 names drafts, unknown ids, withdrawn-with-nothing-
/// retained and L0 rows, but not the private case). So this test pins what
/// studio 0.75.0 does and nothing more: the id stops at step 1 and does not
/// fall through to an imported item of the same id.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn publishing_text_that_names_a_private_item_says_which_directive_and_why() {
    assert!(holds_private(), "the e2e token must hold owner:private");
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("private-named");
    let (secret, secret_sid) = drafted(&b, &format!("{t} secret\n\nNot for anyone."));
    b.publish_with(&secret, None, &privately()).expect("p1");

    // A thread that quotes it, and a fragment that links it.
    let (quoting, _) = drafted_as(
        &b,
        Kind::Thread,
        &format!("{t} quoting\n\n![[{secret_sid}]]\n\nand a word after."),
    );
    match b.publish(&quoting, None) {
        Err(CoreError::NamesPrivate { refusals }) => {
            assert_eq!(refusals.len(), 1, "{refusals:?}");
            assert!(
                refusals[0].directive.contains(&secret_sid),
                "the directive as written: {:?}",
                refusals[0].directive
            );
            assert_eq!(refusals[0].reason, blyg_core::api::PRIVATE_REFUSAL);
        }
        other => panic!(
            "expected the private refusal, got {:?}",
            other.map(|o| o.version)
        ),
    }

    let (linking, _) = drafted(&b, &format!("{t} linking\n\nSee [[{secret_sid}]] for why."));
    match b.publish(&linking, None) {
        Err(CoreError::NamesPrivate { refusals }) => {
            assert_eq!(refusals[0].reason, blyg_core::api::PRIVATE_REFUSAL);
        }
        other => panic!(
            "an inline link is refused too, not {:?}",
            other.map(|o| o.version)
        ),
    }

    // Observed, not reasoned: the private id stops at step 1. The same id is
    // not looked for among imported items, so the refusal is "item is
    // private" and never "ambiguous id" or a resolution to someone else's
    // post. This is studio 0.75.0's behaviour; the spec does not say.
    let e = e2e();
    let rev = server_rev(&sid_of(&b, &quoting));
    let (st, v) = owner(
        "POST",
        &e.url,
        &format!("/api/items/{}/publish", sid_of(&b, &quoting)),
        Some(json!({ "expectedRevision": rev })),
    );
    assert_eq!(st, 400, "{v}");
    assert_eq!(v["code"], "invalid-input");
    let errors = v["details"]["errors"].as_array().expect("the errors");
    assert_eq!(errors.len(), 1, "{v}");
    assert_eq!(errors[0]["reason"], "item is private");
    assert!(errors[0]["directive"].is_string(), "{v}");
}

/// A publish that names no visibility follows the blyg's `defaultVisibility`
/// while the item was never public — which is exactly why Burrow omits the
/// key unless the author chose in that action.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_blygs_default_visibility_decides_a_publish_that_names_none() {
    assert!(holds_private(), "the e2e token must hold owner:private");
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("private-default");

    // The draft is made first, so the blyg's default is private for as
    // short a window as possible: the suite shares one Worker.
    let (id, sid) = drafted(&b, &format!("{t}\n\nTyped into a notebook."));
    set_default_visibility("private");
    // Burrow reads the setting, so it can label the button before the author
    // presses it rather than finding out from the answer.
    assert_eq!(
        b.settings()
            .expect("the blyg's settings")
            .default_visibility,
        Some(Visibility::Private),
        "read from the blyg"
    );
    assert_eq!(
        b.default_visibility(),
        Visibility::Private,
        "and held, so a surface can ask it while drawing"
    );

    let out = b.publish(&id, None).expect("a plain publish");
    set_default_visibility("public");
    assert_eq!(
        out.private_version,
        Some(1),
        "the default made it private, with no `visibility` sent"
    );
    assert_eq!(server_item(&sid)["status"], "private");

    // Back to a public default, read again: an ordinary publish is public.
    assert_eq!(
        b.settings()
            .expect("the blyg's settings")
            .default_visibility,
        Some(Visibility::Public)
    );
    assert_eq!(b.default_visibility(), Visibility::Public);
    let (other, other_sid) = drafted(&b, &format!("{t} two\n\nMeant for everyone."));
    assert_eq!(b.publish(&other, None).expect("public").version, 1);
    assert_eq!(server_item(&other_sid)["status"], "public");

    // And the setting Burrow carries but never acts on survives a write
    // from here: `setupSeenVersion` is still whatever the blyg said.
    let before = b.settings().expect("settings").setup_seen_version;
    b.save_settings(&Settings {
        site_title: b.settings().expect("settings").site_title,
        ..Default::default()
    })
    .expect("a settings write");
    assert_eq!(
        b.settings().expect("settings").setup_seen_version,
        before,
        "a write that names neither key leaves both alone"
    );
}

/// The item list carries a private item, marked as private, so the notebook
/// tab has something to show. Burrow walks `/api/items` whole and reads
/// `status`; it never asks for `?status=private` separately.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_private_item_comes_down_the_ordinary_item_list_marked_private() {
    assert!(holds_private(), "the e2e token must hold owner:private");
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("private-list");
    let (id, sid) = drafted(&b, &format!("{t}\n\nIn the notebook."));
    b.publish_with(&id, None, &privately()).expect("p1");

    let fresh = tempfile::tempdir().unwrap();
    let b2 = manual(fresh.path());
    b2.sync_now().unwrap();
    let held = b2
        .items()
        .into_iter()
        .find(|i| i.server_id.as_ref().is_some_and(|s| s.0 == sid))
        .expect("a private item is in the list this access reads");
    assert!(
        b2.private_state(&held.local_id).is_private(),
        "and arrives marked, from `status: private`"
    );
    assert!(
        b2.private_items()
            .iter()
            .any(|i| i.local_id == held.local_id),
        "so the notebook's own list finds it"
    );

    // It is never offered as a link or quote target: a publish naming it is
    // refused, so offering it would walk the author into that refusal.
    let q = blyg_core::pick::PickQuery {
        text: t.clone(),
        ..Default::default()
    };
    assert!(
        b2.pick_search(&q).iter().all(|p| p.id != sid),
        "the picker leaves a private item out"
    );
}
