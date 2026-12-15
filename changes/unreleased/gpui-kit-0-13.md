section: Development

- **GPUI: gpui-kit 0.6.6 → 0.13.0** (gpui-pre 0.3.6 → 0.3.16, with taffy
  0.16, resvg 0.49 and accesskit 0.25.2). Windows open on the event loop's
  next turn, so `open_main` hands back a task. Animations follow GPUI's
  executor clock: in tests they move only while a test waits
  (`test_wait::settle`, `still`).
