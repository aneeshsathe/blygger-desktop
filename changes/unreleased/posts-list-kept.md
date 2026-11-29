section: Changed

- **The Posts list is kept, not read again, when a change says what moved.**
  The emitters that know which row moved (`create_scratch`, `create_stub`,
  `fork`, `promote`, `delete_draft`, `withdraw`, `set_responses`,
  `set_highlight`) send it with what it was, and the window now patches that
  row into the list it already holds through a `blyg-ivm` ordered index
  (`crates/blyg-app/src/vm.rs`, decided in
  `crates/blyg-app/src/app/posts_index.rs`) instead of searching the store
  again and re-sorting every post. Measured on the real store: a precise
  change costs 66 SQLite steps whether you hold 25 posts or 400, where
  reading the list again costs 1,589 and 21,089. Every other change — a sync
  that merged rows it didn't diff, a shelf move, anything with a search typed
  — still reads the list, as it must. The loose-ends line above the list is
  unchanged and still reads every post on a background thread: whether
  nothing points at a post depends on every other post, which no index here
  can do incrementally.
