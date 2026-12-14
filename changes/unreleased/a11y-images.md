section: Added

- **Accessibility: marks and small pictures say what they mean.** A screen
  reader now hears a reading row's read state ("Unread", "Edited since you
  read it", "Withdrawn"), a Posts row's status and marks (published, saved,
  unpublished edits, a stale quote), the lineage glyph's counts by kind in
  words, the lineage line's glyph and its columns, the lineage map's
  authors and its "+N more", and the status bar's activity sparkline
  ("3 posts in the last 14 days, 1 today"). Theme ornaments stay out of
  the tree. Focus mode's sync dot now has a shape for each state (filled,
  half, dotted, hollow, a cross), so it isn't colour alone, and is named by
  the sync state (HIG plan 01:A8, A16; `crates/blyg-app/src/ax_marks.rs`).
