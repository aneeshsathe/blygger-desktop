section: Development

- **How to write a test that bounds work, not just results**
  (`skills/work-counting/SKILL.md`). The counter has to live in the type
  that performs the work: a count the code under test reports about itself
  passes on the very defect it was written to catch. Two cases a week apart
  say so. Proving `source_note`'s lazy `SyncState` kept the store off the
  keystroke path needed the count taken inside the backend — the
  closure-call count passed on the eager version — and holding
  `crates/blyg-ivm`'s index to the change rather than the collection needed
  the count inside the element's comparison, because `iter().nth(k)` walks
  every element while reporting one row touched. The skill also asks a cost
  test to be calibrated by putting the slow shape back and watching it fail,
  to bound work per bit of collection size where a logarithm is real rather
  than asserting a flat equality correct code would break, and to state what
  the bound cannot see.
