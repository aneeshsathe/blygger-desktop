section: Development

- **Checks: the release-profile test build has no warnings.** The timing
  job builds the tests in release, where `debug_assertions` is off, and
  eleven helpers only debug-only tests use (in `a11y_tests.rs`,
  `reading/ax_sent.rs` and `lineage_strip.rs`) were dead code there. Each is
  now gated as its users are, and `scripts/check.sh clippy-release` (clippy
  with `-D warnings` in the release profile, in the default run and in CI's
  blocking `clippy-release` job) fails on a new one, where the non-blocking
  timing job's log was the only place it showed.
