section: Fixed

- **Cross-post: escaped characters read as themselves.** A backslash
  before punctuation (`\_`, `\*`, `\&`, `\[`) was copied into the
  cross-posted text, in a link's text and outside one; it now gives the
  character alone, as the post itself shows it. A link whose address is
  wrapped in `<…>` (one with parentheses) no longer leaves `>)` behind,
  and a link whose text holds escaped brackets reads as its text
  (`crates/blyg-ext-crosspost/src/text.rs`).
