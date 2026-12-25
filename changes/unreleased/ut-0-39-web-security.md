section: Security

- **Web Settings: a stored custom palette is drawn only once it checks.** A
  blyg's `customTheme` or `customThemeDark` that isn't a palette the
  studio's own check passes reaches the Settings sheet as none, so the
  theme preview never writes it into a `style`; every colour a preview
  style is built from goes through one `#rrggbb` check
  (`crates/blyg-web/www/writing.js` `hex`, scanned by
  `crates/blyg-web/src/ut039_tests.rs`).
