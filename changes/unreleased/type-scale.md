section: Development

- **Interface text: one type scale.** Every size the interface's text comes
  in is a `TextSize` (`crates/blyg-app/src/type_scale.rs`), at 10 pt or more,
  drawn in rems so that one number can scale them all. Every window follows
  that number, but no setting changes it yet, so nothing looks different
  (`BLYGGER_UI_SCALE=150` does in a debug build). Clippy refuses GPUI's
  `.text_size(…)` anywhere else, which replaces the 10 pt source scan.
  `scripts/type-scale-codemod.py` moves a branch's plain sizes over.
- **Layout laws for larger interface text.** Every demo scene is laid out at
  150% and 200%, and today's misses (controls that meet, run out of the
  window or lose their bar) are a list that only shrinks
  (`crates/blyg-app/fixtures/text-scale-baseline.txt`).
- **The bars follow the interface's text.** The title bar, omnibar, status
  bar and web page bars grow with their line of text, and so does what is
  placed by them: popovers, the tour's rings, and the web views. Where the
  toolbar's icons don't fit, the rest are in a » menu, and the four views
  fold into one button last (`title_menu.rs`). At 100% nothing moves in a
  window 720 points wide or more; in a narrower one, where the last button
  could lie under the Posts tab, » shows too.
- **Rows, panes and sheets follow the interface's text.** Icons, avatars,
  chips and one-line boxes grow with the words beside them, the side tabs'
  bar with its names, and sheets with their text. Above 100%, rows of
  buttons wrap, the compose bar's buttons go under its field, and in a
  narrow window the Blyg settings' sections go above the section. The
  traffic lights stay in the middle of the taller title bar. Labels in
  Settings grow with their column, or go above it. The laws now also hold
  that words aren't cut and that no control goes, at a third window size too,
  and their list of misses is down to the lineage graph's shapes. At 100% nothing moves.
