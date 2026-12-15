section: Fixed

- **Accessibility: the text of a post can be read in Reading.** A screen
  reader reached a post's title and buttons and none of its words. In the
  Stream each card now says its body in order: headings, text, list items,
  quotes, pictures by their description, and links. On macOS the Reader's
  post does too: it's a web view, which VoiceOver couldn't reach at all, so
  Burrow says it from the same page, changes with the post on screen, and
  scrolls the page when VoiceOver asks to see a part of it. A link pressed there goes
  where a click on it goes. Headings are exposed as headings on macOS, for
  the rotor. A closed `<details>` says its summary and opens from there,
  and a post of thousands of parts stops with "The rest isn't read here".
  A quote in the Stream is no longer a link with another link
  inside it, and is named by what it quotes. Checked in tests against the tree GPUI builds, not yet with
  VoiceOver or Narrator (HIG plan 01 R6; `crates/blyg-app/src/post_ax.rs`).
- **A click on a link inside a quote in the Stream follows only the link.**
  It opened the quoted post as well.
- **A screen reader gets past the last row in view** in the Stream, the
  Reader's list, Posts and Catch up: scrolling to a row brings the next one
  in with it. They stopped at the window's edge. A post taller than the
  window shows its top, each of its texts scrolls itself into view, and a
  last stop, "End of the post", brings in the next post.
- **Catch up's posts and the Agentic feed's cards** no longer hold their
  links inside a line of text or another link.
