//! The coverage census: how often the generator reaches the states the
//! laws are for.
//!
//! A floor on a count, not a feeling. Three states matter, because each
//! one is the only place a particular class of bug shows:
//!
//! - **promotion** — a row the previous world held, *unchanged*, at a rank
//!   past the window, which enters the window next. An index that drops or
//!   garbles rows it is not currently drawing is right until one is
//!   promoted.
//! - **stale-outside promotion** — a row *edited while outside* the window
//!   and promoted later. The plain promotion census excludes this by
//!   construction (it requires the row to be unchanged), and it is exactly
//!   the `Fault::StaleHeldValue` path: the edit is absorbed out of sight
//!   and the promotion republishes the old value.
//! - **boundary tie** — a change landing in the tie class that straddles a
//!   rank boundary. With a narrow sort-key domain a tie class spans several
//!   ranks, so the window's edge falls inside one; an index that breaks
//!   ties by the wrong thing is right everywhere else.
//!
//! The relational wave adds four more, on the same principle:
//!
//! - **multi-match** — a changed row on one side of a join matching two or
//!   more on the other. A join written for the one-to-one case is right
//!   everywhere else.
//! - **match count crossing zero**, counted in both directions. This is
//!   the left join's own hard case: the left rows under that join key gain
//!   or lose their null-extended copies without appearing in the batch at
//!   all, so an implementation that looks only at the keys it was handed
//!   never finds them. Counted both ways round because getting it right in
//!   one direction and wrong in the other is the ordinary way to get it
//!   wrong.
//! - **a winner moving while its group's membership stands still** — a row
//!   that was losing, edited past the winner. An argmax that recomputes a
//!   group only when the batch names its winner is right until this
//!   happens.
//!
//! A fourth state law (g) needs — a parameter change that changes nothing —
//! is counted by `param::census` rather than here, because it is a
//! property of the schedule and not of the world.
//!
//! The census also counts how often each [`Illegal`](crate::Illegal)
//! variant is reached, because a refusal nothing ever asks for is not
//! proven either.
//!
//! # Measured, at the seed the tests pin
//!
//! 400 histories from `domain::script(16)` at seed 5 — 4,017 steps
//! correlated, 3,568 uncorrelated:
//!
//! | state | correlated | uncorrelated |
//! |---|---|---|
//! | promotion | 364 | 42 |
//! | stale-outside promotion | 59 | 3 |
//! | boundary tie | 2,539 | 2,698 |
//! | empty batch | 621 | 63 |
//! | multi-match | 1,884 | 2,666 |
//! | match count 0 → more | 587 | 1,583 |
//! | match count more → 0 | 551 | 1,581 |
//! | winner moved in place | 402 | 31 |
//!
//! | refusal | asked for |
//! |---|---|
//! | `AlreadyHeld` | 129 |
//! | `NotHeld` | 132 |
//! | `StaleOld` | 112 |
//! | `CountBelowZero` | 75 |
//! | `EmptyDelta` | 140 |
//!
//! The uncorrelated column is the same number of histories with each world
//! drawn independently of the last, and it is why the generator is a fold
//! of small edits: a promotion is a rank move of a row the previous world
//! held **unchanged**, which needs the next world to be mostly the same
//! world. Nearly nine times as often correlated, and twenty times for the
//! stale-outside promotion, which needs two such steps. (TanStack DB's own
//! census records 25 hits against 2 on the same comparison. The ratio here
//! is not larger because the domains are deliberately *narrow*: with three
//! slots and three bodies there are eighteen distinct rows, so two
//! independently drawn worlds collide on a row's value far more often than
//! they would over a wide one. Narrow domains and correlated worlds buy
//! different things, and this table is what says so.)
//!
//! **Boundary ties need no correlation at all** — 2,539 against 2,698 —
//! and that is the honest reading: what reaches them is the narrow sort-key
//! domain, not the fold. They are counted here because a tie class
//! straddling a rank boundary is a state the laws are for; the census's
//! job is to say which part of the generator's design each state is paying
//! for, and for this one it is `SLOTS`.
//!
//! **The two join states go the same way, and further.** Independent
//! worlds reach a multi-match and a match count crossing zero *more* often
//! than correlated ones (2,666 against 1,884; 1,583 against 587), because
//! they churn both sides of the split harder. What buys those states is
//! the narrow join-key domain and `JOIN_SPLIT`, not the fold — same as the
//! boundary ties. **A winner moving in place is the opposite**, and by the
//! widest margin in this table: 402 against 31, thirteen-fold. It is a row
//! edited where it sits, which independent worlds reach only by accident,
//! and it is the state the whole argmax rests on.
//!
//! The floors the tests assert are set at roughly half those figures. They
//! are not to be lowered: a census that cannot meet its floor means the
//! generator stopped reaching the state, and the generator is what should
//! change. It has already. The first generator drew ten keys with up to
//! three edits a step and a departure weight of two, and reached 163
//! promotions and 22 stale-outside ones in 4,090 steps — thin for a state
//! that is the only place a whole class of bug shows. Fourteen keys, up to
//! five edits a step and a departure weight of three gives a world of nine
//! or ten rows, so four or five ranks past the window to be promoted
//! *from*, and enough movement around a row that sits still to promote it:
//! 364 and 59.

