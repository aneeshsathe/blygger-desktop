section: Changed

- **Text and drawing follow GPUI 0.3.16.** Soft wrap breaks lines by
  Unicode's line-breaking rules (ICU, UAX #14) instead of GPUI's old
  heuristic, so long lines (URLs, paths, words joined by `-` or `/`,
  brackets, CJK text) may wrap at different places. macOS text is laid
  out by GPUI's shared Apple text system. Layout moves to taffy 0.16 and
  SVG icons to resvg 0.49. In Low Power Mode windows draw at up to
  30 frames a second. The menu shows Delete Draft's key as ⇧⌘⌫, the key
  that runs it: GPUI used to give AppKit backspace as the forward-delete
  character.
