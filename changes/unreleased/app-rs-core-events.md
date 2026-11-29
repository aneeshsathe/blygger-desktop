section: Development

- **`app.rs` shrinks: core events move to `app/core_events.rs`.** The first pull
  after connecting, the core-event batch handling (`coalesce_core_events` and
  its tests) and the signed-out flow now live in their own `impl MainView`
  file, and `shake_offset` joins the chrome in `app/chrome.rs`. `app.rs` fell
  from 1167 to 909 lines and `APP_RS_MAX_LINES` with it, with no slack left
  over: a ratchet with room to grow is the thing it exists to prevent. No behaviour change.
