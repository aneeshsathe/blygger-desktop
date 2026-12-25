section: Added

- **Web app: your blyg's settings, as the studio has them.** ⚙ Settings now
  follows the studio's Settings page, section by section and in its order
  (General, Feed, Appearance, Links, AI, Housekeeping, Network,
  Extensions), and sets what it sets: Mode (Publish or Notebook), the
  dictionary (your words added or removed, an installed set looked at or
  removed after asking; saved at once), update alerts and the release
  feed, video clips (largest clip up to your blyg's ceiling, most clips),
  the home page's order, the front page and the address of your latest
  posts, the public theme and typeface, the main menu (where it sits, its
  threads in order, your links and the standard links), a model for each
  AI function with the TK house style, drafted change notes and the
  summaries' instructions, Webmentions, collection feeds, and the studio's
  extensions on or off. Each card shows only where your blyg reports its
  settings, and a save sends only what changed
  (`crates/blyg-web/src/web_settings.rs`). Not here: the studio's own
  palette, the custom-theme editor (a custom theme your blyg has can be
  chosen), and AI provider keys, which no API sets.
