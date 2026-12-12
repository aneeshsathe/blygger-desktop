section: Fixed

- **Web: the list you're reading stays put.** A sync, a read mark or a new
  order no longer moves the card you're looking at: posts that came in above
  it wait under a small "N new ↑" that takes you to the top. Each source,
  lens and order keeps its own place when you switch away and back, on the
  desk and the phone (`crates/blyg-web/www/core.js` `drawList`).
- **Web: the Feed's pace-layered order is your blyg's own.** The page reads
  the studio's ranked list (`GET /api/reading?order=pace-layered`), and a
  source, Background, Mentions and Private keep that order; posts that came
  in since go on top until the next read, without reshuffling the rest. The
  order is still the one your blyg keeps.
- **Web: Pace-layered · Chronological is on the list's header** (desk and
  phone), with ⌃⇧O to switch; Chronological says what the studio says, "By
  when each item or version arrived".
- **Web: a hopper lists in the order its posts went in**, newest first, as
  the desktop and the studio do (`crates/blyg-core/src/hopper_order.rs`).
- **Web: the Mentions screen is in the studio's order** (verified newest
  first, then last seen, then id).
- **Web: a post you read in an unread-only view stays** until you leave the
  view (the phone's unread toggle, All unread).
- **Web: a reload reads only the head of your reading list** when it's as
  held, not every page again, and the loading note never flashes.
- **Web: a post whose id holds a slash can be marked read.** An encoded
  slash is allowed in an API path when, read as a slash, it makes no dot or
  empty segment (`crates/blyg-web/www/net.js` `apiPath`).
