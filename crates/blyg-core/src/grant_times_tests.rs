//! What Client access says about when a grant ends, as blygger-studio
//! v0.84.0 says it (`src/ui/grant-times.ts`, other repo: blygger-studio;
//! studio#245). An OAuth grant with offline access no longer ends at a
//! fixed deadline: it is listed until 90 days after its last refresh, so its
//! listed end moves with each refresh, and that refresh is the end less 90
//! days. The listing carries no offline flag; the studio tells the kinds
//! apart by how far the end lies from the grant's creation, and so does
//! Burrow, so both apps print the studio's words for the same row.

use crate::access_ai::{Authorization, GrantTime, GrantTimeLabel};

const DAY: i64 = 86_400;
const MADE: i64 = 1_793_966_400;

fn row(manual: bool, expires_at: Option<i64>) -> Authorization {
    Authorization {
        id: "g1".into(),
        client_id: "client-g1".into(),
        name: "Sample tool".into(),
        manual,
        resource: "https://blyg.example.com/api".into(),
        scope: vec!["owner:read".into()],
        created_at: MADE,
        expires_at,
    }
}

fn said(times: &[GrantTime]) -> Vec<(&'static str, i64)> {
    times.iter().map(|t| (t.label.words(), t.at)).collect()
}

/// A manual token can't be renewed: it has a fixed end, which the studio
/// calls "expires".
#[test]
fn a_manual_token_expires() {
    let r = row(true, Some(MADE + 30 * DAY));
    assert_eq!(said(&r.times()), [("expires", MADE + 30 * DAY)]);
}

/// A grant without offline access has no refresh token: it ends with its
/// one-hour access token, and says only that.
#[test]
fn a_grant_without_offline_access_ends_with_its_hour() {
    let r = row(false, Some(MADE + 3600));
    assert_eq!(said(&r.times()), [("ends", MADE + 3600)]);
    // A minute's slack, as the studio allows.
    let r = row(false, Some(MADE + 3660));
    assert_eq!(said(&r.times()), [("ends", MADE + 3660)]);
}

/// A grant never refreshed yet is listed until 90 days after it was made:
/// it ends if unused, and has no renewal to show.
#[test]
fn a_new_offline_grant_ends_if_unused() {
    let r = row(false, Some(MADE + 90 * DAY));
    assert_eq!(said(&r.times()), [("ends if unused", MADE + 90 * DAY)]);
}

/// Each refresh moves the listed end to 90 days later, so a grant whose
/// end lies past that was last renewed at its end less 90 days.
#[test]
fn a_refreshed_grant_says_when_it_was_last_renewed() {
    let renewed = MADE + 12 * DAY;
    let r = row(false, Some(renewed + 90 * DAY));
    assert_eq!(
        said(&r.times()),
        [
            ("last renewed", renewed),
            ("ends if unused", renewed + 90 * DAY)
        ]
    );
}

/// A grant from before studio#245 is listed until its newest refresh token
/// lapses, which can be sooner than 90 days after it was made (migration
/// 0075). It can still be renewed, so it reads as an offline grant: it ends
/// if unused, with no renewal shown.
#[test]
fn a_grant_from_before_the_change_reads_as_offline() {
    let r = row(false, Some(MADE + 30 * DAY));
    assert_eq!(said(&r.times()), [("ends if unused", MADE + 30 * DAY)]);
}

/// No end listed: nothing said.
#[test]
fn no_end_says_nothing() {
    assert!(row(false, None).times().is_empty());
    assert!(row(true, None).times().is_empty());
    assert!(row(false, Some(0)).times().is_empty());
}

/// Every label is one of the studio's four.
#[test]
fn the_labels_are_the_studios_words() {
    let words: Vec<_> = [
        GrantTimeLabel::Expires,
        GrantTimeLabel::Ends,
        GrantTimeLabel::LastRenewed,
        GrantTimeLabel::EndsIfUnused,
    ]
    .iter()
    .map(|l| l.words())
    .collect();
    assert_eq!(
        words,
        ["expires", "ends", "last renewed", "ends if unused"]
    );
}
