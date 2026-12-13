# Burrow and Apple's Human Interface Guidelines: the plan

Written 2026-12-13 against Burrow 0.34.0 (`dfbe18b8`). This file is the entry point. The
detailed plans, with file:line evidence for every requirement, are:

| File | Area | Size (focused days) |
|---|---|---|
| [00-resources.md](00-resources.md) | Libraries, tools and licence traps: what to reuse instead of building | — |
| [01-accessibility-input.md](01-accessibility-input.md) | VoiceOver, keyboard, focus, text size, contrast, motion | ≈ 41 doable now + 11 oracles; +10–15 blocked |
| [02-structure-patterns.md](02-structure-patterns.md) | Menu bar, standard keys, windows, Settings, undo, restoration, Help, Dock | ≈ 9.5 core + 17.5 + 8.5 optional; 4 oracles |
| [03-visual-layout.md](03-visual-layout.md) | Contrast, sizes, appearance, accent, toolbar, radii, Liquid Glass, icon | ≈ 13.5 must-fix + 14 look; +3–5 glass spike |
| [04-system-integration.md](04-system-integration.md) | Services, Dock menu, URL scheme, Share, notifications, Print, Spotlight, App Intents, Writing Tools | ≈ 17 now; +10.5 GPUI tier, +18.5 Swift tier |

Task and oracle IDs are local to each file, so this README writes them with the file
number: `01:A3`, `02:T7`, `03:M-A`, `04:T3`. The overlaps already removed are: contrast
(`01:A15` = `03:M-A` + `03:M-D`), the 10 pt text minimum (`01:A17` ⊃ `03:M-B`), Services and
Dock menu (`02:T1`/`02:T13` = `04:T1`/`04:T2`), and Spotlight (`02:T16` = `04:T11`). Each of
these is done once, owned by the first file named.

Total: about 145 focused days, plus 1–2 weeks for the gpui-kit upgrade. Core conformance
(all of 01, the core of 02, and the must-fix tier of 03) is about 15 weeks. These are
planning estimates, not measurements.

## Read the HIG first

Apple's HIG is the authority for this work. Each plan cites it as `page § heading`. To get a
local copy:

```sh
python3 -I scripts/hig-mirror.py      # about 3 minutes; writes docs/private/hig/ (172 pages + INDEX.md)
```

The copy is Apple's copyrighted text. It lives in `docs/private/`, which is gitignored, and
is **never committed**. In committed files, cite pages and quote at most a phrase. Re-run the
script when Apple revises the HIG, and note the fetch date in any test that cites a page.

Two findings from reading the real HIG rather than press coverage:

- The layout page no longer has macOS size tables. Measure toolbar and window metrics on the
  machine (`03:L0`).
- Press coverage said macOS 27 added a glass transparency slider, a uniform toolbar and a
  single corner radius. None of that is in the HIG. What is there: Liquid Glass only on the
  controls and navigation layer and never in content, scroll edge effects, concentric radii,
  layered icons, and sidebar and menu icon guidance.

## Rules for this work

1. **Follow the HIG wherever possible, even where it overturns an established Burrow
   decision.** The recorded deviations below are the only exceptions. When a plan file's
   open question conflicts with "Decisions", this README wins.
2. The repo's own rules still hold. Tests come first: each oracle lands red, failing on a
   real instance today (`scripts/test-first.sh`). Run `scripts/check.sh --fix`. Windows must
   not regress, so new UI text goes through `keymap::hint` / `platform_text`. Don't rename
   any of the names in `crates/blyg-app/src/never_rename_tests.rs`. It's a public repo, so no
   personal data.
3. Prefer what already exists (see [00-resources.md](00-resources.md)):
   - GPUI's `.role()` / `.aria_label()`, which the locked gpui-pre already has.
   - The typed `objc2-app-kit` bindings, already a dependency.
   - GPUI's `SystemMenuType::Services`, Dock menu and notifications.
   - gpui-kit components that carry accessibility contracts.
4. Never vendor Zed's `title_bar`, `ui` or `settings_ui` crates, which are GPL-3.0. Never
   depend on `dssim` (AGPL). Use SF Symbols only at runtime on macOS (`NSImage`
   system-symbol names): never bundle them, never use them on Windows, never in the icon.

