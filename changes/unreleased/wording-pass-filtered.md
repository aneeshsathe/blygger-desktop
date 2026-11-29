section: Development

- **CI's Windows-wording pass runs the tests Windows never runs, and those
  only.** It ran blyg-app's whole suite a second time with every UI string
  spelled as Windows shows it: 1302 tests, 220s, the same 220s the `check`
  job had just spent on them. A test that runs on both platforms already gets
  Windows' wording from the `windows` job, which runs the same `cargo test`
  natively, beside the macOS job and minutes earlier; what only this pass can
  read is the Windows spelling of a test Windows never runs — the updater's
  notices, whose tests drive `ditto` and `codesign`. There are 30 of those, so
  the pass now names them on its command line (3.2s locally against 66.6s for
  the whole suite) and `crates/blyg-core/tests/it/wording_scan.rs` walks
  blyg-app's module tree for `#[cfg]`s macOS keeps and Windows drops and fails
  when one of them isn't named. The keymap tests Windows doesn't compile moved
  into `keymap::mac_only` so the pass covers new ones with no command to edit.
- **The cache-prune job no longer waits for the timing reports.** It reads
  nothing they produce, and it can't delete a cache that isn't saved yet, so
  waiting only moved the prune seven minutes later — into the window where a
  lockfile change has two generations of caches alive at once. Shortening
  that window is the whole of the change. How near the peak comes to
  GitHub's 10 GB is deliberately not claimed here: one generation measures
  6.12 GB today, the second generation's sizes are not measured yet, and
  whether the documented limit is decimal or binary moves the answer by
  more than the margin it is being compared against. What is measured is
  the eviction order — LRU by last access, and the two release caches are
  the least recently touched, because only a release run restores them
  (`scripts/ci-cache-prune.sh`).
