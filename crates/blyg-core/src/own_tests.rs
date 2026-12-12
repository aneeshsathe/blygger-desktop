use super::*;
use crate::model::{Kind, LocalId, ServerId};

const ORIGIN: &str = "https://blyg.example.com";

fn item(sid: &str, status: Status, version: u32, updated: &str) -> Item {
    Item {
        local_id: LocalId(format!("local-{sid}")),
        server_id: Some(ServerId(sid.into())),
        kind: Kind::Fragment,
        status,
        version,
        dirty: false,
        content_md: format!("Sample note {sid}"),
        created: updated.into(),
        updated: updated.into(),
        permalink: Some(format!("{ORIGIN}/f/{sid}")),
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

fn ids(rows: &[ReadingItem]) -> Vec<String> {
    rows.iter().map(|r| r.remote_id.to_string()).collect()
}

/// Your rows in Reading are your published posts AND your private ones, as
/// the studio's reader lists them: its identity set takes every own item
/// whose status is public, withdrawn or private (`reading-data.ts`
/// `identitySql`, hidden only from a token without `owner:private`), and a
/// withdrawn one goes to Background. A draft, and a post the blyg hasn't
/// numbered yet, are in no reading list.
///
/// One function says so, for the app, the web app and the test that
/// compares them: the web e2e once built "native" from [`rows`] alone, so
/// the private posts another test left on the blyg read as five rows the
/// web listed and native didn't.
#[test]
fn reading_rows_are_your_published_and_private_posts() {
    let items = vec![
        item("pub", Status::Public, 2, "2026-11-24T09:00:00Z"),
        item("priv", Status::Private, 0, "2026-11-23T09:00:00Z"),
        item("draft", Status::Draft, 0, "2026-11-22T09:00:00Z"),
        item("gone", Status::Withdrawn, 3, "2026-11-21T09:00:00Z"),
        item("unnumbered", Status::Public, 0, "2026-11-20T09:00:00Z"),
    ];
    let rows = reading_rows(&items, ORIGIN);
    assert_eq!(ids(&rows), ["pub", "priv"], "in the items' order");
    assert!(rows.iter().all(is_own_row));
    assert_eq!(rows[0].version, 2);
    assert_eq!(
        rows[0].page.as_deref(),
        Some("https://blyg.example.com/f/pub")
    );
}

/// A private row has no public version and no public page: never unread,
/// and nothing offers a link the blyg wouldn't serve.
#[test]
fn a_private_row_has_no_public_version_or_page() {
    let p = item("priv", Status::Private, 0, "2026-11-23T09:00:00Z");
    let r = private_row(&p, ORIGIN).expect("a private row");
    assert_eq!((r.version, r.read_version), (0, Some(0)));
    assert!(!r.is_unread());
    assert_eq!((r.page, r.source_url), (None, None));
    assert_eq!(r.origin, "https://blyg.example.com/");
    for other in [Status::Public, Status::Draft, Status::Withdrawn] {
        assert!(private_row(&item("x", other, 1, "2026-11-23T09:00:00Z"), ORIGIN).is_none());
    }
}
