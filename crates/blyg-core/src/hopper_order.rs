//! --- hoppers --- A hopper's own order: the order its posts went in,
//! newest first, as the studio lists a hopper (`reading-data.ts`
//! `identitySql`, other repo: blygger-studio: `hi.added_at AS at`, then
//! `at DESC, source ASC, sub ASC, id ASC`). Not the Feed's order, and not
//! the posts' own dates: a post from last year put in today goes on top.
//!
//! - Times compare to the second, as instants: the studio keeps whole
//!   seconds (`…:05Z`) where Burrow keeps milliseconds (`…:05.123Z`), so
//!   posts put in within one second follow the studio's tie order
//!   (`store/hoppers.rs` `hopper_order` does the same in SQL).
//! - Ties: imported posts before your own (`'imported' < 'own'`), then
//!   subscription id, then remote id, each ascending.
//! - A member whose time isn't known (or doesn't parse) goes below every
//!   one whose time is, in the same tie order.

use std::cmp::Ordering;

use crate::OWN_SUBSCRIPTION;
use crate::util::parse_ts_ms;

/// One post in a hopper, as the order needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Member<'a> {
    /// When it went in (`HopperMembership.addedAt`, RFC 3339).
    pub added_at: Option<&'a str>,
    pub sub: &'a str,
    pub remote_id: &'a str,
}

impl Member<'_> {
    /// The second it went in, if known.
    fn second(&self) -> Option<i64> {
        parse_ts_ms(self.added_at?).map(|ms| ms.div_euclid(1000))
    }

    fn own(&self) -> bool {
        self.sub == OWN_SUBSCRIPTION
    }
}

/// The hopper's order between two members: `Less` lists `a` first.
pub fn cmp(a: &Member, b: &Member) -> Ordering {
    // Newest first; an unknown time last.
    match (a.second(), b.second()) {
        (Some(x), Some(y)) => y.cmp(&x),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
    .then_with(|| a.own().cmp(&b.own()))
    .then_with(|| a.sub.cmp(b.sub))
    .then_with(|| a.remote_id.cmp(b.remote_id))
}

/// `items` in the hopper's order, each read as a [`Member`] by `member`.
pub fn sort<T>(items: &mut [T], member: impl Fn(&T) -> Member<'_>) {
    items.sort_by(|a, b| cmp(&member(a), &member(b)));
}

#[cfg(test)]
#[path = "hopper_order_tests.rs"]
mod tests;
