section: Changed

- **Posts: the list is as wide as you drag it.** The line between the posts
  list and the editor drags, between a minimum that grows with the text
  size and a share of the window that leaves the editor (or the preview)
  its own; a double-click puts the usual width back, and the width is kept
  across launches (`state.json`'s `list_width`). Screen readers see it as
  the "Resize the posts list" splitter, with its width; once focused, ← and
  → move it (`crates/blyg-app/src/app/list_width.rs`, HIG 03:L-F).
- **Icons: disclosures draw a chevron, and New is Compose.** The sources
  pane's folders, the blyg switcher, the View menu button, Stale Refs' runs
  and the checkpoint sheet's Details draw Lucide's chevron instead of a
  text triangle (▸ ▾ ▿), and a scan keeps text triangles out of
  disclosures. The toolbar's New post button draws the HIG's Compose
  metaphor (a pencil over a square) instead of a plus (HIG 03:L-E).
