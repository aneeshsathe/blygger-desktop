section: Added

- **Web: Stale Refs** (was Updates; the screen's name only). A row's
  Refresh runs quote refresh on that thread and says what it did, kept on
  the row and at the top; Refresh All says first what it will do and asks;
  Run now; the schedule and the last 30 runs. Each part is shown only
  where the blyg lists its operation; an older blyg keeps the one-thread
  refresh (`crates/blyg-web/src/parity/stale_refs.rs`).
- **Web: the editorial queue.** Flags with their quote's words before and
  after as a word diff, and Fine; blocked threads named by class in the
  warning colour, with notice, mark and withdraw (one at a time), the
  first two in bulk; notice and withdraw ask first.
- **Web: Settings › Housekeeping**: how often quote refresh runs and how
  many threads per run, sent as a partial write.
- **Web: "↩ in response to …"** on a reply's card and full view, worked out
  from the copies the browser holds with blyg-core's rule; the target's
  opening is rendered and passed through the sanitizer. It opens the held
  copy, or peeks at an unheld one.
- **Web: excerpts as written** (studio 0.80.0): quoted blocks left out, a
  quote-only post keeps its quote, struck text and images stay visible.
- **Web: reply to a selected passage**: the blyg makes the stub
  (`createItem` `selection`); one it can't match falls back to the whole
  post with studio's note (`crates/blyg-web/www/stub.js`, oracle
  `crates/blyg-web/oracles/stub.oracle.mjs`).
