//! An id is spliced into a request path through `enc`, which leaves `.` as
//! it is: an id made only of dots would be a dot segment, and the URL
//! parser (ureq's, and every WHATWG one; `%2e` counts as a dot there too)
//! resolves it, so `/api/reading/../../read` leaves the API with the
//! owner's credential on it. Server ids are minted and never look like
//! that, so such a request is refused before anything is sent.
//!
//! Also here: `enc` gives what the shared table says
//! (`crates/blyg-web/oracles/enc-vectors.json`), the table the web app's
//! JS model of `enc` and blyg-web's copy are checked against, so the three
//! can't drift apart unseen.

use super::script_server::Scripted;
use super::*;
use crate::ids::{RemoteId, SubId};

fn scripted() -> Scripted {
    Scripted::start(|_| (200, "{}".into()))
}

/// The refusal names the dot segment, and nothing reached the server.
fn refused<T: std::fmt::Debug>(s: &Scripted, what: &str, r: Result<T>) {
    match r {
        Err(CoreError::Other(m)) if m.contains("dot segment") => {}
        other => panic!("{what}: wanted the dot-segment refusal, got {other:?}"),
    }
    assert_eq!(s.asked(), Vec::<String>::new(), "{what}: nothing is sent");
}

#[test]
fn an_id_made_only_of_dots_is_refused_before_any_request() {
    let s = scripted();
    let api = Api::new(&s.url, Credential::Token("t".into()));
    for id in [".", "..", "..."] {
        refused(&s, &format!("get_item({id})"), api.get_item(id));
        refused(&s, &format!("delete_item({id})"), api.delete_item(id, 1));
        refused(&s, &format!("restore({id})"), api.restore(id, 1, 1));
        refused(
            &s,
            &format!("delete_subscription({id})"),
            api.delete_subscription(id),
        );
        refused(
            &s,
            &format!("resync_subscription({id})"),
            api.resync_subscription(id),
        );
        refused(&s, &format!("hopper({id})"), api.hopper(id));
        refused(&s, &format!("delete_hopper({id})"), api.delete_hopper(id));
        // Two ids: `..` in both climbs out of /api/ altogether.
        let (sub, rid) = (SubId::from(id), RemoteId::from(id));
        refused(
            &s,
            &format!("delete_read({id})"),
            api.delete_read(&sub, &rid),
        );
        refused(
            &s,
            &format!("set_hopper_item({id})"),
            api.set_hopper_item("h", &sub, &rid, true),
        );
        refused(
            &s,
            &format!("set_signal({id})"),
            api.set_signal(&sub, &rid, 1),
        );
    }
}

#[test]
fn a_dot_only_id_is_refused_on_the_studio_session_too() {
    // Client access calls carry the studio session, not the bearer, and go
    // out by their own path; the refusal comes before the sign-in.
    let s = scripted();
    let api = Api::new(&s.url, Credential::Password("pw".into()));
    refused(
        &s,
        "revoke_authorization(..)",
        api.revoke_authorization(".."),
    );
}

#[test]
fn ids_with_dots_and_other_text_are_still_sent() {
    // Only a whole segment of dots is refused: `..a`, `a..` and an
    // encoded `%2e%2e` (which `enc` turns into `%252e%252e`) are ids.
    let s = scripted();
    let api = Api::new(&s.url, Credential::Token("t".into()));
    for id in ["..a", "a..", ".a.", "%2e%2e"] {
        let _ = api.delete_hopper(id);
    }
    assert_eq!(
        s.asked(),
        [
            "/api/hoppers/..a",
            "/api/hoppers/a..",
            "/api/hoppers/.a.",
            "/api/hoppers/%252e%252e"
        ]
    );
}

#[derive(serde::Deserialize)]
struct Table {
    vectors: Vec<(String, String)>,
}

#[test]
fn enc_gives_what_the_shared_table_says() {
    let t: Table =
        serde_json::from_str(include_str!("../../../blyg-web/oracles/enc-vectors.json")).unwrap();
    assert!(t.vectors.len() > 20, "the table has its rows");
    for (id, want) in &t.vectors {
        assert_eq!(&enc(id), want, "enc({id:?})");
    }
}
