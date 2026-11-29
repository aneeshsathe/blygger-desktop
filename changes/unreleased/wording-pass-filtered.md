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
  lockfile change has two full generations of caches alive at once. One
  generation measures 6,118 MB today, so the second puts the peak around
  10,070 MB against GitHub's 10,000, and eviction is LRU by last access —
  which takes the two release caches first, since only a release run
  restores them (`scripts/ci-cache-prune.sh`).
