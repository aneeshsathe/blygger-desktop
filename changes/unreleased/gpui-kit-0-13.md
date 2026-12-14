section: Development

- **GPUI: gpui-kit 0.6.6 → 0.13.0 (gpui-pre 0.3.6 → 0.3.16).** Phase 1
  of the HIG plan, stepped through 0.8.1, 0.9.1, 0.11.0 and 0.12.0. The
  cmd of a ⌘-click (`Modifiers::secondary`, `keymap::secondary_held`) now
  asks the app which platform it runs on, and key bindings load through
  the app's keyboard mapper. Windows open on the event loop's next turn,
  so `open_main` hands back a task: a Dock command after File › Close
  Window runs once the window it reopens is open (`menu_bar.rs`), a
  second request while a window is opening opens no second one (main
  window, About, quick capture), and "Capture in Burrow" quotes sent
  while the panel opens land in it. The main window picks its first
  screen (Reading, or a demo scene) before its first frame. Animations
  follow GPUI's executor clock, so in tests they move only while a test
  waits: `test_wait::settle` and `still` step that clock as they let real
  time pass. gpui-kit is built with its `gpui-pre` feature, and GPUI now
  brings accesskit 0.25.2.
