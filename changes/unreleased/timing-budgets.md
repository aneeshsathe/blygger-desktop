section: Development

- **Timing reports run one at a time.** CI's `timing` job ran every report
  in a test binary at once (four in blyg-core's perf target, six in
  blyg-app), so each report timed the others: over 29 runs every measure
  spread 2.4x to 5.6x, the measures moved together, and four of them
  overran, the worst in 10 of those runs. `scripts/check.sh timing` now
  passes `--test-threads=1`, and `crates/blyg-core/tests/it/timing_scan.rs`
  keeps it there, holding on what the command does rather than on the label
  above it. The first serialised job overran one budget, by 0.3%.
- **A report step whose runs are samples of one quantity is read against
  its fastest run.** `blyg_core::wait::Budget::fastest` runs a step three
  times and takes the quickest, so one descheduled run no longer fails a
  report: an unchanged merge, a row's facts, the neighbourhood map and the
  sources pane go through it. A step that leaves something behind for the
  next run to find is timed once instead, a cache inside what it calls
  included — every `Store::reading()` here fills one, and after a write
  only the first call does the refresh its label names. A fastest-of line
  prints the runs it chose from and says so when they fall rather than
  sitting together, which is what tells the two apart.
- **Opening a post is budgeted at 230 ms.** Its awake time varies about 2x
  between runs, more than anything else in its report, because the poll
  rounds it needs depend on how soon the thread writing the read mark is
  scheduled; the budget is 1.5x the worst of three serialised figures.
- **The reorder report no longer re-times the quadratic scan it replaced.**
  That cost 7.8 s of every timing run to re-prove a settled fact; that the
  two agree is `keep_order_matches_the_pairwise_scan`, which runs in the
  blocking job on every pull request.
- **Opening a post is budgeted on work, not waiting.** The reading screen's
  report measures the time its thread spent awake rather than the wall
  clock it spent waiting on the thread that writes the read mark — the
  pauses a wait makes are a fixed cost of waiting, and budgeting them made
  this the report that overran most often.
