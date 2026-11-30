section: Changed

- **Posts: deleting a draft or scratch note is instant.** The row leaves the
  list the moment you confirm, instead of after the write has been to the
  store (and, for a draft the blyg has, to the blyg). If the write is refused
  the row comes back exactly where it was, with the same selection, and the
  toast says why. The list is no longer read again afterwards either, so what
  a delete costs doesn't grow with how many posts you have
  (`crates/blyg-app/src/app/posts_index.rs`).
- **The engine behind it is a layer, not an edit.** `blyg-ivm` grew an
  optimistic overlay (`crates/blyg-ivm/src/overlay.rs`): the pending row and
  the confirmed row are two rows under one key, a `Union` and an `ArgMax` pick
  the pending one, and so a confirmation publishes nothing at all and a
  failure is the confirmed row the overlay never threw away. Every pending
  change ends confirmed, superseded or rolled back — nothing can stay pending
  for ever (`crates/blyg-ivm/src/overlay_tests.rs`).
