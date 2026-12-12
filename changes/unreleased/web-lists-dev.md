section: Development

- **Web oracles: the list's place and the widened API path.**
  `oracles/list-anchor.oracle.mjs` (A1 the card in view stays, A2 the new
  count) with authored mutants in `oracles/mutants/list-anchor.json`; the
  API-path oracle's L1 also reads `%2F` and `%5C` as slashes and L3 owes
  ids holding them. The ranked Feed's laws (R0–R2) are seeded property
  tests in `crates/blyg-web/src/web_lists_tests.rs`, a hopper's order is
  proptested in `crates/blyg-core/src/hopper_order_tests.rs`, and the flow
  pass's `sync-reading` journey (desk and phone) fails when the card in view
  moves past `listJumpPx`.
