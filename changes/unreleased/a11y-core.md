section: Added

- **Accessibility: the main window, its sheets and its popovers are
  exposed.** Every click target in the main window, the sheets, the
  composer's popovers, Settings, the switcher, the palette and About is
  now a named control in the tree that VoiceOver and Voice Control (and
  Narrator on Windows) read. The Posts list, the palette, the switcher,
  Saved, the dictionary, the quote tray and the AI settings are lists
  whose rows say their place ("3 of 12") and which is selected; where
  the list itself holds the keyboard (the switcher, Saved, the tray),
  the chosen row is the screen reader's focus. Sheets are dialogs titled
  by their heading; Settings' chips are checkboxes; the sync state is a
  status; text fields carry a name (the omnibar, the editor, the
  palette's search, the sheets' fields). Checked in tests against the
  tree GPUI builds, not yet with a screen reader.
