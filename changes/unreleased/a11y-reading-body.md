section: Fixed

- **Accessibility: the text of a post can be read in Reading.** A screen
  reader reached a post's title and buttons and none of its words. In the
  Stream each card now says its body in order: headings, text, list items,
  quotes, pictures by their description, and links. On macOS the Reader's
  post does too: it's a web view, which VoiceOver couldn't reach at all, so
  Burrow says it from the same page, changes with the post on screen, and
  scrolls the page when VoiceOver asks to see a part of it. A link pressed there goes
  where a click on it goes. Headings are exposed as headings on macOS, for
  the rotor. A quote in the Stream is no longer a link with another link
  inside it. Checked in tests against the tree GPUI builds, not yet with
  VoiceOver or Narrator (HIG plan 01 R6; `crates/blyg-app/src/post_ax.rs`).
