section: Development

- **HIG oracle O2: the running app's accessibility tree.**
  `scripts/verify/burrow-verify.sh ax <run dir>` (and `ax-all`, scene by
  scene) reads the app's AX tree (read-only, `scripts/verify/axdump.swift`;
  it needs the terminal's Accessibility grant, so it runs locally, not on
  CI) and checks it with `scripts/verify/axcheck.py`: in one window, each
  toolbar button carries its identifier (`toolbar.<Action>`) and an exact
  name (the new development action `blygger +toolbar` lists them), and no
  actionable element is nameless. Static text is named by its value, where
  macOS gives a list row's name. A dump it can't trust is inconclusive, not
  a pass.
