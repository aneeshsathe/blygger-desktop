section: Added

- **Web app: the studio's reading screens.** ⚙ Blyg has rows for
  **Catch up** (under a post that draws on another, the conversation it
  carries, oldest first, each card only that post's own words, with
  Whole conversation and the blyg's Summarize where it offers one; laid
  out by the desktop's own model, `blyg_core::catchup`), **Signals** (More
  like this, Less like this and Activity, with the studio's counts and
  Load more), the **Address book** (list, add, and remove after asking;
  the `@` list reads the same book), **Dictionary** (Settings, at the
  dictionary) and **Count as read** (the studio's "Count an entry as
  read", which the web reader now follows: under "Only when I mark it"
  opening a post leaves it unread). On Responses each post chooses Show,
  Hide or Site default for its page, and its link notices are listed apart
  under **Linked from**. The Agentic feed screen has the feed's prompt
  (`crates/blyg-web/src/parity/`, `crates/blyg-web/www/catch-up.js`,
  `signals.js`, `address-book.js`, `count-read.js`, `responses.js`).
