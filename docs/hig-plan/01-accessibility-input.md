# HIG plan 01: accessibility and input

> Part of the HIG plan: start at [README.md](README.md). Task and oracle IDs are local to this file; the README prefixes them with the file number (e.g. `02:T7`).

Written 2026-12-13 by a planning agent. **No product code changed.** Paths are from
`crates/blyg-app/src/` unless written in full. HIG cites point into the private mirror
`docs/private/hig/<page>.md` as *page § heading*. Library facts come from
`docs/private/hig-plan/00-resources.md`; this file does not re-research them.

**Tags:** **[V]** means I read the code or the HIG page. **[I]** means inference that still
needs a spike or a run. Counts are from `grep` over non-test files on today's `main`.

---

## 0. Five facts that shape the whole plan

1. **[V] Annotation can start today, with no upgrade.** gpui-pre 0.3.6 (locked) has
   `.role()`, `.aria_label()`, `.aria_description()`, `.aria_keyshortcuts()`, `.aria_selected()`,
   `.aria_expanded()`, `.aria_toggled()`, `.aria_level()`, `.aria_position_in_set()`/`size_of_set`,
   `.tab_index()`, `.tab_stop()`, `.focus_visible()` and `a11y_synthetic_children` on stateful
   elements (`gpui-pre-0.3.6/src/elements/div.rs:800–1487`). gpui-pre-macos and gpui-pre-windows
   both wire AccessKit (`accesskit_macos 0.26.3`, `accesskit_windows 0.34.0` in `Cargo.lock`).
   So the macOS work also reaches Windows (UIA/Narrator) for free. Burrow calls none of these
   (0 hits for `.role(` and `aria_`).
2. **[V] Correction to the brief and to 00-resources: `debug_a11y_tree_json()` is not a
   headless oracle in 0.3.6.** The tree is built only while `a11y.is_active()`
   (`window.rs:3513–3516`). That flag is set only by the platform's activation callback
   (`window.rs:1606–1670`), and the test platform keeps the default no-op
   `fn a11y_init(&self, _callbacks: A11yCallbacks) {}` (`platform.rs:1070`; nothing under
   `src/platform/test/` mentions a11y). In `TestAppContext`/`VisualTestContext` it will return
   `None`. It *does* work in a running app once an AX client has touched the window. So:
   - In process and headless, use gpui-base 0.6.6's `test_support` (`ElementSnapshot`:
     role, label, value, selected, expanded, focused, disabled, bounds). It is exported as
     `gpui_kit::TestSupportExt` (`gpui-kit-0.6.6/src/lib.rs:164`) and is already in reach,
     because Burrow's dev-dependency enables `test-support` (`crates/blyg-app/Cargo.toml:139`).
     It is opt-in per element (`.test_support()`), so Burrow's a11y helpers should apply it.
   - With a real window, `burrow-verify` asks AXorcist, or XCUITest
     `performAccessibilityAudit`, for the tree. That also activates AccessKit, after which a
     dev flag can dump `debug_a11y_tree_json()` from inside the app.
   - Spike A0 settles which route is cheapest.
3. **[V] Burrow uses almost no stock gpui-kit widgets.** The only `gpui_kit::base::*` module it
   imports is `input` (80 imports). There are 0 `Switch::new`, `Toggle::new`, `Tabs::new` and so
   on. The "~41 stock widgets" in the brief do not hold for widgets with AccessKit contracts.
   Everything else is hand-built `div()`s. That has two consequences:
   - the gpui-kit 0.13 upgrade gives Burrow almost no accessibility by itself;
   - the work is annotating Burrow's own primitives.
4. **[V] Most of the input surface already has one source of truth.** `keymap.rs` holds
   (icon, label, key, menu) per action, and `toolbar.rs:63–80` builds buttons from it. That is
   where labels and `aria_keyshortcuts` should come from. `RESERVED` (`keymap.rs:2148–2176`) and
   the Windows `RESERVED` table already enforce the system shortcuts.
5. **[V] The editor's text is the hardest part, and it is upstream.** Burrow is a writing app
   with 51 `Input::new`/`Textarea::new` sites. gpui-base 0.6.6 gives inputs `Role::TextInput`
   and an `accessibility_label` (`gpui-base-0.6.6/src/input/base/mod.rs:149–237`). Value and
   selection are GPUI #274 (from the brief; not re-checked). Until #274 is fixed, VoiceOver can
   find the editor but cannot read or review what was written.

---

## 1. Requirements

Severity: **S1** means a whole group of people cannot use the feature. **S2** is a major
barrier. **S3** is friction. **S4** is polish.

