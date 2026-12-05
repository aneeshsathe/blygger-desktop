section: Added

- **Discover: each row says who writes the blyg and which client publishes
  it.** "by Ada · client blygger-studio/0.75.0" under the address, from the
  directory's `author`, `generator` and `generatorUrl` (studio 0.75). A name
  with an https link opens in your browser by a click, or **a** (author) and
  **c** (client) on the selected row; the keys row shows them when the row
  has the link. An older directory without these fields shows rows as before
  (`crates/blyg-core/src/discover.rs`, `crates/blyg-app/src/reading/discover.rs`).
- **Extensions: Manage says why a capability isn't granted.** "Waiting for
  you to allow (Allow…)" while the extension is on, "Asks to, once you turn it
  on" while it's off, instead of "Not allowed". The tour's sample folders are
  named "the tour's Notes folder" in the Manage, permission and library
  sheets, not by their path in the data folder
  (`crates/blyg-app/src/extensions/words.rs`).
- **Tour: the card keeps clear of what its step rings**, a web view up or
  not (`crates/blyg-app/src/onboarding/tutorial.rs`).
