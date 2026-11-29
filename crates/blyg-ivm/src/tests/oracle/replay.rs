//! The second model: the right answer for a **history** function, computed
//! by replaying the whole history from scratch.
//!
//! [`model`](super::model) is the oracle's authority for the operators
//! whose answer is a function of the latest collection. The operators in
//! [`crate::history`] are not those: `keep_order` leaves an already-held
//! row where it was, and the pace-layered order's entry clock is when the
//! reader first saw an item. For them the law is the same equation over a
//! replay:
//!
//! ```text
//! step(d)  ==  replay(h + d) − replay(h)
//! ```
//!
//! and this file is `replay`. It needs nothing the harness does not
//! already hand a model: [`Model`] and [`OrderModel`] take **every world
//! so far**, and a replay is a fold over them. So the second law is a
//! second model and not a second harness — `laws_of_stage` and
//! `laws_of_order` are the same functions, unchanged.
//!
//! # Why a replay, and not a recompute
//!
//! A *snapshot* model would be wrong in a way that passes. Read as a world
//! function, `keep_order`'s answer is simply the incoming order — every
//! row is "not held before" when there is no before — and that is
//! [`KeptSnapshot`], which exists so that the difference can be shown
//! rather than argued:
//! `history_law_tests::a_resorting_keep_order_is_right_about_the_wrong_question`
//! runs the deliberately-wrong `KeepResorts` operator against both models
//! and watches it pass one and fail the other. That is the whole case for
//! the replay law: it is the only law in the crate that catches an
//! operator which answers the snapshot question correctly.
//!
//! # Independence
//!
//! Like `model.rs`, this file names **nothing** from `crate::ops` or
//! `crate::history`, and `independence_tests` reads its source and fails
//! if it ever does: a model that reached for the operator to decide what
//! the order means would agree with a wrong one and say nothing. The pace
//! replay here re-sorts the whole order after every tick, which is the
//! obvious way and not the operator's way (a merge of the layers' runs),
//! so the two agree on the answer by agreeing on the *definition* rather
//! than on the code.
//!
//! What it does share with the engine is [`crate::delta`]: the batches the
//! engine is given are built by [`model::diff`], and a replay has to know
//! what each refresh *was* in order to replay it, so it reads the same
//! differences. `Batch` and `Delta` are the wire between the model and the
//! engine, not reasoning — the same arrangement `model.rs` documents.

use std::collections::BTreeMap;

use super::model::{self, Ident, Key, Model, OrderModel, Row, World};

/// The latest world, or an empty one.
fn latest(worlds: &[World]) -> World {
    worlds.last().cloned().unwrap_or_default()
}

// ---- keep_order ---------------------------------------------------------

/// The rows of a world in the order a refresh offers them: ascending by
/// `(slot, key)`. The reading list's own `fresh`.
fn fresh(world: &World) -> Vec<(Key, Row)> {
    let mut rows: Vec<(Key, Row)> = world.iter().map(|(key, row)| (*key, *row)).collect();
    rows.sort_by_key(|(key, row)| (model::slot_of(row), *key));
    rows
}

/// One refresh, transcribed from `blyg_app::reading::keep_order`.
///
/// The transcription, line for line, with the row identity
/// ([`model::ident_of`]) standing in for the `(subscription_id,
/// remote_id)` pair the real function keys on:
///
/// ```text
/// let held_keys  = held.map(ident).collect::<set>();
/// let first      = the lowest fresh index of each ident;
/// let mut picks  = fresh indices whose ident is not held;     // on top
/// picks.extend(held.filter_map(|o| first.get(ident(o))));     // where they were
/// picks.map(|i| fresh[i])
/// ```
///
/// The real function moves rows out of `fresh` and clones only where one
/// index is picked twice. That is an allocation optimisation and nothing
/// else — the answer is `picks.map(|i| fresh[i])` either way — so it is
/// not transcribed, and `crate::history::KeepOrder`'s docs say the same.
///
/// Two readings worth spelling out, because they are the whole of the
/// duplicate case and they are what the law is for:
///
/// - a **new** identity takes a rank per row carrying it, each showing its
///   own row (those indices are all in `picks`, since none of their idents
///   is held);
/// - a **held** identity's ranks each show `first`, whatever they showed
///   before. So the second rank of a duplicated identity changes on the
///   refresh after it arrived, with nothing having changed in the world.
fn keep(held: &[(Key, Row)], fresh: &[(Key, Row)]) -> Vec<(Key, Row)> {
    let ident = |(key, row): &(Key, Row)| model::ident_of(key, row);
    let held_idents: std::collections::BTreeSet<Ident> = held.iter().map(ident).collect();
    let mut first: BTreeMap<Ident, usize> = BTreeMap::new();
    for (i, row) in fresh.iter().enumerate() {
        first.entry(ident(row)).or_insert(i);
    }
    let mut picks: Vec<usize> = (0..fresh.len())
        .filter(|i| !held_idents.contains(&ident(&fresh[*i])))
        .collect();
    picks.extend(
        held.iter()
            .filter_map(|row| first.get(&ident(row)).copied()),
    );
    picks.into_iter().map(|i| fresh[i]).collect()
}

