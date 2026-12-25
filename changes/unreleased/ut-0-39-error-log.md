section: Fixed

- **Error Log: safer and sturdier.** The redaction hides a URL's userinfo
  (`https://owner:pw@host`), a quoted value after "token", the
  `x-blyg-owner` header, this computer's home folder wherever it is (a name
  with a space at the end of a message no longer leaves its last word), and
  a home on another volume. File names stay, without their folders, in an
  attach refusal and in "Couldn't read …" alike. Each entry names the
  Burrow version that met it, and the copy says it. One damaged entry no
  longer empties the log, and a file that can't be read is set aside as
  `error-log.json.bad`; the file is written 0600, a failed write isn't
  counted as one, and a run on the sample data (`BLYGGER_FAKE=1`) keeps no
  log in the real data folder unless `BLYGGER_DATA_DIR` says where
  (`app/error_log.rs`, `app/error_log_file.rs`).
