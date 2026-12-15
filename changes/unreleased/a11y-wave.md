section: Added

- **Accessibility: the whole app is exposed to screen readers.** Every
  click target in the main window, its sheets and popovers, Settings, the
  switcher, the palette and About, the reading screens, and the panels
  (extensions, onboarding and tours, the upkeep sheets, the AI helpers,
  the Site sheet, the web pane and its macros, profiles, contacts, Nearby
  and the notes drawer) is now a named control in the accessibility tree
  that VoiceOver, Voice Control and Full Keyboard Access (and Narrator on
  Windows) read. A sheet's key hints (`⏎ connect`, `esc cancel`) are
  buttons named for what they do.
  - **Lists and trees.** The Posts list, the reading list, the stream,
    Subscriptions, Responses, Discover, Catch up, the palette, the
    switcher, Saved, the dictionary and the panels' lists name their rows
    by their posts or blygs, say each row's place ("3 of 40") and which is
    selected. Where the list itself holds the keyboard, the chosen row is
    the screen reader's focus. The view switcher and the panels' tabs are
    tabs. The sources pane is a tree whose folders say whether they are
    open, and their triangles are now 20 pt to click.
  - **Sheets and choices.** Sheets, dialogs and the windows of their own
    (the palettes, the Site sheet, profiles, onboarding, What's new) are
    dialogs named by their titles, said once; a confirm sheet's dialog
    carries its question. Choices of one among several (Settings' layout, fonts,
    theme and its slot, Buttons, Quiet writing, Serendipity, Sounds, the
    reader order, read marks and the changelog's display; Stream or
    Reader; the Feed's order; a post's responses on its page; a Site
    theme or typeface; what Nearby matches; the Connect sheet's way of
    signing in) are radio buttons; an on/off option is a checkbox or a
    switch; disabled controls are marked so; the sync state is a status.
  - **Fields.** Every text field has a name (its caption, or what it's
    for) and a stable identifier, and a key, token or password typed into
    one is never read out.
  - **Not yet.** Nothing here has been checked with a live screen reader,
    only in tests against the tree GPUI builds. Screen readers don't
    announce keys (the tree records them). The results of the Quote and
    Link pickers aren't in the tree.
