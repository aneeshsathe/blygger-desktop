//! Renewing a browser sign-in after studio#245 (blygger-studio v0.84.0,
//! other repo: blygger-studio: `src/oauth.ts`, `src/oauth-routes.ts`,
//! `docs/client-access.md`).
//!
//! An OAuth grant has no fixed end any more: it lasts while its client
//! refreshes it, and ends after 90 days without one. The `grantExpires`
//! claim is still in each access token, but it is now "90 days after this
//! refresh", and a grant an older studio approved can be renewed past the
//! 30-day deadline its claim names. So the claim is no reason to stop
//! asking: only the token endpoint's refusal ends a grant. And a refresh
//! must keep `offline_access` (a refresh whose `scope` drops it is refused
//! with `invalid_scope`, studio 0.84): Burrow sends no `scope`, which the
//! studio renews as before.
//!
//! These run against a scripted token endpoint (`tests/script_server.rs`):
//! a grant past an old studio's deadline can't be made on demand by a real
//! one. The e2e `browser_sign_in_renews_and_revokes` renews against a real
//! studio.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::json;

use super::{OAuthGrant, OAuthSession, now_secs};
use crate::CoreError;
use crate::api::script_server::Scripted;

const DAY: u64 = 86_400;

/// An access token carrying `grantExpires` as the studio mints it.
fn jwt(grant_expires: u64) -> String {
    let payload = URL_SAFE_NO_PAD.encode(
        json!({ "sub": "owner", "grantExpires": grant_expires })
            .to_string()
            .as_bytes(),
    );
    format!("h.{payload}.s")
}

/// A grant whose access token is due for renewal, issued by an older
/// studio with a deadline `deadline` seconds from now (negative: passed).
fn grant(token_endpoint: &str, deadline_from_now: i64) -> OAuthGrant {
    let deadline = (now_secs() as i64 + deadline_from_now) as u64;
    OAuthGrant {
        access: jwt(deadline),
        refresh: Some("refresh-1".into()),
        expires: now_secs().saturating_sub(10),
        deadline,
        scope: "owner:read owner:draft offline_access".into(),
        client_id: "client-1".into(),
        token_endpoint: token_endpoint.into(),
        revocation_endpoint: None,
        resource: "https://blyg.example.com/api".into(),
        invalid: false,
    }
}

/// The studio 0.84 answer to a refresh: a fresh hour, a rotated refresh
/// token, and a grant listed until 90 days from now.
fn renewed(at: u64) -> (u16, String) {
    (
        200,
        json!({
            "access_token": jwt(at + 90 * DAY),
            "refresh_token": "refresh-2",
            "expires_in": 3600,
            "token_type": "Bearer",
            "scope": "owner:read owner:draft offline_access",
        })
        .to_string(),
    )
}

/// A grant an older studio approved, past the 30-day deadline its claim
/// named, whose refresh token the 0.84 studio still takes (migration 0075:
/// "its next refresh joins the 90-day idle window, even past the grant's
/// old 30-day deadline"). Before, Burrow called it ended without asking and
/// the owner had to sign in again.
#[test]
fn a_grant_past_its_old_deadline_is_still_renewed() {
    let at = now_secs();
    let server = Scripted::start(move |_| renewed(at));
    let endpoint = format!("{}/studio/auth/oauth2/token", server.url);
    let session = OAuthSession::new(grant(&endpoint, -(DAY as i64)));
    assert!(
        !session.ended(),
        "a passed grantExpires is no reason to stop asking"
    );
    let token = session.access_token().expect("renewed");
    assert_eq!(server.asked().len(), 1, "one refresh");
    let g = session.grant();
    assert_eq!(token, g.access);
    assert_eq!(
        g.refresh.as_deref(),
        Some("refresh-2"),
        "the rotation is kept"
    );
    assert!(
        g.deadline >= at + 89 * DAY,
        "the listed end moved with the refresh: {}",
        g.deadline
    );
    assert!(!session.ended());
}

/// Each refresh moves the grant's end to 90 days later: the claim the new
/// token carries replaces the old one.
#[test]
fn a_refresh_moves_the_grants_end() {
    let at = now_secs();
    let server = Scripted::start(move |_| renewed(at));
    let endpoint = format!("{}/token", server.url);
    let session = OAuthSession::new(grant(&endpoint, 5 * DAY as i64));
    session.access_token().expect("renewed");
    assert!(session.grant().deadline >= at + 89 * DAY);
}

/// A refresh keeps `offline_access`: Burrow sends no `scope`, which the
/// studio renews with the grant's own scope. A `scope` without
/// `offline_access` would be refused with `invalid_scope` (studio 0.84).
#[test]
fn a_refresh_keeps_offline_access() {
    let at = now_secs();
    let server = Scripted::start(move |_| renewed(at));
    let endpoint = format!("{}/token", server.url);
    let session = OAuthSession::new(grant(&endpoint, 5 * DAY as i64));
    session.access_token().expect("renewed");
    let bodies = server.bodies();
    assert_eq!(bodies.len(), 1);
    let form: Vec<(String, String)> = url::form_urlencoded::parse(bodies[0].as_bytes())
        .into_owned()
        .collect();
    let get = |k: &str| form.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    assert_eq!(get("grant_type"), Some("refresh_token"));
    assert_eq!(get("refresh_token"), Some("refresh-1"));
    assert_eq!(get("client_id"), Some("client-1"));
    if let Some(scope) = get("scope") {
        assert!(
            scope.split(' ').any(|s| s == "offline_access"),
            "a refresh that narrows its scope keeps offline_access: {scope}"
        );
    }
}

/// The token endpoint's refusal still ends the grant, whichever error it
/// names (`invalid_grant` past 90 idle days or after a revoke; the auth
/// error a client that fails authentication now gets first): Burrow asks
/// for a new sign-in and stops asking, without reading which.
#[test]
fn a_refused_refresh_ends_the_grant() {
    for (status, error) in [(400, "invalid_grant"), (401, "invalid_client")] {
        let server = Scripted::start(move |_| (status, json!({ "error": error }).to_string()));
        let endpoint = format!("{}/token", server.url);
        let session = OAuthSession::new(grant(&endpoint, -(DAY as i64)));
        assert!(
            matches!(session.access_token(), Err(CoreError::Unauthorized)),
            "{error}"
        );
        assert!(session.ended(), "{error}");
        assert!(matches!(
            session.access_token(),
            Err(CoreError::Unauthorized)
        ));
        assert_eq!(server.asked().len(), 1, "{error}: not asked again");
    }
}
