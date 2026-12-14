section: Added

- **Accessibility: the toolbar and the side tabs speak.** VoiceOver, Voice
  Control and Full Keyboard Access (and Narrator on Windows) now find the
  toolbar's buttons as buttons named by their labels, even when only the
  icons show, with their keys and, for a disabled button, why it's
  disabled. The Notes and Nearby tabs read as toggle buttons, on or off.
  Each has a stable accessibility identifier (`toolbar.Publish`,
  `side-tab-notes`). Built on new helpers in
  `crates/blyg-app/src/a11y.rs` (button, icon button, toggle, disclosure,
  list and row, heading, dialog, decorative, and a 20×20 pt minimum hit
  area for small glyph buttons), which the rest of the app moves to next.
