---
name: verify-burrow
description: Prove a Burrow UI change works in the real app, with a screenshot of its own window as evidence. Use before calling any user-visible change done, when asked to run, screenshot or check the app, or when tests pass but you haven't seen the screen.
---

# Verifying Burrow in the real app

Tests passing is not proof a screen works. Run the debug build on sample data,
play a demo scene through the user's path, and capture the app's own window.
`scripts/verify/burrow-verify.sh` does each step; it is macOS only.

The script refuses what would touch real data: it always runs fake mode (sample
data, in-memory tokens, no blyg), puts config and data in a throwaway dir,
runs only a `.../debug/blygger` build (never `/Applications/Burrow.app`), never
takes focus, and refuses to override `BLYGGER_FAKE`, `BLYGGER_DATA_DIR`,
`BLYGGER_CONFIG`, `BLYGGER_TEST_TOKEN` or `HOME`. Never send synthetic
keystrokes or clicks to the OS, and never `pkill` by name.

## Launch

```sh
export CARGO_TARGET_DIR=<your own target dir>
cargo build -p blyg-app
scripts/verify/burrow-verify.sh launch <scene> [BLYGGER_THEME=paper ...]
```

It prints the **run dir**. Ready means usable: the app printed
`blygger: demo <scene> ready` (every scene step has run, `demo.rs`) and owns an
on-screen window; it then holds `BURROW_VERIFY_HOLD` (1.5 s) for the scene's
last animation. It gives up after `BURROW_VERIFY_WAIT` (120 s) and stops the
app. `scripts/verify/burrow-verify.sh scenes` lists the scenes (the build's
`blygger +scenes`, from the registry in `crates/blyg-app/src/scenes.rs`); an
unknown `BLYGGER_DEMO` stops the app and names near matches. Teardown is
`stop` (below).

## Doctor

```sh
scripts/verify/burrow-verify.sh doctor <run dir>
```

Read-only. Checks the PID is still the binary this run started, that it is a
debug build, that the scene played, that `app.log` has no panic, that the app
owns a window, and that its data dir is the run's throwaway one. Exit 1 on any
`FAIL`: fix that before reading anything into a screenshot.

## Accessibility audit

```sh
scripts/verify/burrow-verify.sh ax <run dir>        # one scene, after doctor
scripts/verify/burrow-verify.sh ax-all [scene ...]  # launch, ax, stop per scene
```

Read-only: HIG plan 01's oracle O2. `ax` checks one run, so one scene;
`ax-all` walks the scenes you name, or every scene in `scenes` (about
15 s each, so the whole list takes hours), and prints a verdict per scene;
Ctrl-C between scenes stops the app it started.
`scripts/verify/axdump.swift` reads the run's app's accessibility tree (what
VoiceOver gets) as JSON lines into `<run dir>/ax.jsonl`;
`scripts/verify/axcheck.py` checks it and writes `<run dir>/ax.txt`.

The law, in one window: each toolbar button the build's `blygger +toolbar`
lists (read with the run's config; it refuses when `show-buttons = false`) is
an element whose `AXIdentifier` is `toolbar.<Action>` (`toolbar::ax_id`, e.g.
`toolbar.Publish`; set it with GPUI's `.accessibility_id`), named exactly by
one of the row's names (title, description or a title element's text; a trailing "…"
or key aside, so "New folder" is not "New"), with a press action unless it
says it's disabled. Every row marked `always` must be there, and one of the
Delete/Withdraw slot. And no actionable element (a press action, or a
button-like role) is nameless; a name needs a letter or digit. AppKit's
traffic lights, the window's own buttons, are left out: VoiceOver names them
by subrole. Last, the pointer finds what is under it: AX, asked what is at an
element's own centre, answers with the element or something inside it, not the
window, its container or nothing (`platform::forward_hit_tests`). The summary
counts the answers that are right for another reason: a web view's content, an
element drawn over this one, a title-bar button's own groups.

Exit 0 `PASS`, 1 `FAIL` (one line per violation), 2 `INCONCLUSIVE` or
refused. A dump that didn't settle, was capped, hit AX errors, or whose count
disagrees with its header is inconclusive, not a pass. GPUI builds the tree
when an AX client first asks, so the dumper re-reads (bounded, 10 s) until
the element count holds for three reads *and* some window's app view has
children. From outside, a tree that never activated and one with nothing in
it read the same, so an empty view in the window the toolbar is checked in
is inconclusive; an empty view in another window (Quick capture, About) is a
warning line, and doesn't hide the main window's failures. AX errors make a
dump inconclusive first, since a hung app also reads as having no window.

It only copies attributes and action names: never `AXPerformAction`, never an
attribute setter, so nothing reaches the app as input. macOS still asks for the
Accessibility grant (System Settings › Privacy & Security › Accessibility) for
the terminal that runs it, so the step runs locally and never on CI; without
the grant it exits 2 and says so. It refuses a run dir outside
`BURROW_VERIFY_OUT`, a run whose binary isn't a `.../debug/blygger` build, and
a PID that isn't (or stops being) the app the run started.

Today GPUI's view is empty in most scenes (blyg-app sets no `.role(`, and
GPUI exposes only elements with an id and a role), so most scenes are
inconclusive; see `docs/hig-plan/01-accessibility-input.md` (O2, A1) for the
work that makes them pass. Don't weaken the law to pass a scene.

