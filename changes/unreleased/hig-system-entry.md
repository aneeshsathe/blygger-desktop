section: Added

- **`blygger://` links.** Another app, a bookmarklet or a Shortcut opens
  Burrow at a place: `blygger://capture?text=…&url=…&title=…` opens quick
  capture holding the text as a quote, `blygger://new` a new post,
  `blygger://open/<id>` your post, `blygger://reading` Reading. A link only
  opens something; nothing is saved or sent until you do it. The docs have a
  Safari bookmarklet and a Shortcuts recipe (`deeplink.rs`,
  `site/src/links-and-sharing.md`).
- **Share… and Print….** Post › Share… hands a published post's address and
  title to the system's share sheet (dimmed for drafts and private posts), and
  a reading post's right-click menu has it too. File › Print… (⌘P) prints the
  preview, dimmed while there is none (`share.rs`, `app/system_entry.rs`).
- **Notifications, if you want them.** Settings › Notifications turns on a
  notification when someone responds to one of your published posts, or a
  regenerated agentic edition is ready, only while Burrow is in the
  background (`notifications = true` in the config file). macOS asks for
  permission when you turn it on, not at launch.
  One notification per post; clicking it opens the post; the Dock icon counts
  the posts with unread responses (`notify_sink.rs`, `blyg_core::notify`).
