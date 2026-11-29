section: Development

- **The FTS-upkeep test waits for the last thing an upkeep writes, not the
  first.** `Store::fts_upkeep` records which thread it ran on before it
  weighs anything and writes `fts.weighed_at` only after weighing every
  table, so a test that waited for the thread name and then asserted the
  weighing had happened was racing the typing writer across the whole weigh
  loop. It passed locally and failed on a loaded CI runner
  (`crates/blyg-core/src/store/fts_tests.rs`).
