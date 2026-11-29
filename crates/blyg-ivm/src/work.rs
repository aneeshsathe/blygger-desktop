//! What a step cost, which is how a test tells an incremental operator from
//! a convincing one.
//!
//! An operator that rescans everything it holds on every step still gives
//! the right answer, so the law (`step(d) == diff(f(s), f(s + d))`) cannot
//! catch it: being right and being cheap are two claims, and the law
//! settles only the first. The second is checked by counting, not by timing
//! — CLAUDE.md: tests guarding an algorithm count work — because a count
//! reads the same on a loaded machine as on an idle one, and names a bound
//! an operator's doc comment can state exactly.
//!
//! There are two counts here, and the difference between them matters.
//!
//! - [`Work`] is what an **operator says about itself**. It is useful, and
//!   it is not evidence: an operator that reported one row touched while
//!   `clone()`, `retain` or `iter().nth(k)` walked its whole state would
//!   read as cheap, and nothing in the figure could say otherwise.
//! - [`Counted`] counts **from inside the element**. Its `Ord::cmp`,
//!   `PartialEq::eq` and `Clone::clone` bump a shared [`Tally`], so what is
//!   measured is what the data structures actually did, whatever the
//!   operator believes. A test that cares whether a step is cheap uses
//!   this.
//!
//! [`Counted`] sees comparisons and clones. It does not see bytes moved: a
//! `Vec::insert` shifts its tail with a `memmove`, which neither compares
//! nor clones anything. An operator holding a sorted `Vec`
//! ([`crate::ops::Ordered`]) therefore shows `O(log n)` comparisons on a
//! step whose element moves are `O(n)`, and its doc comment says so rather
//! than letting the count imply otherwise.

/// Rows an operator says it touched on the steps it has taken.
///
/// One unit per row read or written, counted by the operator itself: an
/// operator's doc comment says what its own step counts, and a step that
/// looks at the whole state it holds must show that here rather than
/// quietly leave it out. The figure only grows, so a test reads it before
/// and after a step and takes the difference.
///
/// It is the operator's own account of itself. For a measurement that does
/// not depend on the operator being honest, use [`Counted`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work(u64);

impl Work {
    /// The rows touched so far.
    pub fn rows(self) -> u64 {
        self.0
    }

    /// Counts `rows` more. It saturates rather than wrapping: a count that
    /// overflowed would read as a cheap step, which is the one reading a
    /// test must never get wrong.
    pub fn touch(&mut self, rows: u64) {
        self.0 = self.0.saturating_add(rows);
    }
}

#[cfg(test)]
pub use counted::{Counted, Tally};

#[cfg(test)]
mod counted {
    //! An element that counts what is done to it.
    //!
    //! Single-threaded on purpose (`Cell` behind an `Rc`): a test drives one
    //! operator and reads the tally, and making the counter atomic would
    //! only hide which thread did the work.

    use std::cell::Cell;
    use std::cmp::Ordering;
    use std::fmt;
    use std::rc::Rc;

    /// What the elements of one test's structures did.
    #[derive(Debug, Default)]
    pub struct Tally {
        compares: Cell<u64>,
        clones: Cell<u64>,
    }

    impl Tally {
        /// A fresh tally, shared by every element made from it.
        pub fn new() -> Rc<Self> {
            Rc::new(Self::default())
        }

        /// How many times two elements were compared (`cmp`, `eq` or
        /// `partial_cmp`).
        pub fn compares(&self) -> u64 {
            self.compares.get()
        }

        /// How many elements were cloned.
        pub fn clones(&self) -> u64 {
            self.clones.get()
        }

        /// Back to zero, so a test can measure one step rather than a
        /// history.
        pub fn reset(&self) {
            self.compares.set(0);
            self.clones.set(0);
        }
    }

    /// A value that bumps a [`Tally`] whenever it is compared or cloned.
    ///
    /// It is the key or the sort key of the structure under test, so the
    /// count is of what `BTreeMap`, `BTreeSet` and `Vec::binary_search`
    /// really did — not of what the operator claims.
    pub struct Counted<T> {
        /// The value itself, so a test can read what it wrapped.
        pub value: T,
        tally: Rc<Tally>,
    }

    impl<T> Counted<T> {
        /// Wraps `value`, counting into `tally`. Building one is not
        /// counted; only comparing and cloning are.
        pub fn new(value: T, tally: &Rc<Tally>) -> Self {
            Self {
                value,
                tally: Rc::clone(tally),
            }
        }
    }

    impl<T: Clone> Clone for Counted<T> {
        fn clone(&self) -> Self {
            self.tally.clones.set(self.tally.clones.get() + 1);
            Self {
                value: self.value.clone(),
                tally: Rc::clone(&self.tally),
            }
        }
    }

    impl<T: PartialEq> PartialEq for Counted<T> {
        fn eq(&self, other: &Self) -> bool {
            self.tally.compares.set(self.tally.compares.get() + 1);
            self.value == other.value
        }
    }

    impl<T: Eq> Eq for Counted<T> {}

    impl<T: Ord> Ord for Counted<T> {
        fn cmp(&self, other: &Self) -> Ordering {
            self.tally.compares.set(self.tally.compares.get() + 1);
            self.value.cmp(&other.value)
        }
    }

    impl<T: Ord> PartialOrd for Counted<T> {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    impl<T: fmt::Debug> fmt::Debug for Counted<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            self.value.fmt(f)
        }
    }
}
