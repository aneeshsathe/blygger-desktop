section: Development

- **Private items: the core of a notebook.** blyg-core can publish a post
  privately (contract 7.0.0's `visibility`), keeps its private history
  (p1, p2, …), lists the private items it holds and refuses what the blyg
  would refuse — before sending it. The surface for it:
  `Backend::publish_privately`, `private_state`, `private_items`,
  `private_versions`, `private_history_served`, `item_hoppers` and
  `default_visibility` (`crates/blyg-core/src/backend.rs`), answered by the
  store in `crates/blyg-core/src/store/private.rs`. No screen calls it yet:
  only the sample data (`crates/blyg-app/src/fake/private.rs`) does. The
  Notebook UI that uses it comes in 0.30.0.
