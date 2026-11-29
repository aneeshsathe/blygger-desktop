section: Development

- **Core events carry the changed row.** `CoreEvent::ItemRows` names
  exactly the item rows a change moved, each with what the row was and
  what it became (`crates/blyg-core/src/row_change.rs`), so a consumer can
  maintain a view without reading the list again. The coarse
  `ItemsChanged` and `ReadingChanged` stay and still mean "read it again",
  which is all a sync that merged rows it didn't diff can honestly say;
  `CoreEvent::coarse` pairs the two so a consumer that re-reads handles
  both alike. Eight emitters in `crates/blyg-core/src/live.rs` are precise
  (new notes and stubs, forks, promotion, deletion, withdrawal, the
  responses and highlight choices); every other emitter, and the whole
  reading list, stays coarse. `crates/blyg-app/tests/ivm_events.rs` keeps
  a `crates/blyg-ivm` pipeline from nothing but these events and checks it
  against a from-scratch recompute.
