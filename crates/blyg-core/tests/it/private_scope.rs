//! --- private items --- Contract 7.0.0 (studio 0.73) moved private items
//! behind a scope of their own, `owner:private`, which `owner:read` does not
//! imply. A token without it sees a private item exactly as an id no item
//! has: 404 on every item route, and left out of item lists, the summary's
//! counts, search, the reader's own sources, hopper memberships and hopper
//! counts. No 403 says so.
//!
//! That turns an absence into a question Burrow cannot answer from the list
//! alone, and Burrow prunes on a list read to its end. So the studio's
//! `docs/client-access.md` says a client must not treat an item's absence as
//! its deletion unless its token holds the scope, and contract 7.0.0 added
//! `scopes` to `GET /api/capabilities` so a client can tell hidden from gone.
//!
//! The gate is the scope list, never the contract number and never
//! `operations`: that list is filtered by *statically* required scopes, so
//! `publishItem` is offered to any publish-scoped token even though a private
//! publish from it is refused. A studio before 7 has no `scopes` key at all,
//! and no private items either, so its lists still prune.

use std::time::Duration;

use crate::common::*;
use blyg_core::*;

/// Every scope a 7.x studio grants an owner session, private included.
fn all_scopes() -> Vec<String> {
    [
        "owner:read",
        "owner:draft",
        "owner:publish",
        "owner:manage",
        "reading:state",
        "owner:private",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// A grant minted before contract 7: every scope but `owner:private`.
fn scopes_before_7() -> Vec<String> {
    let mut v = all_scopes();
    v.retain(|s| s != "owner:private");
    v
}

/// A blyg on `contract` holding three of your items, serving `scopes` as the
/// scopes this access holds (`None`: a studio with no such key).
fn env_at(contract: &str, scopes: Option<Vec<String>>) -> Env {
    let env = Env::new();
    {
        let mut st = env.mock.state();
        st.contract_version = Some(contract.into());
        st.scopes = scopes;
        st.add_item("fragment", "the first one");
        st.add_item("fragment", "the second one");
        st.add_item("thread", "# The third\nbody");
    }
    env
}

/// Every pull reads every list whole, so a list that lacks a row is a whole
/// walk's word that the row is gone.
fn open(env: &Env) -> LiveBackend {
    env.open(SyncOptions {
        start_worker: false,
        full_pull_every: Duration::ZERO,
        ..fast()
    })
}

/// The id of the item the blyg will hide: the one `content_md` names.
fn id_of(env: &Env, body: &str) -> String {
    env.mock
        .state()
        .items
        .values()
        .find(|i| i.content_md == body)
        .map(|i| i.id.clone())
        .expect("the mock holds that item")
}

/// The blyg stops showing `id` to this access, as it does a private item to
/// a token without `owner:private`.
fn hide(env: &Env, id: &str) {
    env.mock.state().hidden_items.insert(id.to_string());
}

#[test]
fn an_item_this_access_cannot_see_is_not_pruned() {
    let env = env_at("7.3.0", Some(scopes_before_7()));
    let b = open(&env);
    b.sync_now().unwrap();
    assert_eq!(b.items().len(), 3, "all three came in");

    // The owner marks one private in the web studio. To this token it now
    // answers exactly as an unknown id, and drops out of every list.
    hide(&env, &id_of(&env, "the second one"));
    b.sync_now().unwrap();

    assert_eq!(
        b.items().len(),
        3,
        "a list that omits an item this access may not see is not its deletion: \
         without owner:private, absence says nothing"
    );
}

#[test]
fn the_private_scope_lets_the_blygs_lists_prune_again() {
    let env = env_at("7.3.0", Some(all_scopes()));
    let b = open(&env);
    b.sync_now().unwrap();
    assert_eq!(b.items().len(), 3);

    // This access sees everything, so a missing row really is a deletion.
    let gone = id_of(&env, "the second one");
    env.mock.state().items.remove(&gone);
    b.sync_now().unwrap();

    assert_eq!(
        b.items().len(),
        2,
        "with owner:private granted, a list read whole is the truth again"
    );
}

#[test]
fn a_studio_with_no_scopes_key_still_prunes() {
    // Contract 6: no private items, and no `scopes` in its capabilities.
    let env = env_at("6.3.0", None);
    let b = open(&env);
    b.sync_now().unwrap();
    assert_eq!(b.items().len(), 3);

    let gone = id_of(&env, "the second one");
    env.mock.state().items.remove(&gone);
    b.sync_now().unwrap();

    assert_eq!(
        b.items().len(),
        2,
        "a studio that keeps nothing from this access prunes as it always did"
    );
}

#[test]
fn a_grant_that_gains_the_scope_mid_session_prunes_from_then_on() {
    let env = env_at("7.3.0", Some(scopes_before_7()));
    let b = open(&env);
    b.sync_now().unwrap();
    let gone = id_of(&env, "the second one");
    env.mock.state().items.remove(&gone);
    b.sync_now().unwrap();
    assert_eq!(b.items().len(), 3, "withheld while the scope is missing");

    // Signed in again, this time granting the scope.
    env.mock.state().scopes = Some(all_scopes());
    b.sync_now().unwrap();
    assert_eq!(
        b.items().len(),
        2,
        "the re-granted scope is seen on the next check, and the deletion lands"
    );
}

#[test]
fn burrow_asks_the_blyg_for_the_private_scope() {
    assert!(
        blyg_core::api::oauth::OWNER_SCOPES.contains(&"owner:private"),
        "a sign-in that never asks for owner:private can never see a private item, \
         and can never prune again: {:?}",
        blyg_core::api::oauth::OWNER_SCOPES
    );
    assert!(
        blyg_core::api::oauth::SCOPE.contains("owner:private"),
        "the requested scope string carries it too: {}",
        blyg_core::api::oauth::SCOPE
    );
}

#[test]
fn contract_7_is_one_burrow_knows() {
    use blyg_core::api::{Contract, contract};
    for v in ["7.0.0", "7.1.0", "7.2.0", "7.3.0"] {
        assert_eq!(
            contract(Some(v)),
            Contract::Supported,
            "studio 0.73-0.75 speaks {v}, and Burrow vendors it"
        );
    }
    assert_eq!(
        contract(Some("8.0.0")),
        Contract::Newer("8.0.0".into()),
        "the next major is still met by syncing on and removing nothing"
    );
}

#[test]
fn a_hidden_item_is_left_out_of_the_summarys_counts_without_a_403() {
    // The shape Burrow has to cope with: the counts simply go down, and no
    // status code says why. Burrow must not read that as items deleted.
    let env = env_at("7.3.0", Some(scopes_before_7()));
    let b = open(&env);
    b.sync_now().unwrap();
    hide(&env, &id_of(&env, "the first one"));
    hide(&env, &id_of(&env, "# The third\nbody"));
    b.sync_now().expect("a quieter summary is not an error");
    assert_eq!(b.items().len(), 3, "nothing held here went");
}

#[test]
fn the_shelf_takes_a_thousand_entries() {
    // Contract 7.0.0 raised `PUT /shelf`'s ceiling from 50 to 1000.
    assert_eq!(
        blyg_core::shelf::SHELF_MAX,
        1000,
        "a shelf write is capped at the contract's ceiling"
    );
}

#[test]
fn a_private_status_is_not_a_kind_burrow_chokes_on() {
    // `Item.status` gained `private` in contract 6.4.0. Burrow need not do
    // anything with it yet, but it must read the row rather than fail.
    let env = env_at("7.3.0", Some(all_scopes()));
    {
        let mut st = env.mock.state();
        let id = st
            .items
            .values()
            .next()
            .map(|i| i.id.clone())
            .expect("an item");
        st.items.get_mut(&id).unwrap().status = "private".into();
        // The mock checks its own answers against contract 5.0.0, whose
        // `Item.status` has no `private`: the point of the test is a value
        // from a *newer* contract, so these answers aren't checked.
        st.unchecked.push("/api/items".into());
    }
    let b = open(&env);
    b.sync_now()
        .expect("a private item's row reads like any other");
    assert_eq!(b.items().len(), 3, "it is held here, whatever its status");
}

#[test]
fn the_lens_is_polled_no_harder_than_the_studio_polls_it() {
    // Studio 0.72.2: `GET /api/reading` is deliberately left out of the
    // studio's own `revisionReads` short-circuit, because it can depend on
    // an import backfill that advances no counter. So it is built and hashed
    // in full before the ETag check, and a 304 saves the body but not the
    // database reads behind it. The Studio dropped its own polling of it to
    // five minutes to stay inside D1's free tier; Burrow is not more
    // aggressive than the blyg's own Studio.
    for cadence in [SyncCadence::Normal, SyncCadence::Low] {
        let o = SyncOptions::for_cadence(cadence);
        assert!(
            o.background_gap >= Duration::from_secs(5 * 60),
            "the Background lens is re-read at most every five minutes, not {:?} ({cadence:?})",
            o.background_gap
        );
        assert!(
            o.background_gap >= o.reading_gap,
            "and never oftener than the cheap read that tells it to ({cadence:?})"
        );
    }
    // `GET /api/reading/imported` *is* short-circuited, so the read that
    // watches for the blyg's own poll stays quick: pacing it would cost the
    // reader minutes and save the blyg nothing.
    assert_eq!(
        SyncOptions::for_cadence(SyncCadence::Normal).reading_gap,
        Duration::from_secs(60),
    );
}

/// A blyg on contract 7: its item bodies haven't got `provenance`, and they
/// are strict, so sending it is a 400 naming the key
/// (`State::refused_keys`, the studio's own wording).
fn env_refusing_provenance() -> Env {
    let env = env_at("7.3.0", Some(all_scopes()));
    env.mock
        .state()
        .refused_keys
        .insert("provenance".to_string());
    env
}

/// The writes of an item, since `from` in the mock's log.
fn item_writes(env: &Env, from: usize) -> Vec<String> {
    env.mock
        .state()
        .log
        .iter()
        .skip(from)
        .filter(|l| l.starts_with("PATCH /api/items") || l.starts_with("POST /api/items"))
        .cloned()
        .collect()
}

/// Save `body` with one scope's provenance and sync.
fn save_generated(b: &LiveBackend, id: &LocalId, body: &str) {
    b.save_with_provenance(
        id,
        body,
        &[Some(ScopeProvenance {
            model: "a-model".into(),
            ..Default::default()
        })],
    )
    .unwrap();
    b.sync_now().unwrap();
}

#[test]
fn a_blyg_that_records_its_own_disclosure_is_asked_once_a_session() {
    // Contract 7.0.0 removed `provenance` from item create and edit, and both
    // schemas are strict, so sending it is a 400 naming the key. Burrow used
    // to meet that by walking a four-step retry ladder and then falling back
    // — reading `push_provenance`, up to six requests where one would do, on
    // every save of a generated item.
    let env = env_refusing_provenance();
    let b = open(&env);
    b.sync_now().unwrap();
    let before = env.mock.state().log.len();

    let body = "[TK]write a line[=]a generated line[/TK]";
    let id = b.create_draft(Kind::Fragment, body).unwrap();
    save_generated(&b, &id, body);

    // The create asks once and is refused, then creates the text alone; the
    // edit that follows doesn't ask at all. One probe a session, not a ladder.
    let writes = item_writes(&env, before);
    assert!(
        writes.len() <= 3,
        "a create that asks once and is refused, the create of the text alone, \
         and an edit that doesn't ask: {writes:?}"
    );
    assert!(
        !b.provenance_available(),
        "and Burrow knows it cannot disclose generated text here, so it can say so \
         while the author is still writing rather than at publish time"
    );

    // Every save after the probe costs exactly one request: nothing offers
    // the key again this session.
    let before = env.mock.state().log.len();
    let body = "[TK]write a line[=]a generated line, longer[/TK]";
    save_generated(&b, &id, body);
    assert_eq!(
        item_writes(&env, before).len(),
        1,
        "one request a save once the blyg has said no"
    );
}

#[test]
fn a_blyg_that_takes_provenance_again_is_believed_next_launch() {
    // The recovery the mark on disk must not block. `refuses_key` reads a
    // message, and a message can be misread; a studio can also be fixed or
    // rolled back. So the skip lives for the session only, and the next
    // launch asks again — otherwise one refusal, right or wrong, would end
    // disclosure on that blyg for good.
    let env = env_refusing_provenance();
    let body = "[TK]write a line[=]a generated line[/TK]";
    let id = {
        let b = open(&env);
        b.sync_now().unwrap();
        let id = b.create_draft(Kind::Fragment, body).unwrap();
        save_generated(&b, &id, body);
        assert!(!b.provenance_available(), "the blyg refused it");
        id
    };

    // The blyg takes the key again, and Burrow opens afresh on the same
    // database: the mark is still there, so the UI is right from launch...
    env.mock.state().refused_keys.clear();
    let b = open(&env);
    assert!(
        !b.provenance_available(),
        "the mark on disk is what the UI reads before the first push"
    );
    // ...and the first push of a generated save asks again, lands, and
    // clears it. The disclosure held here all along is what goes.
    save_generated(&b, &id, "[TK]write a line[=]a generated line, again[/TK]");
    assert!(
        b.provenance_available(),
        "a push that landed clears the mark: a blyg that takes provenance again \
         is not shut out by what an earlier session found"
    );
}

/// The no-disclosure notice (`CoreEvent::ProvenanceUnavailable`) only
/// where it is true. A blyg that takes no provenance from a client still
/// discloses the text Burrow writes in the `impyrt` form: a scope naming
/// only its model on every contract 7 studio, one naming its sources too
/// from studio 0.83. Burrow used to say "no model and no sources" the
/// moment the key was refused, on every contract 7 blyg. It says so now
/// only when a save's answer shows the blyg didn't read the names a scope
/// gives (a studio before 0.83), and then once.
#[test]
fn the_no_disclosure_notice_comes_only_where_names_go_unread() {
    let told = |env: &Env| {
        env.events()
            .iter()
            .filter(|e| matches!(e, CoreEvent::ProvenanceUnavailable))
            .count()
    };
    let named = |src: &str| {
        Some(ScopeProvenance {
            model: "a-model".into(),
            sources: vec![ProvenanceSource {
                id: src.to_string(),
                ..Default::default()
            }],
            ..Default::default()
        })
    };

    // A studio that reads names (0.83): nothing to say, model or sources.
    let env = env_refusing_provenance();
    env.mock.state().unresolved_sources = vec!["https://example.org/gone".into()];
    let b = open(&env);
    b.sync_now().unwrap();
    // A post on another blyg: an id the way the protocol writes one.
    let src = "0abcdefghjkmnpqrstvwxyz123";
    let id = b.create_draft(Kind::Fragment, "draft").unwrap();
    save_generated(&b, &id, "[TK]write a line[=]a generated line[/TK]");
    assert!(!b.provenance_available(), "the key was refused");
    b.save_with_provenance(
        &id,
        &format!("[TK]sum up ![[{src}]][=]a summary[/TK]"),
        &[named(src)],
    )
    .unwrap();
    b.sync_now().unwrap();
    assert!(b.names_impyrt_sources(), "its answers read the names");
    assert_eq!(told(&env), 0, "everything is disclosed: {:?}", env.events());
    drop(b);

    // A studio before 0.83: a scope naming only its model is still
    // disclosed, so the refusal alone says nothing...
    let env = env_refusing_provenance();
    let b = open(&env);
    b.sync_now().unwrap();
    // A post on another blyg: an id the way the protocol writes one.
    let src = "0abcdefghjkmnpqrstvwxyz123";
    let id = b.create_draft(Kind::Fragment, "draft").unwrap();
    save_generated(&b, &id, "[TK]write a line[=]a generated line[/TK]");
    assert!(!b.provenance_available(), "the key was refused");
    assert_eq!(told(&env), 0, "its model is disclosed: {:?}", env.events());
    // ...and a scope naming a source, which it reads as an ordinary one,
    // is said once, while the author is still writing.
    b.save_with_provenance(
        &id,
        &format!("[TK]sum up ![[{src}]][=]a summary[/TK]"),
        &[named(src)],
    )
    .unwrap();
    b.sync_now().unwrap();
    assert_eq!(told(&env), 1, "{:?}", env.events());
    b.save_with_provenance(
        &id,
        &format!("[TK]sum up ![[{src}]][=]a longer summary[/TK]"),
        &[named(src)],
    )
    .unwrap();
    b.sync_now().unwrap();
    assert_eq!(told(&env), 1, "said once");
}

// ------------------------------------------------- which reason it is

/// Why a prune is withheld rides with the decision. Until 0.29.2 there was
/// one reason, so `Store::newer_contract` was written as "prunes withheld";
/// the scope gate added a second, and reading it as the first told an owner
/// whose sign-in merely lacked a permission to update Burrow — which does
/// nothing at all for it.
#[test]
fn a_prune_withheld_for_hidden_items_is_not_a_newer_contract() {
    use blyg_core::api::{Held, Prune, contract, narrow_prune, shelf_prune};
    let known = contract(Some("7.3.0"))
        .prune()
        .expect("7.x is a contract Burrow reads");
    assert_eq!(known, Prune::Allowed, "the contract itself allows pruning");
    assert_eq!(
        narrow_prune(known, Some(&scopes_before_7())),
        Prune::Withheld(Held::HiddenItems),
        "a contract Burrow knows, read by a sign-in that can't see private items"
    );
    assert_eq!(narrow_prune(known, Some(&all_scopes())), Prune::Allowed);
    assert_eq!(
        contract(Some("9.0.0")).prune(),
        Some(Prune::Withheld(Held::NewerContract)),
        "the other reason, and the only one an updated Burrow mends"
    );
    // Nothing widens a prune, and an unknown contract keeps its own
    // reason: it is the thing to put right first, and the Burrow that
    // knows it asks for the scope as well.
    assert_eq!(
        narrow_prune(
            Prune::Withheld(Held::NewerContract),
            Some(&scopes_before_7())
        ),
        Prune::Withheld(Held::NewerContract)
    );
    // The shelf is the one list a sign-in that can't see every entry still
    // reads and replaces whole.
    assert_eq!(
        shelf_prune(Prune::Withheld(Held::HiddenItems)),
        Prune::Allowed
    );
    assert_eq!(
        shelf_prune(Prune::Withheld(Held::NewerContract)),
        Prune::Withheld(Held::NewerContract),
        "an unknown contract's shapes are in question, so nothing is written"
    );
}

/// `PUT /api/shelf` from a sign-in without `owner:private` keeps the
/// entries it cannot see in their places — the contract says so in
/// `putShelf`'s own description, and the studio rebuilds the list that way.
/// That promise is what makes the write safe to send, and it is read from
/// the contract rather than from a studio version.
#[test]
fn the_contract_promises_a_restricted_shelf_replace_keeps_hidden_entries() {
    let doc: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/openapi-current.json"))
            .expect("the vendored contract");
    let put = &doc["paths"]["/shelf"]["put"];
    assert_eq!(put["operationId"], "putShelf");
    let scopes = put["security"].to_string();
    assert!(
        scopes.contains("owner:manage") && !scopes.contains("owner:private"),
        "putShelf asks for owner:manage alone, so a sign-in without the private \
         scope may write the shelf: {scopes}"
    );
    let entries = put["requestBody"]["content"]["application/json"]["schema"]["properties"]
        ["entries"]["description"]
        .as_str()
        .expect("the entries description");
    assert!(
        entries
            .contains("For a token without owner:private, entries it cannot see keep their places"),
        "the promise Burrow's shelf write rests on is in the contract: {entries}"
    );
}

// --------------------------------------- the notice that can be acted on

/// What the blyg's authorization server advertises, at the path
/// `oauth::discovery_url` reads. Unauthenticated, unlike the scopes a
/// sign-in holds, which is what makes the pair worth comparing.
fn advertise(env: &Env, scopes: &[&str]) {
    env.mock.state().public.insert(
        "/studio/auth/.well-known/openid-configuration".into(),
        serde_json::json!({ "scopes_supported": scopes }),
    );
}

/// A 7.3.0 node's own order: `owner:private` is **second**, so nothing may
/// match a position.
const ADVERTISED: &[&str] = &[
    "owner:read",
    "owner:private",
    "owner:draft",
    "owner:publish",
    "owner:manage",
    "reading:state",
];

#[test]
fn a_sign_in_that_cannot_see_private_items_is_told_once() {
    let env = env_at("7.3.0", Some(scopes_before_7()));
    advertise(&env, ADVERTISED);
    let b = open(&env);
    b.sync_now().unwrap();
    b.sync_now().unwrap();
    let told: Vec<CoreEvent> = env
        .events()
        .into_iter()
        .filter(|e| *e == CoreEvent::PrivateItemsHidden)
        .collect();
    assert_eq!(
        told,
        [CoreEvent::PrivateItemsHidden],
        "said once a session: a new sign-in is what changes the answer"
    );
    assert!(
        !env.events()
            .iter()
            .any(|e| matches!(e, CoreEvent::ServerNewer(_))),
        "and never called a newer studio, which is what the first cut did"
    );
}

#[test]
fn a_blyg_that_doesnt_offer_the_scope_is_not_a_notice() {
    // Nothing to grant, so a notice would send the owner looking for a
    // permission that isn't there. Prunes stay withheld all the same: the
    // blyg's `scopes` is what says this access may be reading lists with
    // items left out of them.
    let env = env_at("7.3.0", Some(scopes_before_7()));
    advertise(
        &env,
        &["owner:read", "owner:draft", "owner:publish", "owner:manage"],
    );
    let b = open(&env);
    b.sync_now().unwrap();
    hide(&env, &id_of(&env, "the second one"));
    b.sync_now().unwrap();
    assert_eq!(b.items().len(), 3, "still nothing removed on a list's word");
    assert!(!env.events().contains(&CoreEvent::PrivateItemsHidden));
}

#[test]
fn a_sign_in_that_sees_everything_is_told_nothing() {
    let env = env_at("7.3.0", Some(all_scopes()));
    advertise(&env, ADVERTISED);
    let b = open(&env);
    b.sync_now().unwrap();
    assert!(!env.events().contains(&CoreEvent::PrivateItemsHidden));
}

#[test]
fn the_advertised_scopes_are_matched_by_value_not_by_place() {
    use blyg_core::api::{PRIVATE_SCOPE, oauth};
    let env = Env::new();
    assert!(
        !oauth::advertises(&env.mock.url, PRIVATE_SCOPE).unwrap(),
        "a blyg with no discovery document has nothing to offer"
    );
    advertise(&env, &["owner:read", "owner:manage"]);
    assert!(!oauth::advertises(&env.mock.url, PRIVATE_SCOPE).unwrap());
    // Last, first, and among names that merely contain it.
    for list in [
        vec!["owner:read", PRIVATE_SCOPE],
        vec![PRIVATE_SCOPE, "owner:read"],
        vec!["owner:private:extra", "x owner:private", PRIVATE_SCOPE],
    ] {
        advertise(&env, &list);
        assert!(
            oauth::advertises(&env.mock.url, PRIVATE_SCOPE).unwrap(),
            "{list:?}"
        );
    }
    advertise(&env, &["owner:private:extra", "x owner:private"]);
    assert!(
        !oauth::advertises(&env.mock.url, PRIVATE_SCOPE).unwrap(),
        "a name that only contains it is not it"
    );
}
