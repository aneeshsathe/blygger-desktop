section: Fixed

- **Themes: a strong `color-sel` in a theme of your own no longer hides text.**
  In a light theme with a dark selected row, or a dark one with a pale row,
  the active view tab's label and the text in quote boxes could vanish into
  that colour. The tab now takes a faint wash of ink there, and a quote box a
  tint of the page. The selected row's title, its published chip and its
  "unpublished edits" mark are lightened or darkened until they read.
- **Themes: a dark `color-side` or a pale `color-toast` in a light theme needs
  no text colours of its own.** The sidebar's and the toast's text, left to
  their defaults, are made to read there. Colours you set yourself
  (`color-quote-bg`, `color-sel-ink`, `color-side-ink`, `color-toast-ink`) are
  kept, and the built-in themes are as they were.
