section: Fixed

- **Web: subscribing no longer redraws the Feed twice.** The new
  subscription's posts went on top for one draw and pushed the page's last
  cards off, then the blyg's rank, read right after, put them back. A list
  that moved now keeps what it shows until its rank is in, for at most
  1.5 s (`crates/blyg-web/www/web-reading.js` `rankEnsure`,
  `crates/blyg-web/src/web_feed.rs` `wr_rank_plan`). The same happened
  when a sync brought posts in. A list drawn again also keeps every card
  it showed: posts that came in above no longer push the last cards off
  the page for a frame (`crates/blyg-web/www/core.js` `keptDepth`).
- **Web: a sync reads the Feed's rank once.** A rank read that started
  while the sync checked the reading list's head went stale when the list
  came in, and was read again.
- **Web: a sync no longer works out every card's excerpt again.** Each
  excerpt renders the post's Markdown; they are now kept by the text
  they're made from, so only new or changed posts are worked out.
