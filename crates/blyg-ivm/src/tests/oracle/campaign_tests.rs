//! Testing the campaign: the seeds it runs, and the line a failure prints.
//!
//! [`campaign`](super::campaign) is what every property run in the oracle
//! goes through, so a campaign that ran one seed four times, or printed a
//! replay line naming the wrong test, would make every law's failure
//! unreproducible without any law noticing. These say what it does, and
//! each fails against a campaign that does it differently.

use std::cell::RefCell;
use std::panic::{self, AssertUnwindSafe};

use proptest::test_runner::RngSeed;

use super::campaign::{self, Campaign};

/// A campaign named after the test running it, which is what the path
/// check in [`campaign::run_with`] wants.
fn named(name: &'static str, budget: u32) -> Campaign {
    Campaign {
        module: module_path!(),
        name,
        budget,
        ignored: false,
    }
}

/// What a campaign that panicked said, as text.
fn panic_text(run: impl FnOnce()) -> String {
    let payload = panic::catch_unwind(AssertUnwindSafe(run)).expect_err("the campaign must fail");
    match payload.downcast::<String>() {
        Ok(text) => *text,
        Err(payload) => payload
            .downcast::<&str>()
            .map(|text| (*text).to_string())
            .unwrap_or_else(|_| "a panic that is not text".to_string()),
    }
}

/// Three fixed seeds and one random one; and with a seed forced, that seed
/// alone.
#[test]
fn a_campaign_runs_three_fixed_seeds_and_one_random_one() {
    assert_eq!(campaign::seeds(RngSeed::Random, || 99), vec![1, 2, 3, 99]);
    assert_eq!(
        campaign::seeds(RngSeed::Fixed(42), || unreachable!(
            "no random seed is drawn"
        )),
        vec![42],
        "a forced seed is the only one run"
    );
}

/// Each seed runs a quarter of the budget, so the campaign costs what one
/// run of the whole budget did; a forced seed runs the quarter it ran in
/// the campaign, which is all a replay needs.
#[test]
fn each_seed_runs_a_quarter_of_the_budget() {
    let c = named("each_seed_runs_a_quarter_of_the_budget", 256);
    let cases = RefCell::new(0);
    campaign::run_with(
        &c,
        RngSeed::Random,
        || 99,
        &(0u32..1000),
        |_| {
            *cases.borrow_mut() += 1;
        },
    );
    assert_eq!(*cases.borrow(), 256, "four seeds of 64");

    *cases.borrow_mut() = 0;
    campaign::run_with(
        &c,
        RngSeed::Fixed(2),
        || unreachable!(),
        &(0u32..1000),
        |_| {
            *cases.borrow_mut() += 1;
        },
    );
    assert_eq!(*cases.borrow(), 64, "one seed of 64");
}

/// A failure names the seed it happened at and prints the line that runs
/// that seed again, for this test and nothing else.
#[test]
fn a_failure_names_its_seed_and_the_line_that_replays_it() {
    let c = named("a_failure_names_its_seed_and_the_line_that_replays_it", 256);
    let text = panic_text(|| {
        campaign::run_with(
            &c,
            RngSeed::Random,
            || 99,
            &(0u32..1000),
            |x| {
                assert!(x < 500, "{x} is too large");
            },
        );
    });
    assert!(text.contains("at seed 1"), "the first fixed seed: {text}");
    assert!(
        text.contains(
            "PROPTEST_RNG_SEED=1 cargo test -p blyg-ivm --locked \
             oracle::campaign_tests::a_failure_names_its_seed_and_the_line_that_replays_it \
             -- --exact"
        ),
        "the replay line: {text}"
    );
    assert!(
        text.contains("minimal failing input: 500"),
        "proptest's shrunk input: {text}"
    );
}

/// An ignored campaign's replay line says `--ignored`, or it would run
/// nothing at all.
#[test]
fn an_ignored_campaigns_replay_line_says_so() {
    assert_eq!(
        campaign::replay_line("oracle::law_tests::law_long_histories", 7, true),
        "PROPTEST_RNG_SEED=7 cargo test -p blyg-ivm --locked \
         oracle::law_tests::law_long_histories -- --exact --ignored"
    );
    assert_eq!(
        campaign::replay_line("oracle::law_tests::law_long_histories", 7, false),
        "PROPTEST_RNG_SEED=7 cargo test -p blyg-ivm --locked \
         oracle::law_tests::law_long_histories -- --exact"
    );
}

/// The replay runs exactly the cases the failing seed ran in the
/// campaign: the same values, in the same order. Without this a replay
/// line is a guess that happens to fail.
#[test]
fn a_replay_runs_the_cases_its_seed_ran_in_the_campaign() {
    let c = named("a_replay_runs_the_cases_its_seed_ran_in_the_campaign", 40);
    let seen = RefCell::new(Vec::new());
    campaign::run_with(
        &c,
        RngSeed::Random,
        || 99,
        &(0u32..1_000_000),
        |x| {
            seen.borrow_mut().push(x);
        },
    );
    let whole = seen.take();
    assert_eq!(whole.len(), 40);

    for (leg, seed) in campaign::FIXED.into_iter().enumerate() {
        campaign::run_with(
            &c,
            RngSeed::Fixed(seed),
            || unreachable!(),
            &(0u32..1_000_000),
            |x| seen.borrow_mut().push(x),
        );
        assert_eq!(
            seen.take(),
            whole[leg * 10..(leg + 1) * 10],
            "seed {seed} replays the tenth of the campaign it ran"
        );
    }
}

/// A campaign whose name is not the test running it is refused, because
/// its replay line would run some other test, or none.
#[test]
fn a_campaign_named_for_another_test_is_refused() {
    let c = named("law_every_operator_holds_on_a_history_of_small_edits", 4);
    let text = panic_text(|| {
        campaign::run_with(&c, RngSeed::Random, || 99, &(0u32..10), |_| {});
    });
    assert!(
        text.contains("names another test"),
        "the campaign must refuse to run under a wrong name: {text}"
    );
}
