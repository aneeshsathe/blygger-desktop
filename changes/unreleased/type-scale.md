section: Development

- **Interface text: one type scale.** Every size the interface's text comes
  in is a `TextSize` (`crates/blyg-app/src/type_scale.rs`), at 10 pt or more,
  drawn in rems so that one number can scale them all. Nothing sets that
  number yet and nothing looks different. Clippy refuses GPUI's
  `.text_size(…)` anywhere else, which replaces the 10 pt source scan.
  `scripts/type-scale-codemod.py` moves a branch's plain sizes over.
