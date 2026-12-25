# 02 · App structure, windows and patterns (HIG, macOS 27 era)

> Part of the HIG plan: start at [README.md](README.md). Task and oracle IDs are local to this file; the README prefixes them with the file number (e.g. `02:T7`).

Planner 2 of 4. Scope: UX behaviour (menus, windows, settings, undo, launch/restore, onboarding,
feedback, modality, search, files, drag and drop, full screen, notifications, loading, help, Dock).
Visual styling is not covered here. Written 2026-12-13 against `main` of blygger-desktop. Nothing in
the repo was changed.

**Sources.** HIG mirror `docs/private/hig/` (cited as *page › heading*). Library facts come from
the scout's `docs/private/hig-plan/00-resources.md` (cited as *00-resources*). I didn't research
libraries again.

**Legend.** **V** means verified: I read the code, the HIG text or the GPUI source in
`~/.cargo/registry`. **I** means inference that still needs checking. Severity:
**S1** = the HIG calls it essential, or every Mac user hits it (a missing standard menu or key).
**S2** = a clear guideline miss users will notice. **S3** = polish or optional. **OK** = complies.

---

## 1. Requirements and current state

### 1a. Standard menu-bar audit (*the-menu-bar*)

What Burrow builds: `menus_with` in `crates/blyg-app/src/main.rs:405-655`. It has 116 action items
and 18 separators (V, counted). The menus are, in order: **Burrow** (411), **Edit** (430, with
**Format** as a *submenu* at 442 and **Spelling** at 467), **Post** (478), **Blyg** (530),
**View** (613) and **Help** (644). Windows shows the same tree through the title-strip "Menu" button,
`windows_menu.rs:1-8`, which reads `get_menus` (V). `menu_tests::menus_match_the_keymap_table`
(main.rs:658) ties every item to `keymap::table()` (V). (Since T0 the bar is
`menu_bar::bar`, one tree per platform, and that test is
`menu_bar_tests::menus_match_the_keymap_table`.)

**Menu order** (*the-menu-bar › Anatomy*: App, File, Edit, Format, View, app-specific, Window, Help)

