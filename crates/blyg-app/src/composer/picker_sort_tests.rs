//! --- picker sort --- The `[[` picker's newest/oldest choice survives a
//! restart: it is kept in `state.json` (`pick_sort`) on this device.
//!
//! # The law
//!
//! **The last choice is the one that comes back, and nothing else
//! moves.** For every history of choices made (each one written as the
//! picker writes it), a fresh start reads the last one (newest with none),
//! and every other field `state.json` held before is as it was.
//!
//! Fixed seeds and one fresh seed per run; a failure prints the replay
//! line. A mutant that forgets the choice is shown failing it.

use blyg_core::PickSort;
use blyg_core::state::AppState;
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestRng, TestRunner};

use super::{remember_sort, remembered_sort};

#[test]
fn oldest_first_comes_back_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(remembered_sort(Some(dir.path())), PickSort::Newest);
    remember_sort(Some(dir.path()), PickSort::Oldest);
    assert_eq!(remembered_sort(Some(dir.path())), PickSort::Oldest);
    let raw = std::fs::read_to_string(dir.path().join("state.json")).unwrap();
    assert!(raw.contains("\"pick_sort\": \"oldest\""), "{raw}");
    remember_sort(Some(dir.path()), PickSort::Newest);
    assert_eq!(remembered_sort(Some(dir.path())), PickSort::Newest);
    // No data dir (the sample data): nothing kept, newest.
    remember_sort(None, PickSort::Oldest);
    assert_eq!(remembered_sort(None), PickSort::Newest);
}

// ------------------------------------------------------------ the law

const FIXED_SEEDS: &[u64] = &[1, 2, 3, 0x0078_0009];

fn fresh_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(7)
}

fn runner(seed: u64) -> TestRunner {
    let mut bytes = [0u8; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    TestRunner::new_with_rng(
        Config {
            cases: 64,
            failure_persistence: None,
            ..Config::default()
        },
        TestRng::from_seed(RngAlgorithm::ChaCha, &bytes),
    )
}

type Remember = fn(Option<&std::path::Path>, PickSort);

fn law(remember: Remember, seed: u64) -> Result<(), String> {
    let history = (
        proptest::collection::vec(
            prop_oneof![Just(PickSort::Newest), Just(PickSort::Oldest)],
            0..6,
        ),
        any::<bool>(),
        proptest::option::of("[a-z]{1,8}"),
    );
    runner(seed)
        .run(&history, |(choices, launched, view)| {
            let dir = tempfile::tempdir().map_err(|e| TestCaseError::fail(e.to_string()))?;
            let before = AppState {
                launched_before: launched,
                view: view.clone(),
                ..AppState::default()
            };
            before
                .save(dir.path())
                .map_err(|e| TestCaseError::fail(e.to_string()))?;
            for c in &choices {
                remember(Some(dir.path()), *c);
            }
            let want = choices.last().copied().unwrap_or_default();
            let got = remembered_sort(Some(dir.path()));
            if got != want {
                return Err(TestCaseError::fail(format!(
                    "chose {choices:?}; a restart reads {got:?}"
                )));
            }
            let after = AppState::load(dir.path());
            if (after.launched_before, after.view) != (launched, view) {
                return Err(TestCaseError::fail("another state.json field moved"));
            }
            Ok(())
        })
        .map_err(|e| e.to_string())
}

#[test]
fn law_the_last_choice_comes_back() {
    let fresh = fresh_seed();
    for &seed in FIXED_SEEDS.iter().chain([fresh].iter()) {
        if let Err(e) = law(remember_sort, seed) {
            panic!(
                "law “the last choice comes back” broke with seed {seed:#x}: {e}\n\
                 replay: add {seed:#x} to FIXED_SEEDS in crates/blyg-app/src/composer/picker_sort_tests.rs"
            );
        }
    }
}

/// The law bites: a picker that never writes the choice fails it.
#[test]
fn law_rejects_a_picker_that_forgets() {
    let forget: Remember = |_, _| {};
    assert!(FIXED_SEEDS.iter().any(|&s| law(forget, s).is_err()));
}
