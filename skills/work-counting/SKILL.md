---
name: work-counting
description: Write a test that bounds how much work an algorithm does, so it fails when the work comes back. Use when a test guards a cost rather than a result — a step that must touch the change and not the collection, a render that must not read the store, a keystroke path, a cache that must be consulted once.
---

# Count where the work is answered, not where it is asked for

A test that guards an algorithm's cost is only as good as the thing doing
the counting. The counter must live in the type that *performs* the work.
A count the code under test reports about itself passes on the defect it
was written to catch, because the defect is in the reporting too.

Twice in one week, in unrelated code:

- `crates/blyg-app/src/reading/sources.rs`'s `source_note` was changed to
  take `impl FnOnce() -> SyncState` instead of a `SyncState`, because
  reading the state eagerly put four `meta` reads, two queries, a
  whole-table read and two `SHELF_MAX`-length parses on the keystroke
  path for every source. The fix was proved by reintroducing the eager
  version the types still allow — `let eager = backend.shelf_state();
  source_note(&src, || eager)` — and running two counts. The one counting
  inside the **backend** failed (`Smart(All)'s header read the store for
  Saved's state, left: 6 right: 5`). The one counting calls to the
  closure passed. A self-reported counter would have passed.
- `crates/blyg-ivm`'s index had to touch the change, not the collection.
  `iter().nth(k)` walks every element while reporting one row touched, so
  the counter went inside the element type's comparison and clone
  (`crates/blyg-ivm/src/work.rs`: `Counted`, `Tally`), where the work is
  actually spent.

## Writing one

1. **Put the counter in the type that does the work.** The element's
   `PartialOrd` or `Clone`, the backend behind the trait, the store
   handle — whichever one a wrong implementation would have to go
   through. Never a field the function under test increments.
2. **Calibrate it: neuter the fix and watch the test fail.** A cost test
   that has never failed is a cost test that measures nothing. Put the
   slow shape back (the types usually still allow it), run, see the
   number move, revert. If it passes, the counter is in the wrong place.
3. **State the bound in a form a correct change survives.** Equality
   across two collection sizes only where the quantity really is
   size-independent — clones of the change, store reads per render. Where
   a logarithm is real, bound the work **per bit of collection size**, not
   by a constant: `crates/blyg-ivm/src/tests/oracle/work_tests.rs`
   asserts an index's comparisons per bit across three decades, because
   `log2(100_000) != log2(1_000)` and a flat equality would fail against
   correct code. A scanning step would need thousands per bit and is
   still caught decisively.
4. **Say what the bound does not cover.** A sorted `Vec` shifts its tail
   on every insert and removal, and that memmove is invisible to both a
   comparison counter and a clone counter — so the index's docs say its
   step is not sublinear in the collection, and no law claims otherwise.
   A bound whose blind spot is unstated reads as a stronger claim than it
   is.

## Why this is a skill and not a check

CLAUDE.md's rule is that a mistake which happens twice gets a check. This
one does not have a sound one yet, and the reason is specific rather than
general.

The repo's pattern for exactly this kind of rule is
`crates/blyg-core/tests/it/list_prune_scan.rs`. It faces the same
objection — a scan cannot tell whether a function honours a decision —
and does not try: it refuses the dangerous **shape**, and every judgement
call lives in `crates/blyg-core/tests/fixtures/list-prune-allow.txt`, one
line per exemption with its reason. It reads names, not types. That is
fail-to-review, not fail-open, and it works because `DELETE FROM <table>`
is an unambiguous textual marker of the operation being governed.

A self-reported counter has no equivalent marker. The sound and unsound
shapes look alike in source: a legitimate closure-call counter and a
bogus caller-side one are near-identical text, so the allow-list would
end up holding nearly every instance — the point at which a check stops
being a check.

So the claim is not "this is unenforceable". It is **"the shape that goes
wrong is not textually distinctive enough to key on"**. If someone finds
a marker that is, build the check on
`crates/blyg-core/tests/it/list_prune_scan.rs`'s pattern and
delete this section.
