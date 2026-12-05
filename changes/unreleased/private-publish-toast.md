section: Fixed

- **A private publish's toast says what happened.** Publishing privately
  (⇧⏎ on the publish sheet) said "Published v0" with a link and "⌘O opens
  it", though no public page serves a private post. It now says "Kept
  privately as p1" (the post's private version) and that nothing was
  announced, as the web app does (`crates/blyg-app/src/app/publish.rs`).
