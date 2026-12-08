section: Development

- **Web e2e: Reading compared as the clients and the studio list it.** The
  web e2e's model of native Burrow's Reading built your rows from your
  published posts alone, so the private posts the core e2e leaves on the
  local blyg read as rows the web listed and native didn't. Native, the web
  and the studio's reader all list them. One function now builds your rows
  (`blyg_core::own::reading_rows`, with the private row in
  `own::private_row`, no longer copied in the app and the web), and the test
  checks them against the studio's own `GET /api/reading`. That check also
  showed the test reading neither the capabilities nor the Background lens,
  as `live.js` and `reading_with_own` do, nor listing a withdrawn post of
  yours given the Foreground choice, as `with_background` and the studio's
  reader do; it does all three now, and turns the
  studio's Background rules off while it runs (`RulesOff` in
  `crates/blyg-web/tests/e2e.rs`), since its posts, made seconds apart, are
  what those rules put in Background.
