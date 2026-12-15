section: Development

- **Interface text: a type scale to move onto.** `crates/blyg-app/src/type_scale.rs`
  names the sizes the interface's text comes in and the one scale they will
  grow by. Nothing uses it yet and nothing looks different. New text takes a
  `TextSize`: a check refuses a new `.text_size(…)`, and today's are
  baselines that only shrink (`crates/blyg-app/fixtures/type-scale/`).
  `scripts/type-scale-codemod.py` moves the plain ones.
