//! `GET /api/items/{id}/private-versions` is read to its last page however
//! many pages it has, and a list that changes (or whose cursor the studio no
//! longer accepts) under the read starts again from the first page.
//!
//! The loop used to count pages against `CURSOR_RESTARTS`, so a private
//! history of more than four pages answered `CursorExpired` every time,
//! and an expired cursor ended the read instead of restarting it.

use serde_json::{Value, json};

use super::script_server::{INVALID_CURSOR, Scripted, param};
use super::*;
use crate::api::auth::Credential;

const PATH: &str = "/api/items/P1/private-versions";

fn caps() -> String {
    json!({ "contractVersion": "7.4.0", "operations": [PRIVATE_VERSIONS_OPERATION] }).to_string()
}

fn page(versions: std::ops::Range<u32>, next: Option<String>) -> String {
    let items: Vec<Value> = versions
        .map(|v| json!({ "itemId": "P1", "version": v, "publishedAt": "2026-12-01T00:00:00Z" }))
        .collect();
    json!({ "items": items, "page": { "limit": 100, "nextCursor": next } }).to_string()
}

fn api(s: &Scripted) -> Api {
    Api::new(&s.url, Credential::Token("t".into()))
}

fn versions(v: &[PrivateVersion]) -> Vec<u32> {
    v.iter().map(|v| v.version).collect()
}

/// Ten pages of three versions each, the cursor naming the next page.
fn ten_pages(t: &str) -> (u16, String) {
    if t.starts_with("/api/capabilities") {
        return (200, caps());
    }
    let n: u32 = param(t, "cursor").map_or(0, |c| c.parse().unwrap());
    let next = (n < 9).then(|| (n + 1).to_string());
    (200, page(n * 3 + 1..n * 3 + 4, next))
}

#[test]
fn a_history_of_many_pages_is_read_to_its_end() {
    let s = Scripted::start(ten_pages);
    let got = api(&s).private_versions("P1").unwrap().expect("offered");
    assert_eq!(versions(&got), (1..=30).collect::<Vec<_>>());
    assert_eq!(s.asked_at(PATH).len(), 10, "one request a page");
}

#[test]
fn an_expired_cursor_restarts_the_history_from_its_first_page() {
    let first = std::sync::Arc::new(std::sync::Mutex::new(0));
    let n = first.clone();
    let s = Scripted::start(move |t| {
        if t.starts_with("/api/capabilities") {
            return (200, caps());
        }
        match param(t, "cursor") {
            None => {
                let mut n = n.lock().unwrap();
                *n += 1;
                let next = if *n == 1 { "stale" } else { "fresh" };
                (200, page(1..3, Some(next.into())))
            }
            Some("stale") => (400, INVALID_CURSOR.into()),
            Some(_) => (200, page(3..5, None)),
        }
    });
    let got = api(&s).private_versions("P1").unwrap().expect("offered");
    assert_eq!(versions(&got), [1, 2, 3, 4], "the restart's pages only");
}

#[test]
fn a_history_whose_cursor_is_refused_every_time_gives_up() {
    let s = Scripted::start(|t| {
        if t.starts_with("/api/capabilities") {
            return (200, caps());
        }
        match param(t, "cursor") {
            None => (200, page(1..3, Some("stale".into()))),
            Some(_) => (
                409,
                r#"{"code":"cursor-expired","message":"changed"}"#.into(),
            ),
        }
    });
    let r = api(&s).private_versions("P1");
    assert!(matches!(r, Err(CoreError::CursorExpired)), "{r:?}");
    assert_eq!(
        s.asked_at(PATH).len(),
        2 * (CURSOR_RESTARTS + 1),
        "bounded: {:?}",
        s.asked_at(PATH)
    );
}
