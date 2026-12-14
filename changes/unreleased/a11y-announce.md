section: Added

- **Accessibility: announcements.** A screen reader now hears the results
  that matter without the focus moving there, once each and without being
  flooded. Toasts are said as they come; a failed publish is said at once
  (assertive), a published one politely. The sync state is said as it goes
  offline or fails and as it recovers, no longer at every change of the
  waiting count. An AI helper that writes at the caret says it's done. In
  the lists the keyboard drives from a field (Posts from the omnibar, the
  command palette, the mention popup, the link picker), ↑/↓ say the row
  reached ("Harbour notes, 3 of 20"), and typing says how many are left
  ("4 posts") once it pauses. On macOS this asks VoiceOver directly
  (`NSAccessibilityAnnouncementRequestedNotification`); on Windows it
  speaks through a live region. Checked in tests through a recorder, not
  yet with VoiceOver or Narrator.