## Bundled runs and the menu bar

```sh
scripts/verify/burrow-verify.sh launch --bundle <scene>   # or: run --bundle <scene>
scripts/verify/burrow-verify.sh menu <run dir>
```

A bare `blygger` has no bundle, so nothing in `packaging/Info.plist.in`
(Services, URL schemes, the bundle's name and icon) applies to it. `--bundle`
builds `Burrow Verify.app` inside the run dir around a copy of the debug
binary (an APFS clone, never a link: signing writes into it), fills the plist
as `scripts/bundle.sh` does, and signs it ad-hoc (`codesign -s -`, never
`scripts/sign.sh`, which notarizes when release credentials are set). Its
bundle ID is the real one plus `.verify` (`org.blygger.desktop.verify`) and
its name is `Burrow Verify`: the script refuses the real ID, so
LaunchServices, preferences and saved window state never mix with the
installed app's. The same refusals hold (a debug build only, fake mode and the throwaway data
dir and config forced), and `<run dir>/bundle-Info.plist` keeps what the
system was told, with `~` for your home folder. Other evidence (`run.env`,
`app.log`) may hold full paths: read it before sharing it.

The bundle stays fake when the script isn't the one starting it.
LaunchServices can start it by itself: a Services pick, a Dock recent, reopen
at login, a Finder double-click, a URL scheme it declares. The data dir,
config and Keychain service are then the real app's, since they're constants.
So its Info.plist carries an `LSEnvironment` with the same variables `launch`
forces (`BLYGGER_FAKE=1`, the run's own data, config and extensions dirs, no
updates, no activation), and the app refuses to start from a bundle whose ID
ends `.verify` without fake mode, its own data dir and its own config (an
empty variable, or the default data dir by name, doesn't count). It refuses every
`+action` there too, except `--version`, `+help`, `+scenes` and `+ext`, which
read no config or data (`platform::verify_bundle_refusal_for`). `+ext <name>`
is how the app starts a bundled extension, with every `BLYGGER_*` scrubbed. The paths in
`LSEnvironment` are absolute: a bundled launch resolves the evidence dir
first. Only one bundled run lives at a time, since they'd share the
`.verify` ID; a lock in the account's temp dir holds that across evidence dirs. `launch --bundle` refuses while another is live under
`BURROW_VERIFY_OUT`, counting one still building its bundle (its `run.env`
is a marker until the app starts). It first unregisters and deletes the
bundles of runs whose app is gone.

The script runs the binary inside the bundle directly, not through `open`.
That keeps the bundle's identity (macOS takes the main bundle from the
executable's path, so the plist, ID, name and icon all apply). It also keeps
the PID the script signals, passes the environment, and nothing activates the
app. `open -g` would launch it unfocused too, but the script would lose the
PID and the environment, so it isn't used. Expect LaunchServices to know the
bundle anyway: a GUI app checks in with it when it starts, which very likely
registers the bundle. The Services menu (built by `pbs`) and URL-scheme
routing may still not offer it until it's registered properly, so
`launch --bundle --register <scene>` registers it (`lsregister -f`) for those
checks. For the run, other apps' Services menus then show "Capture in Burrow
Verify", and a scheme the bundle declares may route to it rather than the
installed app.

A `launch` that fails or is interrupted cleans up after itself: before the
app starts its run dir goes, after that it is stopped and the evidence kept.
`stop` signals a PID only if it is still the process the run started (path and
start time) and that is a debug build or the run's own bundle.

`stop` (and Ctrl-C during `run`) cleans up whatever `.app` the run dir holds,
not what `run.env` names, and only under `BURROW_VERIFY_OUT`. It unregisters
it (`lsregister -u`), deletes it, refreshes Services (`pbs -update`), and drops
the `.verify` ID's files: preferences, saved state, and its `Caches`, `WebKit`
and `HTTPStorages` folders. Never the real ID's. A step that's refused warns,
and the rest goes on.

`menu` reads the run's app's menu bar through AX (`axdump.swift --menu`:
titles, key equivalents and glyph keys such as ↩ ⌫ arrows and F-keys, check
marks, enabled state; it opens and presses nothing) into
`<run dir>/menu.jsonl`, with an outline in `<run dir>/menu.txt`. It never
reads into the Apple menu, which is macOS's and holds your recent documents
and account name, nor into the Services submenu, which lists the tools on this
Mac (its title is kept). A dump that did, or that holds the account's or the
Mac's name anywhere, is deleted and the step exits 3, which fails
`run --bundle` too; it says how many rows, never the text. The enabled
state is AppKit's last validation, which runs when a menu opens, so a menu
nobody opened may show it stale. `menu` needs the Accessibility grant, as `ax`
does, and works on a bundled or bare run. `run --bundle` includes it (a
missing grant is a note there, not a failure). It exits 2 when there's no
menu bar, or the read was capped or hit AX errors. `ax` works on a bundled
run too.

## Drive

A scene is the driver: `BLYGGER_DEMO=<scene>` calls the same methods the keys
call, from inside the app. Every scene is a row in
`crates/blyg-app/src/scenes.rs` (its name and area); `demo.rs` sends each step
to its area's handler (`demo.rs`, `reading/demo.rs`, `notes/drawer.rs`,
`settings_page.rs`, upkeep, …), which matches on the `Scene` variant. To
check a new behaviour, add a scene for it (a registry row, then an arm in its
handler; steps 0, 1, 2 run at about 0.4, 1.3 and 2.5 s) rather than poking
state from outside. Extra `BLYGGER_*` variables tune
a scene (`BLYGGER_DEMO_SCROLL=bottom`, `BLYGGER_THEME=<name>`;
`BLYGGER_TEST_SPELLING=windows` shows the app's text as Windows spells it,
`Ctrl+B` for `⌘B`, in a debug build: the wording only, not the keys). A starting
config goes in `BURROW_VERIFY_CONFIG=<file>` (only `*.example.com` and
localhost URLs). The feature map below names the scenes per feature.

