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
use std::hash::{BuildHasher, RandomState};

use proptest::strategy::Strategy;
use proptest::test_runner::{Config, RngSeed, TestError, TestRunner};

/// The seeds every campaign runs, in this order, before its random one.
pub const FIXED: [u64; 3] = [1, 2, 3];

/// How many legs a campaign has: the fixed seeds and one random one. The
/// budget is split evenly between them.
const LEGS: u32 = FIXED.len() as u32 + 1;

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

impl Campaign {
    /// A campaign at proptest's default case count (256, or
    /// `PROPTEST_CASES`), which is what the `proptest!` blocks it replaced
    /// ran.
    pub fn default_budget(module: &'static str, name: &'static str) -> Self {
        Self {
            module,
            name,
            budget: Config::default().cases,
            ignored: false,
        }
    }

    /// The test's path as libtest names it: the module path without the
    /// crate, then the function.
    pub fn path(&self) -> String {
        let module = self
            .module
            .split_once("::")
            .map_or("", |(_crate, rest)| rest);
        if module.is_empty() {
            self.name.to_string()
        } else {
            format!("{module}::{}", self.name)
        }
    }

    /// The cases each seed runs.
    fn cases_per_seed(&self) -> u32 {
        (self.budget / LEGS).max(1)
    }
}

/// The seeds a campaign runs: the one forced, or the fixed three and a
/// random one.
pub fn seeds(forced: RngSeed, random: impl FnOnce() -> u64) -> Vec<u64> {
    match forced {
        RngSeed::Fixed(seed) => vec![seed],
        RngSeed::Random => {
            let mut out = FIXED.to_vec();
            out.push(random());
            out
        }
    }
}

/// The line that runs one seed of one test again.
pub fn replay_line(path: &str, seed: u64, ignored: bool) -> String {
    let ignored = if ignored { " --ignored" } else { "" };
    format!("PROPTEST_RNG_SEED={seed} cargo test -p blyg-ivm --locked {path} -- --exact{ignored}")
}

/// A seed nobody chose: the standard library's per-process hash keys,
/// which is randomness the crate already has without a dependency.
fn random_seed() -> u64 {
    RandomState::new().hash_one(FIXED)
}

/// Runs `test` over `strategy` as a campaign, with the seed proptest's
/// configuration names (`PROPTEST_RNG_SEED`) or the fixed three and a
/// random one.
pub fn run<S>(campaign: &Campaign, strategy: &S, test: impl Fn(S::Value))
where
    S: Strategy,
    S::Value: Debug,
{
    run_with(
        campaign,
        Config::default().rng_seed,
        random_seed,
        strategy,
        test,
    );
}

/// [`run`], with the forced seed and the random one handed in, so that
/// the campaign's own tests can say what it does.
pub fn run_with<S>(
    campaign: &Campaign,
    forced: RngSeed,
    random: impl FnOnce() -> u64,
    strategy: &S,
    test: impl Fn(S::Value),
) where
    S: Strategy,
    S::Value: Debug,
{
    let path = campaign.path();
    // libtest names each test's thread after the test. A name that is
    // not a test path (a test run on the main thread) checks nothing.
    if let Some(running) = std::thread::current().name()
        && running.contains("::")
    {
        assert_eq!(
            running, path,
            "this campaign names another test ({path}), so its replay line would run that \
             one: name it after the test it is in"
        );
    }

    for seed in seeds(forced, random) {
        let leg = match forced {
            RngSeed::Fixed(_) => "the seed PROPTEST_RNG_SEED names",
            RngSeed::Random if FIXED.contains(&seed) => "a fixed seed",
            RngSeed::Random => "the random seed",
        };
        let config = Config {
            cases: campaign.cases_per_seed(),
            rng_seed: RngSeed::Fixed(seed),
            failure_persistence: None,
            ..Config::default()
        };
        let line = replay_line(&path, seed, campaign.ignored);
        match TestRunner::new(config).run(strategy, |value| {
            test(value);
            Ok(())
        }) {
            Ok(()) => {}
            Err(TestError::Fail(why, value)) => panic!(
                "{path} failed at seed {seed} ({leg}): {}\n\
                 minimal failing input: {value:?}\n\
                 run it again: {line}",
                why.message()
            ),
            Err(TestError::Abort(why)) => panic!(
                "{path} aborted at seed {seed} ({leg}): {}\nrun it again: {line}",
                why.message()
            ),
        }
    }
}
