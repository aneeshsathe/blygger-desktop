section: Development

- **A test build's timestamps never tie, so a work count can be asserted as
  an equality.** `blyg_core::util::now_iso` is millisecond-granular, and a
  loop that seeds posts writes far faster than that: 200 posts through
  `create_draft` came out on **7** distinct `updated` values. Burrow's Posts
  list sorts by `updated` (`crates/blyg-app/src/vm.rs`'s `place`), so the
  length of the ordered index's run of equal sort keys — and with it what a
  step costs — was a function of how fast the machine ran. Two work-count
  equalities went red on it, `[22, 20]` and `[26, 30]`, both on a loaded
  runner and neither reproducible on an idle one. A build with
  `test-support` now stamps with `max(now, last + 1)`
  (`blyg-core/src/util.rs`'s `stamp_ms`), so nothing a process writes ties.
  A shipped build keeps the real clock: there, tied rows order by local id,
  which rises with the clock too, so the order comes out the same and only
  the cost of the tie-break moves. The fix is at the clock rather than in
  the tests because one of the two keys was the product's own, which a test
  cannot change without giving up what it is checking.
- **Three claims that had gone backwards.**
  `crates/blyg-core/tests/it/crate_graph.rs` said nothing depended on
  blyg-ivm and described its input as "batches of weighted changes" — the
  design that crate explicitly rejected; it now states the derivation
  (`delta.rs`), and that blyg-app and blyg-web depend on it. The docs site's
  architecture page said "a workspace of four crates" and listed four of
  twelve. And `doc_paths.rs` now says in its own module docs that `docs/` is
  outside what it reads, so the backticked paths in `docs/SPEC.md`,
  `docs/IVM.md` and their siblings are on trust, and why widening it is a
  job: those pages name around sixty of the reference Worker's own sources.
