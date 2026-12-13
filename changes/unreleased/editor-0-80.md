section: Added

- **Editor: a blockquote button and a code-block button on the Aa row**
  (studio 0.80), on the desktop and the web. Blockquote puts `> ` before each
  selected line, or the caret's line; pressed on lines that are all quoted, it
  takes one level off. It's an ordinary quote, not a verified quote of an item:
  it always leaves a blank line above the quote, so the `>` lines can't attach
  to a `![[id]]` line above as a partial quote of it, and one below, so the next
  paragraph doesn't run into it. Inside a code block it's refused, and says
  why. Code block puts the selected lines between fences (longer ones when the
  selection holds backticks), or starts an empty block with the caret inside.
  Each is one undo step, and both are in Edit › Format and the command palette.
  The transforms are shared by the two apps
  (`crates/blyg-app/src/app/text_blocks.rs`).