/// Every refresh so far, folded: the order on screen after the history.
fn replay_keep(worlds: &[World]) -> Vec<(Key, Row)> {
    let mut held: Vec<(Key, Row)> = Vec::new();
    for world in worlds {
        held = keep(&held, &fresh(world));
    }
    held
}

/// `keep_order` replayed over the whole history.
///
/// `state_rows` is the two figures an incremental `keep_order` is entitled
/// to hold, and they are not the same figure: one row per row of the
/// collection, because a row that is drawn nowhere can still become the
/// one a rank shows; and one per rank on screen, because a duplicated
/// identity has more ranks than rows behind them. Both are computed here
/// without asking the operator anything, and both are zero once the whole
/// collection has departed.
pub struct Kept;

impl OrderModel for Kept {
    fn ordered(&self, worlds: &[World]) -> Vec<(Key, Row)> {
        replay_keep(worlds)
    }

    fn state_rows(&self, worlds: &[World]) -> usize {
        latest(worlds).len() + replay_keep(worlds).len()
    }
}

impl Model for Kept {
    type K = usize;
    type V = (Key, Row);

    fn recompute(&self, worlds: &[World]) -> BTreeMap<usize, (Key, Row)> {
        replay_keep(worlds).into_iter().enumerate().collect()
    }

    fn state_rows(&self, worlds: &[World]) -> usize {
        OrderModel::state_rows(self, worlds)
    }
}

/// `keep_order` read as a **world function**, which is the wrong question
/// put precisely: with no history, no row was held before, so the answer
/// is the incoming order and nothing else.
///
/// It is here to be failed. The deliberately-wrong `KeepResorts` operator
/// answers this model and not [`Kept`], which is the one result that says
/// the replay law does work no other law in the crate does.
pub struct KeptSnapshot;

impl OrderModel for KeptSnapshot {
    fn ordered(&self, worlds: &[World]) -> Vec<(Key, Row)> {
        keep(&[], &fresh(&latest(worlds)))
    }

    fn state_rows(&self, worlds: &[World]) -> usize {
        let world = latest(worlds);
        world.len() + keep(&[], &fresh(&world)).len()
    }
}

// ---- the pace-layered order --------------------------------------------

/// Pace layers, as `crate::history` has them. Named again rather than
/// imported: a model that read the operator's own constant would agree
/// with a wrong one.
const LAYERS: usize = 6;

/// How deep an entry of `layer` sinks per tick, in thirty-seconds of a
/// place. The studio sinks by `2^-layer` in `f64`; every such speed and
/// every sum of them is an exact dyadic, so the integer is the same number.
fn sink(layer: usize) -> i64 {
    (1 << (LAYERS - 1)) >> layer.min(LAYERS - 1)
}

/// One entry of the replay: how deep it has sunk, when it entered, and the
/// layer it sinks at.
#[derive(Clone, Copy, Debug)]
struct Live {
    depth: i64,
    entered: u64,
    layer: usize,
}

