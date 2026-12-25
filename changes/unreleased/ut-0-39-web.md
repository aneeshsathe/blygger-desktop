section: Fixed

- **Web setup walk: what the user test of 0.39.0 found.** The walk opened
  from the hub's banner reads the blyg's AI models, so its model menus
  list them. It reads the studio's version from the blyg's own
  `blyg.json`, so the walk's what's-new and the `setupSeenVersion` it
  writes follow the studio, not Burrow. An untouched walk closes without
  asking to discard (the quote-refresh start and the device's time zone
  are its own seeds, and a what's-new walk seeds no zone it doesn't show),
  and its button says Finish. Esc twice on the discard question puts the
  keys back in the walk, Walk through everything asks before it drops an
  edit, a step goes to its checked radio, and a step with nothing the
  blyg reports isn't shown.
- **Web Settings: links the blyg already has never block a save.** Links
  are read again only when they were changed, and a label may hold a `|`
  (the address is after the last ` | `). Discard changes, asked on the way
  to the setup walk, goes on to the walk.
- **Web theme card.** A palette started under Custom and left for a preset
  isn't sent; Custom with no palette yet starts the editor from Paper; a
  new paste clears the last import's error; a theme's name is counted as
  the studio counts it (UTF-16 units, also on the desktop's Site page).
- **Web ⚙ Reading › Background judging.** The instruction keeps what was
  typed when a save fails, is held to the studio's 500 characters, and
  isn't sent unchanged; the studio's own key names in an error keep their
  case ("bgInstruction"). A judging switch that is on can be turned off,
  one write at a time; the flag row shows as an instruction is typed, and
  only where the blyg reports it.
