section: Changed

- **Menus and keys: the Mac's standard ones.** The menu bar is in the HIG's
  order: Burrow, File, Edit, Format, View, Blyg, Post, Window, Help. File has
  New Post, Quick Capture, Open… (⌘O, any address), the OPML import and
  export, and Close Window; Format is its own menu; Connect and Disconnect
  are in Blyg, and Blyg and Post group their items in submenus (Feeds,
  Subscribe, Agentic Feed, Upkeep, Tangle). On Windows the Menu button has
  its own tree: File holds Settings, Check for Updates, the config file and
  Exit, and Help ends with About Burrow (`menu_bar.rs`).
- **Keys that moved (macOS).** ⌘B and ⌘I are bold and italic; Saved is
  ⌃⌘B, the profile ⌃⌘I, the preview ⌃⌘E, fragment or thread ⌃⌘T, lineage
  ⌃⌘J, Open on the Web ⌃⌘O, Subscriptions ⌃⇧⌘S, focus mode ⇧⌘F, and Open…
  is ⌘O (was ⇧⌘O). ⌥⌘F goes to the search, as ⌘L does. On Windows bold and
  italic are Ctrl+B and Ctrl+I, Saved Alt+B, the profile Alt+I, Open Ctrl+O
  and Open on the Web Ctrl+Shift+O; the one-time "Bold is Alt+B" hint is
  gone (`keymap.rs`).
- **Menus show their toggles' state.** Formatting Buttons, Thread, Preview,
  Focus, Quiet Writing, Notes, Nearby Thoughts, the Sources Pane and Browsing
  History have a check mark when on; Save to Saved / Remove from Saved and
  Show / Hide Browser Pane say what choosing them does. Windows' Menu panel
  draws the check marks too (`menu_bar::Toggles`, `windows_menu.rs`).
