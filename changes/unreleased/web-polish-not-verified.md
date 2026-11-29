section: Not verified

- **Burrow web's start-up numbers were not measured again.** The request
  count is held by a static check over the page's own files
  (`crates/blyg-web/src/web_polish_tests.rs`); the browser passes
  (`scripts/browser-web-perf-check.sh`, `scripts/browser-web-flow-pass.sh`)
  were not re-run, so `coldRequests` in
  `scripts/browser-web-perf-check.mjs` still says 30 and should be lowered
  once a run confirms the new figure. Nothing of the Background lens, the
  "N new" notice or the one stylesheet has been seen in a browser.
