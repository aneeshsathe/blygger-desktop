//! The seeds a property runs at, and the line that runs a failure again.
//!
//! Every property in the oracle runs as one **campaign**: the fixed seeds
//! 1, 2 and 3, and then one random seed, each with a quarter of the case
//! budget. The fixed seeds mean every run, on every machine and in CI,
//! asks at least the same three quarters of the cases, so a law that went
//! red on a branch goes red on `main` too; the random seed keeps the
//! campaign looking somewhere new each time, which is what found the
//! window bug `PaceLayered::window` documents. A quarter each keeps the
//! campaign's cost what one run of the whole budget cost.
//!
//! A failure prints the seed it happened at and the line that runs that
//! seed alone:
//!
//! ```text
//! PROPTEST_RNG_SEED=<seed> cargo test -p blyg-ivm --locked <test path> -- --exact
//! ```
//!
//! With `PROPTEST_RNG_SEED` set, the campaign runs that seed and no other,
//! with the same quarter of the budget, so it generates exactly the cases
//! the failing leg did, in the same order (`campaign_tests` holds it to
//! that). proptest reads the variable itself, into
//! [`Config::rng_seed`](proptest::test_runner::Config), and this reads it
//! from there rather than from the environment a second time.
//!
//! Before this, the law campaigns were random-only with no persistence,
//! so a CI failure printed the shrunk input and no way to run it again.
//!
//! The path in the replay line is the test's own, and the campaign checks
//! it against the name libtest gives the thread it runs on: a campaign
//! whose name was copied from another test is refused on its first run,
//! rather than printing a replay line that runs something else.

use std::fmt::Debug;

use proptest::strategy::Strategy;
use proptest::test_runner::RngSeed;

/// The seeds every campaign runs, in this order, before its random one.
pub const FIXED: [u64; 3] = [1, 2, 3];

/// One property's campaign.
#[derive(Clone, Copy, Debug)]
pub struct Campaign {
    /// `module_path!()` at the test, for the replay line's path.
    pub module: &'static str,
    /// The test function's name.
    pub name: &'static str,
    /// The cases the whole campaign asks for; each seed asks a quarter.
    pub budget: u32,
    /// Whether the test is `#[ignore]`d, so that its replay line runs it.
    pub ignored: bool,
}

/// The seeds a campaign runs. Not written yet.
pub fn seeds(_forced: RngSeed, _random: impl FnOnce() -> u64) -> Vec<u64> {
    unimplemented!("the campaign is not written yet")
}

/// The line that runs one seed of one test again. Not written yet.
pub fn replay_line(_path: &str, _seed: u64, _ignored: bool) -> String {
    unimplemented!("the campaign is not written yet")
}

/// Runs a campaign. Not written yet.
pub fn run_with<S>(
    _campaign: &Campaign,
    _forced: RngSeed,
    _random: impl FnOnce() -> u64,
    _strategy: &S,
    _test: impl Fn(S::Value),
) where
    S: Strategy,
    S::Value: Debug,
{
    unimplemented!("the campaign is not written yet")
}
