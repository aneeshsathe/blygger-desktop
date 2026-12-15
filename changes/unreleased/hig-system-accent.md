section: Changed

- **Themes: Paper and Ink take your system's accent colour.** Links, the
  caret, marks, selected text and the post you're reading follow the accent
  chosen in macOS's or Windows' settings, and change with it without a
  restart. On a Mac set to Multicolour, they keep Burrow's own red and coral.
  **On Windows, which has no such setting, Paper and Ink now take the Windows
  accent, which is blue unless you changed it**; to keep Burrow's red or
  coral, set `color-accent = #a4271b` or `#e0775a`. The woody and
  oceanic themes keep their own. The new `color-accent` config key
  decides for every theme: `system` makes any theme follow, and a colour
  (`color-accent = #a4271b`) wins over the system. A colour that wouldn't
  read is darkened or lightened just enough, with Increase Contrast and in
  windows behind others too. With a blue or grey accent, the unread and
  edited dots take shapes of their own, as they do under Differentiate
  Without Colour. `BLYGGER_SYSTEM_ACCENT=#953d96` (or
  `multicolor`) stands in for the system's accent for a run
  (`crates/blyg-app/src/system_accent.rs`, `docs/THEMES.md`; HIG plan
  03:M-H).
