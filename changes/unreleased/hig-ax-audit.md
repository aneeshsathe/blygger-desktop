section: Development

- **HIG oracle O2: the running app's accessibility tree.**
  `scripts/verify/burrow-verify.sh ax <run dir>` reads the app's AX tree
  (read-only, `scripts/verify/axdump.swift`; it needs the terminal's
  Accessibility grant, so it runs locally, not on CI) and checks it with
  `scripts/verify/axcheck.py`: the window names the toolbar's buttons (the
  new development action `blygger +toolbar`), and no element with a press
  action is nameless. Red today.
