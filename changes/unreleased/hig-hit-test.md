section: Fixed

- **Accessibility: VoiceOver finds what's under the pointer.** On the Mac,
  anything that asks for the element at a point (VoiceOver's mouse tracking,
  Hover Text, Accessibility Inspector) got the whole window for everything
  Burrow draws itself: tabs, the toolbar, lists, fields and buttons. It now
  gets the element. Web pages and a post's text in the Reader already
  answered (`crates/blyg-app/src/platform.rs`, HIG plan 01).
