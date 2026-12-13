section: Development

- **HIG oracles: click targets, Reduce Motion and the text floor.** Three
  source scans over blyg-app hold Apple's Human Interface Guidelines, each
  with a reviewed baseline of today's violations that only shrinks (a fix
  lowers its line; a new violation or a stale line fails `cargo test`).
  `crates/blyg-app/src/a11y_names_tests.rs`: every `.on_click`/`.on_mouse_down`
  chain has a `.role(…)` and a non-empty `.aria_label(…)`, and a
  mouse-down-only one a press action (`fixtures/a11y-unlabelled-allow.txt`).
  `reduce_motion_tests.rs`: every animation that moves, resizes or repeats
  sits in a branch `delight::reduce_motion()` chooses
  (`fixtures/reduce-motion-allow.txt`; macOS only reports the setting).
  `text_floor_tests.rs`: no interface text below 10 pt, following a `let`
  one step (`fixtures/text-floor-allow.txt`). Every HIG oracle's baseline
  is held by one shared ratchet, `hig_ratchet_tests.rs`.
