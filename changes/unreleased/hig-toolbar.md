section: Changed

- **Toolbar: three groups, one prominent action, and no bar behind the
  row.** The title bar is macOS 27's unified toolbar height, 52 pt, with
  the traffic lights on its centre line (they sat at (12, 11) in a 34 pt
  bar). The toolbar's items, now 28 pt, lie in three groups, each on a
  ground of its own (a capsule in the round themes): the views (Write,
  Preview, Full editor); what you do to a post (New, Make draft, Generate,
  Discard, Delete or Withdraw, Quick capture); and Search, a new button
  for the omnibar (⌘L), Versions and Publish. Publish is the one prominent
  action: its ground is your accent colour, its label and symbol white or
  black. The row itself has no fill, hairline or band any more: the title,
  the blyg switcher and the view tabs lie on the window's own colour, and
  the posts list (while it is scrolled) and the editor end the chrome above
  them with a short fade of their own ground, one height in both, instead of
  a line. `show-buttons = false` still gives the window with no toolbar
  (HIG plan 03, L-B; `crates/blyg-app/src/toolbar.rs`,
  `crates/blyg-app/src/app/scroll_edge.rs`).
- **Themes: the title-bar band is retired.** Cutaway's meadow, Kumiko's
  lattice, Aizome's indigo, Saltspace's horizon and the other bands behind
  the title bar are gone with the bar's ground; the groups take the theme's
  `color-bar`. A theme file that still sets `titlebar.band` loads without a
  word, the line ignored (`docs/THEMES.md`).
