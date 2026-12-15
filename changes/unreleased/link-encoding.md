section: Fixed

- **An address or a title from elsewhere stays in its one link.** A quote's
  source line, a link captured from the omnibar, the browser's link for your
  notes, a mention and the web app's links take an address and a title from a
  feed, a page or another blyg. A space, a line break, `<`, `>`, a backslash,
  a backtick or a `$` in either could end the link early and leave the rest in
  your note as Markdown, a link of its own included. Those characters are now
  encoded or escaped, so the link goes where the address said and the title
  reads as written. A link you paste over your own words keeps your words'
  Markdown.
- **Capture in Burrow (macOS Services) keeps the sending app's address in
  its link too.** One with unusual characters (anything but plain
  printable ASCII, or a `<`, `>`, backtick or backslash) is left out, and the
  quote arrives alone.
