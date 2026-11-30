section: Development

- **Live queries: an incremental-view-maintenance engine, `crates/blyg-ivm`.**
  Batches of keyed changes in, the changes they caused out, so an edited row
  costs the change rather than a walk of the collection on screen. It
  depends on nothing, and what proves it on its own is its oracle — a law
  against from-scratch recomputes over generated histories, with
  deliberately-wrong operators to show the law can fail. `delta.rs` is the
  change itself (what a row was, what it became, and the canonical form
  that holds one change per key and is therefore safe to apply in any
  order); `ops.rs` holds a filter, a value rewrite, a
  one-row-to-many-groups fan-out, a group count, an ordered index that
  answers `len`, `at`, `rank` and `range` for a virtualised list, an inner
  and a left join, a union, a winner-per-group and a filter whose predicate
  the caller can change; `history.rs` holds the two orders that are
  functions of the history rather than of the latest collection;
  `work.rs` counts what a step cost, from inside the element type so that
  an operator cannot flatter itself.
