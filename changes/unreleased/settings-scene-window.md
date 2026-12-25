section: Development

- **Demo scenes: a scene that opens Settings is shot in the Settings
  window.** Since 0.36.0 Settings is a window of its own, but the scenes
  that open it still sized the main window behind it, a `BLYGGER_SNAPSHOT`
  frame saved the main window, and the redraws a window nobody brought
  forward needs went to the main window. `demo::scene_window` now picks the
  Settings window when a scene leaves it open, for the snapshot (one
  `snapshot_later`, the tour's copy gone), the redraws and
  `settings-count-read`'s scroll; `BLYGGER_SNAPSHOT_WIDTH` sizes only the
  main window, since Settings keeps its own size.
  `scripts/verify/burrow-verify.sh shot` already captured every window the
  app owns, so its runs of these scenes had both; its selftest now holds
  that (`the_verify_script_shoots_every_window_the_app_owns`), and the
  feature map's Settings page says which is which.