/// The order of what has entered: shallowest first, and at equal depth the
/// later entrant on top (the studio's `ranked`). Sorted from scratch, every
/// time it is asked — which is the point of a model.
fn ranked(live: &BTreeMap<Key, Live>) -> Vec<Key> {
    let mut keys: Vec<Key> = live.keys().copied().collect();
    keys.sort_by_key(|key| (live[key].depth, std::cmp::Reverse(live[key].entered)));
    keys
}

/// The pace-layered order, replayed over the whole history.
///
/// A transcription of the studio's `paceLayeredOrder` inner loop, in the
/// reduced form `crate::history::PaceLayered` documents: an arrival is a
/// tick that sinks every other entry by its layer's speed and enters the
/// newcomer on top; a new version climbs a place, none when it was
/// maintenance; a departure takes an entry out and ticks nothing.
///
/// The events are each world transition's [`model::diff`], in the order
/// the batch holds them — key order — which is the order the engine is
/// shown them in, split or not.
fn replay_pace(worlds: &[World]) -> Vec<(Key, Row)> {
    let mut live: BTreeMap<Key, Live> = BTreeMap::new();
    let mut clock: u64 = 0;
    for pair in worlds.windows(2) {
        for delta in model::diff(&pair[0], &pair[1]).iter() {
            match (delta.old, delta.new) {
                // A tick: everything else sinks, and the newcomer enters
                // on top as the latest entrant.
                (None, Some(row)) => {
                    for (key, entry) in live.iter_mut() {
                        if *key != delta.key {
                            entry.depth += sink(entry.layer);
                        }
                    }
                    live.insert(
                        delta.key,
                        Live {
                            depth: 0,
                            entered: clock,
                            layer: model::layer_of(&row),
                        },
                    );
                    clock += 1;
                }
                (Some(_), None) => {
                    live.remove(&delta.key);
                }
                // A new version: one place, none for maintenance.
                (Some(_), Some(row)) => {
                    if let Some(entry) = live.get_mut(&delta.key) {
                        entry.layer = model::layer_of(&row);
                    }
                    if model::maintenance_of(&row) {
                        continue;
                    }
                    let order = ranked(&live);
                    let Some(at) = order.iter().position(|key| *key == delta.key) else {
                        continue;
                    };
                    if at == 0 {
                        continue;
                    }
                    let above = order[at - 1];
                    let (own, theirs) = (live[&delta.key].depth, live[&above].depth);
                    if let Some(entry) = live.get_mut(&delta.key) {
                        entry.depth = theirs;
                    }
                    if let Some(entry) = live.get_mut(&above) {
                        entry.depth = own;
                    }
                    // At equal depths the swap changes nothing and the
                    // tie-break decides, so the climber becomes the latest
                    // entrant — which takes it to the top of its whole
                    // depth class, not up one rank.
                    if theirs == own
                        && let Some(entry) = live.get_mut(&delta.key)
                    {
                        entry.entered = clock;
                        clock += 1;
                    }
                }
                (None, None) => {}
            }
        }
    }
    let world = latest(worlds);
    ranked(&live)
        .into_iter()
        .filter_map(|key| world.get(&key).map(|row| (key, *row)))
        .collect()
}

/// The pace-layered order, replayed. `state_rows` is one entry per row of
/// the collection — a departure takes its entry out, so an operator that
/// kept one would be caught by (d) and nothing else.
pub struct Pace;

impl OrderModel for Pace {
    fn ordered(&self, worlds: &[World]) -> Vec<(Key, Row)> {
        replay_pace(worlds)
    }

    fn state_rows(&self, worlds: &[World]) -> usize {
        latest(worlds).len()
    }
}

impl Model for Pace {
    type K = usize;
    type V = (Key, Row);

    fn recompute(&self, worlds: &[World]) -> BTreeMap<usize, (Key, Row)> {
        replay_pace(worlds).into_iter().enumerate().collect()
    }

    fn state_rows(&self, worlds: &[World]) -> usize {
        OrderModel::state_rows(self, worlds)
    }
}

/// `keep`, for the tests that need one refresh rather than a history: the
/// (c) counterexample and the non-idempotence of a duplicated identity.
pub fn one_refresh(held: &[(Key, Row)], world: &World) -> Vec<(Key, Row)> {
    keep(held, &fresh(world))
}
