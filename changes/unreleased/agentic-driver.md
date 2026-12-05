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
  post read live, with Subscribe…, ⇧⌘U, Alt+U on Windows; the key also
  subscribes to the blyg of any post you peek at). `reading/agentic.rs`,
  `blyg_core::agentic`.