| # | HIG requirement (page § heading) | Burrow today (evidence) | Sev |
|---|---|---|---|
| R1 | Provide labels for all key interface elements; label custom elements (*voiceover § Descriptions*: "Provide alternative labels…"; *accessibility § Vision*: "Describe your app's interface…") | **[V] None.** 437 `.on_click`/`.on_mouse_down` targets, 0 `.role(`, 0 `aria_label`. Example: `split.rs:520–527` `split-close` is a bare "×" with no role or label. Toolbar labels exist (`toolbar.rs:75–78`) but are never exposed. | S1 |
| R2 | Text fields are labelled (same as R1; *entering-data § Best practices*: "Be clear about the data you need") | **[V]** 51 inputs, 0 `accessibility_label`. Role `TextInput` comes from gpui-base (inference that `Input`/`Textarea` route through `InputBase`: **[I]**). | S1 |
| R3 | Editable text exposes its value and selection (implied by *voiceover § Descriptions*; Voice Control dictation and editing, *accessibility § Mobility*) | **[V]** Blocked upstream: GPUI #274. | S1 (blocked) |
| R4 | Group, order and link elements; use titles and headings (*voiceover § Navigation*: "Use titles and headings…", "Specify how elements are grouped…") | **[V]** Window titles are set (`main.rs:284`, `about/mod.rs:75`, `app.rs:679`). There are no list, listitem or heading roles, and 38 `list(` plus 2 `uniform_list(` sites have no semantics. | S2 |
| R5 | Tell VoiceOver about visible changes (*voiceover § Navigation*: "Inform VoiceOver when visible content or layout changes occur") | **[V]** Toasts are drawn, then auto-dismiss after 2.6–3.2 s (`app/chrome.rs:28–60`) with no announcement. Sync state changes (`app/chrome.rs:245–251`) are silent. gpui-pre 0.3.6 has no `aria_live` (grep). | S2 |
| R6 | Describe meaningful images and charts, and hide decorative ones (*voiceover § Descriptions*) | **[V]** 14 `canvas(` and 5 `img(` sites. Lineage strip and glyphs (`lineage_strip.rs`, `reading/lineage_vm.rs` labels like `"0 · 6"`) have no description. Corrected 2026-12-14: on macOS the web-view reader (wry/WKWebView) is **not** reachable **[V]**. accesskit_macos replaces the window's content view's `accessibilityChildren` with its own nodes (`subclass.rs`, 0.27.3), and the web view is a subview below it; an AX dump showed the post pane with its controls and no article. The Reader now says its post through GPUI nodes read from the page it loaded, and the Stream's cards say their bodies (`crates/blyg-app/src/post_ax.rs`). On Windows WebView2 is a child window, which UI Automation should add to the app's tree itself **[I]**, so the post isn't said a second time there. Still unreachable on macOS: the other web views (the author's site in the Reader, the editor's preview, the browser pane). | S2 |
| R7 | Support the rotor where possible (*voiceover § Navigation*) | **[V]** Not found. Needs headings and landmarks first (R4). | S4 |
| R8 | Full Keyboard Access; navigate the app with the keyboard alone (*keyboards § Best practices*: "Support Full Keyboard Access…"; *accessibility § Speech*: "Let people use the keyboard alone…") | **[V]** Keymap coverage is rich (`keymap.rs`, 2,736 lines, with menu mirrors), and there are 50 `track_focus`. But: 0 `tab_index`/`tab_stop`, no Tab or Shift-Tab traversal (grep finds only `contacts/sheet.rs:288`, `profiles/mod.rs:551` and `pref_preview.rs:547` as local handlers), and 0 `focus_visible`. Macs' FKA works through the AX tree, so it needs R1 **[I]**. | S1 |
| R9 | Focus effects consistent with the platform: a ring for fields, a highlight for list rows; don't move focus without user action (*focus-and-selection § Best practices*) | **[V]** Rows highlight with `p.pick()`/`p.sel` (theme tests check it shows: `theme_ext.rs:300–330`). Custom controls have no focus ring (0 `focus_visible`). Not audited: focus jumps on async events **[I]**. Example of an explicit refocus: `nearby/mod.rs:1340` puts focus back in the editor on a click (deliberate). | S2 |
| R10 | Respect standard keyboard shortcuts; don't repurpose them (*keyboards § Standard keyboard shortcuts*) | **[V]** System and global ones are enforced (`keymap.rs` `RESERVED`). Burrow repurposes in its editor: ⌘B → Saved… (`keymap.rs:840`; HIG: Bold), ⌘I → Profile (`:1154`; Italic/Info), ⌘T → Fragment⇄Thread (`:348`; Fonts), ⌘G → Generate TK (`:708`; Find Next), ⌘E → Preview (`:355`; Use selection for Find), ⌘J → Lineage (`:759`; Scroll to selection), ⌥⌘F → Focus mode (`:1358`; HIG: jump to search field). Find is ⌘L (`:315`); `docs/SPEC.md:893` says ⌘F in Reading. | S3 (decision) |
| R11 | Don't override system accessibility shortcuts (⌃F1–F7, ⌘F5, ⌥⌘8, ⌥⌘=/-, ⌃⌥⌘8/,/.) (*keyboards* table; *accessibility § Speech*) | **[V]** None bound today (grep). `RESERVED` doesn't list them, so nothing stops a future binding. | S3 |
| R12 | Modifier order ⌃⌥⇧⌘ in displayed shortcuts (*keyboards § Custom keyboard shortcuts*) | **[I]** `keymap::glyphs`/`hint` exist. Not audited. A unit test over `table()` is cheap. | S4 |
| R13 | Controls at least 20×20 pt (28×28 default) on macOS, and spacing between them (*accessibility § Mobility*: "Offer sufficiently sized controls") | **[V]** `split-close` (`split.rs:521–527`): an 11.5 pt "×", no padding, so roughly 7×14 pt. `src-disclose-*` (`reading/sources.rs:1702–1708`): `w(px(10.))`, 9 pt glyph. Trail "×" (`trails.rs:765–769`). There is no systematic measurement. | S2 |
| R14 | Make tap targets bigger, not the controls (*gestures § macOS*: "Make tap targets bigger…"); touch on Mac: hidden controls (*pointing-devices § macOS › Touch support for hidden controls*, added 2026-10-28) | **[V]** Hover-only surfaces: the focus-mode status bar shows only while hovered (`focus.rs:365`); the hover card's "label it" action (`hover_card.rs:1–8`); 68 `.tooltip(` uses carry the only description of icon-only controls. | S3 |
| R15 | Offer alternatives to gestures, and context-menu access to essential hidden controls (*accessibility § Mobility*; *pointing-devices § Touch support…*: "Make essential hidden controls available in a context menu") | **[I]** There is a context menu for rows. Not audited against R14's list. | S3 |
| R16 | Support larger text, ideally 200%; macOS default 13 pt, minimum 10 pt (*accessibility § Vision*: "Support larger text sizes", table; *typography § Ensuring legibility*; *typography § macOS*: "macOS doesn't support Dynamic Type") | **[V]** The writing text scales 12–32 pt (`prefs.rs:155–157`, ⌘=/⌘-/⌘0 at `keymap.rs:471–486`), so the maximum is 168% of 19. **The chrome doesn't scale at all**: about 560 hard-coded `text_size(px(N))`, mostly 10.5–12.5. **11 sites are below 10 pt**: `side.rs:426` (8.5), `switcher.rs:435` (9), `reading/sources.rs:1706` and `:1841` (9), `settings_page.rs:848`, `:913` and `:974` (9.5), `reading/neighbourhood_view.rs:343` (9.5), `profiles/view.rs:393` (9.5), and 5×9.5 plus 3×9 in total. | S2 |
| R17 | Contrast of 4.5:1 for text up to 17 pt and 3:1 for bold or larger; check both appearances (*accessibility § Vision*: "Strive to meet color contrast minimum standards"; *dark-mode § Dark Mode colors*: 4.5 minimum, strive for 7:1) | **[V]** Good, and enforced: `theme_ext.rs:290–330` (`chrome_pairs_read_in_every_builtin`, `text_reads_on_every_surface_of_every_builtin`) over every built-in. **Gap:** `muted` text is held to `MARK` = 3.0 (`theme_ext.rs:16`, used at `:306`, `:310`, `:318`, `:325`, sidebar `:342`). Yet muted is the colour of 11–11.5 pt *text* (e.g. the status bar, `app/chrome.rs:300–301`), and HIG asks 4.5:1 for that. | S2 |
| R18 | Provide higher-contrast colours under Increase Contrast; supply an increased-contrast variant for custom colours (*accessibility § Vision*; *color § Best practices*: "…work well in light, dark, and increased contrast contexts") | **[V]** Not found: 0 hits for `IncreaseContrast`, `ShouldIncreaseContrast` and `HighContrast`. The flag is bound in objc2-app-kit 0.3.2 (00-resources). | S2 |
| R19 | Test with Reduce Transparency, alone and with Increase Contrast (*dark-mode § Best practices*: "Test your content…") | **[V]** Not read anywhere. Burrow draws opaque grounds and blur only in shadows (`theme_ext.rs:178`, `:229`, `:249`), so the impact is low today. It becomes real if the Liquid Glass/`NSGlassEffectView` work (another planner) lands. | S3, S2 once glass lands |
| R20 | Don't convey information with colour alone (*accessibility § Vision*; *color § Inclusive color*) | **[V]** The main status bar pairs the dot with text (`app/chrome.rs:245–251`). The focus-mode hairline shows only the dot (`focus.rs:370–380`): colour-only sync state. | S3 |
| R21 | Under Reduce Motion, cut automatic and repetitive motion, and replace x/y/z moves with fades (*accessibility § Cognitive*: "Be cautious with fast-moving and blinking animations"; *motion § Best practices*: "Make motion optional") | **[V] Partial.** `delight.rs:91–128` reads `accessibilityDisplayShouldReduceMotion`, and its own doc (`delight.rs:5–10`) promises "every one of them is a cut". Of 22 `with_animation` sites, the gated ones are `delight.rs`, `palette.rs:916`, `serendipity.rs:564` and `focus.rs:395`. **Ungated and spatial:** error shake `app/chrome.rs:422–426` (`d.left(…)`), toast rise `:519–525` (`mb`), notes drawer slide `notes/drawer.rs:1134–1140`, quick-capture drop-in `capture.rs:627–630` (`mt`). **Ungated and repeating:** the syncing pulse `app/chrome.rs:272–281` (`.repeat()`, 1.4 s). It bypasses `delight_dot` (`delight.rs:225–236`), which gates only the ease. That contradicts the module doc. Others are opacity-only fades (allowed): `reading/mod.rs:1431`, `profiles/view.rs:122`, `extensions/sheets.rs:558`, `extensions/reading_slots.rs:488`, `browser/view.rs:1385`. **Windows:** `system_reduce_motion()` is `false` off macOS (`delight.rs:124–127`). | S2 (pulse/shake), S3 |
| R22 | Let people cancel motion; keep feedback brief (*motion § Providing feedback*) | **[V]** All durations are 180–350 ms, and none block input. | OK |
| R23 | Keep time-boxed elements to a minimum (*accessibility § Cognitive*: "Minimize use of time-boxed interface elements") | **[V]** Toasts auto-dismiss in 2.6–3.2 s (`app/chrome.rs:30`). Sticky toasts exist for important ones (`:66–90`). A VoiceOver user may never hear a toast (see R5). | S3 |
| R24 | Voice Control: label elements so they can be named (*accessibility § Mobility*: "Let people use Voice Control…") | **[I]** Follows from R1/R2. Today Voice Control can address only native menu items, which GPUI renders as NSMenu. | S1 (via R1) |
| R25 | Switch Control (*accessibility § Speech*: "Support Switch Control") | **[I]** Follows from R1 and R8: it needs focusable AX elements with a press action. | S1 (via R1) |
| R26 | Pointer styles match meaning: arrow, pointing hand for links, I-beam for text, resize cursors on dividers (*pointing-devices § macOS › Pointers*) | **[V]** 267 `cursor*` calls. `cursor_pointer` is used on buttons and rows as well as links. HIG reserves pointing hand for links, and AppKit buttons use the arrow. Not audited per site **[I]**. | S4 (cross-ref: visual planner) |
| R27 | Expansion tooltip for truncated text in fields (*entering-data § macOS*) | **[V]** `.truncate()` is used (e.g. `split.rs:514`). Whether a tooltip shows on truncation is not found. | S4 |
| R28 | Plain, people-first language (*inclusion § Welcoming language*, *§ Accessibility*) | **[I]** Out of scope for the code. A copy pass could fold in with the onboarding caption tests. | S4 |
| R29 | Audit with Accessibility Inspector, and consider Accessibility Nutrition Labels (*accessibility*, intro) | **[V]** No audit infrastructure. See O2 and the XCUITest audit in 00-resources. Nutrition Labels apply only on the App Store, and Burrow ships outside it **[I]**. | S3 |

