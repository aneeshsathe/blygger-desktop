section: Changed

- **The preview follows studio 0.75.0.** A nested `[TK]` scope now says what
  to do about it ("mark the text around the inner scope instead"), marking a
  selection as generated works when the selection already holds a scope (each
  stretch around it is wrapped on its own, so nothing nests), and a quote or
  link naming a post that was published privately is refused with the
  studio's own reason, "item is private"
  (`crates/blyg-render/src/tk.rs`, `crates/blyg-render/src/transclusion.rs`).
