section: Development

- **The incremental engine is in the instructions an agent reads first.**
  `CLAUDE.md`'s crate list named blyg-core, blyg-ai and blyg-app and left
  `crates/blyg-ivm` out, so a crate with 170 tests that two crates depend
  on was invisible in the file every agent is told to read first. It has a
  line there now, pointing at `docs/IVM.md`: what the engine is, why a
  change is a keyed delta rather than a row and a weight, what the laws
  (a) to (g) each catch that the others cannot, why an operator is never
  the authority on its own answer, why being right and being cheap are two
  claims, and what was deliberately not built — weights, a count's
  reparameterise, most of the studio's pace-layered inputs, an optimistic
  anything but the delete, an incremental loose-ends summary.
- **A `next(self) -> Option<Self>` chain is checked for its shape, not its
  length** (`crates/blyg-core/tests/it/chain_scan.rs`). Two agent waves
  each added five faults to blyg-ivm's oracle and each raised its `FAULTS`
  ratchet 13 → 18; git merged the two identical constants with no conflict
  at all, the union of the two chains ended twice, and `Fault::all()`
  walked the first wave's tail, counted 18 and agreed with the constant —
  five faults uncontrolled with 153 tests passing. The scan requires one
  head, one tail, no fork and a walk that reaches every variant the match
  names, which is not a quantity a merge can satisfy by moving both sides
  at once. `the_merge_that_spliced_two_tails_is_caught` holds that merge
  verbatim.
