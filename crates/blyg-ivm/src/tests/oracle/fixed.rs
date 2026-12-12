//! Fixed histories: the ones written by hand, run under every law on
//! every run, beside the campaigns' random ones.
//!
//! A random history is a sample; these are the cases a sample is not
//! trusted to find. Each is a [`History`] like any other — worlds, their
//! differences, split patterns and awkward inputs — so the laws read them
//! with the same harness, and the counterexamples that show a law is
//! *false* of a history operator are pinned to the same values rather
//! than to steps driven by hand beside the oracle.
//!
//! - **Twenty rows, the top removed each time.** The generator settles at
//!   seven or eight rows and removes them in any order, so it reaches
//!   neither the size nor the run of rank-0 removals. This is what catches
//!   an index that holds only a bounded number of rows past the window
//!   (`fault_tests`'s `BoundedBuffer`), and for a history operator it is
//!   the hardest case there is: every removal rewrites the ranks below
//!   it, and `keep_order` must still not move the rows that stayed
//!   relative to each other.
//! - **Two in-place changes with untouched ranks between them**: the case
//!   `ops.rs` documents as deliberately conservative under (f).
//! - **A refresh in two pieces** ([`split_refresh`]): law (c)'s
//!   counterexample for `keep_order`, and a split the world functions and
//!   the pace order must still survive.
//! - **A no-op refresh over a duplicated identity**
//!   ([`duplicated_identity_then_nothing`]): `keep_order`'s
//!   non-idempotence.
//! - **A no-op update** ([`no_op_update`]): nothing to a world function,
//!   a new version to the pace order.
//! - **Every reach** ([`Reach`]): a history built to enter each census
//!   state and refusal.

use super::History;
use super::domain::{self, BadKind};
use super::model::{Key, Row, World};
use super::reach::Reach;

/// Every fixed history, with what it is for a failure message.
pub fn histories() -> Vec<(String, History)> {
    let mut out = vec![
        (
            "twenty rows, the top removed each time".to_string(),
            domain::directed_top_deleted(20),
        ),
        (
            "two in-place changes with untouched ranks between them".to_string(),
            domain::directed_straddling_changes(7),
        ),
        ("a refresh in two pieces".to_string(), split_refresh()),
        (
            "a no-op refresh over a duplicated identity".to_string(),
            duplicated_identity_then_nothing(),
        ),
        ("a no-op update".to_string(), no_op_update()),
    ];
    out.extend(
        Reach::all()
            .into_iter()
            .map(|reach| (format!("the reach for {reach:?}"), reach.history())),
    );
    out
}

fn row(slot: u8, body: u8) -> Row {
    Row {
        slot,
        body,
        live: true,
    }
}

fn world(rows: &[(Key, Row)]) -> World {
    rows.iter().copied().collect()
}

/// Two rows arrive in one refresh — key 0 at slot 0, then key 1 at slot
/// 1 — and the split fork is handed them one at a time.
///
/// `h.batches[0]` is the refresh and `h.chunks[0]` is `1`.
pub fn split_refresh() -> History {
    domain::from_worlds(
        vec![world(&[(0, row(0, 0)), (1, row(1, 0))])],
        vec![1],
        Vec::new(),
    )
}

/// Keys 0 and 10 — one identity — arrive, and then a refresh says
/// nothing.
///
/// `h.batches[0]` is the arrival and `h.batches[1]` is empty.
pub fn duplicated_identity_then_nothing() -> History {
    let both = world(&[(0, row(0, 0)), (10, row(1, 1))]);
    domain::from_worlds(vec![both.clone(), both], Vec::new(), Vec::new())
}

/// Two rows of one slot arrive, and then key 0 is offered an update whose
/// old and new are the same.
///
/// `h.batches[0]` is the arrival and `h.bad[1]` is the no-op update.
pub fn no_op_update() -> History {
    domain::from_worlds(
        vec![world(&[(0, row(0, 0)), (1, row(0, 0))])],
        Vec::new(),
        vec![None, Some(BadKind::NoOp)],
    )
}