Not applicable on a Mac: Dynamic Type proper, Assistive Access, haptics, captions (Burrow has
no media).

---

## 2. Work breakdown (one PR each; focused days)

Dependencies: **⟂** means it can start now. **O#** means its oracle lands first (red). **↑0.13**
means after the gpui-kit 0.13 upgrade. **#274** means upstream GPUI.

### Foundation
| Task | What | Days | Depends |
|---|---|---|---|
| A0 | **Spike: the headless a11y route.** (a) Does `TestSupportExt::test_support()` give role and label on a hand-built `div().id().role().aria_label()` under `VisualTestContext`? (b) Can a test drive activation (`debug_a11y_tree_json()` ≠ None)? (c) Does AXorcist dump Burrow's window under `burrow-verify` (needs TCC Accessibility for the terminal)? Write up which to use. | 1 | ⟂ |
| A1 | **`a11y.rs` primitives.** `button(id, label)`, `icon_button(id, label, key)`, `toggle`, `disclosure(expanded)`, `list`/`row(selected, pos, size)`, `heading(level)`, `dialog(title)`, `decorative()`. Each sets the role and name, adds `aria_keyshortcuts` from `keymap` (spelled by `keymap::hint`, so Windows gets Ctrl), and `.test_support()` under `cfg(test)`. Also folds in a minimum hit-area padding (A13). **As built** (`crates/blyg-app/src/a11y.rs`): control constructors (`button`, `action_button`, `toggle`, `checkbox`, `switch`, `disclosure`, `link`, `row`, `tab`, `tree_item`, `menu_item`, `splitter`) and containers (`list`, `tab_list`, `tree`, `menu`, `group`, `toolbar`, `heading`, `dialog`, `image`, `status`) that start the chain; the AX identifier is the element id, `area.thing` or `(area.thing, entity id)`; `action_button`'s third argument is the keymap action, spelled by `keymap::action_glyphs`; disabled, modal, live and hidden go through `Ax` (one per element, GPUI's `a11y_synthetic_children` slot); no `.test_support()`, because gpui-pre 0.3.16's `simulate_accessibility_activation` makes `debug_a11y_tree_json()` a headless whole-tree oracle (fact 2 holds for 0.3.6 only). | 1.5 | A0 |

