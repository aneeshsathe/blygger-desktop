section: Development

- **Web oracles.** `crates/blyg-web/oracles` holds the web app's
  JavaScript oracles, on `@tanstack/oracles` (pinned in
  `crates/blyg-web/package.json`): laws the page's door to the network
  keeps, judged with fixed seeds and one random seed. `scripts/check.sh
  web-oracles` runs them (and the default run does, where node is
  installed), as does CI's `web oracles` job. Its README says how to add
  one. `enc`'s encodings are pinned in one table that both Rust copies and
  the JS model are checked against.