| Requirement | Burrow | Sev |
|---|---|---|
| App-specific menus sit between View and Window (*› App-specific menus*) | Post and Blyg come **before** View (main.rs:478, 530 vs 613) **V** | S2 |
| Format is top-level, after Edit (*› Anatomy*, *› Format menu*) | It's a submenu of Edit (main.rs:442) **V**. The Format menu may be left out if the app has no formatted text, but Burrow has 16 format commands | S2 |
| Window menu exists even with one window, with Minimize and Zoom (*› Window menu*: "Provide a Window menu even if your app has only one window") | **Not found** (V: no menu named "Window" in main.rs; grep over src) | **S1** |
| View menu exists (*› View menu*) | Yes (613) **V** | OK |
| Order of app-specific menus is most general first, mirroring the hierarchy (*› App-specific menus*: Mail's Mailbox → Message) | Post (specific) comes before Blyg (general) **V** | S3 |
| One-word menu titles (*› Best practices*) | Burrow, Edit, Post, Blyg, View, Help **V** | OK |
| File menu, or rename/remove it if the app handles no files (*› File menu*) | No File menu **V**. Allowed by the HIG, but New Post, Close, Import/Export OPML and Quick Capture have no File-shaped home | S3 |

**App menu** (*the-menu-bar › App menu*)

| Item, std key | Burrow | Sev |
|---|---|---|
| About Burrow, first, alone in its group | Yes, with separator (415-416) **V** | OK |
| Settings… ⌘, | Yes (417; keymap.rs:493) **V** | OK |
| App-specific config items after Settings | Check for Updates…, Open Config File, Reload Config (418-420) **V**; Quick Capture, Connect…, Disconnect… (421-424) are not app configuration **V** | S3 |
| Services submenu | **Missing**. GPUI supports `MenuItem::os_submenu(.., SystemMenuType::Services)` (gpui-pre 0.3.6 `app_menu.rs:70`, `gpui-pre-macos platform.rs:470` calls `setServicesMenu_`) **V**; *00-resources* agrees. Burrow already *provides* a service (`capture_service.rs:4`) | **S1** |
| Hide Burrow ⌘H, Hide Others ⌥⌘H, Show All | **Missing**. GPUI has `cx.hide()`, `hide_other_apps()`, `unhide_other_apps()` (gpui-pre `app.rs:1388-1398`) **V**. keymap.rs:2153-2154 *reserves* ⌘H and ⌥⌘H but nothing handles them, so ⌘H does nothing in Burrow (**I**, high confidence: AppKit only hides via a menu key equivalent) | **S1** |
| Quit Burrow ⌘Q | Yes (426; keymap.rs:513) **V** | OK |
| Option-alternates (Quit and Keep Windows; *› Dynamic menu items*) | GPUI has no `isAlternate` support (V: no `setAlternate` in gpui-pre-macos). Allowed: dynamic items must never be the only route | S3 (n/a) |

**Edit menu** (*the-menu-bar › Edit menu*, *edit-menus*, *undo-and-redo › macOS*)

| Item, std key | Burrow | Sev |
|---|---|---|
| Undo ⌘Z / Redo ⇧⌘Z at the top | Yes (433-434) **V**. Labels are always plain "Undo"/"Redo"; the HIG says name the target ("Undo Typing") | S2 |
| Cut, Copy, Paste, Select All | Yes (436-439) **V**, wired as plain GPUI actions, not `OsAction` (AppKit `cut:`/`copy:`). The browser pane forwards them itself (`browser/view.rs:1270` `fwd::<Copy>("copy:")`) **V** | S3 |
| Paste and Match Style (⌥⇧⌘V) | **Missing** **V**. For a Markdown composer this could mean "paste as plain text, no conversion" (**I**) | S2 |
| Delete | **Missing** **V** | S3 |
| Find submenu (Find ⌘F, Find Next ⌘G, Find Previous ⇧⌘G, Use Selection for Find ⌘E, Jump to Selection ⌘J) | **Missing**. "Find…" lives in **Post** on ⌘L (keymap.rs:315). **⌘F is bound to nothing** (V: only ⌥⌘F Focus, keymap.rs:1358). ⌘G, ⇧⌘G, ⌘E and ⌘J are taken by other commands (table 1b). The HIG allows Find in File when it finds objects (*› Edit menu*: "Determine whether Find menu items belong in the Edit menu") | **S1** (⌘F) |
| Spelling and Grammar submenu (Show Spelling ⌘:, Check Document Now ⌘;, Check While Typing…) | Only "Check Spelling While Typing", checked (467-470) **V** | S3 |
| Substitutions, Transformations, Speech | Missing **V** | S3 |
| Start Dictation, Emoji & Symbols (added by the system) | Unknown. Whether AppKit adds them to a GPUI-built Edit menu is **I**; check it with a screenshot | S3 |

**View menu** (*the-menu-bar › View menu*)

| Item, std key | Burrow | Sev |
|---|---|---|
| Enter/Exit Full Screen ⌃⌘F | **Not in the menu** **V**. Reserved but unhandled (keymap.rs:2163). GPUI has `window.toggle_fullscreen()` (gpui-pre `window.rs:6421`) **V**. Whether AppKit adds the item to a menu titled "View" by itself is **I** | **S1** |
| Show/Hide items name the current state (*› View menu*: "Ensure that each show/hide item title reflects the current state") | "Show/Hide Browser Pane" (638) is fixed text. Preview, Focus, Quiet Writing, Nearby Thoughts, Notes (Sources Pane is in Blyg, Formatting Buttons in Edit › Format) are toggles with **no checkmark** **V**. Only Spelling uses `.checked()` (470) **V** | S2 |
| Show/Hide Sidebar | Sources Pane (Blyg menu, 551) does the job but sits in the wrong menu **V** | S3 |
| No window-management items in View | Holds Command Palette, Open Browser… and Left/Right Post focus (625, 633-637) **V**. These are navigation, not appearance | S3 |

**Window menu** (*the-menu-bar › Window menu*)

| Item, std key | Burrow | Sev |
|---|---|---|
| Minimize ⌘M | **Missing**. ⌘M is reserved but unhandled (keymap.rs:2155). GPUI has `window.minimize_window()` (window.rs:6416) **V** | **S1** |
| Zoom | **Missing**. GPUI has `zoom_window()` (window.rs:2835) **V** | **S1** |
| Bring All to Front + list of open windows | Missing. A menu titled exactly "Window" becomes AppKit's `windowsMenu` (gpui-pre-macos `platform.rs:290-293`) **V**, and AppKit then fills in the window list (**I**, standard AppKit behaviour) | S2 |
| Show/hide panels (optional) | Notes / Nearby / Browser panes are in View. Fine | OK |

**Help menu** (*the-menu-bar › Help menu*, *offering-help*)

| Item | Burrow | Sev |
|---|---|---|
| *Burrow* Help as the first item | **Missing**. Help holds Burrow Tutorial, then About Burrow (647-650) **V**. A docs site exists (`site/src/getting-started.md`, `keys.md`, `releases.md`) **V** | S2 |
| Extra items (release notes, …) after a separator, few in number | Has none. Release notes are reached only through the what's-new card (`onboarding/whats_new.rs:1-8`) **V** | S3 |
| No duplicate About on macOS | About is in Help too (650) **V**. Help › About is the *Windows* convention, so it should be platform-split | S3 |
| Help menu search field (macOS adds it to the Help menu) | **I**. GPUI never calls `setHelpMenu:` (V: grep). AppKit may still find a menu titled "Help". Needs a screenshot | S2 |
| ⌘? opens the Help menu (*keyboards*) | Reserved as `cmd-shift-/` (keymap.rs:2168) **V**. Works only if AppKit recognises the Help menu (**I**) | S2 |

**General menu rules** (*menus*, *the-menu-bar › Best practices*)

| Rule | Burrow | Sev |
|---|---|---|
| Show the same items always and disable the unavailable ones, never hide them | GPUI validates items (`validateMenuItem:` in gpui-pre-macos `platform.rs:136`, using action availability) **V** at the mechanism level. Live behaviour per item is **I** | OK |
| "Be mindful of menu length" (*menus › Organization*) | **Blyg has ~37 items, Post ~31** (main.rs:478-610) **V** | S2 |
| Ellipsis on items that need more input (*menus › Labels*) | Used consistently (Publish…, Withdraw…, Settings…) **V**. "Find…" focuses a field, which is fine | OK |
| Toggled item: a checkmark or a changeable label (*menus › Toggled items*) | "Save / Remove from Saved" (513) and "Fragment ⇄ Thread" (487) show both states at once **V** | S2 |
| Prefer a submenu to a term repeated in more than two items (*menus › Submenus*) | Image Small/Medium/Full Width (458-460), and three "Subscribe…" items **V** | S3 |

### 1b. Standard keys bound to something else (*the-menu-bar › Best practices*: "Support the keyboard shortcuts defined for the standard menu items you include"; *keyboards › Standard keyboard shortcuts*)

This overlaps with the input planner. I list only the keys that belong to *standard menu items*.

| Std key → std meaning | Burrow binding (keymap.rs) | Sev |
|---|---|---|
| ⌘F Find | **unbound** **V** (Find is ⌘L, :315) | **S1** |
| ⌘W Close window | bound only in the About window (:1307). Does nothing in the main window **V** | **S1** |
| ⌘M Minimize, ⌘H Hide, ⌥⌘H Hide Others, ⌃⌘F Full Screen | reserved, no handler **V** (:2153-2163) | **S1** |
| ⌘G / ⇧⌘G Find Next/Previous | AiGenerate / AiShorten (:708, :718) **V** | S2 |
| ⌘E Use Selection for Find | TogglePreview (:355) **V** | S2 |
| ⌘O Open… | OpenPermalink, "Open on the Web" (:464) **V** | S2 |
| ⌘T Show Fonts | ToggleKind (:348) **V** | S3 |
| ⌘J Jump to Selection | ShowLineage (:759) **V** | S3 |
| ⇧⌘S Save As/Duplicate | ShowSubscriptions (:741) **V** | S3 |
| ⌘B / ⌘I Bold / Italic | Bold and Italic **inside the editor** (`MainInput`, :376-386). The same keys open Saved / Profile in the main window (:840, :1154) **V**. The context split is defensible | S3 |
| ⌘. Cancel (*alerts › Buttons*: "Pressing Escape (Esc) or Command-Period (.)") | **Deliberately unbound**, and a test asserts it: `keymap_mac_only_tests.rs:24` ("⌘. … stays unbound") **V** | S2 |

### 1c. Pattern requirements

| HIG page › heading: requirement | Burrow state (evidence) | Sev |
|---|---|---|
| *windows › Best practices*: windows adapt fluidly to sizes | min 640×360, resizable (main.rs:291) **V** | OK |
| *windows › Best practices*: option to view content in a new window | One main window. Beside-split exists (`split.rs`, Post › Open Beside) **V**, but no "Open in New Window" | S3 |
| *windows › macOS*: no critical info/actions only in a bottom bar | A status bar is drawn (`app/chrome.rs:241`, app.rs:893) **V**. Whether anything critical lives *only* there is **I**, needs an audit | S3 |
| *windows › Best practices*: use the word "window" in UI | Not audited (wording) | S3 |
| *launching › Best practices*: restore previous state (scroll, windows "in the same state and location") | **Frame:** always centred 1100×720 (`main.rs:281`, `Bounds::centered`) **V**. GPUI can encode and restore the native frame and Space (`Window::native_window_state` / `restore_native_window_state`, gpui-pre `window.rs:2429-2438`; gpui-pre-macos `window.rs:334-370`) **V**, and *00-resources* says "gpui-pre-macos already restores the window frame". Burrow neither stores nor replays that blob (V: grep finds no caller). **Screen:** always launches into Reading (`main.rs:307` → `reading/mod.rs:1054-1056`) and doesn't reopen the last post or scroll position **V**. **Panes:** many are restored through `AppState` (`blyg-core/src/state.rs`: view, reading_mode, sources hidden/width, notes_open, nearby, split widths) **V** | S2 |
| *launching*: launch instantly; no splash | No splash. Launch is timed (`launched: Instant`, main.rs:275) but I found no launch budget test (**I**) | S3 |
| *settings › macOS*: Settings item in the App menu, ⌘, | Yes **V** | OK |
| *settings › macOS*: separate settings window; minimise/zoom dimmed; fixed toolbar of panes; title shows the pane; restore the last pane | A **page over the main window** (`settings_page.rs:1-3`, "a page over the whole window … not a pop-up"; registered as a sheet, :17-18) titled "Settings" (:243). One scrolling page with LAYOUT/HOUSEKEEPING/… rows, no panes **V**. You can't keep Settings open beside the main window. *00-resources*: "a ⌘, window is just a second GPUI window"; gpui-kit's Settings component is searchable | S2 |
| *settings › Best practices*: no redundant copies of system settings | Theme has "System" (settings_page.rs:708) **V**. OK | OK |
| *undo-and-redo › Best practices*: undo many times; show the result; predictable | Text editing only (gpui-base input). *No app-level undo*: actions that change content or state go through "asks first" sheets instead (`discard.rs:38-40` DELETE/WITHDRAW/DISCARD notes; `reading/hoppers.rs:1020`; keymap.rs:1092 Mark All Read "asks first") **V** | S2 |
| *alerts › Best practices*: "Avoid displaying alerts for common, undoable actions, even when they're destructive" | Mark All Read… and Delete Draft… ask first. Whether these *could* be undoable depends on local state (read marks) and the server (draft delete) (**I**) | S2 |
| *feedback*: warn only before *unexpected, irreversible* loss | Withdraw and pin are truly irreversible and public, so a confirmation is correct **V** (discard.rs:39; versions.rs:707) | OK |
| *alerts › Buttons*: Cancel never default; Return OK for a deliberately chosen destructive action | Delete sheet: "⏎ deletes, esc cancels" (`discard.rs:5`). That fits the HIG's Empty Trash example **V** | OK |
| *modality*, *sheets › Best practices*: one sheet at a time; an obvious dismiss | The `SheetSlot` holds at most one (`sheet/mod.rs:1-3`) **V**. Esc closes **V** | OK |
| *sheets › macOS*: you can still use other app windows while a sheet is up | Sheets are in-window overlays. About and Capture are separate windows **V**, so this is OK | OK |
| *modality*: confirm before discarding user content when a modal closes | Not audited per sheet (**I**). Publish / Site sheets have text fields | S3 |
| *searching › Best practices*: one search location, scope shown, suggestions | Omnibar plus command palette (⇧⌘P), with palette recents (`AppState.palette_recent`) **V** | OK |
| *searching › Systemwide search*: Spotlight indexing of content | Not found **V** (grep: no CoreSpotlight). *00-resources* #7: `objc2-core-spotlight` exists | S3 |
| *file-management › macOS*: system open/save panels | OPML, extensions and site use `prompt_for_paths` / `prompt_for_new_path` (`reading/opml.rs:205, 399`; `extensions/mod.rs:807`; `site/mod.rs:546`) **V** | OK |
| *file-management › Saving work*: autosave, no explicit save | Drafts autosave to the store (core outbox) **V** at the design level | OK |
| *drag-and-drop › Best practices*: support it widely, with alternatives, undo and multi-item | Drop files into the editor (`app/writing.rs:377`), compose (`reading/compose.rs:841`); reorder subs and folders (`reading/sources.rs:1537-1801`), tray and trails **V**. Dragging posts *out* (to Finder or another app as a URL/Markdown) not found; undo of a drop-move not found **V** | S3 |
| *going-full-screen › macOS*: system full screen; enter via the button, View item or ⌃⌘F | The green button works (system). Menu item and key missing (1a) **V** | S1 (via 1a) |
| *going-full-screen*: Focus / Quiet Writing are custom "modes" | ⌥⌘F Focus and Quiet Writing are in-window modes, not window modes, so they are allowed. The HIG warns against a "custom menu of window modes" only | OK |
| *managing-notifications*: notification settings live in the app | Burrow sends **no** system notifications (V: grep) | n/a |
| *loading*: show something at once, let people work meanwhile | Local-first SQLite, sync in the background **V** (design). Per-screen placeholders not audited | S3 |
| *onboarding*: interactive, skippable, never repeated, easy to find again | The first run is a card; "esc or Skip ends it at any step; it never blocks the app" (`onboarding/mod.rs:1-7`) **V**. The tutorial runs against the real window on FakeBackend **V**. Help › Burrow Tutorial (647) **V**. What's-new per release (`whats_new.rs`) **V** | OK |
| *offering-help › Creating tips*: context-specific tips | Hints exist (e.g. `AppState.chatgpt_notice_shown`, a notice shown once) **V** | OK |
| *offering-help › macOS*: tooltips ≤ 60-75 chars, start with a verb | 74 `tooltip(` calls (V, count). Content not audited | S3 |
| *dock-menus*: high-value items, also available elsewhere | **No Dock menu** (V: grep). GPUI has `cx.set_dock_menu` (gpui-pre `app.rs:2537`) **V** | S3 |
| Dock click with no windows reopens the main window | `app.on_reopen` (main.rs:211) **V** | OK |
| *designing-for-macos › Best practices*: "Use the menu bar to give people easy access to all the commands" | Strong: every keymap row with a menu is in a menu, tested (main.rs:658) **V** | OK |
| *designing-for-macos*: touch displays (change log 2026-10-28) | Visual/input planners' area | — |

---

## 2. Work breakdown (one PR each, focused days)

The scout's findings change three things here. Services, Hide, Minimize, Zoom and full screen are
all GPUI calls that already exist, so T1–T3 are small. Frame restore is a replay of an existing
GPUI blob, so T9 shrinks. A ⌘, window is a second GPUI window, and undo is GPUI actions with no
NSUndoManager, so T10 and T11 have no blockers. **None of these tasks needs the gpui-kit 0.13
upgrade.** Only T10's *optional* use of the searchable Settings component does.

Every task follows `scripts/test-first.sh`: the oracle commit lands first and fails (§3). Any
change to the menu or keymap also regenerates `site/src/generated/*` (`keymap_docs.rs` enforces
it) and updates tour captions (`onboarding/caption_tests.rs` quotes menu items). That ripple is
counted in each estimate.

| # | Task | Days | Depends on | Start |
|---|---|---|---|---|
| T0 | **`blygger +list-menus`** plus moving `menus_with` out of `main.rs` into `menu_bar.rs`, with a `Platform` parameter (macOS tree / Windows tree). Both platforms' trees become data the oracles can read | 1 | — | **now** |
| T1 | App menu: Services (`os_submenu`), Hide Burrow ⌘H, Hide Others ⌥⌘H, Show All. macOS only | 0.5 | T0, O1 | now (after O1) |
| T2 | Window menu: Minimize ⌘M, Zoom, separator, Bring All to Front (AppKit fills the window list). Add Close Window ⌘W for the main window (closing is safe: `on_reopen` brings it back). macOS only; Windows keeps its caption buttons | 1 | T0, O1, O2 | now |
| T3 | View › Enter/Exit Full Screen ⌃⌘F (`toggle_fullscreen`), with a label that follows the state. Check by screenshot that AppKit doesn't add a duplicate | 0.5 | T0, O1 | now |
| T4 | ⌘F → Find (keep ⌘L as an alias), ⌘? check, ⌘. cancels every sheet (flip `keymap_mac_only_tests.rs:24`). Additive keys only | 1 | O2, O6, **Q2** (for ⌘.) | now (⌘F); ⌘. after Q2 |
| T5 | Toggle state in menus: checkmarks or Show/Hide labels for Preview, Focus, Quiet Writing, Nearby, Notes, Sources Pane, Browser Pane, Formatting Buttons and Saved. `refresh_menus` when they change. Windows' Menu button renders the checks | 1.5 | T0, O3 | now |
| T6 | Help menu: Burrow Help (docs site), Keyboard Shortcuts (`keys.md`), Release Notes, separator, Burrow Tutorial, Report an Issue…. About only in the Windows Help menu. Screenshot to check AppKit's Help search | 1 | T0, O7, **Q5** (docs URL) | now |
| T7 | **Menu bar restructure**: order App, File, Edit, Format (top level), View, Blyg, Post, Window, Help. File holds New Post ⌘N, Quick Capture, Open Profile…, Import/Export OPML, Close Window. Split Blyg/Post into submenus (Reading, Subscriptions, Upkeep, AI…) under the length ratchet. Move Connect/Disconnect into Blyg. Ripple: tour captions, generated docs, `menus_match_the_keymap_table` | 3 | T0–T6, O1, O8, **Q1** | blocked on Q1 |
| T8 | Edit menu completeness: Paste and Match Style (plain paste), Delete, a Find submenu (Find ⌘F, Find Next/Previous, Use Selection for Find), Spelling and Grammar (Show ⌘:, Check Now ⌘;). Wire Cut/Copy/Paste/SelectAll through `OsAction` where it helps Services/WebKit. In-editor find, if wanted, is its own feature | 2 (+3 if in-document find) | T7, **Q2**, **Q3** | blocked |
| T9 | State restoration: save `native_window_state()` on quit and on move/resize into `AppState` (the scout says app state goes in SQLite, so follow whichever store owns `AppState`), then replay it in `open_main`. Restore the last screen (posts/reading), open post, scroll positions and the settings section. Respect the Reading launch choice if the maintainer wants it kept (**Q4**) | 2 (frame 0.5, the rest 1.5) | O4, Q4 (screen only) | now (frame) |
| T10 | Settings as its own window: a ⌘, window that keeps the same `render_settings_page` content and only changes host. Title "Burrow Settings", or per section once there are panes. Minimise/zoom dimmed. Remembers its last section. Second press of ⌘, focuses it. Windows: a separate window too (Ctrl+,). Later, panes or gpui-kit's searchable Settings once the upgrade lands | 3 | O4 (pane restore), **Q6** | after Q6 |
| T11 | App-level undo for reversible commands: one `UndoStack` global, its entries GPUI actions that Edit › Undo/Redo dispatch, with "Undo <Command>" labels through `refresh_menus`. First commands: read-mark batches (Mark All Read), Save/Remove from Saved, tray add/remove, Put in Hopper, folder/subscription moves, drop-moves. Undo scrolls to and flashes what it restored (*undo-and-redo › Show the results*). Then remove the "asks first" sheets for anything that became undoable | 6 | O5, **Q7** | now (stack and first two commands) |
| T12 | Undo of Delete Draft (a soft delete, or keep the deleted body locally for the session), if the studio allows it | 1.5 | T11, Q7 (server) | blocked |
| T13 | Dock menu: New Post, Quick Capture, Reading, Check All Feeds Now (all already in the menu bar, as *dock-menus* asks). Windows: none (no jump list in GPUI, **I**) | 0.5 | T0 | now |
| T14 | Audit of bottom bar, tooltips, the word "window" and modal data loss: a read-only sweep that files fixes | 1 | — | now |
| T15 | Drag-out of posts (URL + Markdown on the pasteboard), multi-item drag badge, ⌥-drop copy where a move happens | 2.5 | T11 (undo of drops) | later |
| T16 | (Optional) Spotlight indexing of posts | 3 | Q8 | blocked |

**Totals.** Core (T0–T6, T9 frame, T13, T14) ≈ **9.5 days**. With the restructure, Edit menu,
full restoration, Settings window and undo (T7–T12) ≈ **+17.5 days**. Optional work (T15, T16, in-document
find) ≈ **+8.5 days**. Oracles (§3) ≈ **4 days**, of which about 1.5 is inside T11. **The plan
totals about 31 focused days**, and the S1 gaps close in the first ~5.

---

## 3. Oracles to build first

Every row is meant to join the enforcer table in `CLAUDE.md`, so each must land **red** on a real,
named instance today. Menus can't be screenshotted without synthetic clicks, which the repo rules
forbid. So the menu oracles are static tests over the menu data (`menus_with` / T0's `menu_bar.rs`)
and `keymap::table()`, following the existing `menus_match_the_keymap_table`.

**O1 · Standard skeleton.** *On macOS the top-level menus appear in the HIG order (App, File?,
Edit, Format?, View, app-specific…, Window, Help), and the app, Edit, View and Window menus each
contain their required standard items.* The required items are About, Settings…, Services, Hide,
Hide Others, Show All, Quit / Undo…Select All / Enter Full Screen / Minimize, Zoom, Bring All to
Front.
- Build: `menu_bar_tests.rs`, holding a `REQUIRED` table of (menu, item, action, key) checked
  against `menus(Platform::Mac)`.
- Red today: there's no Window menu, no Services/Hide/Show All, Post and Blyg come before View, and
  Format is nested (main.rs:411-650).
- Windows: same test with `Platform::Windows`, but the law is File, Edit, View, …, Help. There are
  no Services/Hide/Window/Minimize items (the caption buttons own those), About is the **last** item
  of Help, and Exit is Alt+F4/Ctrl+Q. If the test is `cfg(macos)`, the wording pass has to name it
  (`wording_scan.rs`). Better to run it on both with an explicit platform parameter, like `spelled_as`.

**O2 · Standard keys belong to standard commands.** *A key the HIG gives a standard menu command is
either bound to that command or unbound. Every reserved app-level key (⌘H, ⌥⌘H, ⌘M, ⌘W, ⌃⌘F, ⌘?)
is carried by a menu item, except entries on a reviewed `STANDARD_KEY_EXCEPTIONS` list with
reasons.*
- Build: extend `RESERVED` (keymap.rs:2147) into a `STANDARD` table that names the expected menu
  command (e.g. `("cmd-f", "Find", Some("Find"))`), and reuse the clash machinery behind
  `windows_overrides_are_real_and_clash_with_nothing`.
- Red today: ⌘F unbound while a Find item exists (keymap.rs:315), ⌘M/⌘H/⌃⌘F with no item
  (:2153-2163), and ⌘G=AiGenerate (:708).
- Q2 settles whether ⌘G, ⌘E and ⌘O go into the exception list or get moved.
- Windows: the same law over Windows standards: Ctrl+F Find, Ctrl+W close, F1 Help, Ctrl+N new,
  Ctrl+O open, Ctrl+, settings, Ctrl+Z / Ctrl+Y.

**O3 · Toggle items show state.** *Every menu item whose action toggles a visible state carries a
checkmark equal to that state, or a label naming what choosing it will do. Both come from the same
value the view renders from.*
- Build: add a `toggle: Option<fn(&MainView, &App) -> bool>` column to `keymap::table()` rows. The
  static half: every action named `Toggle*` / `*Mode` has one. The gpui-test half: toggle, rebuild
  the menus, assert the check flipped.
- Red today: only `ToggleSpellcheck` is `.checked()` (main.rs:470); "Show/Hide Browser Pane" is
  fixed text (main.rs:638).
- Windows: `windows_menu.rs` must draw the check. Assert it on its rendered rows.

**O4 · Relaunch restores where you were.** *Quitting and relaunching on the same data reopens the
main window at the same frame, on the same screen, post, pane layout and settings section.*
- Build: a gpui test that drives MainView, runs the `on_app_quit` hooks and builds a new MainView
  from the saved `AppState`. It compares a `Restorable` snapshot, the same way `count_read_tests`
  rebuilds reading state. The frame half on macOS is a `burrow-verify` scene: launch, resize, stop,
  relaunch, then compare `winid.swift` bounds. That is a scene, not a unit test.
- Red today: the launch is always Reading (main.rs:307; reading/mod.rs:1054) and the bounds are
  always centred (main.rs:281).
- Windows: same law. Frame through GPUI bounds, since the native blob is macOS-only.

**O5 · Undo inverts and confirmations are rare** (for T11).
- *Law (a):* for every command in the `REVERSIBLE` registry, running it, then Undo, then Redo
  returns the store-visible state and the selection to the before and after states.
- *Law (b):* only commands on the `IRREVERSIBLE` list, each with a reason, may open a confirmation
  sheet.
- Build: (a) a proptest model over random command sequences on `FakeBackend`, in the repo's
  oracle style (the blyg-ivm oracle, `walk_model_tests.rs`). (b) a static scan for confirmation
  sheets (`discard.rs`, `hoppers.rs`, `marks.rs`) against the list.
- Red today: (a) Edit › Undo after ToggleShelf is unavailable. (b) Mark All Read asks first
  (keymap.rs:1092), but it's reversible.
- Windows: identical (Ctrl+Z / Ctrl+Y).

**O6 · Every modal cancels the standard ways.** *Any sheet or confirmation closes on Esc, and on
macOS on ⌘. too, with no side effects. Cancel is never the default button.*
- Build: iterate the `sheets!` registry kinds (sheet/mod.rs), open each through its demo scene,
  send the key, then assert the slot is empty and the store unchanged.
- Red today: ⌘. does nothing, and a test pins that (keymap_mac_only_tests.rs:24).
- Windows: Esc only.

**O7 · Help resolves.** *Every Help item that opens documentation points at a page that exists in
`site/src`, and the first Help item is Burrow's own help.*
- Build: on top of `doc_paths.rs`.
- Red today: Help's first item is the Tutorial and nothing links to the docs (main.rs:647).

**O8 · Menu length ratchet.** *No top-level menu has more than `MENU_MAX_ITEMS` action items, and
the constant is only ever lowered.* It copies `APP_RS_MAX_LINES` (`app/size_cap.rs`).
- Start it at 25.
- Red today: Blyg (~37) and Post (~31).

**Top three:** O2 and O1, since together they close every S1, then O3 and O4.

---

## 4. Gains

- **Help menu search, for free.** If AppKit recognises the Help menu, typing in it finds and
  highlights any of the ~116 commands in place. That teaches where commands live, which the command
  palette can't do (**I**, check by screenshot).
- **App Shortcuts rebinding** (System Settings › Keyboard › App Shortcuts) works on menu *titles*.
  Users could rebind any menu command with no keybinding UI in Burrow. **I**: GPUI dispatches keys
  through its own keymap before NSMenu, so test whether a user key equivalent reaches
  `handleGPUIMenuItem`. A stable menu structure (T7) matters here, because renamed items break
  user bindings.
- **Full Keyboard Access / VoiceOver** reach Minimize, Zoom, Hide and Full Screen through the
  menus (*the-menu-bar › Window menu* gives this as the reason).
- **The Window menu** adds Burrow's About, Capture and Settings windows to the system window list,
  so ⌘` and Mission Control behave.
- **Services menu**: Burrow's own text can be sent to other apps' services (it already *offers*
  "Capture in Burrow"). It's also the opening for Writing Tools later (*00-resources*).
- **State restoration**: returning to the same post and scroll position after a quit or update
  fits a writing app better than always landing in Reading.
- **App-level undo** replaces several "asks first" sheets with one key, so it's faster and the
  HIG-endorsed path.
- **A Settings window** can stay open beside the main window while you try themes and fonts
  (`pref_preview.rs` already previews live).
- **Muscle memory**: ⌘F, ⌘W, ⌘M and ⌘H work like in every other Mac app. Testers already pressed
  ⌘. (keymap_mac_only_tests.rs:23).

---

## 5. Open questions for the maintainer

> **Resolved 2026-12-13.** Every question here is answered in [README.md](README.md), "Decisions". Where an answer below conflicts with that file, the README wins.

1. **Menu structure (T7).** Should the bar follow Mail's model: Burrow, File, Edit, Format, View,
   Blyg, Post, Window, Help, with Blyg and Post split into submenus? That breaks tour captions and
   users' memory of where things are, once. Or keep the current structure and only add the missing
   standard menus?
2. **Keys that clash with standard ones.** ⌘G Generate, ⇧⌘G Shorten, ⌘E Preview, ⌘O Open on the
   Web, ⌘T Fragment⇄Thread, ⌘J Lineage, ⇧⌘S Subscriptions: move them, or put them on a reviewed
   exception list? Also, may ⌘. become Cancel, reversing the pinned decision in
   `keymap_mac_only_tests.rs:24`?
3. **Find in the document.** Should the editor get real Find / Find Next (Edit › Find), or does
   Find stay "search posts" (allowed in File per the HIG)?
4. **Launch screen.** Is "always open on Reading" (main.rs:307) a product decision, or should
   relaunch restore the last screen?
5. **Help URL.** Which docs site URL can Help › Burrow Help link to in a public repo, and should
   Help also get "Report an Issue…"?
6. **Settings.** A separate window, as the HIG says, or keep the full-window page? Would you take
   gpui-kit 0.13's searchable Settings once the upgrade lands?
7. **Undo scope.** Which "asks first" actions should become undoable instead: Mark All Read,
   Delete Hopper, Delete Draft? Can the studio restore a deleted draft, or is local-only undo
   (within the session) acceptable?
8. **Out of the core plan:** Spotlight indexing of posts, a Dock menu, and system notifications
   for new Responses. Are any of these wanted at all?
