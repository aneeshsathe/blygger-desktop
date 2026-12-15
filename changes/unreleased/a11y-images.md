section: Added

- **Accessibility: marks and small pictures say what they mean.** A screen
  reader now hears a row's state first, in its name: a reading row's
  "Unread", "Edited since you read it" or "Withdrawn", and a Posts row's
  "Saved", "Unpublished edits" or "Has a stale quote" (its published
  status is its description). It also hears the lineage glyph's counts by
  kind in words, the lineage line's glyph (in the line's name) and its
  columns, the lineage map's authors and relations and its "+N more", and
  the status bar's activity sparkline ("3 posts in the last 14 days, 1
  today"). Theme ornaments stay out of the tree. Focus mode's sync dot now
  has a shape for each state (filled, ringed dot, dashed ring, hollow ring,
  square), so it isn't colour alone, and is named by the sync state (HIG
  plan 01:A8, A16; `crates/blyg-app/src/ax_marks.rs`).
