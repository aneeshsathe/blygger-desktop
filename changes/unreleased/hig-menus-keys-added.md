section: Added

- **Find in a post.** ⌘F (Edit › Find › Find…) opens a find bar over the
  post: every match is marked, ⏎ or ⌘G goes to the next, ⇧⏎ or ⇧⌘G to the
  one before, esc closes it with the match selected. ⌘E uses the selection
  for Find, ⌘J jumps back to the caret, and ⌘G and ⇧⌘G find the next and
  previous match with the bar closed too; AI's Generate and Shorten moved to
  ⌃⌘G and ⌃⇧⌘G (`app/find.rs`).
- **Edit and Help menus complete.** Paste and Match Style (⌥⇧⌘V, Ctrl+Shift+V
  on Windows) pastes the text alone; Delete; Spelling and Grammar › Check
  Document Now (⌘;) goes to the next misspelled word with its suggestions.
  ⌘. cancels a sheet as esc does. Help has Burrow Help (⌘?, F1 on Windows),
  Keyboard Shortcuts, Release Notes, the tutorial and Report an Issue…, each
  opening the documentation site or GitHub (`app/edit.rs`, `menu_bar.rs`).
