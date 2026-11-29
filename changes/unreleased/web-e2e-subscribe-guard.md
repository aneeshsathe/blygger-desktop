section: Development

- **The subscribe-guard scan reads Burrow in a browser's e2e too.** Every e2e
  subscription has to be bound to a drop guard that names it, so a test that
  panics first doesn't leave it behind for whatever runs next to meet as a 409
  "already subscribed". The scan read blyg-core's e2e directory and nothing
  else, so neither subscribe in `crates/blyg-web/tests/e2e.rs` had a guard: in
  the studio 0.75.0 run its Shelf test panicked before its own `unsubscribe`,
  and the only other test in that file then failed with a 409 that said nothing
  about its own cause. Each source now has its own test in
  `crates/blyg-core/tests/it/e2e/subscribe_guard.rs`, because the guards a file
  may use live in its own test binary, and the web e2e keeps an `Unsub` of its
  own. `crates/blyg-app/src/switcher_e2e.rs` stays out of the scan and the
  module says why: its subscribe is made only when the blyg isn't already
  followed, and the subscription is kept when it was, so there is nothing for a
  guard to name.
