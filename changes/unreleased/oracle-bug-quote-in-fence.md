section: Fixed

- **Format row: the blockquote button finds code blocks after list items
  as the Markdown renderer does.** It's refused inside a fenced code block,
  and it misread where a list item ends in three cases: a bare `>` line
  under an item (which ends the item), a `>` line indented under it (which
  doesn't), and a line right after the item's own closed code block (which
  ends it). A code block after such a line was then placed in the wrong
  block, and one opened in a quote inside a list item (`- item`, then
  `` > ``` ``) wasn't seen at all, so the button could write `>` into code
  instead of saying a quote can't go inside a code block
  (`crates/blyg-app/src/app/text_blocks.rs`).
