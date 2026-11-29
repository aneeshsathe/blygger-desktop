section: Added

- **Private items: the core of a notebook.** Burrow can publish a post
  privately (contract 7.0.0's `visibility`), keeps its private history
  (p1, p2, …), lists the private items it holds and refuses what the blyg
  would refuse — before sending it. The surface for it:
  `Backend::publish_privately`, `private_state`, `private_items`,
  `private_versions`, `private_history_served`, `item_hoppers` and
  `default_visibility` (`crates/blyg-core/src/backend.rs`), answered by the
  store in `crates/blyg-core/src/store/private.rs`. No new screens yet.
- **A publish names a visibility only when you chose one.** With nothing
  chosen, the blyg's own `defaultVisibility` decides, so a notebook that
  publishes privately by default keeps doing so through Burrow. A publish
  that default makes private is never answered by publishing publicly.
- **Clearer refusals around private posts.** Text that quotes or links a
  private post is refused with the directive you wrote and the blyg's
  reason, not one flat message; a published post says to withdraw rather
  than reporting a conflict; text a generated passage drew from a private
  post may only publish privately; and a sign-in that can't write private
  items says which permission is missing, and whether the blyg's default or
  your own choice made the publish private.
- **The blyg's `defaultVisibility` and `setupSeenVersion` round-trip.** A
  settings change from Burrow no longer leaves either behind.
