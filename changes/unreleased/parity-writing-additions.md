section: Added

- **Writing: the web studio's writing commands, in Burrow's menus.** Post ›
  **Copy + Link** copies a published post's text as plain text, a blank
  line, then its permalink (studio 0.83's "copy + link"; the text rules are
  `blyg_render::share_text`, a port of the studio's `plain-text.ts`). Post ›
  **Copy [[id]]** copies `[[id | label]]` for your published post or a post
  you're reading. Post › **Clear Reply** makes a reply stop replying (the
  studio's "clear stub", `PATCH /api/items/:id {stubOf: null}`,
  `Backend::clear_stub`); its text stays. Post › **Mark Selection as
  Generated** wraps the selection as `[TK]impyrt=…[/TK]`, asking first when
  it holds a gap. Edit › **Link from Clipboard** links the copied address
  over the selection with its trackers stripped (`blyg_core::links::clip`,
  the studio's `links.ts`, shared with the web app). Edit › **Attach Image
  or Video…** picks a file for the drop and paste upload, and names a file
  the blyg can't take in the studio's words. None has a key, as in the
  studio; all are in the command palette. `crates/blyg-app/src/app/`
  (`copy_text.rs`, `clip_link.rs`, `stub_clear.rs`, `mark_generated.rs`,
  `attach.rs`).
