section: Added

- **Accessibility: Burrow follows Reduce Transparency and Increase Contrast.**
  With macOS's Reduce Transparency on, or Windows' Transparency effects off,
  every translucent surface is drawn opaque: veils behind a modal card, the
  toolbar's hover, toasts, tooltips, sheets, popovers, the capture panel and
  what follows the pointer on a drag. With macOS's Increase Contrast or
  Windows' high contrast on, every theme, your own included, draws text at
  7:1 or better, lines and control edges at 3:1, a solid text selection, and
  no ornaments. With macOS's Differentiate Without Colour on, unread and
  edited marks in the Stream are told apart by shape. Burrow notices when
  the setting changes, without a restart. `BLYGGER_REDUCE_TRANSPARENCY=1`
  and `BLYGGER_INCREASE_CONTRAST=1` turn each on for a run (`0` turns it off),
  and Reduce Motion is now read in the same place (`a11y_display.rs`).
