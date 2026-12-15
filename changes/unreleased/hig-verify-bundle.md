section: Development

- **HIG plan 04, T8: bundled verify runs and a menu-bar dump.**
  `scripts/verify/burrow-verify.sh launch --bundle <scene>` (and
  `run --bundle`) wraps the debug binary in a throwaway, ad-hoc signed
  `Burrow Verify.app` inside the run dir, its Info.plist filled from
  `packaging/Info.plist.in` with the bundle ID `org.blygger.desktop.verify`
  (the real ID is refused) and an `LSEnvironment` that keeps it in fake
  mode on the run's own dirs even when LaunchServices starts it (the app
  refuses a `.verify` bundle without fake mode and its own data dir and
  config), and runs it with the same
  fake-mode refusals, one bundled run at a time;
  `--register` also registers it with LaunchServices for Services and
  URL-scheme checks, and `stop` unregisters and deletes it. The new `menu`
  step reads the app's menu bar through AX (read-only,
  `scripts/verify/axdump.swift --menu`) into `menu.jsonl` and `menu.txt`. It
  leaves out the Apple menu and what's inside Services, and deletes a dump
  that holds the account's or the Mac's name. A launch that fails or is
  interrupted leaves no app, bundle or marker, and `stop` signals only the
  process its run started.
