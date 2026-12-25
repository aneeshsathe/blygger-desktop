section: Changed

- **Corners: every corner comes from the theme, and a nested one is
  concentric with what holds it.** A theme's `radius`, `sheet.radius`,
  `toast.radius` and `chip.radius` now derive every corner Burrow draws
  (`docs/THEMES.md`, "Corners"); about 240 hard-coded ones are gone. Square
  themes stay square throughout: portolan's buttons, badges, menus and
  boxes lose the 4–6 pt corners they kept before, and fortress's,
  saltspace's, kumiko's and aizome's shrink to their theme's own. In the
  round themes, title-bar buttons become capsules, as macOS 26 and 27 draw
  toolbar items; a title-bar menu's rows, the command palette's field and
  rows, and the capture panel's chips and buttons are their container's
  corner less the inset between them (the palette's rows go nearly square
  in the plain look, 2 pt). Tooltips take 6 pt (was 5), and boxes that were
  3 pt take 4 (HIG plan 03, L-A).
