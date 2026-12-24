section: Added

- **`blygger://` links.** Another app, a bookmarklet or a Shortcut opens
  Burrow at a place: `blygger://capture?text=…&url=…&title=…` opens quick
  capture holding the text as a quote, `blygger://new` a new post,
  `blygger://open/<id>` your post, `blygger://reading` Reading. A link only
  opens something; nothing is saved or sent until you do it. The docs have a
  Safari bookmarklet and a Shortcuts recipe (`deeplink.rs`,
  `site/src/links-and-sharing.md`).
- **Share… and Print….** Post › Share… hands a published post's address and
  title to the system's share sheet, opened at the window's centre, and a
  reading post's right-click menu has it too, for the post's page. On a
  draft or a private post it says there's nothing to share. File › Print…
  (⌘P) prints the preview, and says to show the preview first while there
  is none; the command palette dims both with the same reasons. Share… is
  macOS's alone: Windows has no share sheet yet, and Post › Copy Link does
  what it would (`share.rs`, `app/system_entry.rs`).
- **Notifications, if you want them.** Settings › Notifications turns on a
  notification when someone responds to one of your published posts, or a
  regenerated agentic edition is ready, only while Burrow is in the
  background (`notifications = true` in the config file). macOS asks for
  permission when you turn it on, not at launch, and Settings says so; if
  it's refused, the setting goes back off and Settings says to allow Burrow
  in System Settings › Notifications. On Windows nothing is shown yet, and
  Settings says that too.
  One notification per post; clicking it opens the post; the Dock icon counts
  the posts with unread responses (`notify_sink.rs`, `blyg_core::notify`).
