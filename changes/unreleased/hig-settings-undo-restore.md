section: Added

- **Settings: a window of its own.** ⌘, (Ctrl+, on Windows) opens **Burrow
  Settings** beside the main window instead of a page over it, with the same
  rows. It can't be minimised or zoomed, a second ⌘, brings it forward, esc
  or ⌘W closes it, and it reopens where you left it, after a relaunch too
  (unless a size was being tried or the interface size changed). It grows
  wider with the interface's text. Settings › Help's tour and
  onboarding buttons leave it for the main window
  (`crates/blyg-app/src/app/settings_window.rs`, HIG plan 02:T10).
- **Undo for commands: Edit › Undo and Redo.** ⌘Z takes back the last read
  mark (one post's or Mark All Read's), Save to or Remove from Saved, Put in
  or Take out of Hopper, and Add to or Remove from the Tray; ⇧⌘Z (Ctrl+Y on
  Windows) does it again. The menu names the command (*Undo Mark All Read*),
  and undo scrolls to what it restored and marks it for a moment (with no
  motion under Reduce Motion); its toast says *Undone: Mark All Read* and
  how to redo it. A text field keeps its own ⌘Z
  (`crates/blyg-app/src/app/undo.rs`, HIG plan 02:T11).
- **Mark All Read no longer asks first.** ⇧R and every Mark All Read mark
  at once (the menus drop the "…"), and the toast says ⌘Z undoes it.
- **A relaunch reopens where you were.** The screen, the post open in the
  editor, the reading source and the reading post open in it, and the row at
  the top of the posts and reading lists come back on the same blyg. A
  source since removed reopens as the Feed, and a reading post you'd marked
  unread is chosen in the list, not opened (opening would mark it read)
  (`crates/blyg-app/src/app/restore.rs`, HIG plan 02:T9; kept in
  `state.json`).
