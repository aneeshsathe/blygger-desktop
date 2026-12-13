section: Development

- **HIG checks: menus, standard keys, toggle state and relaunch.** Four
  tests hold Burrow to Apple's Human Interface Guidelines for the menu bar
  (the HIG's menus, order and standard items, and a tree of Windows' own),
  standard keys (each does its standard command or nothing, and the
  common ones have a menu item, on both platforms), toggle items (a check
  or a label that follows the state) and restoration (a relaunch reopens
  the window's frame, screen and post). Each lands with a baseline of
  today's misses that only shrinks, in `crates/blyg-app/fixtures/`.