use std::collections::{BTreeMap, BTreeSet};

use crate::Illegal;

use super::model::{self, Group, Key, Model as _, Row, World};
use super::{History, Refusal};

/// How often one run of the generator reached each state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Census {
    /// Steps taken, for the counts to be read against.
    pub steps: usize,
    /// Steps whose batch says nothing at all. A batch that says nothing
    /// must change nothing, which is a case worth reaching rather than
    /// only writing by hand.
    pub empty_batches: usize,
    /// Steps where an unchanged row past the window entered it.
    pub promotions: usize,
    /// Steps where a row edited while past the window entered it.
    pub stale_promotions: usize,
    /// Steps where a change landed in a tie class straddling a rank
    /// boundary.
    pub boundary_ties: usize,
    /// Steps where a changed row on one side of a join matches **two or
    /// more** rows on the other. One delta, several output pairs: the
    /// state a join that handled only the one-to-one case would be right
    /// everywhere else in.
    pub multi_matches: usize,
    /// Steps where a join key's match count on the right went **from zero
    /// to more**, with a left row under it. Every such left row loses its
    /// null-extended copy without being mentioned in the batch at all,
    /// which is the left join's own hard case.
    pub matches_appear: usize,
    /// Steps where a join key's match count on the right went **to zero**,
    /// with a left row under it: the same transition back, which a left
    /// join can get right in one direction and wrong in the other.
    pub matches_vanish: usize,
    /// Steps where a group's winner changed while the group's
    /// **membership did not**: a row that was losing edited past the
    /// winner. An argmax that recomputed a group only when the batch named
    /// its winner is right until this happens.
    pub winner_moves_in_place: usize,
    /// How often each refusal was asked for, by the variant's name.
    pub refusals: BTreeMap<&'static str, usize>,
}

impl Census {
    /// Adds another run's counts.
    fn absorb(&mut self, other: &Self) {
        self.steps += other.steps;
        self.empty_batches += other.empty_batches;
        self.promotions += other.promotions;
        self.stale_promotions += other.stale_promotions;
        self.boundary_ties += other.boundary_ties;
        self.multi_matches += other.multi_matches;
        self.matches_appear += other.matches_appear;
        self.matches_vanish += other.matches_vanish;
        self.winner_moves_in_place += other.winner_moves_in_place;
        for (what, count) in &other.refusals {
            *self.refusals.entry(what).or_insert(0) += count;
        }
    }
}

/// The variant's name, for the refusal census.
fn named<K>(illegal: &Illegal<K>) -> &'static str {
    match illegal {
        Illegal::AlreadyHeld(_) => "AlreadyHeld",
        Illegal::NotHeld(_) => "NotHeld",
        Illegal::StaleOld(_) => "StaleOld",
        Illegal::CountBelowZero => "CountBelowZero",
        Illegal::EmptyDelta(_) => "EmptyDelta",
    }
}

/// How many of a collection's rows are under one join key.
fn under(side: &World, join: u8) -> usize {
    side.iter()
        .filter(|(key, row)| model::join_key(key, row) == join)
        .count()
}

/// Every join key any of these collections has a row under.
fn join_keys(sides: [&World; 4]) -> BTreeSet<u8> {
    sides
        .iter()
        .flat_map(|side| side.iter().map(|(key, row)| model::join_key(key, row)))
        .collect()
}

/// Which keys each group of a world holds.
fn members(world: &World) -> BTreeMap<Group, BTreeSet<Key>> {
    let mut out: BTreeMap<Group, BTreeSet<Key>> = BTreeMap::new();
    for (key, row) in world {
        out.entry(model::group_of(key, row))
            .or_default()
            .insert(*key);
    }
    out
}

/// The join states one step reached, read off the two worlds: a delta with
/// several matches on the other side, and a match count crossing zero
/// under a left row.
fn join_states(
    before: &World,
    after: &World,
    batch: &crate::delta::Batch<Key, Row>,
) -> (bool, bool, bool) {
    let (left_before, right_before) = (model::left_side(before), model::right_side(before));
    let (left_after, right_after) = (model::left_side(after), model::right_side(after));

    let mut multi = false;
    for delta in batch.iter() {
        let on_left = delta.key < model::JOIN_SPLIT;
        let (other_before, other_after) = if on_left {
            (&right_before, &right_after)
        } else {
            (&left_before, &left_after)
        };
        for row in delta.old.iter().chain(delta.new.iter()) {
            let join = model::join_key(&delta.key, row);
            multi |= under(other_before, join) >= 2 || under(other_after, join) >= 2;
        }
    }

    let (mut appear, mut vanish) = (false, false);
    for join in join_keys([&left_before, &right_before, &left_after, &right_after]) {
        if under(&left_before, join) == 0 && under(&left_after, join) == 0 {
            continue;
        }
        let (was, is) = (under(&right_before, join), under(&right_after, join));
        appear |= was == 0 && is > 0;
        vanish |= was > 0 && is == 0;
    }
    (multi, appear, vanish)
}

