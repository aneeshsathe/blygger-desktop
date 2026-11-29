section: Fixed

- **Burrow web stops re-reading the Background lens for your own posts.**
  The lens is `GET /api/reading?background=true`, read page by page, and
  it is worked out from the reading list, the subscriptions and the
  settings — never from your own posts, as native sync's
  `BACKGROUND_DEPS` has it. The browser marked it stale whenever your
  posts were installed, so it read the whole lens again on every start and
  after every publish, restore, withdraw or draft delete. Now only a
  reading list that moved does (`crates/blyg-web/src/read_api.rs`
  `place_reading_rows`, `live.rs` `live_reading`).
