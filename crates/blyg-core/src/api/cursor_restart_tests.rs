//! A cursor the studio no longer accepts restarts the list; the same 400
//! to a first page is the plain error it is.
//!
//! Studio 0.75.1 changed what the cursors of interactions, thumbs,
//! imported Reading, hoppers, hopper memberships and search encode, so a
//! cursor minted before a node upgraded is refused with 400
//! `invalid-input` (src/cursor-page.ts `invalid()` (other repo:
//! blygger-studio), the same answer as for a malformed cursor or a bad
//! `limit`). A real studio can't be upgraded under a test, so these use a
//! scripted local server (`tests/script_server.rs`).

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::script_server::{INVALID_CURSOR, Scripted, param};
use super::*;
use crate::api::auth::Credential;

fn page(ids: &[&str], next: Option<&str>) -> String {
    let items: Vec<Value> = ids.iter().map(|id| json!({ "id": id })).collect();
    json!({ "items": items, "page": { "limit": 100, "nextCursor": next } }).to_string()
}

fn api(s: &Scripted) -> Api {
    Api::new(&s.url, Credential::Token("t".into()))
}

fn ids(v: &[Value]) -> Vec<&str> {
    v.iter().filter_map(|v| v["id"].as_str()).collect()
}

#[test]
fn a_cursor_the_studio_no_longer_accepts_restarts_the_list() {
    // The first walk's cursor is refused (the node upgraded between its
    // pages); the restart's cursor is accepted.
    let first_page = Arc::new(Mutex::new(0));
    let n = first_page.clone();
    let s = Scripted::start(move |t| match param(t, "cursor") {
        None => {
            let mut n = n.lock().unwrap();
            *n += 1;
            let next = if *n == 1 {
                "minted-before"
            } else {
                "minted-after"
            };
            (200, page(&["a", "b"], Some(next)))
        }
        Some("minted-before") => (400, INVALID_CURSOR.into()),
        Some(_) => (200, page(&["c"], None)),
    });
    let got: Vec<Value> = api(&s).collect("/api/hoppers", "").unwrap();
    assert_eq!(ids(&got), ["a", "b", "c"], "the restart's pages only");
    let asked = s.asked();
    let cursors: Vec<Option<&str>> = asked.iter().map(|t| param(t, "cursor")).collect();
    assert_eq!(
        cursors,
        [None, Some("minted-before"), None, Some("minted-after")]
    );
}

#[test]
fn a_first_page_refused_as_invalid_input_is_a_plain_error() {
    // No cursor was sent, so the 400 says something else is wrong (a bad
    // `limit`, a filter): it is surfaced, not retried.
    let s = Scripted::start(|_| (400, INVALID_CURSOR.into()));
    let r: Result<Vec<Value>> = api(&s).collect("/api/hoppers", "");
    assert!(
        matches!(r, Err(CoreError::Rejected { status: 400, .. })),
        "{r:?}"
    );
    assert_eq!(s.asked().len(), 1, "no retry: {:?}", s.asked());
}

#[test]
fn a_400_for_everything_restarts_once_and_then_surfaces() {
    // A bad `limit` is the same 400 with or without a cursor. A cursor
    // request's 400 restarts the list once; the first page then answers
    // the same 400, and that is the error, after two requests.
    let calls = Arc::new(Mutex::new(0));
    let c = calls.clone();
    let s = Scripted::start(move |t| {
        let mut c = c.lock().unwrap();
        *c += 1;
        if *c == 1 && param(t, "cursor").is_none() {
            (200, page(&["a"], Some("next")))
        } else {
            (400, INVALID_CURSOR.into())
        }
    });
    let r: Result<Vec<Value>> = api(&s).collect("/api/hoppers", "");
    assert!(
        matches!(r, Err(CoreError::Rejected { status: 400, .. })),
        "{r:?}"
    );
    let asked = s.asked();
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert_eq!(param(&asked[1], "cursor"), Some("next"));
    assert_eq!(param(&asked[2], "cursor"), None, "the restart: page 1");
}

#[test]
fn a_cursor_refused_on_every_walk_gives_up_after_the_restarts() {
    // Page 1 always hands out a cursor the next request refuses: the list
    // is read again at most CURSOR_RESTARTS times, then left for now.
    let s = Scripted::start(|t| match param(t, "cursor") {
        None => (200, page(&["a"], Some("dead"))),
        Some(_) => (400, INVALID_CURSOR.into()),
    });
    let r: Result<Vec<Value>> = api(&s).collect("/api/hoppers", "");
    assert!(matches!(r, Err(CoreError::CursorExpired)), "{r:?}");
    assert_eq!(
        s.asked().len(),
        2 * (CURSOR_RESTARTS + 1),
        "{:?}",
        s.asked()
    );
}

#[test]
fn another_400_to_a_cursor_request_is_not_a_restart() {
    // Only `invalid-input` means the cursor: a 400 with another code is
    // surfaced as it is.
    let s = Scripted::start(|t| match param(t, "cursor") {
        None => (200, page(&["a"], Some("next"))),
        Some(_) => (400, r#"{"code":"bad-request","message":"no"}"#.into()),
    });
    let r: Result<Vec<Value>> = api(&s).collect("/api/hoppers", "");
    assert!(
        matches!(r, Err(CoreError::Rejected { status: 400, .. })),
        "{r:?}"
    );
    assert_eq!(s.asked().len(), 2);
}

#[test]
fn a_held_reading_cursor_the_studio_refuses_reads_as_expired() {
    // The imported Reading walk keeps its cursor across pulls: the one
    // request that carries a cursor minted before the upgrade.
    let s = Scripted::start(|_| (400, INVALID_CURSOR.into()));
    let r = api(&s).reading(100, Some("minted-before"));
    assert!(matches!(r, Err(CoreError::CursorExpired)), "{r:?}");
    let r = api(&s).reading(100, None);
    assert!(
        matches!(r, Err(CoreError::Rejected { status: 400, .. })),
        "{r:?}"
    );
}