## Evidence

```sh
scripts/verify/burrow-verify.sh shot <run dir> [name]
```

Captures only the windows the run's PID owns (`screencapture -l`, window ids
from `winid.swift`) into `<run dir>/shots/<name>-<window id>.png`. Run dirs
live in `BURROW_VERIFY_OUT` (default `target/verify/`); `run.env` and
`app.log` stay with the shots after cleanup. Shots taken while the Mac is
locked are refused: `launch` and `shot` exit 2 while `ioreg -n Root -d1 -a`
says `IOConsoleLocked` is true (the 0.28 user-testing pass took its shots
that way and missed obvious layout bugs), so unlock it and run again; never
work around it. A shot that comes back one flat colour (checked by
`scripts/verify/shotcheck.swift`) is renamed `*.BLANK.png` and fails the
shot. Open the PNG and look at it:
check the thing the change is about, not just that a window appeared. Report
the PNG paths with your result.

## Cleanup

```sh
scripts/verify/burrow-verify.sh stop <run dir>
```

Signals only the PID it started (after checking it is still that binary), then
deletes the run's data and config; the evidence stays.

`scripts/verify/burrow-verify.sh run <scene>` does launch, doctor, shot and
stop in one go. Prefer it, or put `launch`, `shot` and `stop` in one shell
command: where a command gate lets one app on screen at a time, the launched
app holds that turn, so a `shot` sent as a separate command waits for it and
is refused.

## Feature map

`features/README.md` names Burrow's main features and how to reach each one
through a scene. If a scene's sample data can't show a journey, write that
under the feature's Gotchas; never weaken the journey to make it pass.

## Keeping it working

- `crates/blyg-app/tests/verify_script.rs` runs `burrow-verify.sh selftest`
  (the scene list and the refusals, a locked screen and a blank shot among
  them, the `ax` checker over canned dumps, a throwaway bundle built and
  checked but never launched, and the menu outline over a canned dump) in
  `cargo test` on macOS. The live `ax` and `menu` steps need the
  Accessibility grant, so no test runs them.
- `scenes.rs`'s tests fail on a feature file naming a scene that doesn't
  exist, so renaming a scene means updating the feature files with it.
- Those checks prove the names, not that each feature still renders.
  `user-testing-pass` walks only the features an update touched (plus one
  everyday journey), so `burrow-release` runs every mapped feature's
  starting scene live before each release.
