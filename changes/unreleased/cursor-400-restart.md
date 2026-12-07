section: Fixed

- **Sync: a list whose cursor the blyg stopped accepting starts again from
  its first page.** Since studio 0.75.1, a cursor minted before the blyg
  was upgraded is refused with `400 invalid-input`. Reading kept such a
  cursor across pulls and sent it again on every pull, so it stopped
  updating until Burrow was restarted; other lists failed instead of
  reading again. A 400 `invalid-input` to a request that sent a cursor now
  restarts the list as a `409 cursor-expired` does (at most three times,
  never pruning on a partial list), in the app and the web app
  (`crates/blyg-core/src/api/mod.rs`, `crates/blyg-web/src/api.rs`).
