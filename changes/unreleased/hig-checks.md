section: Development

- **Checks for Apple's Human Interface Guidelines.** The tests hold names
  and roles, contrast, 20×20 pt click targets, concentric corners, Reduce
  Motion, menus and standard keys, toggle states, window restoration, the
  interface's layout at 150% and 200%, entry points for outside addresses,
  notifications and AI disclosure. Where the app still misses one, the
  misses are a reviewed list that only shrinks (`crates/blyg-app/fixtures/`,
  `crates/blyg-core/tests/fixtures/`). Interface text comes in one scale
  (`type_scale.rs`), and clippy refuses GPUI's own text sizes.
- **`scripts/verify/burrow-verify.sh` reads the running app's accessibility
  tree** (`ax`, `ax-all`) and menu bar (`menu`), and can run the app as a
  throwaway bundle (`--bundle`) for what only a bundle has. `blygger
  +toolbar` and `blygger +list-menus [mac|windows]` print the toolbar and
  the menus without starting the app.
