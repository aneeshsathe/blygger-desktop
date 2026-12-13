section: Fixed

- **Capture in Burrow (macOS Services): the sending app's address stays in its
  link.** An address holding a space, a line break, a control character, `<`
  or `>` could end the quote's source link early and write the rest of it
  into your note as Markdown, a link of the sender's choosing included. Such
  an address is now left out, and the quote arrives alone
  (`crates/blyg-app/src/capture_service.rs`).
