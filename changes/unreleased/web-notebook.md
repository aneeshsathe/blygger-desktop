section: Added

- **Burrow web: Notebook mode.** The web app does what the desktop's 0.30.0
  does with private posts (blygger-studio 0.73-0.75, contract 7). Reading's
  sources pane lists **Private**, with how many private posts you have,
  under Your blyg: on a blyg that publishes privately by default, or
  whenever you have one. A private card is marked `private` and offers no
  public link, reply, quote, fork or `[[` link. **Make public** asks first,
  naming the public hoppers the post will join, then publishes it publicly
  as v1. The Publish button and sheet say what the blyg will do, from its
  `defaultVisibility`: **Add version** ("Add a private version of “…” (p2)")
  on a notebook, **Publish publicly** on a private post, **Publish**
  otherwise, and **Publish privately** (⇧⏎ in the note field, or a click)
  for a never-published post on an ordinary blyg. A publish names a
  `visibility` only when you chose one. The refusals (a published post made
  private, text drawn from a private post, a sign-in that can't write
  private posts, text naming a private post) say what happened and what to
  do, and never offer to publish publicly instead
  (`crates/blyg-web/src/parity/notebook.rs`, `www/writing.js`,
  `www/web-reading.js`).
