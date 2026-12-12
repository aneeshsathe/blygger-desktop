//! Declared reach: a history built by hand for every state the census
//! counts and every refusal, which enters that state on every run.
//!
//! The census ([`census`](super::census)) is **measured** reach: it draws
//! histories from the generator at a fixed seed and sets a floor on how
//! often each state comes up. That says the generator is pointed the
//! right way, and nothing about any one run: a property run is a sample,
//! and a state reached a few hundred times in four thousand steps can be
//! missed by the run that matters. A constructed history is the other
//! half. It is written to enter one state, it is checked to enter it with
//! the census's own reading (`reach_tests` asserts each one), and it runs
//! under every law on every run (`fixed`), so no state the laws are for
//! depends on chance alone.
//!
//! The list is [`Reach`], walked from an exhaustive [`Reach::next`] and
//! held to [`REACHES`], for `FAULTS`'s reason: a variant nothing points at
//! would satisfy the match and never be built. [`Reach::counted`] reads
//! the census through an exhaustive destructure, so a state added to
//! [`Census`] does not compile until it is given a reach, and
//! [`Reach::of_illegal`] is exhaustive over [`Illegal`] for the refusals.
//!
//! Each history is the smallest one that enters its state. Small is the
//! point: a constructed history that reached its state by luck of being
//! large would be a measured reach again.

use crate::Illegal;

use super::History;
use super::census::{self, Census};
use super::domain::{self, BadKind};
use super::model::{Key, Row, World};

/// How many reaches [`Reach::all`] walks: eleven census states and five
/// refusals. A variant added to [`Reach`] and not spliced into
/// [`Reach::next`] fails [`Reach::all`] instead of going unbuilt.
pub const REACHES: usize = 16;

/// A state the census counts, or a refusal it counts being asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// An unchanged row past the window enters it.
    Promotion,
    /// A row edited while past the window enters it later.
    StalePromotion,
    /// A change lands in a tie class straddling a rank boundary.
    BoundaryTie,
    /// A batch that says nothing.
    EmptyBatch,
    /// A changed row matches two or more on the other side of a join.
    MultiMatch,
    /// A join key's match count goes from zero to more under a left row.
    MatchesAppear,
    /// A join key's match count goes to zero under a left row.
    MatchesVanish,
    /// A group's winner changes while its membership stands still.
    WinnerMovesInPlace,
    /// A held row's place in the incoming order changes.
    HeldRowWouldMove,
    /// One row identity is carried by two keys at once.
    DuplicateIdent,
    /// A tick lands on a collection holding a row of non-zero pace layer.
    LayeredTick,
    /// [`Illegal::AlreadyHeld`] is asked for.
    RefusesAlreadyHeld,
    /// [`Illegal::NotHeld`] is asked for.
    RefusesNotHeld,
    /// [`Illegal::StaleOld`] is asked for.
    RefusesStaleOld,
    /// [`Illegal::CountBelowZero`] is asked for.
    RefusesCountBelowZero,
    /// [`Illegal::EmptyDelta`] is asked for.
    RefusesEmptyDelta,
}

