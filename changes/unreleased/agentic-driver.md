section: Added

- **Agentic feed: who writes it (studio 0.75).** Blyg › AI on Your Blyg…
  › Agentic feed chooses the built-in digest, an external agent (Burrow's
  own AI is one) or off, how often the digest writes (every hour, every day
  at 7:00, every Monday at 7:00), and, while off, hiding the tab in Reading.
  Each is sent alone (`agenticDriver`, `agenticFrequency`, `agenticHidden`),
  and shown only where the blyg has it.
- **Agentic feed: Regenerate now.** While the built-in digest writes the
  feed, ⇧⌘E (Ctrl+Shift+X on Windows; Blyg › Regenerate the Agentic Feed
  Now, or the chip under the masthead) asks the blyg for a fresh edition,
  saying "Regenerating…" while it works. Asked only where the blyg's
  capabilities list `regenerateAgentic`. Off, the tab says so.
- **Agentic feed: entries from outside your reading.** The digest's verified
  mentions of your posts ("Ada quoted your post", opening their page, and
  "your post" opening yours) and the latest from blygs it met (opening the
  post read live, with Subscribe…, ⇧⌘U, Alt+U on Windows). j/k stop on
  these cards between your posts, ⏎ opens one, and ⇧⌘U follows the selected
  card's blyg (with none selected, a peeked post's). `reading/agentic.rs`,
  `blyg_core::agentic`.
- **Agentic feed: Burrow's writer defers to the driver.** ⌥⌘E writes an
  edition only while an external agent writes the feed; with the built-in
  digest it says so (and Regenerate now's key), and while off, where to
  turn it on.
