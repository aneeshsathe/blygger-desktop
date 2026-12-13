section: Development

- **HIG oracles: contrast, hit targets and concentric radii.** Checks from
  the HIG plan's visual-design file (`crates/blyg-app/src/hig_visual_tests/`),
  each landed while the app still breaks its law and held to a reviewed
  baseline in `crates/blyg-app/fixtures/` that only shrinks: a worse figure
  fails and is fixed in the code. Contrast: the listed text/ground pairs in
  every built-in theme (palette tokens, the derived sidebar, row, bar and
  status palettes, and the status colours drawn as text) are at least 4.5:1,
  muted text included, where the old test asked muted text and links for
  3:1; and a scan keeps text from being dimmed with `.opacity(` where it is
  drawn. Hit targets: every click target the Posts and Reader scenes measure
  is at least 20×20 pt (the sources pane's folder triangle is 10 pt wide).
  Concentric radii: in the listed nestings, a corner is no rounder than its
  parent's radius less its inset (the capture panel's footer buttons and
  clipboard chip).
