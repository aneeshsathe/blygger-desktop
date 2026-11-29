section: Changed

- **Burrow web asks for one stylesheet, not five.** A start asked the
  blyg's host for 32–34 things before it drew anything, five of them
  stylesheets. The sources stay one per area; `crates/blyg-web/serve.sh`
  concatenates them into one file in the cascade's order, and
  `crates/blyg-web/src/web_polish_tests.rs` holds what a cold start asks
  for (28, lowered and never raised) so it can't drift back.
