//! --- precise changes --- What changed about one keyed row, for a
//! consumer that keeps a view instead of reading one again.
//!
//! `CoreEvent`'s coarse variants ([`CoreEvent::ItemsChanged`],
//! [`CoreEvent::ReadingChanged`]) mean "re-pull", and they stay: a sync
//! that merged a page of rows it didn't diff cannot honestly say which
//! ones moved, and anything that forced it to would make it guess. What
//! they cannot serve is a consumer that maintains a view incrementally
//! (`crates/blyg-ivm`), because re-pulling is the cost that consumer
//! exists to avoid. So the emitters that *do* hold the changed row send
//! it, as [`CoreEvent::ItemRows`].
//!
//! **The previous value is the point.** An operator that groups, counts or
//! orders rows has to know which group or place a row is leaving, and only
//! the row as it was can say: an event reading "row X is now Y" makes
//! every retraction downstream a guess, and a count or an order built from
//! one drifts without ever saying so. This is the same reason TanStack
//! DB's sync API refuses an update without its previous value, and the
//! reason `blyg_ivm::Delta` is `{ key, old, new }`.
//!
//! [`RowChange`] is that shape, restated rather than shared. blyg-core may
//! not depend on blyg-ivm — `crates/blyg-core/tests/it/crate_graph.rs`
//! allows blyg-core `blyg-core` and `blyg-render`, dev-dependencies
//! counted — so what holds the two together is a test in the one crate the
//! graph lets see both: `crates/blyg-app/tests/ivm_events.rs` drives a
//! `blyg-ivm` pipeline from nothing but these events and checks its answer
//! against a from-scratch recompute.

use crate::model::{Item, LocalId};

/// One row as it was and as it is: `old: None` is a row that arrived,
/// `new: None` one that left, both of them a row that changed.
///
/// A change with neither, or with the same row twice, is not a change at
/// all, and [`RowChange::moved`] is the door that refuses it, so every row
/// in an event is a row that moved.
#[derive(Debug, Clone, PartialEq)]
pub struct RowChange<K, V> {
    /// Which row changed. A row whose key changed is a departure and an
    /// arrival, never one change, because the key is what a consumer
    /// groups, counts and orders by.
    pub key: K,
    /// What the row was, or `None` if it wasn't there.
    pub old: Option<V>,
    /// What the row became, or `None` if it's gone.
    pub new: Option<V>,
}

impl<K, V: PartialEq> RowChange<K, V> {
    /// The change between two reads of one row, or `None` when the row
    /// didn't move: absent both times, or identical both times.
    ///
    /// A no-change event would cost every consumer a step for nothing, and
    /// a consumer that keeps an ordered view would repaint the row. The
    /// emitters go through here rather than deciding it each.
    pub fn moved(key: K, old: Option<V>, new: Option<V>) -> Option<Self> {
        if old == new {
            return None;
        }
        Some(Self { key, old, new })
    }
}

/// One of your own posts, as [`crate::backend::Backend::items`] lists them,
/// keyed by the id it keeps for life.
pub type ItemChange = RowChange<LocalId, Item>;