## Decisions (2026-12-13)

### Settled by the HIG

| Question | Decision | HIG page |
|---|---|---|
| Standard keys used for Burrow commands (⌘B Saved, ⌘I Profile, ⌘G Generate, ⇧⌘G Shorten, ⌘E Preview, ⌘O Open on the Web, ⌘T, ⌘J, ⇧⌘S, ⌥⌘F Focus) | Return them to their standard meanings. ⌘B/⌘I become bold/italic in the editor, ⌘G Find Next, ⌘E Use Selection for Find, ⌘O Open, ⇧⌘S Duplicate/Save As. Burrow's commands move to chords the HIG doesn't reserve, checked against the Windows keymap. Tour captions follow. | keyboards, the-menu-bar |
| ⇧⌘P Command Palette, ⌥⌘T Publish Trail, ⇧⌘C Clip Page (Page Setup's, Show/Hide Toolbar's and Show Colors' keys) | Move them (2026-12-13). On a Mac the palette is ⌃⌘P (P for palette, one modifier from ⇧⌘P), Publish Trail ⇧⌘T (⇧T starts a trail in Reading; ⌃⌘T stays free for ⌘T's Fragment ⇄ Thread) and Clip Page ⌃⌘K (K is the quote keys' letter: ⌘K Quote, ⌥⌘K the tray; browser pane only). Not ⇧⌘X for Clip: it is strikethrough's usual key elsewhere, and `FormatStrike` has none yet. The HIG's "don't add a modifier to a standard shortcut for an unrelated command" was weighed: only D, K, L, R and Y have no standard ⌘ meaning, and Burrow already uses all five (⌃⌘D is Look Up). Clip takes K. The palette keeps ⌃⌘P over Print: ⌃⌘K is gone to Clip, and ⌃⌘L, ⌃⌘R or ⌃⌘Y would mean nothing. Publish Trail keeps ⇧⌘T over Show Fonts: no free letter means trail. Windows reserves none of the old keys and keeps Ctrl+Shift+P, Ctrl+Alt+T and Ctrl+Shift+C (`WINDOWS_OVERRIDES`; plain respelling would land on Ctrl+P Print, Ctrl+Shift+T the tray and Ctrl+K Quote). The ⌃⌘ letters of the ten keys above stay free for their commands. | keyboards |
| ⌘. | Make it Cancel in every sheet. Flip the pin in `keymap_mac_only_tests.rs`. | keyboards |
| Menu bar | Use the standard order: Burrow, File, Edit, Format, View, Blyg, Post, Window, Help. Format moves out of Edit. Add the Window menu, Services, Hide/Hide Others/Show All, and Enter Full Screen. Toggle items show their state. | the-menu-bar |
| Find | Real in-document Find (⌘F, ⌘G, ⇧⌘G, Use Selection) under Edit. Post search stays as a search field. | the-menu-bar, searching |
| Muted text | 4.5:1 for all text in every built-in theme, including Paper's dates and hints. Split the token into muted text (≥ 4.5) and muted non-text marks (≥ 3). | color, accessibility |
| Increase Contrast | Support it in every theme: derive the variant automatically, and let a theme file override it. Target ≥ 7:1. | accessibility, color |
| Text size | Interface text scales too, up to 200%. The writing text maximum rises from 168% to 200%. | typography, accessibility |
| Interface font | The system font (SF Pro; Segoe UI on Windows) for small interface text. Theme and brand fonts stay for headings. | branding, typography |
| Accent colour | Follow the user's system accent. Burrow's own accent applies only when the user's setting is "multicolor". | color, sidebars |
| How far toward the macOS 26/27 look | `03` option (b): a grouped toolbar (at most 3 groups, one prominent action), concentric radii, a scroll edge effect instead of a bar background, glass-like fill on floating chrome only and never in the content layer. Retire the themes' title-bar bands. | materials, toolbars |
| Native glass | Run the 3-day spike (`03:L-G`, Rio's technique). If it holds, ship native glass with the imitation as fallback. | materials |
| Single-appearance themes | Follow the system: each light theme gets a paired dark theme (`03:M-F`). | dark-mode |
| Window title | The blyg or post name, never "Burrow". | toolbars, windows |
| App icon | A layered Icon Composer icon (light, dark, tinted, clear), unmasked, built with `actool`. | app-icons |
| Launch | Restore the previous state: window frame, screen, post and scroll position. | launching |
| Settings | Its own window on ⌘, with a non-customizable pane toolbar and dimmed minimize/zoom buttons. gpui-kit's Settings component is a fit after the upgrade. | settings |
| Confirmations | Undo, not alerts, for common actions that can be undone (Mark All Read, Delete Hopper, …). Keep alerts for rare destructive actions that can't be undone. | alerts, undo-and-redo |
| Toasts | Don't dismiss on a timer; dismiss on an explicit action. At minimum, keep toasts up while VoiceOver is running. | accessibility |
| Dock menu, Spotlight | Add both. Spotlight covers published posts by default; drafts, private items and notes only if the user opts in. | dock-menus, privacy |
| Notifications | Opt-in, asking permission at the Settings toggle rather than at launch. Timely items only: responses to your own posts. Never while Burrow is in front. | notifications, managing-notifications |
| AI disclosure | Disclose proofread like every other AI helper, and say which provider sees what data. | generative-ai |
| Writing Tools | Support it in the editor, next to Burrow's own AI (blocked: see below). | generative-ai |
| VoiceOver in the editor | Required, so contribute the GPUI #274 fix upstream rather than wait. | accessibility, voiceover |

### Recorded deviations and engineering choices

| Question | Decision |
|---|---|
| In-app browser pane (HIG web-views: "avoid using a web view to build a web browser") | **Keep it, as a recorded deviation, but improve its ergonomics.** Plan next: ⌘[ / ⌘] back and forward, ⌘L for the address, "Open in default browser", Share, Find in page, reader controls, and accessibility labels throughout. This work isn't in any plan file yet. |
| Sandbox | Stay unsandboxed with Developer ID (sandboxing breaks the CLI AI bridges), as a recorded deviation. No Mac App Store for now. |
| URL scheme | `blygger://`, to match the identifiers that never change. |
| Swift in the build | Allowed: a small Swift target for App Intents, Spotlight actions and the share extension (`04:T12`). |
| GPUI changes | Upstream first (#274 editable text, URL/text drops, `continueUserActivity`). Adding the Services requestor at runtime with objc2 is acceptable on the reviewed FFI list. |
| Native accessibility audit | Allowed locally: a one-time Accessibility (TCC) grant to the terminal, AXorcist dumps, and an XCUITest target running `performAccessibilityAudit`. Not on CI. |
| Windows | May follow in a later release, but must never regress. |
| gpui-kit | **Upgrade from 0.6.6 to 0.13 (or the latest) even where not strictly needed**, for the extra affordances, and do it before element annotation. |
| Swift rebuild of the UI | Deferred. Revisit later. |

Facts still to establish: can the studio restore a deleted draft (`02:T12`)? Which docs URL
should Help link to (`02:T6`)? Who designs the icon (`03:L-D`)?

## Order of work

**Phase 0, weeks 1–2: no product decisions needed**

- Land the oracles red (next section).
- Run the spikes: `01:A0` (headless accessibility route), `03:L0` (measure macOS chrome),
  `04:T9` (Writing Tools today).
- Quick wins:
  - `02:T0` (`blygger +list-menus`, `menu_bar.rs`).
  - `02:T1`–`T3`: Services, Hide, the Window menu, ⌘W, Full Screen.
  - `02:T13`: Dock menu.
  - `02:T9`, the window-frame half of restoration.
  - `03:M-B`: text ≥ 10 pt.
  - The Reduce Motion gaps from `01`'s O3.
  - `04:T8`: bundled verify mode.

**Phase 1, weeks 2–4: upgrade gpui-kit to 0.13**

- Do this before annotating, so the 0.11 element-API changes don't mean redoing work.
- The breaking steps are listed in [00-resources.md](00-resources.md). Wry 0.57.3 touches
  `crates/blyg-app/src/studio/webview.rs`.
- Afterwards, prefer kit components where they carry semantics: Sidebar/SidebarMenu,
  Menu/ContextMenu, Dialog/Sheet, Command, Settings, Tree. Keep custom lists where
  performance matters, and keep the composer.

**Phase 2, weeks 4–10: core conformance**

- `01:A1` (`a11y.rs` helpers), then `A2`–`A6` (annotate every click target until the
  ratchet hits zero), `A7` (announcements), `A8` (images).
- `01:A9`: Tab stops and focus rings.
- `03:M-A`, `M-D`, `M-E`: contrast retune, Increase Contrast, Reduce Transparency.
- `01:A17`: interface text scaling.
- `03:M-C`: hit targets.
- `03:M-G`, `M-H`, `M-I`: inactive windows, accent colour, window title.

**Phase 3: the HIG-settled decisions**

- `02:T4`: ⌘F, ⌘.
- Key moves: see Decisions.
- `02:T5`–`T8`: toggle states, Help, the menu restructure, Edit completeness.
- `02:T10`: Settings window.
- `02:T11`: undo stack; `02:T12` if the studio allows it.
- `02:T9`: full restoration.
- `04:T3`: URL scheme. `04:T4`: Share. `04:T5`: notifications. `04:T6`: Print. `04:T7`:
  AI disclosure. `04:T11`: Spotlight.
- Browser pane ergonomics: plan first.

**Phase 4: look**

- `03:L-A` (concentric radii), then `L-B` (toolbar), `L-C` (glass-in-spirit surface),
  `L-D` (icon), `M-F` (dark pairs), `L-G` (native glass spike).

**Blocked tier**

- Editor VoiceOver: GPUI #274, contribute upstream.
- Writing Tools: `04:T9`/`T10`.
- Link and text drops: `04:T10a`, needs a GPUI patch.
- App Intents and the share extension: `04:T12`–`T15`, Swift target.

## Oracles to land first

Each has a law and a real case it fails on today, so it can land red. Details are in the
plan files.

| Oracle | Law | Fails today on |
|---|---|---|
| `01` O1, accessibility completeness | Every click target has a role and a name (a source-scan ratchet, then `ElementSnapshot`). | `split.rs` close button, a bare "×" |
| `01` O3, Reduce Motion | With Reduce Motion on, every movement and repeat becomes a cut. | The syncing pulse in `app/chrome.rs`, the error shake, the notes slide |
| `01` O4 / `03:M-B`, text minimum | Interface text is ≥ 10 pt and comes from the type scale. | 11 sites, e.g. `side.rs` side tabs at 8.5 pt |
| `02` O1, menu structure | Menus are in HIG order with the standard items; Windows has its own tree. | No Window menu, Services or Hide |
| `02` O2, standard keys | A standard key does its standard job or is unbound, and every reserved key has a menu item. | ⌘F, ⌘M, ⌘H, ⌃⌘F, ⌘G |
| `02` O3 / O4, toggles and restoration | Toggle items show their state; relaunch restores frame, screen and post. | Labels never change; the window always opens at 1100×720 on Reading |
| `03` O1, contrast | Every text/background token pair in every theme is ≥ 4.5:1 (≥ 3:1 for large or bold text), and ≥ 7:1 under Increase Contrast. | Paper muted 3.62, Ink 4.28, konkan links 3.71; the test at `theme.rs` asks muted text for only 3.0 |
| `03` O3, hit targets | Every click target is ≥ 20×20 pt. | Sources folder disclosure, 10 pt wide |
| `03` O4, concentric radii | An inner radius equals max(R − inset, 0). | Capture panel radius 9 inside a sheet radius of 2 |
| `04` O1–O3 and O5, entry points, deep links, notifications, AI disclosure | Every Info.plist entry point has one handler; deep links never panic or write; at most one notification per item and none while the app is active; every AI helper that writes text records provenance. | New code (the provenance list starts with proofread) |
| Native audit (local only) | XCUITest `performAccessibilityAudit` and AXorcist dumps agree with the in-process checks. | Today Burrow exposes nothing to accessibility |

One correction to [00-resources.md](00-resources.md): `Window::debug_a11y_tree_json()` is
**not** a headless oracle. GPUI builds the tree only after a platform accessibility client
activates it, which the test platform never does. It works in the running app. The headless
route is gpui-kit's `ElementSnapshot` (`TestSupportExt`), where each element opts in. `01:A0`
settles which route to use.
