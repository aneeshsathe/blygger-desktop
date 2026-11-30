section: Development

- **How to use the incremental-view-maintenance engine**
  (`skills/burrow-ivm/SKILL.md`). When to keep a view instead of re-reading
  it and what adopting that costs; the **whole operator inventory**, which
  exists because two agents in a row reasoned about the engine from the
  part of it they had read, concluded `blyg-ivm` has no join, and committed
  that as a fact — it has `Join` and `LeftJoin`, both with fault controls;
  what each of the laws (a)-(g) and the replay law asks of someone writing
  an operator, and why (d) is the only one that can see a leak; the real
  path from a precise `CoreEvent` carrying a previous value through
  `blyg_core::row_change` to the one function that decides step-or-re-read
  (`crates/blyg-app/src/app/posts_index.rs`) and the tests that prove it;
  the optimistic overlay as `Union` -> `ArgMax` -> `MapValue` -> `Filter`,
  where the exact undo is `ArgMax` naming the runner-up and a confirmation
  is a no-op because `MapValue` drops a no-op update; and the calibration
  discipline — neuter your own fix and watch the named test fail. Each trap
  carries the instance that earned it, including the clock-derived sort key
  that turned `main` red and the `FAULTS` ratchet two agents raised to 18
  when the truth was 23, which a clean git merge and 153 passing tests both
  agreed with.
