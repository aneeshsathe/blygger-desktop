section: Added

- **Burrow web says what came in.** A refresh that brings reading posts in
  now says "N new to read", as the desktop tells you what there is to
  read; before, posts appeared with no word at all. It counts posts this
  browser hasn't seen and you haven't read, never your own, says it once
  per post, and says nothing for the posts a start fills the list with. A
  browser opened on a list it held from a last visit says what arrived
  while it was away (`crates/blyg-web/src/live.rs` `reading_news`,
  `reading_news_seen`; `www/live.js`).
