section: Fixed

- **Links Burrow writes: an address or a title from outside stays in its
  one link.** A quote's source line (`> — [title](address)`), a link
  captured from the omnibar, a pasted link and a mention take addresses
  from feeds, pages and other apps. A space, a line break, `<`, `>`, a
  backslash or a backtick in one ended the link early and left the rest
  of it in your note as Markdown, a link of its own included. Those
  characters are now percent-encoded (`%20`, `%3E`, …); a well-formed
  address is written as it was. A `<` in a page's title is escaped, so
  `<https://…>` there no longer becomes a second link inside the first
  (`crates/blyg-app/src/vm.rs`, in the app and the web app alike).
