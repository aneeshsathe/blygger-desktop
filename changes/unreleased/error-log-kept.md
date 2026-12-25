section: Added

- **Error Log: kept across relaunches.** Help › Error Log… keeps its newest
  100 entries in `error-log.json` in Burrow's data folder, written a moment
  after a change and when Burrow quits, so a relaunch lists them again, as
  the studio's device log does. Only the redacted text is written, Clear
  error log empties the file too, and a file Burrow can't read is set aside
  (`app/error_log_file.rs`).
