//! --- private items --- One name per permission, in every line a person
//! reads on the way through one sign-in.
//!
//! The 0.29.2 user-testing pass met the private-posts permission under
//! three spellings in sequence: the toast called it "the private
//! permission", the manual-token line "private where offered", and the
//! blyg's own refusal `owner:private`. The wire id belongs on the wire;
//! what a person is told to go and tick is the word the studio's Client
//! access page prints, which is the scope without its `owner:` prefix.

use super::{MANUAL_TOKEN_PERMISSIONS, OWNER_SCOPES, missing_scope_message, permission_name};
use crate::api::PRIVATE_SCOPE;

/// A permission's user-facing name is the scope less `owner:`, which is
/// what the studio's consent and Client access pages print.
#[test]
fn a_permission_has_one_user_facing_name() {
    assert_eq!(permission_name(PRIVATE_SCOPE), "private");
    assert_eq!(permission_name("owner:publish"), "publish");
    // `reading:state` is no `owner:` scope and is printed as it is, the way
    // the Client access page lists it.
    assert_eq!(permission_name("reading:state"), "reading:state");
    // An unknown scope a challenge names is passed through, not swallowed.
    assert_eq!(permission_name("something:new"), "something:new");
}

/// The line that tells someone which boxes to tick names every permission
/// Burrow asks for, each by that one name, and reads as a sentence: it
/// used to run "…manage, and `reading:state` and private where offered",
/// with two `and`s in a row.
#[test]
fn the_manual_token_line_names_every_permission_once_and_reads_as_english() {
    for scope in OWNER_SCOPES {
        let name = permission_name(scope);
        assert!(
            MANUAL_TOKEN_PERMISSIONS.contains(name),
            "{MANUAL_TOKEN_PERMISSIONS:?} doesn't name {name:?}"
        );
    }
    assert!(
        !MANUAL_TOKEN_PERMISSIONS.contains("owner:"),
        "{MANUAL_TOKEN_PERMISSIONS:?} shows a wire id"
    );
    assert_eq!(
        MANUAL_TOKEN_PERMISSIONS.matches(" and ").count(),
        1,
        "{MANUAL_TOKEN_PERMISSIONS:?} has more than one `and`"
    );
    assert!(
        !MANUAL_TOKEN_PERMISSIONS.contains("and and")
            && !MANUAL_TOKEN_PERMISSIONS.contains(", and "),
        "{MANUAL_TOKEN_PERMISSIONS:?}"
    );
}

/// The blyg's refusal and the line that answers it call the permission the
/// same thing, so the two sentences a person meets in sequence are about
/// one permission and look like it.
#[test]
fn a_refusal_names_the_permission_the_way_the_fix_does() {
    let token = missing_scope_message(&[PRIVATE_SCOPE.to_string()], None);
    assert!(token.contains("the private permission"), "{token}");
    assert!(!token.contains("owner:"), "{token}");
    let browser = missing_scope_message(
        &[PRIVATE_SCOPE.to_string()],
        Some("owner:read owner:draft owner:publish owner:manage reading:state"),
    );
    assert!(browser.contains("the private permission"), "{browser}");
    assert!(!browser.contains("owner:"), "{browser}");
    // Several at once still read as a list of permissions, not of scopes.
    let two = missing_scope_message(
        &["owner:publish".to_string(), PRIVATE_SCOPE.to_string()],
        Some("owner:read"),
    );
    assert!(two.contains("the publish and private permissions"), "{two}");
}