impl Reach {
    /// The next reach in the walk, or `None` after the last.
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Promotion => Some(Self::StalePromotion),
            Self::StalePromotion => Some(Self::BoundaryTie),
            Self::BoundaryTie => Some(Self::EmptyBatch),
            Self::EmptyBatch => Some(Self::MultiMatch),
            Self::MultiMatch => Some(Self::MatchesAppear),
            Self::MatchesAppear => Some(Self::MatchesVanish),
            Self::MatchesVanish => Some(Self::WinnerMovesInPlace),
            Self::WinnerMovesInPlace => Some(Self::HeldRowWouldMove),
            Self::HeldRowWouldMove => Some(Self::DuplicateIdent),
            Self::DuplicateIdent => Some(Self::LayeredTick),
            Self::LayeredTick => Some(Self::RefusesAlreadyHeld),
            Self::RefusesAlreadyHeld => Some(Self::RefusesNotHeld),
            Self::RefusesNotHeld => Some(Self::RefusesStaleOld),
            Self::RefusesStaleOld => Some(Self::RefusesCountBelowZero),
            Self::RefusesCountBelowZero => Some(Self::RefusesEmptyDelta),
            Self::RefusesEmptyDelta => None,
        }
    }

    /// Every reach, walked from the chain.
    pub fn all() -> Vec<Self> {
        let mut out = vec![Self::Promotion];
        while let Some(next) = out[out.len() - 1].next() {
            out.push(next);
        }
        assert_eq!(
            out.len(),
            REACHES,
            "a state was added to Reach but nothing in next() points at it"
        );
        out
    }

    /// The refusal this reach asks for, or `None` for a census state.
    pub fn illegal(self) -> Option<Illegal<Key>> {
        match self {
            Self::RefusesAlreadyHeld => Some(Illegal::AlreadyHeld(0)),
            Self::RefusesNotHeld => Some(Illegal::NotHeld(0)),
            Self::RefusesStaleOld => Some(Illegal::StaleOld(0)),
            Self::RefusesCountBelowZero => Some(Illegal::CountBelowZero),
            Self::RefusesEmptyDelta => Some(Illegal::EmptyDelta(0)),
            _ => None,
        }
    }

    /// The reach that asks for a refusal. Exhaustive over [`Illegal`], so
    /// a variant added there does not compile until it has a reach.
    pub fn of_illegal(illegal: &Illegal<Key>) -> Self {
        match illegal {
            Illegal::AlreadyHeld(_) => Self::RefusesAlreadyHeld,
            Illegal::NotHeld(_) => Self::RefusesNotHeld,
            Illegal::StaleOld(_) => Self::RefusesStaleOld,
            Illegal::CountBelowZero => Self::RefusesCountBelowZero,
            Illegal::EmptyDelta(_) => Self::RefusesEmptyDelta,
        }
    }

    /// How often the census counted this state in `got`.
    pub fn counted(self, got: &Census) -> usize {
        // Every field, by name: a state added to the census is a compile
        // error here until it is read, and so until it has a reach.
        let Census {
            steps: _,
            empty_batches,
            promotions,
            stale_promotions,
            boundary_ties,
            multi_matches,
            matches_appear,
            matches_vanish,
            winner_moves_in_place,
            held_rows_that_would_move,
            duplicate_idents,
            layered_ticks,
            refusals,
        } = got;
        match self {
            Self::Promotion => *promotions,
            Self::StalePromotion => *stale_promotions,
            Self::BoundaryTie => *boundary_ties,
            Self::EmptyBatch => *empty_batches,
            Self::MultiMatch => *multi_matches,
            Self::MatchesAppear => *matches_appear,
            Self::MatchesVanish => *matches_vanish,
            Self::WinnerMovesInPlace => *winner_moves_in_place,
            Self::HeldRowWouldMove => *held_rows_that_would_move,
            Self::DuplicateIdent => *duplicate_idents,
            Self::LayeredTick => *layered_ticks,
            Self::RefusesAlreadyHeld
            | Self::RefusesNotHeld
            | Self::RefusesStaleOld
            | Self::RefusesCountBelowZero
            | Self::RefusesEmptyDelta => {
                let illegal = self.illegal().expect("a refusal reach names its refusal");
                refusals.get(census::named(&illegal)).copied().unwrap_or(0)
            }
        }
    }

    /// The history built to reach this state.
    ///
    /// Ranks are the model's: by slot, then by key. The window is ranks
    /// 2 to 4, keys below 7 are a join's left side, a group is a slot, a
    /// winner has the greatest `(body, key)`, an identity is a key modulo
    /// ten and a pace layer is a slot (see [`model`](super::model)).
    pub fn history(self) -> History {
        // Six rows in one tie class: keys 0 to 5 at ranks 0 to 5, so key 5
        // sits one past the window.
        let six = || world(&(0..6).map(|key| (key, row(0, 0))).collect::<Vec<_>>());
        let worlds = match self {
            // Key 0 leaves, and key 5 — untouched — moves up into rank 4.
            Self::Promotion => {
                let mut after = six();
                after.remove(&0);
                vec![six(), after]
            }
            // Key 5 is edited at rank 5, out of sight; a step later key 0
            // leaves and key 5 is promoted carrying that edit.
            Self::StalePromotion => {
                let mut edited = six();
                edited.insert(5, row(0, 1));
                let mut after = edited.clone();
                after.remove(&0);
                vec![six(), edited, after]
            }
            // Four rows tie at slot 0 across ranks 0 to 3, so the class
            // straddles the window's first rank, and one of them changes.
            Self::BoundaryTie => {
                let before = world(&[
                    (0, row(0, 0)),
                    (1, row(0, 0)),
                    (2, row(0, 0)),
                    (3, row(0, 0)),
                ]);
                let mut after = before.clone();
                after.insert(1, row(0, 1));
                vec![before, after]
            }
            // The same world twice: the step between says nothing.
            Self::EmptyBatch => vec![world(&[(0, row(0, 0))]), world(&[(0, row(0, 0))])],
            // Two right rows (keys 7 and 8) under join key 0, and a left
            // row arrives under it.
            Self::MultiMatch => {
                let before = world(&[(7, row(0, 0)), (8, row(0, 0))]);
                let mut after = before.clone();
                after.insert(0, row(0, 0));
                vec![before, after]
            }
            // A left row under join key 0, and its first right match
            // arrives.
            Self::MatchesAppear => vec![
                world(&[(0, row(0, 0))]),
                world(&[(0, row(0, 0)), (7, row(0, 0))]),
            ],
            // The same, the other way round: the only match leaves.
            Self::MatchesVanish => vec![
                world(&[(0, row(0, 0)), (7, row(0, 0))]),
                world(&[(0, row(0, 0))]),
            ],
            // Group 0 holds keys 0 and 1, and key 0 wins on body. Key 1 is
            // edited past it: the same members, a different winner.
            Self::WinnerMovesInPlace => vec![
                world(&[(0, row(0, 1)), (1, row(0, 0))]),
                world(&[(0, row(0, 1)), (1, row(0, 2))]),
            ],
            // Keys 0 and 1 tie at slot 1; key 0 moves to slot 2 and so
            // below key 1, while both are held.
            Self::HeldRowWouldMove => vec![
                world(&[(0, row(1, 0)), (1, row(1, 0))]),
                world(&[(0, row(2, 0)), (1, row(1, 0))]),
            ],
            // Keys 0 and 10 carry one identity.
            Self::DuplicateIdent => vec![world(&[(0, row(0, 0)), (10, row(1, 1))])],
            // A row of layer 1 is held when a row arrives.
            Self::LayeredTick => vec![
                world(&[(0, row(1, 0))]),
                world(&[(0, row(1, 0)), (1, row(0, 0))]),
            ],
            Self::RefusesAlreadyHeld => {
                return refusal_after(world(&[(0, row(0, 0))]), BadKind::AlreadyHeld);
            }
            Self::RefusesNotHeld => {
                return refusal_after(world(&[(0, row(0, 0))]), BadKind::NotHeld);
            }
            Self::RefusesStaleOld => {
                return refusal_after(world(&[(0, row(0, 0))]), BadKind::StaleOld);
            }
            Self::RefusesCountBelowZero => {
                return refusal_after(world(&[(0, row(0, 0))]), BadKind::CountUnder);
            }
            Self::RefusesEmptyDelta => {
                return refusal_after(world(&[(0, row(0, 0))]), BadKind::EmptyDelta);
            }
        };
        domain::from_worlds(worlds, Vec::new(), Vec::new())
    }
}

/// Whether `h` reaches `reach`, read by the census and nothing else: a
/// reach is only declared once the census agrees it is one.
pub fn reaches(reach: Reach, h: &History) -> Result<(), String> {
    let got = census::count(h);
    if reach.counted(&got) > 0 {
        Ok(())
    } else {
        Err(format!(
            "{reach:?}: the history built for it never reaches it ({} steps, census {got:?})",
            got.steps
        ))
    }
}

/// A history in which nothing ever happens: every batch is empty. It
/// reaches the empty batch and nothing else, which is what the reach
/// check's own test needs.
pub fn nothing() -> History {
    domain::from_worlds(vec![World::new()], Vec::new(), Vec::new())
}

/// A live row.
fn row(slot: u8, body: u8) -> Row {
    Row {
        slot,
        body,
        live: true,
    }
}

/// A world of `rows`.
fn world(rows: &[(Key, Row)]) -> World {
    rows.iter().copied().collect()
}

/// `w` arriving, then `kind` offered against it before it departs.
fn refusal_after(w: World, kind: BadKind) -> History {
    domain::from_worlds(vec![w], Vec::new(), vec![None, Some(kind)])
}
