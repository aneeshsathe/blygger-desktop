section: Fixed

- **Web: the 0.34.0 user-testing pass.** On a phone, "↩ in response to" in
  a reply's full view opens what it answers instead of going back to the
  list, and the toolbar's ↩ Reply quotes the text you selected. Toasts show
  above open panels and the settings sheet. A passage stub that falls back to
  the whole post leaves studio's note showing. A card's title shows its
  formatting (struck, superscript, subscript, highlight) instead of the
  marks. A reply's full view names what it answers once, and says "your
  post" when it is yours (`crates/blyg-web/www/web-reading.js`,
  `crates/blyg-web/www/stub.js`, `crates/blyg-web/src/read_api.rs`).
- **Web: Stale Refs.** Run now, Refresh All and the queue's actions leave
  their outcome at the top of the page, and an action says what it did.
  **Change** opens Settings at Housekeeping and comes back to Stale Refs.
  A question keeps your place and focus. A flag whose passage didn't change
  says so. An off schedule reads as studio's does, and a blocked row names
  its reason once. Rows open their thread, and tap targets are larger on a
  phone (`crates/blyg-web/src/parity/stale_refs.rs`,
  `crates/blyg-web/www/parity.js`).
