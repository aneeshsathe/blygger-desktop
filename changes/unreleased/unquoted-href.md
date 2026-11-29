section: Fixed

- **Browsing: a link to a minified blyg names its item again.** A static-site
  minifier leaves off the quotes a value doesn't need, so a Hugo-built page's
  item link reads `<link rel=alternate type=application/json href=…>`
  (§5.8). The probe that classifies a link read a value only when it was
  quoted, so such a blyg's posts were never recognised behind a link, and
  nothing said why. It now reads a value in each of HTML's three forms —
  double-quoted, single-quoted or unquoted, which ends at whitespace or `>`
  — as protocol 0.4 §15.4 step 1 asks and the studio's own reader does
  (`crates/blyg-core/src/browse/probe.rs`).
