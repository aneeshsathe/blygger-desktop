section: Added

- **Web app: the Agentic feed tab shows the edition, and says who writes
  it.** The tab reads your blyg's edition (`GET /api/agentic/default`,
  where the blyg offers `getAgentic`): a masthead, then sections of cards,
  the assistant's words marked ✦. As in studio 0.75 and Burrow 0.31.0, the
  built-in digest's entries from outside what you hold show too: a
  verified mention of your post (opens the page that mentioned you; "your
  post" opens yours) and the latest from a blyg the digest met (opens in
  Peek, with ＋ Subscribe…, ⌃⇧U). j/k and ↑/↓ move through the cards, ⏎
  opens the one selected. While the built-in digest writes the feed,
  Regenerate now (⌃⇧E) asks it for a fresh edition and says
  "Regenerating…" while it works. An empty tab says what the built-in
  digest, an external agent or an off feed means for it.
  `crates/blyg-web/src/web_agentic.rs`, `crates/blyg-web/www/agentic.js`.
- **Web app: Blyg › Agentic feed.** Who writes the feed (the built-in
  digest, an external agent, or off), how often the digest writes it, and
  hiding the tab while it's off, each shown only where your blyg has the
  setting and saved with a partial `PATCH /api/settings`. The tab's name
  (`agenticTitle`) is there too. Reading leaves the tab out while the feed
  is off and hidden, on the desk and on a phone.
