section: Fixed

- **Format row: the blockquote button is refused in every code block.** A
  bare `>` line under a list item didn't end the item in Burrow's model of
  the text, so an indented fence after it was read as the item's, and the
  button wrote `>` into the code block instead of saying a quote can't go
  there (`crates/blyg-app/src/app/text_blocks.rs`).
