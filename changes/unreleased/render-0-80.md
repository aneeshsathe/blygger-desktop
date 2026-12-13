section: Changed

- **Preview: renders as blygger-studio 0.80 does.** The studio moved to
  markdown-it 15 and linkify-it 6, and Burrow's renderer follows: a
  `[[id]]` link's label leaves out the quotes a post transcludes and shows
  `[image: alt]`, `~~struck~~`, `^sup^` and `~sub~` where plain text lost
  them; a quoted mail name (`"a b"@example.com`) is no longer linked;
  `_example.com_` is emphasis, not a link; links keep an IPv6 host's
  brackets; a backslash before a space is a literal backslash; and a code
  span of only spaces keeps them. `docs/RENDER.md` lists every change.
