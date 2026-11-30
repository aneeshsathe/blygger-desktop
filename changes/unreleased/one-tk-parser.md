section: Fixed

- **AI: a post of your own is a generation source only once it is published.**
  A `[[id]]`, or a link to its address, naming your own draft, private post
  or withdrawal used to be read and fed to the configured AI provider. The
  studio refuses all three (`resolveTarget`), and Burrow now does too,
  saying which it is at the checkpoint so you can go on without it
  (`crates/blyg-app/src/ai/generate.rs`).
- **AI: a `[TK]` written inside code is an example, not a scope.** The TK
  generation path read the grammar with a second parser of its own, so a
  scope quoted in a code span shifted which scope a generation filled. It
  now reads scopes through the renderer, the one implementation of the
  studio's grammar (`crates/blyg-render/src/tk.rs`): a nested scope says
  what the studio says ("mark the text around the inner scope instead"), a
  `![[id]]` only the output names is no longer sent to the model as a
  source, and an `impyrt` scope — text generated elsewhere and pasted in —
  is refused instead of written over.
