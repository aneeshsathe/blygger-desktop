section: Fixed

- **Links to someone else's address: the address and the title stay in
  their one link.** A quote's source line (`> — [title](address)`), a
  pinned version's quote, a link captured from the omnibar (in the app
  and the web app), the browser's link for your notes and a mention all
  take an address and a name from a feed, a page or another blyg. A
  space, a line break, `<`, `>`, a backslash, a backtick or a `$` in
  either could end the link early and leave the rest in your note as
  Markdown, a link of its own included, and an entity such as `&copy;` in
  an address was decoded. In those links the address now has those
  characters percent-encoded (`%20`, `%3E`, …) or, for `$` and `&`,
  backslash-escaped, so the link goes where the address said; other
  addresses are written as they were. The title is shown as written:
  `<https://…>`, `*`, `_`, `~`, `^`, `=`, `$` and `&` in it no longer
  become a second link, emphasis, maths or an entity
  (`crates/blyg-app/src/vm.rs`). A link you paste over your own words
  keeps your words' Markdown.
