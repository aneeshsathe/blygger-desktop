section: Added

- **Accessibility: the panels and their sheets are named.** Every button,
  chip, link and row in the extensions (the ⌃⌘P palette, the permission
  and manage sheets, the notes library), the onboarding and tours, the
  upkeep sheets (stale quotes, signals, alt text, housekeeping), the AI
  helpers and their settings, the Site sheet, the web pane and its macros,
  profiles, contacts and sent mentions, Nearby and the notes drawer now
  has a role and a name in the accessibility tree that VoiceOver and
  Narrator read. Their lists say each row's place and which is selected,
  their tabs which is open, their choices (a theme, a typeface, what
  Nearby matches) are radio buttons, disabled controls are marked so, and
  the sheets that are their own windows (the palettes, the Site sheet,
  profiles, onboarding, What's new) are dialogs named by their titles.
  Their text fields are named too (Search contacts, Address, Alt text,
  the API key fields), and a key or token typed in one is never read out.
  Checked in tests against the tree GPUI builds, not yet with a screen
  reader.
