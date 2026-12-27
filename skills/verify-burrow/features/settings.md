# Settings

## Sub-features

- A window of its own ("Burrow Settings", since 0.36.0) holding one page of
  the config file's options: theme, fonts, writing, reading, AI,
  extensions, the blyg's own settings.
- Changes write the Ghostty-style config file; the app reloads it.

## How to get to it (user POV)

Burrow › Settings… (⌘,), or the toolbar's settings button.

## Driving it with burrow-verify

| Scene | Shows |
|---|---|
| `settings` | Settings opened as a user does |
| `settings-full` | the page with the blyg's changelog loaded |
| `settings-full` + `BLYGGER_DEMO_SCROLL=bottom` | the end of the page |
| `settings-count-read` | READ MARKS' own row, "Count an entry as read" (when I see it / when I open it / only when I mark it) and how time on screen is measured |
| `settings-background-keys` | the keyboard on BACKGROUND's second rule (⇥ until the cursor is on BACKGROUND, below READ MARKS, then →): focus ring, ✓ / ○ off states, Withdrawn shown as fixed |
| `tb-settings` | the toolbar's way in |
| `site-studio-theme` | the blyg's own settings: Blyg › Site… › Appearance, scrolled to "Studio theme" and its swatches |
| `blyg-setup-walk` | Blyg › Set Up Your Blyg… on a blyg never set up: the walk at its first step |
| `blyg-whats-new-walk` | the same on a blyg whose studio has settings newer than it saw: the what's-new walk, only the steps with new settings |

```sh
scripts/verify/burrow-verify.sh run settings-full BLYGGER_DEMO_SCROLL=bottom
```

## Gotchas

- These scenes end with two windows: Settings in front of the main window.
  `shot` captures every window the app owns, so a run has a shot of each
  (`<name>-<window id>.png`); the Settings one is 720 pt wide at 100%. A
  `BLYGGER_SNAPSHOT` frame is the Settings window's (`demo::scene_window`).
- Settings has its own fixed size: `BLYGGER_SNAPSHOT_WIDTH` / `_HEIGHT`
  size only the main window behind it.

- The run's config file starts empty (or from `BURROW_VERIFY_CONFIG`), so the
  page shows defaults. A setting changed in the scene is written to the run's
  throwaway config, never `~/.config/blygger/config`.
- The blyg's own settings come from the fake backend; there's no server to
  disagree with.
