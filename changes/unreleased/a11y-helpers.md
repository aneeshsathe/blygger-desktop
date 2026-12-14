section: Added

- **Accessibility: the toolbar and the side tabs are exposed.** The
  toolbar's buttons are in the accessibility tree that VoiceOver, Voice
  Control and Full Keyboard Access (and Narrator on Windows) read: buttons
  named by their labels even when only the icons show, the view buttons
  as toggles, a disabled button marked disabled with its reason, and each
  button's key recorded (screen readers don't announce keys yet). The
  Notes and Nearby tabs are toggle buttons, on or off, and the drawers'
  edges are splitters. Each has a stable accessibility identifier
  (`toolbar.Publish`, `side.notes`). Checked in tests against the tree
  GPUI builds, not yet with a screen reader. Built on new helpers in
  `crates/blyg-app/src/a11y.rs`, which the rest of the app moves to next.
