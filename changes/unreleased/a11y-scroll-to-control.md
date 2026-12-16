section: Fixed

- **Accessibility: a control out of view can be reached and pressed.** When
  a screen reader asks for a control that is scrolled out of view, in
  Settings, a sheet, the Reader or a list inside a page, Burrow now scrolls
  to it, no further than it takes. A press on one scrolls to it first and
  then presses it; before, it could press whatever was drawn at that place
  instead. A control under a sheet isn't pressed through it. Buttons that
  can't be used now, and rows that do nothing when clicked, no longer offer
  a press. Nothing changes for the pointer or the keyboard. Checked in
  tests, not yet with VoiceOver or Narrator; text fields don't answer a
  request to scroll to them yet.