/// Whether a group's winner moved while its membership stood still. The
/// winners come from the model, which is the oracle's authority; no
/// operator is consulted.
fn winner_moved_in_place(before: &World, after: &World) -> bool {
    let at = model::WinnersUnder(model::By::Body);
    let (was, is) = (
        at.recompute(std::slice::from_ref(before)),
        at.recompute(std::slice::from_ref(after)),
    );
    let (before_members, after_members) = (members(before), members(after));
    before_members.iter().any(|(group, keys)| {
        after_members.get(group) == Some(keys) && was.get(group) != is.get(group)
    })
}

/// Whether the tie class of `slot` straddles rank `boundary`: some of its
/// rows sit below the boundary and some at or above it.
fn straddles(world: &World, slot: u8, boundary: usize) -> bool {
    let ranks: Vec<usize> = world
        .iter()
        .filter(|(_, row)| model::slot_of(row) == slot)
        .filter_map(|(key, _)| model::rank_in(world, *key))
        .collect();
    ranks.iter().any(|rank| *rank < boundary) && ranks.iter().any(|rank| *rank >= boundary)
}

/// The census of one history. It reads the worlds, never an operator.
pub fn count(h: &History) -> Census {
    let mut out = Census {
        steps: h.batches.len(),
        ..Census::default()
    };
    // Rows edited while their rank was past the window, still waiting to
    // be promoted.
    let mut edited_outside: BTreeSet<Key> = BTreeSet::new();

    for (i, batch) in h.batches.iter().enumerate() {
        let (before, after) = (&h.worlds[i], &h.worlds[i + 1]);
        out.empty_batches += usize::from(batch.is_empty());

        if let Some(bad) = h.bad[i].as_ref() {
            for refusal in [&bad.by_order, &bad.by_count] {
                if let Refusal::Raises(illegal) = refusal {
                    *out.refusals.entry(named(illegal)).or_insert(0) += 1;
                }
            }
        }

        // A row edited out of sight carries a mark until it is promoted.
        // An edit that lands with the row *inside* the window clears it:
        // whatever an index absorbed wrongly it has had the chance to put
        // right, and the promotion that follows publishes nothing stale.
        for delta in batch.iter() {
            if delta.old.is_none() || delta.new.is_none() {
                continue;
            }
            let inside_after = model::rank_in(after, delta.key)
                .is_some_and(|rank| model::window().contains(&rank));
            let outside_before =
                model::rank_in(before, delta.key).is_some_and(|rank| rank >= model::WINDOW_END);
            if inside_after {
                edited_outside.remove(&delta.key);
            } else if outside_before {
                edited_outside.insert(delta.key);
            }
        }

        // A promotion is a rank move of a row the previous world held
        // **unchanged**: the step publishes a row at a rank on screen
        // without being told anything about it. A stale-outside promotion
        // is one of those carrying an edit from an earlier step, which is
        // the only moment an absorbed-out-of-sight edit becomes visible.
        let mut promoted = false;
        let mut stale = false;
        for (key, row) in after {
            let Some(rank) = model::rank_in(after, *key) else {
                continue;
            };
            if !model::window().contains(&rank) {
                continue;
            }
            let outside_before =
                model::rank_in(before, *key).is_some_and(|rank| rank >= model::WINDOW_END);
            if !outside_before || before.get(key) != Some(row) {
                continue;
            }
            promoted = true;
            if edited_outside.remove(key) {
                stale = true;
            }
        }
        out.promotions += usize::from(promoted);
        out.stale_promotions += usize::from(stale);

        // A row that left keeps no mark.
        edited_outside.retain(|key| after.contains_key(key));

        let touched: BTreeSet<u8> = batch
            .iter()
            .flat_map(|delta| {
                delta
                    .old
                    .iter()
                    .chain(delta.new.iter())
                    .map(model::slot_of)
                    .collect::<Vec<_>>()
            })
            .collect();
        let straddled = touched.iter().any(|slot| {
            [model::WINDOW_START, model::WINDOW_END]
                .iter()
                .any(|boundary| {
                    straddles(before, *slot, *boundary) || straddles(after, *slot, *boundary)
                })
        });
        out.boundary_ties += usize::from(straddled);

        let (multi, appear, vanish) = join_states(before, after, batch);
        out.multi_matches += usize::from(multi);
        out.matches_appear += usize::from(appear);
        out.matches_vanish += usize::from(vanish);
        out.winner_moves_in_place += usize::from(winner_moved_in_place(before, after));
    }
    out
}

/// The census over many histories.
pub fn over(histories: &[History]) -> Census {
    let mut out = Census::default();
    for h in histories {
        out.absorb(&count(h));
    }
    out
}
