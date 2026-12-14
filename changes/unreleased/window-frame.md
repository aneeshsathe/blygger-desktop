section: Added

- **Window: Burrow reopens where you left it.** The main window's size and
  place, and the display it was on, are kept in `state.json`
  (`window_frame`) when it moves or resizes (once the drag stops) and when
  you quit, and the next launch opens it there, maximized if it was. A
  frame on a display that's no longer connected reopens centred on the main
  one, and one too big for its display shrinks to fit. Which screen and post
  the window shows still starts on Reading.
