section: Development

- **Timing reports run one at a time.** CI's `timing` job ran every report
  in a test binary at once (four in blyg-core's perf target, six in
  blyg-app), so each report timed the others: over 29 runs every measure
  spread 2.4x to 5.6x, the measures moved together, and four of them
  overran, the worst in 10 of those runs. `scripts/check.sh timing` now
  passes `--test-threads=1`, and `crates/blyg-core/tests/it/timing_scan.rs`
  keeps it there, holding on what the command does rather than on the label
  above it. The first serialised job overran one budget, by 0.3%.
- **A repeatable report step is read against its fastest run.**
  `blyg_core::wait::Budget::fastest` runs a step three times and takes the
  quickest, so one descheduled run no longer fails a report: the store's
  reads, an unchanged merge, the cached changelogs, a row's facts, the
  neighbourhood map, the unread count and the sources pane go through it.
  Every budgeted figure is now printed in one format, the fastest-of lines
  with the runs they chose from.
- **Opening a post is budgeted on work, not waiting.** The reading screen's
  report measures the time its thread spent awake rather than the wall
  clock it spent waiting on the thread that writes the read mark — the
  pauses a wait makes are a fixed cost of waiting, and budgeting them made
  this the report that overran most often.
