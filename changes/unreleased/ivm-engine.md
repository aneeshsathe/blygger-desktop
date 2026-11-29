section: Development

- **Live queries: an incremental-view-maintenance engine, `crates/blyg-ivm`.**
  A leaf crate nothing depends on yet, so it can be proven on its own:
  batches of keyed changes in, the changes they caused out, so an edited
  row costs the change rather than a walk of the collection on screen.
  `delta.rs` is the change itself (what a row was, what it became, and the
  canonical form that holds one change per key and is therefore safe to
  apply in any order); `ops.rs` holds a filter, a value rewrite, a
  one-row-to-many-groups fan-out, a group count and an ordered index that
  answers `len`, `at`, `rank` and `range` for a virtualised list;
  `work.rs` counts what a step cost, from inside the element type so that
  an operator cannot flatter itself.
