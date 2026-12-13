section: Development

- **Checks: the first HIG system-integration oracles (plan 04 O1, O2, O3,
  O5).** `blyg-core/tests/it/hig_entry_points.rs` ties every Services
  message and URL scheme in `packaging/Info.plist.in` to one handler (red:
  the `blygger://` scheme is neither declared, handled nor registered on
  Windows). `crates/blyg-app/src/hig_deep_links_tests.rs` holds outside
  URLs to "a route or a refusal, no panic, no write" (red: a Services
  capture's address can leave its attribution link, by a newline or by a
  `>` that closes the link early; a `blygger:` URL split into several
  arguments runs `+import-opml`; no `deeplink::parse` yet).
  `blyg-core/tests/it/hig_notifications.rs` states the notification laws
  as a proptest model, shown failing on the ungated GPUI call, and scans
  that the OS's notifications are reached only under `notify::decide`
  (no notification code yet; 04:T5 wires the real policy in).
  `blyg-core/tests/it/hig_ai_disclosure.rs` fails an AI helper that writes
  post text with no provenance (red: proofread). Each lands with a
  reviewed baseline that only shrinks.
