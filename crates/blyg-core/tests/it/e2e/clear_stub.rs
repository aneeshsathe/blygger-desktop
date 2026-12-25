//! Clear Reply: the studio's "clear stub" (blygger-studio 0.83
//! `authoring.tsx:2765-2767`, other repo: blygger-studio), `PATCH
//! /api/items/:id {stubOf: null}`. The post stops replying to what it
//! answered; its text, the quote included, stays as it is.

use super::*;

/// A reply the blyg holds: after Clear Reply the blyg's copy names no
/// `stubOf`, this Mac's says the same, and the text is untouched.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn clear_reply_drops_the_blygs_stub_of_and_keeps_the_text() {
    let dir = tempfile::tempdir().unwrap();
    let me = manual(dir.path());
    let origin = format!("{}/", me.base_url().unwrap().trim_end_matches('/'));
    let (_, target) = published(&me, Kind::Fragment, &tag("answered"), None);
    let of = RemoteRef {
        origin,
        id: target.clone(),
        version: 1,
        cited: None,
    };
    let text = format!(
        "{}{} a reply that stops being one.",
        blyg_render::stub_quote::stub_body(&target),
        tag("reply")
    );
    let stub = me.create_stub(&of, &text).unwrap();
    me.sync_now().unwrap();
    let sid = sid_of(&me, &stub);
    assert_eq!(server_item(&sid)["stubOf"]["id"], target.as_str());

    me.clear_stub(&stub).expect("clear the reply");
    let wire = server_item(&sid);
    assert!(wire["stubOf"].is_null(), "{wire}");
    assert_eq!(wire["contentMd"], text.as_str(), "the text stays");
    let local = me.item(&stub).unwrap();
    assert_eq!(local.stub_of, None);
    assert_eq!(local.content_md, text);
}

/// A reply not yet on the blyg: cleared here, it's created without one.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_reply_cleared_before_it_syncs_is_created_without_stub_of() {
    let dir = tempfile::tempdir().unwrap();
    let me = manual(dir.path());
    let origin = format!("{}/", me.base_url().unwrap().trim_end_matches('/'));
    let (_, target) = published(&me, Kind::Fragment, &tag("answered"), None);
    let of = RemoteRef {
        origin,
        id: target.clone(),
        version: 1,
        cited: None,
    };
    let stub = me
        .create_stub(&of, &format!("{} not a reply after all.", tag("local")))
        .unwrap();
    me.clear_stub(&stub).expect("clear the reply");
    assert_eq!(me.item(&stub).unwrap().stub_of, None);
    me.sync_now().unwrap();
    let wire = server_item(&sid_of(&me, &stub));
    assert!(wire["stubOf"].is_null(), "{wire}");
}
