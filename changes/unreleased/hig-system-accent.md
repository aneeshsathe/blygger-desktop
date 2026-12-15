section: Changed

- **Themes: Paper and Ink take your system's accent colour.** Links, the
  caret, marks and selected text follow the accent chosen in macOS's or
  Windows' settings, and change with it without a restart. While macOS's is
  set to Multicolour, they keep Burrow's own red and coral; the woody and
  oceanic themes always keep their own. The new `color-accent` config key
  decides for every theme: `system` makes any theme follow, and a colour
  (`color-accent = #a4271b`) wins over the system. A colour that wouldn't
  read is darkened or lightened just enough, with Increase Contrast and in
  windows behind others too. `BLYGGER_SYSTEM_ACCENT=#953d96` (or
  `multicolor`) stands in for the system's accent for a run
  (`crates/blyg-app/src/system_accent.rs`, `docs/THEMES.md`; HIG plan
  03:M-H).
