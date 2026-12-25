section: Added

- **Help › Error Log…** The errors Burrow showed since it started, newest
  first, as the studio's device error log keeps them (blygger-studio 0.83
  `settings.tsx:1215-1294`, `error-log.ts`): the sync's (a core error, a
  sync that stops, a failing blyg, a refused sign-in) and every message that
  said something couldn't be done, with the config file's problems as they
  stand. The same failure within a minute is counted once; the latest 100
  are kept, in memory only. **Copy diagnostics** copies it with Burrow's
  version and system for a bug report; **Clear error log** empties it. A
  token, password or key and the home folder in a path are hidden before
  anything is kept. `crates/blyg-app/src/app/error_log.rs`.
