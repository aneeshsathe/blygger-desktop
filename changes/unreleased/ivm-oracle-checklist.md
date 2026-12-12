section: Development

- **IVM oracle: fixed seeds, a replay line, and a declared reach for every
  state.** Each property in `crates/blyg-ivm/src/tests/oracle/` now runs as
  a campaign (`oracle/campaign.rs`): seeds 1, 2 and 3 and one random seed, a
  quarter of the budget each. A failure prints
  `PROPTEST_RNG_SEED=<seed> cargo test -p blyg-ivm --locked <path> -- --exact`,
  which runs that seed alone. Every state the census counts and every
  refusal has a history built to enter it (`oracle/reach.rs`), checked by
  the census, and the laws run over these and the other hand-written
  histories (`oracle/fixed.rs`) on every run. The oracle files now hold laws
  only: fifteen example tests moved to `ops_tests.rs` and
  `history_tests.rs`. Each law names the doc comment that is its authority
  and what it does not check.