### Annotation (VoiceOver, Voice Control, Switch Control, FKA, and Narrator on Windows)
| Task | What | Days | Depends |
|---|---|---|---|
| A2 | Toolbar, title-bar labels, status bar (sync text as the dot's label), side tabs (`side.rs`): from `keymap` rows | 1 | A1, O1 |
| A3 | Lists: Posts list, Reading list and stream, sources sidebar with disclosure `aria_expanded`, palette, switcher. Settled roles: the Posts and Reading lists are `a11y::list`/`row` (AccessKit ListBox/ListBoxOption) with `.in_set`, and `.keyboard_cursor` on the cursor row only (the focused list must be in the tree); the sources sidebar is `a11y::tree`/`tree_item`. GPUI #230 may affect this (per 00-resources). | 3 | A1, O1 |
| A4 | Sheets, dialogs and popovers (`sheet/`, `extensions/sheets.rs`, reading sheets, palette, About, access, contacts): Dialog role plus title, modal containment, Escape. | 3 | A1, O1 |
| A5 | Label all 51 text fields (`accessibility_label` or the field's visible caption) | 1 | ⟂ (O1 covers it) |
| A6 | Ratchet the remaining click targets to zero, in about four area PRs (reading/, notes+nearby+trails+tray, profiles+settings+site+access, browser+ai+onboarding+extensions) | 6 | A1, O1 |
| A7 | Announcements: toasts, sync state, publish result, AI done. macOS posts `NSAccessibilityAnnouncementRequestedNotification` via objc2 (same pattern as `delight.rs:111–122`). Windows uses a UIA notification **[I]**, or AccessKit `Live::Polite` through `a11y_synthetic_children` (`parent_node()` returns `&mut accesskit::Node`; inference that it carries `live`). | 1.5 | A1 |
| A8 | Infographics and images: describe the lineage strip, glyphs and counters (`label()` strings exist, e.g. `lineage_vm.rs`), and the canvases. Mark decorative ornaments hidden (`ornament.rs`). | 2 | A1 |

### Keyboard and focus
| Task | What | Days | Depends |
|---|---|---|---|
| A9 | Tab/Shift-Tab between panes and fields (`tab_stop`/`tab_index`). Consistent focus ring (`focus_visible`) on custom controls, and a row highlight in lists (R8, R9). Check against FKA on, then off. | 3 | A1; O8 |
| A10 | Standard-shortcut decision (R10, Q2), then extend `RESERVED` with the HIG rows the maintainer keeps plus the accessibility shortcuts (R11) | 1 | Q2 |
| A11 | Hover-only to keyboard, context menu and touch: focus-mode status (a key or menu), hover card "label it" (context menu plus a key), tooltip-only meanings become labels (R14, R15) | 2 | A1 |

### Vision settings
| Task | What | Days | Depends |
|---|---|---|---|
| A12 | Reduce Motion: route every spatial or repeating `with_animation` through a `delight::motion()` gate (fades stay); the pulse becomes a static dot. Windows reads `SPI_GETCLIENTAREAANIMATION` **[I]**. | 1.5 | O3 |
| A13 | Hit targets: pad the small glyph buttons to ≥ 20×20 pt without changing the visible size (R13; the *gestures § macOS* wording) | 2 | O5, A1 |
| A14 | Raise muted *text* to 4.5:1 and keep `MARK` for non-text marks (R17). This splits `muted` into `muted_text` and `mark`, so it needs a design call (Q4). | 1 | O6, Q4 |
| A15 | Increase Contrast and Reduce Transparency: read the NSWorkspace flags (objc2-app-kit 0.3.2), plus Windows `SPI_GETHIGHCONTRAST` **[I]**. Derive a contrast palette (text ≥ 7:1, marks ≥ 4.5:1, edges ≥ 3:1) from every built-in and user theme. Re-render when the setting changes. | 4 | O6 |
| A16 | Colour-only state: give the focus-mode dot a shape or text (R20) | 0.5 | A2 |
| A17 | **Chrome text scale.** Replace about 560 literal `text_size(px(N))` with a type scale (`ChromeSize::{Caption, Footnote, Body, Title…}`, after *typography § macOS built-in text styles*). Scale it with a new `ui-size` setting (or with the existing ⌘= when focus is outside the editor; Q3). Floor at 10 pt. Test at 200%: truncation, layout. This is the biggest single task, so split it into about three PRs (tokens plus the floor first). | 5 | O4, Q3 |

*A17, decided 2026-12-14:* the scale follows the macOS system text size where an app can read it. Finding (2026-12-14): a
third-party app can't. The Accessibility › Display › Text size setting (macOS 14+) applies only to the Apple apps its
sheet lists; there is no API to read it and no notification when it changes, and `NSFont.preferredFont(forTextStyle:)`
returns the same sizes whatever it says (it gives optical sizes, not the user's size). The HIG's *typography* page says
macOS doesn't support Dynamic Type. Sources: Apple Developer Forums threads 818858 (March 2026, macOS 26; a DTS
engineer's accepted answer gives no API) and 771719 (macOS 15), and Apple's support page on changing the text size of
listed apps. No `NSApplication` or public `UserDefaults` key was found. So A17 takes the fallback: a Settings › Appearance
"Interface text size" control, with ⌘= kept for the writing text. Re-check with each macOS release.
Built: `ui-text-size` (percent), Settings › INTERFACE SIZE; SIZE is now WRITING SIZE and goes to 38 px.

### Blocked or later
| Task | What | Days | Depends |
|---|---|---|---|
| B1 | Editor value, selection and caret for VoiceOver, Voice Control dictation and editing, and braille. Contribute upstream to #274, or wait. | 5–10 (upstream; uncertain) | #274 |
| B2 | Adopt AccessKit-contract widgets from gpui-kit 0.13 where Burrow would adopt the widget anyway (e.g. Switch in settings). Mostly design work, little a11y gain (fact 3). | 2 | ↑0.13 |
| B3 | Native live regions if 0.13 or a later gpui-pre adds `aria_live` (replaces A7's objc path) | 0.5 | ↑0.13 **[I]** |
| B4 | Rotor and custom rotors (headings, links in Reading) | 2 | A3, A8; upstream support **[I]** |

**Totals:** about **41 days** of work that can proceed now (A0–A17), plus **about 11 days** of
oracles (section 3), so **about 52 focused days**. Blocked work adds 10–15 days. #274 is the
large unknown.

---

## 3. Oracles to land first (red), per the repo's "every rule has an enforcer" table

Each oracle below fails today on a real instance I read, so each can land red with an
allow-list that only shrinks. Model each on `key_handlers_tests.rs` +
`fixtures/key-handlers-allow.txt` (scan, fixture, reason per line), and give each a self-test
that keeps the offending shape verbatim, as `chain_scan.rs` does.

**O1. Every click target has a role and a name.**
- *Law:* every element chain in blyg-app with `.on_click(` or `.on_mouse_down(` either calls
  `.role(` together with `.aria_label(` (or a non-empty text child), or is built by an
  `a11y::*` helper.
- *Build:* a source scan, reusing the comment and string blanking in `key_handlers_tests.rs`
  (`blank`, `prepare`, `enclosing_fns`). The fixture `fixtures/a11y-unlabelled-allow.txt` keys
  on (file, fn, count), and a count may only fall.
- *Red today:* `split.rs:521–527` `split-close` (and the other 436).
- *Windows:* the scan is platform-free and runs in both CI jobs. The labels it forces reach
  UIA through `accesskit_windows`.

**O2. The running app's AX tree names every actionable element** (the e2e audit).
- *Law:* for every scene in `Scene::all()`, Burrow's window exposes at least the toolbar's
  keymap buttons, each by its identifier and an exact name, in one window, and no actionable
  AX element (a press action or a button-like role) has an empty title, description and
  title element (AppKit's own title-bar buttons aside).
- *Build:* `burrow-verify.sh ax <run dir>` (after `doctor`; `ax-all [scene ...]` loops
  launch, ax, stop over the scenes, every one by default). It is read-only:
  `scripts/verify/axdump.swift` dumps the tree, `scripts/verify/axcheck.py` checks it against
  `blygger +toolbar`, a development action listing each toolbar button's presence, its
  `AXIdentifier` (`toolbar.<Action>`, `toolbar::ax_id`, which the A1 helpers must set with
  `.accessibility_id`) and its accepted names. A dump that didn't settle, was capped or hit AX
  errors is inconclusive (exit 2), not a pass. XCUITest `performAccessibilityAudit` is not
  built (it needs an Xcode test target).
- *The pointer (2026-12-15):* the same step checks that AX finds each element, or something
  inside it, at its own centre. It was red in every window: GPUI's view covers the content view
  that AccessKit answers on, and kept the question, so AX found only the window.
  `platform::answer_hit_tests` works around it until GPUI answers for itself **[V]**.
- *Today (run 2026-12-13): inconclusive, not red, until the main window's view exposes at
  least one element.* `tb-main`, `rd-three-pane` and `settings` expose 7 elements: the window,
  AppKit's three title-bar buttons (and two groups inside one), and GPUI's view as one
  `AXGroup` (subrole `AXUnknown`) with no children; `rd-stream` adds one `AXStaticText`. No
  toolbar button is there. GPUI exposes only elements with an id and a role, and blyg-app sets
  no `.role(`. From outside, a tree that never activated and an empty one read the same, so an
  empty view in the window the toolbar is checked in is inconclusive (an empty view in another
  window is a warning) **[V for the dumps; I that the tree activated]**. Once A1 gives the main
  view an element, the step can say red or green.
- *Constraints:* the terminal needs the TCC Accessibility grant, so this runs locally and not
  on CI **[I]**. Read-only AX calls only (no `AXPerformAction`) keeps to the CLAUDE.md rule
  against synthetic input (Q6).
- *Windows:* the same law via UI Automation (PowerShell `UIAutomationClient`) **[I]**. Whether
  GitHub's Windows runner has a desktop session for it is unknown.

**O3. Under Reduce Motion nothing moves, scales or repeats.**
- *Law:* every `with_animation(` whose closure changes anything other than opacity or colour
  (`left`, `top`, `mt`, `mb`, `w`, `h`, `size`, `scale`) or calls `.repeat()` sits behind
  `delight::reduce_motion()` (or the new `motion()` gate).
- *Build:* a source scan with a fixture.
- *Red today:* `app/chrome.rs:272–281` (repeating pulse, contradicting `delight.rs:5–10`),
  `:422–426` (shake), `:519–525`, `notes/drawer.rs:1134`, `capture.rs:627`.
- *Second layer:* `BLYGGER_REDUCE_MOTION=1` already exists (`dev_flags.rs:192`), so
  `burrow-verify` can shoot the `toast` scene twice and diff the frames.
- *Windows:* the scan runs on both. Behaviour on Windows stays "never reduced" until A12 reads
  the system setting. The oracle should say so in its name, not pass silently.

**O4. Chrome text is at least 10 pt and comes from the type scale.**
- *Law:* no `text_size(px(N))` with N < 10 (*accessibility § Vision* table). After A17,
  no literal `text_size(px(` outside the scale module.
- *Build:* a scan with a fixture.
- *Red today:* `side.rs:426` (8.5), `switcher.rs:435`, `reading/sources.rs:1706` and `:1841`
  (9), and 7 sites at 9.5.
- *Windows:* same (Segoe UI's minimum is similar **[I]**).

**O5. Click targets are at least 20×20 pt.**
- *Law:* every element that an `a11y::*` helper builds has bounds of at least 20×20.
- *Build:* `VisualTestContext` plus `ElementSnapshot::bounds()` (gpui-base `test_support`,
  needs A0), or `debug_bounds` on the 301 existing `debug_selector`s, over scenes that open the
  split, trails and sources sidebar.
- *Red today:* `split-close` (`split.rs:521`), and `src-disclose-*` at 10 pt wide
  (`reading/sources.rs:1704`).
- *Windows:* same in logical px.

**O6. Text contrast is 4.5:1, and 7:1 under Increase Contrast.**
- *Law:* every foreground used as text meets 4.5:1 on its ground in every built-in (and 7:1
  in the contrast palette). `MARK` (3:1) is only for non-text marks.
- *Build:* extend `theme_ext.rs` `chrome_pairs_read_in_every_builtin`.
- *Red today:* likely on `muted on page` for several built-ins. The test only asks 3.0 there
  (`theme_ext.rs:306`). **[I]** I have not run it, so which themes fall between 3.0 and 4.5 is
  unmeasured. Per the repo's rule, run it red before claiming it.
- *Windows:* platform-free.

**O7. Standard and accessibility shortcuts are honoured.**
- *Law:* `RESERVED` includes the HIG's editor-standard rows the maintainer keeps (Q2) and the
  accessibility shortcuts (R11). The existing test refuses any other binding on them.
- *Red today:* `cmd-b` → Saved, `cmd-i` → Profile, `alt-cmd-f` → Focus (`keymap.rs:840`,
  `:1154`, `:1358`), but only if the maintainer keeps those rows.
- *Note:* the accessibility-shortcut half has no real instance today, so by the table's rule
  it cannot be a row of its own. Fold it into this one.
- *Windows:* `WINDOWS_RESERVED` already exists and would gain the Narrator and Magnifier keys
  (Win+Ctrl+Enter, Win+Plus) **[I]**.

**O8 (after A0). Keyboard reachability.**
- *Law:* from launch, repeated Tab/Shift-Tab in `VisualTestContext` reaches every pane's
  primary focus target (the editor, the list, the omnibar, the sidebar) and returns.
- *Build:* `test_support::has_observed_focus`.
- *Red today:* Tab from the list does not reach the sidebar (0 `tab_stop`) **[I]**.
- *Windows:* same.

Order: O1, O3 and O4 are pure scans (half a day to a day and a half each) and can land this
week. O6 is half a day. O5 and O8 wait on A0. O2 is the e2e investment.

---

## 4. What adopting this gains

- **Accessibility features working at all**: VoiceOver, Voice Control ("click Publish"),
  Switch Control and Full Keyboard Access. Today they reach only the menu bar.
- **Windows Narrator and UIA for free** from the same annotations (`accesskit_windows` is
  wired in gpui-pre-windows) **[V wiring / I behaviour]**.
- **AX-driven e2e.** `burrow-verify` can assert "the Publish button is enabled and named
  Publish" instead of comparing pixels, and tests can find elements by role and name instead
  of `debug_selector` strings. The keymap becomes the expected list.
- **Agent and automation access.** macOS automation tools and Shortcuts-via-UI-scripting
  read the same tree **[I]**.
- **One source of truth extended.** Labels and shortcut hints come from `keymap.rs`, so
  toolbar, menu, tooltip, AX label and docs cannot drift (the same argument as
  `toolbar.rs:3–6`).
- **Reduce Motion and Increase Contrast** reach the people who set them, and **chrome text
  scaling** helps everyone on large displays.

## 5. Open questions for the maintainer

> **Resolved 2026-12-13.** Every question here is answered in [README.md](README.md), "Decisions". Where an answer below conflicts with that file, the README wins.

1. **Scope:** is full VoiceOver support a goal for the *editor*? It is blocked on #274
   (contribute upstream, or wait?), while everything around it can proceed.
2. **Shortcuts (R10):** keep Burrow's ⌘B (Saved), ⌘I (Profile), ⌘T, ⌘G, ⌘E, ⌘J and ⌥⌘F
   (Focus), or move them so the Markdown editor gets ⌘B/⌘I bold and italic and ⌥⌘F goes to
   the search field? This is the Notational Velocity heritage against the HIG.
3. **Text size (R16):** should ⌘=/⌘- scale the chrome too, or should a separate `ui-size`
   config key do it? Should the writing maximum rise from 32 pt (168%) to 38 pt (200%)?
4. **Muted text (R17):** accept a darker secondary text (4.5:1) in every theme, or keep 3:1
   and offer 4.5:1 only under Increase Contrast?
5. **Increase Contrast with custom themes:** derive the contrast variant automatically, or let
   theme files declare one?
6. **AX oracle (O2):** do read-only AX queries from `burrow-verify` fit "never send synthetic
   keystrokes to the OS"? Is a one-time TCC Accessibility grant to the terminal acceptable?
   Do you want XCUITest's `performAccessibilityAudit`, which needs an Xcode test target?
7. **Toasts (R23):** should toasts stay longer, or until dismissed, while VoiceOver is
   running?
