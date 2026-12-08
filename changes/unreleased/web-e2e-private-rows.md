section: Development

- **Web e2e: your private posts count as your rows in Reading.** The web
  e2e's model of native Burrow's Reading built your rows from your published
  posts alone, so the private posts the core e2e leaves on the local blyg read
  as rows the web listed and native didn't. Native, the web and the studio's
  reader all list them. One function now builds your rows
  (`blyg_core::own::reading_rows`, with the private row in
  `own::private_row`, no longer copied in the app and the web), and the test
  checks them against the studio's own `GET /api/reading`.
