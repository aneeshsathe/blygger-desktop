section: Development

- **The optimistic overlay grew transactions.** Several proposed changes can now
  be shown, confirmed and undone as one unit
  (`crates/blyg-ivm/src/overlay.rs`): `Overlay::transact` admits them whole or
  not at all, publishes one batch with a delta per row, and a failure puts back
  every row the transaction still holds in one more batch, so a list never
  shows half a user action. A one-row transaction *is* a proposal — `propose`
  is that door with one ask — so there is one path and not two. Each row still
  settles against the collection on its own, because the authority arrives one
  row at a time and holding a known-stale row on screen to wait for the rest
  would be worse; the overlay's module docs argue that against the
  alternatives. Every transaction ends confirmed, superseded, rolled back or
  retired by a whole read, and nothing can stay pending for ever
  (`crates/blyg-ivm/src/overlay_tests.rs`).
- **Nothing in the app deletes more than one post**, so no multi-row action is
  wired to it: `ListModel::propose_deletes` is the door `propose_delete` is one
  ask of, and `crates/blyg-app/src/app/optimistic_tests.rs` drives two writes
  through it as one transaction against a real store.
