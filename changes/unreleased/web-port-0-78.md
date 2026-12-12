section: Added

- **Web app: studio 0.78's additions.** On blygger-studio 0.78 or later the
  web app has the unsubscribe trash (⚙ Blyg › Subscriptions ends with
  **Trash · N**, "deleted after 30 days": each source with what it kept and
  the days left, **Restore** and **Delete now**, asked twice; hidden while
  empty, and no buttons for a sign-in that can't restore or delete); the
  studio's refusal of a blyg you already follow under another address, and
  the same-blyg line on a flagged subscription; the **Aa** formatting row
  under the editor (the desktop's own transforms, each one undo step, open
  or closed per browser); **Discard** in plain view while a published post
  has edits; images resized before upload as the studio does (over 2400 px
  or 5 MB; GIF and SVG untouched; kept only if smaller), the avatar too;
  the TK position warning; the avatar, "Use the avatar in link previews",
  "Each blog in your blogroll as its own link" and "Start the change note
  with the label" in Settings; and the [[ picker's newest/oldest order,
  kept in the browser (`crates/blyg-web/src/web_trash.rs`, `web_format.rs`,
  `web_editor.rs`; `www/trash.js`, `www/format-row.js`,
  `www/image-shrink.js`).
- **Web app: opens on Reading.** A plain load of `/burrow/` lands on
  Reading (the Feed), on a desk and a phone, as the studio and the desktop
  app do: opening to read a post takes one input instead of two. An
  address that names a view, or the place a reload keeps, still wins
  (`www/app.js`). A first start draws the Feed once its list and rank are
  in (at most 1.5 s), instead of moving cards as it fills, and reads the
  rank once.
