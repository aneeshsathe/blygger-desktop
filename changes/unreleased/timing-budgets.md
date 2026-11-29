section: Development

- **Timing reports run one at a time, and are read against the runner's
  speed.** CI's `timing` job ran every report in a test binary at once
  (four in blyg-core's perf target, six in blyg-app), so each report timed
  the others: over 29 runs every measure spread 2.4x to 5.6x and the
  measures moved together. `scripts/check.sh timing` now passes
  `--test-threads=1`, and `crates/blyg-core/tests/it/timing_scan.rs` keeps
  it there. `blyg_core::wait::Budget` takes the machine off what is left: a
  fixed calibration workload gives a runner-speed factor, which a figure is
  divided by before it is compared, and every line prints what the figure
  would be at the baseline's speed. The factor is the machine's and never
  the code's, and is clamped to between 1 and 4, so it widens a budget for
  a slow runner but cannot absorb a slowdown in Burrow.
- **A repeatable report step is read against its fastest run.**
  `Budget::fastest` runs a step three times and takes the quickest, so one
  descheduled run no longer fails a report: the store's reads, an unchanged
  merge, the cached changelogs, a row's facts and the neighbourhood map go
  through it. Opening a post on the reading screen is budgeted on the time
  its thread spent awake rather than the wall clock it spent waiting on the
  thread that writes the read mark — the report that overran most often.
