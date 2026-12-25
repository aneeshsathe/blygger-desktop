section: Changed

- **Toolbar: the Discard Draft button says Discard,** and its tooltip
  "Discard draft or scratch note…", as Post › Discard Draft… does
  (`crates/blyg-app/src/keymap.rs`, `toolbar.rs`).
- **Error log: a failed message is kept as it is shown,** where every
  toast is shown (`show_toast_with`), not when the window draws it, so one
  replaced by the next before the window drew it is kept too
  (`crates/blyg-app/src/app/error_log.rs`, `chrome.rs`).
