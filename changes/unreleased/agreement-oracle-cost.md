section: Development

- **Tests: a case in a GPUI property test closes its window, and the app's
  globals are set once.** The reading list's read-mark agreement oracle
  (`crates/blyg-app/src/reading/read_mark_agreement_tests.rs`) runs 128
  histories twice over in one GPUI app, and left every case's window open
  and re-ran `bind_keys` per case — so a refresh drew every window a case
  had ever opened, through a keymap each case made one table longer, and
  every case's `LiveBackend` (two SQLite connections and a writer thread)
  stayed alive. A case cost 271 ms at the start of the run and 1,080 ms
  thirty-two cases in; it now costs the same at both ends. Same 128 cases,
  same six properties, same histories.
