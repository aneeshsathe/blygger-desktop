//! A whole walk of the reading list held across pulls, whose cursor the
//! studio stopped accepting (studio 0.75.1 changed what imported Reading's
//! cursors encode, so one minted before a node upgraded is refused with
//! 400 `invalid-input`). The pull restarts the walk from page 1 rather
//! than sending the dead cursor again on every pull, and nothing is
//! pruned on the refused attempt. Run on `Engine::read_reading` itself,
//! against a scripted local server (`api/tests/script_server.rs`): a real studio
//! can't be upgraded under a test.

use serde_json::{Value, json};

use super::walk::{Start, Walk};
use super::*;
use crate::api::auth::Credential;
use crate::api::script_server::{INVALID_CURSOR, Scripted, param};

const IMPORTED: &str = "/api/reading/imported";

fn key(rid: &str) -> (SubId, RemoteId) {
    (SubId::from("s1"), RemoteId::from(rid))
}

fn held(rid: &str) -> ReadingItem {
    ReadingItem {
        subscription_id: "s1".into(),
        remote_id: rid.into(),
        subscription_title: "s1".into(),
        origin: "https://a.blyg.example.com/".into(),
        kind: Kind::Fragment,
        state: "current".into(),
        version: 1,
        created: None,
        updated: None,
        observed_at: "2030-01-01T00:00:00Z".into(),
        content_md: rid.into(),
        content_html: String::new(),
        author: None,
        page: None,
        thumb: None,
        hoppers: vec![],
        pinned_version_retained: None,
        read_version: None,
        stub_of: None,
        forked_from: None,
        transclusions: vec![],
        lineage_known: false,
        source_url: None,
        generated: None,
        background: None,
    }
}

/// An imported row as the studio serves it.
fn served(rid: &str, minute: u32) -> Value {
    json!({
        "subscriptionId": "s1", "subscriptionTitle": "s1",
        "origin": "https://a.blyg.example.com/", "remoteId": rid,
        "kind": "fragment", "withdrawn": false, "l0": false, "version": 1,
        "readVersion": null, "created": "2030-01-01T00:00:00Z",
        "updated": "2030-01-01T00:00:00Z",
        "observedAt": format!("2030-01-01T00:{minute:02}:00Z"),
        "contentMd": rid, "contentHtml": format!("<p>{rid}</p>"),
        "author": null, "page": null, "sourceUrl": null,
        "pinnedVersionRetained": null, "thumb": null, "hoppers": [],
        "transclusions": null, "stubOf": null, "forkedFrom": null, "generated": null
    })
}

fn page(rows: &[(&str, u32)], next: Option<&str>) -> String {
    let items: Vec<Value> = rows.iter().map(|(r, m)| served(r, *m)).collect();
    json!({ "items": items, "page": { "limit": 100, "nextCursor": next } }).to_string()
}

/// A studio on a contract whose lists may remove rows.
fn capabilities() -> (u16, String) {
    (200, json!({ "contractVersion": "7.3.0" }).to_string())
}

/// An engine holding rows `A` and `OLD`, part-way through a whole walk
/// (it has read both) whose next page is at a cursor minted before the
/// studio was upgraded.
fn engine(s: &Scripted) -> Engine {
    let store = Store::open_in_memory().unwrap();
    store.set_lists_prune(Prune::Allowed);
    store
        .merge_reading(&[held("A"), held("OLD")], true, &HashMap::new())
        .unwrap();
    let api = Api::new(&s.url, Credential::Token("t".into()));
    let e = Engine::new(
        store,
        api,
        SyncOptions {
            start_worker: false,
            lineage_fetches: 0,
            ..SyncOptions::default()
        },
    );
    {
        let mut st = e.state();
        st.read_flags = Some(Default::default());
        st.walk = Some(Walk {
            whole: true,
            cursor: Some("minted-before".into()),
            keys: [key("A"), key("OLD")].into(),
            ..Walk::default()
        });
    }
    e
}

fn held_keys(e: &Engine) -> HashSet<(SubId, RemoteId)> {
    e.store
        .reading()
        .into_iter()
        .map(|r| (r.subscription_id, r.remote_id))
        .collect()
}

fn cursors(s: &Scripted) -> Vec<Option<String>> {
    s.asked_at(IMPORTED)
        .iter()
        .map(|t| param(t, "cursor").map(str::to_string))
        .collect()
}

#[test]
fn a_held_walk_whose_cursor_the_studio_refuses_restarts_and_completes() {
    let s = Scripted::start(|t| match (t.split('?').next(), param(t, "cursor")) {
        (Some(IMPORTED), Some("minted-before")) => (400, INVALID_CURSOR.into()),
        (Some(IMPORTED), None) => (200, page(&[("C", 3), ("B", 2)], Some("after"))),
        (Some(IMPORTED), Some(_)) => (200, page(&[("A", 1)], None)),
        (Some("/api/capabilities"), _) => capabilities(),
        _ => (404, r#"{"code":"not-found","message":"no"}"#.into()),
    });
    let e = engine(&s);
    e.read_reading(&None, Start::Continue, false).unwrap();
    assert_eq!(
        cursors(&s),
        [Some("minted-before".into()), None, Some("after".into())],
        "the dead cursor once, then the list from page 1"
    );
    // The restarted walk reached its end: the blyg's rows, and `OLD`
    // (read before the refusal, gone from the blyg) pruned only now.
    assert_eq!(held_keys(&e), [key("A"), key("B"), key("C")].into());
    assert!(e.state().walk.is_none(), "the walk is done");
}

#[test]
fn a_refused_cursor_then_a_refused_first_page_surfaces_and_prunes_nothing() {
    // A 400 to every request (a bad `limit` is one): the cursor's restarts
    // the walk once, page 1's is the error. Nothing read before the
    // refusal counts towards a prune, nothing is pruned, and the next pull
    // starts at page 1 instead of resending the dead cursor.
    let s = Scripted::start(|t| match t.split('?').next() {
        Some(IMPORTED) => (400, INVALID_CURSOR.into()),
        Some("/api/capabilities") => capabilities(),
        _ => (404, r#"{"code":"not-found","message":"no"}"#.into()),
    });
    let e = engine(&s);
    let r = e.read_reading(&None, Start::Continue, false).err();
    assert!(
        matches!(r, Some(CoreError::Rejected { status: 400, .. })),
        "{r:?}"
    );
    assert_eq!(cursors(&s), [Some("minted-before".into()), None]);
    assert_eq!(held_keys(&e), [key("A"), key("OLD")].into());
    let st = e.state();
    let w = st.walk.as_ref().expect("a whole walk is still under way");
    assert!(w.whole && w.cursor.is_none() && w.keys.is_empty(), "{w:?}");
}
