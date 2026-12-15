section: Development

- **Interface text: one type scale.** Every size the interface's text comes
  in is a `TextSize` (`crates/blyg-app/src/type_scale.rs`), at 10 pt or more,
  drawn in rems so that one number can scale them all. Every window follows
  that number, but no setting changes it yet, so nothing looks different. Clippy refuses GPUI's
  `.text_size(…)` anywhere else, which replaces the 10 pt source scan.
  `scripts/type-scale-codemod.py` moves a branch's plain sizes over.
- **Layout laws for larger interface text.** Every demo scene is laid out at
  150% and 200%, and today's misses (controls that meet, run out of the
  window or lose their bar) are a list that only shrinks
  (`crates/blyg-app/fixtures/text-scale-baseline.txt`).
