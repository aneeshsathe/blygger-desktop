section: Added

- **Writing: the formatting row (Aa).** As in studio 0.78's editor, **Aa ▾**
  at the top of the editor (with the toolbar on) opens a row of buttons:
  bold, italic, link, strike (`~~…~~`), superscript (`^…^`), subscript
  (`~…~`), highlight (`==…==`), a task list (add the boxes, tick them,
  clear them), a table (a skeleton, or selected tab-separated lines made a
  table) and the size of the image under the caret (`{width=33%}`,
  `{width=66%}`, full width). Each is one undo step, and each is in **Edit ›
  Format** and the command palette, with **Formatting Buttons** to show or
  hide the row; it stays open or closed on this Mac (`app/format_row.rs`,
  the transforms in `app/format_text.rs`).
- **Writing: Discard shows where studio shows it.** The toolbar's Discard
  button now appears while a published post has unpublished edits, as
  studio 0.78 shows “discard changes” beside “save draft”; a draft has
  Delete in its place (`toolbar::visible`).
