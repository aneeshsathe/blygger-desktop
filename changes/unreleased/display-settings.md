section: Added

- **Accessibility: Burrow follows Reduce Transparency and Increase Contrast.**
  With macOS's Reduce Transparency on, or Windows' Transparency effects off,
  floating chrome (sheets, popovers, toasts, tooltips, chips, the capture
  panel and the toolbar's hover) is opaque; the veil behind a modal card
  stays a light dim. With macOS's Increase Contrast or Windows' high contrast
  on, every theme, your own included, draws small text at 7:1 or better
  (large or bold text at 4.5:1), lines and control edges at 3:1, a solid text
  selection, and no ornaments; the reader keeps a blyg's own stylesheet where
  it has one. With macOS's Differentiate Without Colour on, unread and edited
  marks in the Stream are told apart by shape. Burrow notices when a setting
  changes, without a restart. `BLYGGER_REDUCE_TRANSPARENCY=1` and
  `BLYGGER_INCREASE_CONTRAST=1` turn each on for a run (`0` turns it off),
  and Reduce Motion is now read in the same place (`a11y_display.rs`).
