section: Fixed

- **Capture in Burrow (macOS Services): the sending app's address stays in its
  link.** The address another app hands over could end the quote's source
  link early (with a space, a line break, `<` or `>`) or open a code span
  over it (with a backtick), writing the rest of it into your note as
  Markdown, a link of the sender's choosing included. An address with
  unusual characters (anything but plain printable ASCII, or one holding
  `<`, `>`, a backtick or a backslash) is now left out, and the quote
  arrives alone (`crates/blyg-app/src/capture_service.rs`).
- **Quotes from pages and posts: a backtick in a title can't break the
  source link.** A page title with a backtick, quoted with an address that
  holds one too, turned part of the `> — [title](address)` line into code
  and the rest of the address into live Markdown. Titles' backticks are
  now escaped, in the app and the web app alike (`crates/blyg-app/src/vm.rs`).
