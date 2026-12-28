section: Development

- **Demo scenes: `cm-link` shows the link picker again.** The scene types
  `See also [[gar`, but since 0.21.0 a typed `[[` opens the picker only with
  `bracket-picker = on` (the default, `quotes`, leaves it as text, #53), so
  it showed none. The scene now plays with that setting on, as the tour's
  picker step says (`crates/blyg-app/src/composer/demo.rs`); the app was
  right. `crates/blyg-app/src/scenes_041_tests.rs` checks `cm-link` and
  `cm-quote` open their pickers.
