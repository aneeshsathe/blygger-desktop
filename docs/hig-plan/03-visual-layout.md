# HIG plan 03: visual design and layout

> Part of the HIG plan: start at [README.md](README.md). Task and oracle IDs are local to this file; the README prefixes them with the file number (e.g. `02:T7`).

Planner 3 of 4. Area: materials, layout, colour, Dark Mode, typography, icons, app icon, toolbars,
sidebars, split views, windows (visual), buttons, lists, branding. Planning only. No product code was
changed, and nothing was run except a contrast calculation over the built-in theme files (script in the
session scratchpad, WCAG 2.x relative luminance).

HIG source: `docs/private/hig/` (fetched 2026-12-13). Cites read `page.md § heading`. Burrow cites read
`crates/blyg-app/src/<file>:<line>` unless another crate is named.

**Revised after the resource scout** (`docs/private/hig-plan/00-resources.md`; cited as "00-resources" below
and not re-researched). It changed section 2 (native glass is now a real spike, not a non-starter), M-D/M-E
(typed bindings), and the oracles (an Apple-authored audit as cross-check; odiff for shots).

Tags: **[V]** verified (read in the HIG mirror or the code, or computed). **[I]** inference (reasoned,
remembered or untested). Wherever a line mixes the two, the tag belongs to the specific claim.

---

## 0. What the mirror says about "macOS 27" (checking the secondary sources)

The mirror's change logs carry every 2026 revision. Relevant to this area, they read:

| Page | 2026 change (verbatim change-log line, paraphrased) | Tag |
|---|---|---|
| scroll-views | Jun 8 2026: updated guidance for scroll edge effects | V |
| sidebars | Jun 8 2026: sidebar icon colours; adaptable sidebar style | V |
| menus | Jun 8 2026: menu item icons | V |
| app-icons | Jun 8 2026: refined guidance for Liquid Glass; Oct 28 2026: icon format options | V |
| layout | Sep 9 2026: "updated guidance to reflect current best practices" (the page no longer has any macOS spec tables) | V |
| branding | Sep 9 2026: refined guidance for brand colour | V |
| designing-for-macos, pointing-devices | Oct 28 2026: touch input on Mac, revealing hover-only controls by touch | V |
| materials | last changed **Sep 9 2025**. No 2026 change | V |
| toolbars | last changed **Dec 16 2025** ("Updated guidance for Liquid Glass"). No 2026 change | V |
| dark-mode, color, typography, buttons, windows, split-views | no 2026 change | V |

The secondary sources' claims, checked against the mirror:
- **"Darker glass edges" and "a user transparency slider".** The mirror doesn't confirm either. `materials.md § Liquid Glass` says only
  that the variants "can differ in response to certain system settings, like if people choose a
  preferred look for Liquid Glass in their device's settings, or turn on accessibility settings that
  reduce transparency or increase contrast". So a user preference for the look exists **[V]**. The
  mirror says nothing about whether that preference is a slider **[V]**.
- **"Restored a uniform toolbar".** The mirror doesn't confirm it, because toolbars.md has had no 2026 change **[V]**. The HIG isn't a set
  of release notes, so this doesn't refute the claim either **[I]**.
- **"Consistent corner radius".** The mirror doesn't confirm a 2026 change. The rule that exists is older: custom toolbar components
  must be **concentric** with the bar's corners (`toolbars.md § Best practices`) **[V]**. App icons'
  mask "precisely match[es] the curvature of other rounded interface elements throughout the system"
  (`app-icons.md § Icon shape`) **[V]**.
- **New since the secondary sources:** Macs with touch displays (`designing-for-macos.md § Best
  practices`: "Use larger tap targets and controls that expand on touch ... while keeping control size
  and density the same") **[V]**. This is mainly the input planner's area, but I note it under layout below.

Plan against the guidance the mirror shows. Measure macOS 27's actual window and toolbar metrics on the
machine (task L0) instead of trusting either the mirror or the blogs for numbers. The HIG no longer
publishes them **[V: layout.md has no macOS tables]**.

---

## 1. Requirements table

Severity: **H** fails a legibility or accessibility rule that users hit today. **M** is a visible
deviation from platform convention. **L** is polish.

### 1a. MUST (legibility, contrast, appearance modes, minimum sizes)

| # | HIG requirement (page § heading) | Burrow today (evidence) | Gap | Sev |
|---|---|---|---|---|
| M1 | Text up to 17 pt needs a contrast of 4.5:1 or more. 3:1 is allowed only at 18 pt or larger, or for bold text (`accessibility.md § Vision`, the WCAG AA table). Dark Mode says the same: minimum 4.5:1, strive for 7:1 for custom colours in small text (`dark-mode.md § Dark Mode colors`) | The built-in test holds body text at 4.5 but holds **muted** text at only **3.0** (`theme.rs:744,750,754,760,775,786`). Muted text is set at 9.5–12 pt (dates, hints, labels). Raw tokens, computed by me: **Paper (the default light theme) muted on bg = 3.62:1**, Ink muted 4.28, kumiko sidebar muted 4.24, portolan 4.31, saltspace 4.39. Links (accent on page) are held at 3.0 (`theme.rs:764`): konkan accent/bg 3.71, saltspace 4.25 **[V computed from `crates/blyg-core/themes/*`; derived surfaces such as `on_side()` may adjust a pair, which the oracle will settle]** | Secondary text in the default theme fails AA | **H** |
| M2 | Colours must work in light, dark **and increased contrast**. Custom colours need an increased-contrast variant "that provides a significantly higher amount of visual differentiation" (`color.md § Best practices`). With no AA by default, provide a higher-contrast scheme under Increase Contrast at least (`accessibility.md § Vision`) | Nothing reads Increase Contrast. The only accessibility display setting Burrow reads is Reduce Motion (`delight.rs:91–120`, via NSWorkspace FFI) **[V: grep for increaseContrast/high-contrast found nothing]** | No IC palette | **H** |
| M3 | Test with Increase Contrast and Reduce Transparency, separately and together, in Dark Mode (`dark-mode.md § Best practices`). Liquid Glass and materials change under both settings (`materials.md § Liquid Glass`) | Reduce Transparency isn't read **[V]**. The app does have translucent surfaces: ornaments with `opacity=` (`ornament.rs`, the rule at lines 6–8), the selection tint at 20% (THEMES.md), veils, and the capture panel's transparent window (`capture.rs:181`) **[V]** | No RT handling. Any glass imitation (section 2) makes this mandatory | **H** (M once there is no glass) |
| M4 | macOS text: default 13 pt, **minimum 10 pt** (`typography.md § Ensuring legibility`) | Literal sizes below 10 pt in product code: `side.rs:426` (8.5, the side tab labels), `switcher.rs:435` (9), `reading/sources.rs:1706,1841` (9), `settings_page.rs:848,913,974` (9.5), `reading/neighbourhood_view.rs:343` (9.5), `profiles/view.rs:393` (9.5) **[V]**. About 330 sites sit at 10–11.5 pt, all of it fixed chrome that doesn't scale with the font-size preference (`prefs.rs:373` scales only the list) **[V]** | 9 sites below the minimum | **H** |
| M5 | macOS controls: default **28×28 pt, minimum 20×20 pt**. Allow about 12 pt of padding around bezelled elements and about 24 pt around bezel-less ones (`accessibility.md § Mobility`) | Toolbar buttons are 22 pt high; icon-only ones are about 23 pt wide; the gap between buttons is 1 pt (`toolbar.rs:458,62–67`) **[V]**. That passes the minimum and misses the default. The folder disclosure hit target is **10 pt wide** (`reading/sources.rs:1700–1714`, `src-disclose-*`), below the minimum **[V]**. The rest is unknown until oracle O3 runs | At least one control below the minimum | **H** |
| M6 | Dark Mode: people expect every app to respect the system appearance; avoid an app-specific appearance setting (`dark-mode.md § Best practices`) | `theme = system` (the default) follows the OS **[V]**. Any named theme without `theme-dark` "stays as it is" when macOS goes dark (THEMES.md "Light and dark"; `theme.rs:481–490`) **[V]**. So a cutaway user stays light at night | Woody and oceanic themes ignore the system appearance unless the user pairs them by hand | **M** |
| M7 | Windows: key, main and inactive windows look different. Custom windows must update their own appearance on state change (`windows.md § macOS window states`). Inactive windows don't use materials (same section). There is a colour for "unemphasized selected content" (`color.md § macOS`) | The activation observer only moves the keyboard (`app.rs:423–428`) **[V]**. Selection, accent and title bar look the same whether the window is key or not **[I: no other activation-driven styling found]** | No inactive-window appearance | **M** |
| M8 | Sidebar icons and selection follow the user's system accent colour; fixed colours only where they carry meaning (`sidebars.md § Best practices`, changed Jun 2026; `color.md § App accent colors`) | The accent is always the theme's own `color-accent`. Nothing reads `controlAccentColor` **[V: grep]** | The user's accent choice is ignored | **M** |
| M9 | Use system label colours and system text views where possible (`dark-mode.md § Text`). Choose materials and colours by meaning, not by looks (`materials.md § Standard materials`) | Burrow draws everything with its own palette (by design: themes) **[V]**. It does map tokens to the semantic roles in spirit (ink, muted, line, sel ≈ label, secondaryLabel, separator, selectedContentBackground) **[I]** | An accepted deviation. Make the mapping explicit so the IC and RT transforms have hooks | L |
| M10 | Don't put critical information or actions at the bottom of a window or sidebar (`layout.md § macOS`; `sidebars.md § macOS`; `windows.md § macOS window anatomy` (bottom bar: small, status-only, like Finder)) | The status bar (30 pt, `app.rs:652`, `chrome.rs:241–430`) carries the sync dot, the counter and AI and macro status **[V]**. Errors also arrive as toasts and banners **[I: toasts verified in `chrome.rs`; not traced for every error]** | Fine if every critical state also surfaces above the fold. Audit only | L |
| M11 | Split views: a thin 1 pt divider; minimum and maximum pane sizes that keep the divider visible; several ways to reveal hidden panes (`split-views.md § macOS`). Let people hide the sidebar (`sidebars.md § Best practices`) | The list divider is 1 px (`app.rs:708`) **[V]**. The list width is proportional, 24% or 38% of content (`app.rs:704`), not draggable **[V]**. ⌘3 and Focus mode hide it (`docs/SPEC.md:1116`) **[V]** | The posts list can't be resized | L–M |

### 1b. LOOK (Liquid Glass, radii, toolbar, icon)

| # | HIG requirement | Burrow today | Gap | Sev |
|---|---|---|---|---|
| G1 | Liquid Glass is a functional layer for controls and navigation that floats above content. **Don't use it in the content layer.** Use it sparingly on custom controls (`materials.md § Liquid Glass`) | No glass and no materials. A solid title bar and status bar (`chrome.rs:135–136`, `.bg(p.bar)`, `.border_b_1()`) **[V]** | Looks pre-macOS 26 beside system apps **[I]**. Not a rule violation: nothing obliges a custom renderer to use glass | M |
| G2 | Separate controls from content with Liquid Glass plus a **scroll edge effect**, not a solid or semi-opaque background under the controls (`layout.md § Visual hierarchy`). Reduce toolbar backgrounds and tinted controls (`toolbars.md § Best practices`). Scroll edge effects are not decoration; use one per view, at a consistent height across split panes (`scroll-views.md § Scroll edge effects`, Jun 2026) | The title bar paints `p.bar` and a hairline (`chrome.rs:135–137`), and themes paint bands on it (`ornament::titlebar_band`). The theme slot `scroll.edge` is a **decorative** fade at the foot of the posts list (THEMES.md, ornament slots; `ornament.rs:759`) **[V]** | A solid bar where the HIG wants glass plus an edge effect. `scroll.edge` is an ornament, which is acceptable as content | M |
| G3 | Toolbar layout: leading, centre and trailing groups, at most about 3. A prominent primary action on the trailing side, only one. Symbols without borders. Keep text-labelled items apart. Every item also in the menu bar (`toolbars.md § Actions`, `§ Item groupings`, `§ macOS`) | One row with 1 pt gaps and 9 pt separators, starting at x=78 after the traffic lights. Labels drop to icons when space is short (`toolbar.rs:14–16,60–69`) **[V]**. Items are generated from `keymap::TOOLBAR`, so every button is a key and menu item (`toolbar.rs:1–9`) **[V]** | Grouping and a prominent action are absent. Menu parity is already met | M |
| G4 | Standard toolbar controls have radii **concentric** with the bar's corners. A custom one must be too (`toolbars.md § Best practices`) | Toolbar buttons are `rounded(5)` (`toolbar.rs:464`). The app has about 100 hard-coded radii (`rounded(px(6.))` ×30, 5 ×25, 4 ×15, …) beside the theme tokens `radius`, `sheet.radius`, `chip.radius` and `toast.radius` (`theme.rs:366–369`; a scaler at `theme.rs:424–427`) **[V]**. Nothing relates a child's radius to its parent's and its inset **[V]** | No concentric system | M |
| G5 | Title: useful and short (under 15 characters). **Don't title windows with the app name** (`toolbars.md § Titles`) | `Burrow — {host}`, or plain `Burrow` when unconnected (`vm.rs:984–989`). The switcher shows the same text (`switcher.rs:434`) **[V]** | The app name is in the title | M |
| G6 | App icon: layered (Icon Composer) is preferred. Provide **square, unmasked** layers; pre-masking hurts specular highlights and edges. Let the system add highlights and shadows. Variants: default, dark, clear, tinted (`app-icons.md § Icon formats`, `§ Icon shape`, `§ Visual effects`, `§ Appearances`) | `packaging/icon.svg` is a **pre-masked** 824 px rounded tile (`rx=185`) with a hairline stroke on a 1024 canvas, labelled a "placeholder mark". It ships as `Burrow.icns` (`packaging/Info.plist.in:15`) **[V]**. macOS 26+ shows such icons inside a grey squircle **[I: platform behaviour, not in the mirror]** | Pre-masked bitmap, no variants | M |
| G7 | Sidebar and toolbar icons: prefer SF Symbols, or custom symbols over bitmaps (`sidebars.md`, `toolbars.md § Actions`, `sf-symbols.md`). Use standard icons for common actions, and a uniform treatment within a menu group (`icons.md` standard icons table; `menus.md § Icons`, Jun 2026) | 14 bundled Lucide SVGs (`toolbar.rs:38`; `assets/icons/`) **[V]**. Disclosure triangles are text glyphs `▸ ▾` (`reading/sources.rs:1708`, `switcher.rs:435`) **[V]**. Burrow ships on Windows, and the SF Symbols licence is Apple-platforms only **[I: licence recalled, not in the mirror]** | Acceptable: Keep Lucide. SF Symbols may be used only at runtime on macOS (`NSImage imageWithSystemSymbolName:`): never bundled, never on Windows, never in the icon (00-resources). Fix the glyph triangles and check the metaphors against the standard icons table | L |
| G8 | Typography: a custom font must stay legible, and system fonts are best for small sizes. A brand font suits headings; use system fonts for body and captions (`typography.md § Using custom fonts`; `branding.md § Best practices`) | The chrome font defaults to bundled Inter (THEMES.md, `font-chrome`); fortress uses Menlo for the whole interface, portolan ET Book throughout (THEMES.md, built-in themes) **[V]** | A deliberate brand choice. Watch small sizes | L |
| G9 | Brand: apply the accent judiciously and let branding defer to content (`branding.md § Best practices`, Sep 2026) | Ornaments are low-contrast and never sit behind text (`ornament.rs:6–8`) **[V]** | None | – |
| G10 | Floating panels, sheets and popovers: the glass "regular" variant for text-heavy floating components (`materials.md § Liquid Glass`) | The capture panel is a transparent-window popup with `sheet_radius` corners (`capture.rs:172–181,548`). Sheets drop from the title bar with `sheet_radius` (`theme_ext.rs:164–234`) **[V]** | Candidates for a glass-in-spirit surface (section 2) | L |
| G11 | Touch Macs: hover-only controls need a tap to reveal them; larger tap targets without changing control density (`designing-for-macos.md`; `pointing-devices.md § Touch support for hidden controls`, Oct 2026) | Not audited here. Hover-revealed chips exist **[I]** | Hand off to the input planner | L |

---

## 2. Liquid Glass recommendation for a non-AppKit renderer

**Recommendation: match the structure in spirit (B), and imitate the material only on floating chrome.
Don't try per-control native glass over GPUI content.** Run one time-boxed **spike on window-level native
glass** (A″ below, the Rio technique) and, if it holds, offer it as an opt-in theme key with `Blurred` as the
pre-26 fallback and Mica on Windows.

### The options

| Option | What it means | Verdict |
|---|---|---|
| A. Host native glass per control | An `NSGlassEffectView` (or SwiftUI `glassEffect`) placed under or over individual regions of GPUI's Metal layer (toolbar groups, sheets) | **No.** GPUI draws the whole window into one Metal layer **[I: GPUI architecture]**. Glass under that layer would refract the window background, not Burrow's own scrolling content, and content showing through the glass is the material's whole point (`materials.md § Liquid Glass`: "allows content to scroll and peek through"). Glass over the layer would need per-frame geometry sync, hit-testing hand-offs, z-order with WebKit surfaces and IME, and it would be macOS 26+ only with nothing on Windows. High cost, permanent fragility, and the visible result would be a desktop-tinted bar, which `Blurred` already gives far more cheaply |
| B. Match in spirit (**recommended**) | Adopt what the HIG asks of the *structure*: a functional layer for controls kept separate from content; grouped toolbar clusters on capsule or rounded grounds (G3); concentric radii (G4); no solid bar background, with a scroll edge effect where content passes under chrome (G2); larger corner radii on floating sheets and panels. Imitate the *material* only on floating chrome (toolbar groups, sheets and popovers, the capture panel, toasts) as a tinted translucent fill, a 1 px inner highlight edge and a soft shadow | Most of the visual gain of macOS 26/27 for a fraction of the cost, and it works on Windows too. GPUI has no per-element backdrop blur **[I: none in gpui-pre 0.3.6 as far as I saw; the library planner should confirm]**, so the imitation is translucency without blur. Keep translucency low enough that O1 holds against the worst backdrop (below) |
| C. Ignore | Keep the solid title bar and theme-specific look | Allowed: no HIG page obliges a custom renderer to use glass. "Standard components ... pick up the appearance ... automatically. If you apply Liquid Glass effects to a custom control, do so sparingly" (`materials.md`) **[V]**. The cost is that Burrow looks one generation old beside Finder and Mail **[I]**. The radii and toolbar-grouping parts of B are cheap enough that ignoring them wastes value |
| A′. Window-level material (old style) | GPUI's `WindowBackgroundAppearance::Blurred` (macOS; it installs an NSVisualEffectView subclass, per 00-resources **[V there]**) / `MicaBackdrop` / `MicaAltBackdrop` (Windows 11) exist in gpui-pre 0.3.6 (`src/platform.rs:2449–2467`) **[V: enum present]** | The fallback for A″ on macOS before 26, and the Windows path. It fights the woody and oceanic ornaments, so it's off by default |
| A″. Window-level **native** Liquid Glass (spike) | Rio terminal's `glass.rs` (MIT): an `NSGlassEffectView` becomes the window's `contentView`, with the Metal view re-parented into it and the corner radius matched. objc2-app-kit 0.3.2, already a dependency, binds `NSGlassEffectView` (regular/clear, `cornerRadius`, `tintColor`) and `NSBackgroundExtensionView` (00-resources) **[V there]**. That it transfers to GPUI is unproven **[I]** | **Spike only (L-G).** It yields real glass behind the *whole window*, so the desktop shows through wherever GPUI paints translucent (a sidebar, the toolbar area). The glass still can't see Burrow's own scrolling content, because that is drawn in the same Metal layer above it **[I]**. So it is a window material, not per-control glass. Risks: gpui issue #172 (a transparent window gets an accent-tinted glass gradient, open); Rio has no Reduce Transparency handling, so Burrow must add it (rule 4 below); WebKit surfaces and IME sit in the re-parented hierarchy **[I]**. A native NSToolbar on a GPUI window is unproven and high risk (00-resources), so the toolbar stays GPUI-drawn either way |

### HIG rules that bind any imitation (B or A′)

1. **No glass in the content layer** (`materials.md § Liquid Glass`) **[V]**. The posts list rows, editor,
   reader WebView, stream, quote boxes and theme ornaments are content. Only toolbar groups, sheets,
   popovers, toasts and the capture panel may use the imitation. The one exception is a transient
   control *while it is being activated* (sliders and toggles), which Burrow can ignore.
2. **Sparingly; a monochrome toolbar on colourful content; colour on the background of the one prominent
   action, not on symbols** (`color.md § Liquid Glass color`, `toolbars.md § Actions`) **[V]**.
3. **The "regular" variant for text-heavy components** such as sheets and sidebars. Clear glass only over
   rich media, with a 35% dimming layer over bright content (`materials.md § Liquid Glass`) **[V]**.
   Burrow has no media chrome, so it never needs clear glass **[I]**.
4. **Reduce Transparency** → every imitation surface becomes opaque (its tint at alpha 1), ornaments in
   chrome drop, and `Blurred` falls back to `Opaque` **[V obligation: `materials.md`, `dark-mode.md`; the mechanics are I]**.
5. **Increase Contrast** → surfaces opaque or near opaque, a visible ≥3:1 border on every control
   group and sheet, and text at ≥7:1 **[V obligation: `color.md § Best practices` "significantly higher";
   the thresholds are mine, from `dark-mode.md`'s 7:1 "strive for"]**.
6. **Inactive windows don't use materials** (`windows.md § macOS window states`) **[V]** → the
   imitation flattens when the window isn't key. That doubles as M7.
7. **Legibility against the worst backdrop.** Text on a translucent surface must pass O1 against the
   composite of its tint over the darkest and lightest content that can sit beneath it, not against the
   tint alone **[I: what the rule implies for a translucent surface]**.
8. **Provide light and dark colours even for a single-mode theme**, "to support Liquid Glass adaptivity"
   (`color.md § Best practices`) **[V]**.

---

## 3. Work breakdown (one PR each; focused days include the test-first commit)

Repo rules apply to every task: the test is committed first and fails without the change
(`scripts/test-first.sh`); `scripts/check.sh --fix` passes; Windows wording; `app.rs` doesn't grow
(features go in `app/<feature>.rs`).

### MUST tier

| ID | Task | Days | Depends on | Start |
|---|---|---|---|---|
| **M-A** | **Contrast oracle O1, tightened.** Every text-bearing token pair for every built-in theme, by size class (below 18 pt regular: 4.5; at least 18 pt or bold: 3.0); add the missing pairs ("page muted" is absent from `theme.rs:741`). Then retune the failing tokens (Paper `color-muted` #8a867c → about #6e6a61; Ink's muted lighter; sidebar muted for kumiko, portolan and saltspace; links in konkan and saltspace) and run the user-theme `readable()` adjustment (`theme_ext.rs:21–45`) on muted text as well | 2 | none | **done** (branch `hig/contrast`): the O1 baseline is empty, status text goes through `*_text` helpers (a scan holds it), and Paper's and Ink's muted are the reader's greys #6b665d and #9a9489. The values were signed off on 2026-12-14 (Q1), with Konkan's accent going rust-brown |
| **M-B** | **Text size floor O2.** A source scan: no `text_size(px(n))` with n < 10 in blyg-app product code (the same shape as the `platform_text.rs` scan). Fix the 9 sites. The side tab labels (`side.rs:426`, 8.5 pt in a 34 pt column, `side.rs:33`) need a layout change: widen the column to about 40 pt, or use icons with tooltips | 1 | none | **now** |
| **M-C** | **Hit-target oracle O3 and fixes.** Every element with a click handler in the listed scenes measures at least 20×20 pt. Fix `src-disclose-*` (move the click to the whole folder row's leading 20 pt, or make the glyph cell 20×20). Raise toolbar buttons to a 28 pt height and the separators or gaps toward HIG padding, together with L-B if that is approved, so the toolbar isn't reworked twice | 2.5 | O3 harness (below) | **now** (harness); the toolbar-size part waits for L-B |
| **M-D** | **Increase Contrast.** Read `accessibilityDisplayShouldIncreaseContrast` through objc2-app-kit's typed NSWorkspace binding (00-resources; move `delight.rs:110`'s Reduce Motion onto it too), re-read on `NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification`; also read DifferentiateWithoutColor for the sync dot and unread marks (`color.md § Inclusive color`) and Windows high contrast (`SPI_GETHIGHCONTRAST`, or UISettings), plus a dev flag `BLYGGER_INCREASE_CONTRAST` (a DevFlags row; `dev_flags.rs:364` pattern). Add `Palette::increased()`: ink and muted to at least 7:1, lines and control edges to at least 3:1, ornaments' opacity cut or off, selection solid. Re-run O1 at IC thresholds. On Windows high contrast, prefer the system colours **[I]** | 2.5 | M-A | after M-A |
| **M-E** | **Reduce Transparency.** Read `accessibilityDisplayShouldReduceTransparency` (the same typed binding and notification as M-D; build the shared reader here first) and Windows' "Transparency effects" setting **[I: registry `EnableTransparency`]**, with a dev flag. Make every translucent chrome surface opaque (veils stay translucent dims: no text sits on them); everything carrying text is opaque, the capture panel's ground included. A prerequisite for L-C | 1 | none | **done** (branch `hig/display-settings`) |
| **M-F** | **Appearance pairing (M6).** Give each built-in theme a `pair = <dark theme>` (or `light`) key, so `theme = cutaway` follows the system into a chosen dark sibling unless `theme-dark` is set. Update Settings' For: switch copy and THEMES.md | 1.5 | design decision Q3 | blocked on Q3 |
| **M-G** | **Inactive-window appearance (M7).** On deactivation the selection becomes the unemphasized tint (`sel` greyed and drawn toward the sidebar), the sidebar's accent marks are greyed, and the title-bar ink is muted; links keep their colour. `Palette::unemphasized()` (`theme_inactive.rs`); `Themes::pick_for` composes it with Increase Contrast, quiet first | 1 | none | **done** (branch `hig/inactive-window`) |
| **M-H** | **System accent (M8).** `color-accent = system`: read the accent the user chose for the system (Windows: `UISettings.GetColorValue(Accent)`), run it through `readable()`, and make it the default for the plain themes only (woody and oceanic keep their brand accent, as the HIG's "fixed colour with meaning" allows) | 1.5 | M-A (readable on muted) | **done** (branch `hig/system-accent`): `color-accent` (`system` or a colour) in the config and in theme files; Paper and Ink follow by default, and so does a user theme on a plain base that names no accent. On macOS their own accent is used while the system's is Multicolour (README, Decisions); Windows has no such setting, so there they always take its accent (blue unless it was changed). `system_accent.rs` reads it: macOS through `NSTintConfiguration`'s documented preferred-colour rule (`NSColor.controlAccentColor` is a colour even at Multicolour, so it can't tell); Windows through `UISettings`, written but neither compiled nor run on Windows yet. An accent whose hue is close to the edited mark's, or a grey one, isn't shifted: the unread and edited marks take their Differentiate Without Colour shapes. `hig_visual_tests/accent_tests.rs` holds the contrast, inactive-window, focus-ring and marks laws over the listed accents in all four looks |
| **M-I** | **Window title (G5).** Title is the blyg's title or host, never "Burrow". Unconnected, show the screen name ("Posts", "Reading"). Display only; nothing named in `never_rename_tests.rs` changes | 0.5 | Q5 | **done** (branch `hig/window-title`): `app/window_title.rs`. The open post's title (`Untitled` when empty), else the blyg's title or host on Posts, else the screen's name; "<title> - Burrow" on Windows |

**MUST tier: about 13.5 days.**

### LOOK tier

| ID | Task | Days | Depends on | Start |
|---|---|---|---|---|
| **L0** | **Measure macOS 27.** Window corner radius with and without a toolbar, toolbar height, toolbar item group heights and radii, traffic-light inset, sidebar inset, from a native reference app (a throwaway SwiftUI or AppKit window) captured with the existing `winid.swift` and shot tooling. Write the numbers into `docs/private/hig-plan/` as the oracle's constants. Windows 11: the same for its caption and Mica **[I: 8 px window corners and 4 px controls are recalled, not verified]** | 1 | none | **now** |
| **L-A** | **Concentric radius system (G4) and oracle O4.** Add `Radii { window, bar_group, control, row, field, sheet }` derived from one theme `radius` and the measured window radius: `inner = max(outer − inset, 0)`. Replace the about 100 hard-coded `rounded(px(n))` with token calls (the scaler `theme.rs:424` already exists). Square themes (portolan `radius=0`, fortress 2) keep their square look, because concentric with 0 is 0. Only the window's own corner (system-drawn) isn't themeable | 3 | L0 | after L0 |
| **L-B** | **Toolbar as grouped clusters (G2, G3).** Taller title-bar/toolbar to L0's height, at most 3 groups (navigation and screen; post actions; trailing: search, inspector, and one prominent action, Publish, tinted with the accent), 28 pt items with HIG spacing, no hairline, `p.bar` only behind the groups, and a scroll edge effect on panes whose content now passes under the bar. Keep `show-buttons = false` as the minimal layout. Windows keeps the OS caption (`main.rs:287`) **[V]** | 4 | L0, L-A, M-C; Q2 | blocked on Q2 |
| **L-C** | **Glass-in-spirit surface (section 2, option B).** One `chrome::material()` style: tint + alpha + inner highlight + shadow, constructible only from chrome modules (O5 as a type: the `Material` struct has a private constructor outside `app/chrome.rs`). Apply it to toolbar groups, sheets and popovers, toasts and the capture panel. It honours RT (M-E), IC (M-D) and inactive windows (M-G) | 3 | M-D, M-E, M-G, L-B; Q2 | blocked |
| **L-D** | **App icon (G6).** A layered Icon Composer `.icon` from full-bleed square layers (drop the pre-masked `rx=185` tile and stroke), with dark and tinted variants. Keep `.icns` for older macOS and `.ico` for Windows. Packaging: `.icon` → `xcrun actool` → Assets.car + `.icns` fallback, scripted after tauri-bundler's `bundle/macos/icon.rs`; it replaces today's `scripts/make-icon.sh` (iconutil) and needs Xcode 26+ on the release runner (00-resources). A new mark goes beyond the placeholder **[V: icon.svg comment]** | 2 + design | Q6 | design-blocked; packaging spike can start now |
| **L-E** | **Icons tidy (G7).** Chevron SVG disclosure triangles instead of `▸▾` glyphs; check the 14 Lucide icons against `icons.md`'s standard-action table (share, delete, new, search) | 1 | none | **now** |
| **L-F** | **Resizable posts list (M11).** A draggable divider with min and max widths, its width saved in `state.json`, reusing `split.rs`'s own divider. gpui-kit 0.13 `Resizable` would need the breaking 0.6.6→0.13 upgrade (00-resources), so don't wait for it | 1.5 | none | **now** |
| **L-G** | **Spike: window-level native glass (A″), time-boxed.** Port Rio's `glass.rs` technique onto GPUI's NSWindow with objc2-app-kit `NSGlassEffectView`: glass as contentView, GPUI's Metal view re-parented, corner radius matched; check WebKit surfaces, IME, the traffic lights, gpui #172's tint, and that it goes away under Reduce Transparency and in inactive windows. Exit: a go/no-go note plus shots. If go: a `material = glass` theme key (macOS 26+), `Blurred` before 26, Mica on Windows, then +2 days to productise | 3 (spike) + 2 | M-E | spike can start **now** (it only needs RT to ship); shipping needs Q7 |

**LOOK tier: about 14 days without L-G; L-G adds a 3-day spike and 2 days to ship it if it holds.**

**Total: about 27 focused days for MUST + LOOK (24–30), plus 3–5 days if the glass spike runs and ships. Eight tasks
can start today in parallel without decisions: M-A, M-B, M-E, M-G, L0, L-E, L-F, and the L-G spike.**

Non-overlapping subtrees, for parallel agents: M-A in `theme.rs`/`theme_ext.rs`/`crates/blyg-core/themes`;
M-B in the scan plus the 9 sites; M-E/M-D in `delight.rs` plus a new `a11y_display.rs` and `dev_flags.rs` (one owner
for `dev_flags.rs`); M-G in `app/chrome.rs`; L-E in `assets/icons` and `reading/sources.rs`; L-F in `app.rs:700–725`
plus `side.rs` (watch the `app.rs` size cap).

---

## 4. Oracles to build before the work

Built on the existing infra: the palette test (`theme.rs:730`), the `debug_bounds` test harness (used in 43
files, for example `side_tests.rs:120`), source scans (`platform_text.rs`, `timing_scan.rs` pattern),
DevFlags, and the shots taken by `burrow-verify.sh` (`shotcheck.swift`). The repo rule ("a new row needs a check shown
failing on a real past instance") is met where an instance is listed.

| ID | Law (one sentence) | How to build | Real instance that fails today | Windows |
|---|---|---|---|---|
| **O1 Contrast** | Every text-on-ground pair a theme can produce has WCAG contrast ≥ 4.5:1 below 18 pt regular and ≥ 3:1 at 18 pt or larger or bold. Under Increase Contrast it is ≥ 7:1 for text and ≥ 3:1 for control edges and dividers | Extend `text_reads_on_every_surface_of_every_builtin` (`theme.rs:730`). Tag each pair with its size class instead of the hard-coded 3.0. Add "page muted" (absent today). Run it over `Palette` and `Palette::increased()`. A second test runs the same pairs on a fuzzed user theme after `readable()`. The WCAG formula already exists (`theme.rs:94`), so no crate is needed (00-resources: the `palette` crate is optional) | **Paper muted/bg 3.62:1** (the default theme; the test passes it only because muted's bar is 3.0, `theme.rs:744`). Also Ink 4.28; konkan links 3.71 **[V computed]** | Same palettes. Windows high contrast swaps in system colours (exempt, or checked against the reported colours) |
| **O2 Text floor** | No product text is drawn below 10 pt | A source scan over `crates/blyg-app/src` (non-test) for `text_size(px(<10))`, plus a runtime assert in the `text_size` helper if one is introduced | `side.rs:426` (8.5), `switcher.rs:435`, `reading/sources.rs:1706/1841`, `settings_page.rs:848/913/974`, `neighbourhood_view.rs:343`, `profiles/view.rs:393` **[V]** | Same floor. Windows text scaling (UISettings TextScaleFactor) is a separate later question **[I]** |
| **O3 Hit target** | Every clickable element is at least 20×20 pt (macOS minimum), and toolbar items are at least 28 pt high once L-B lands | GPUI `VisualTestContext` over a list of scenes (`scenes.rs`), measuring `debug_bounds` for every `debug_selector` whose element has a click listener. For an exhaustive walk, use `Window::debug_a11y_tree_json()` (it is in locked gpui-pre 0.3.6, per 00-resources) once the accessibility planner's `.role()` annotations land on the 415 `.on_click(` sites, reading each actionable node's bounds **[I: that the JSON carries bounds is unchecked]**. Until then, use an allow-listed selector list with a scan proving each `on_click` element carries a selector | `src-disclose-<folder>`: 10 pt wide (`reading/sources.rs:1704`) **[V]** | Same law (no claim about Fluent's own numbers here) |
| **O4 Concentric radii** | A rounded child inset by `d` inside a parent of radius `R` has radius `max(R − d, 0)` (±0.5 pt). The window's measured radius is the root | Make radii data: `Radii::child(parent, inset)` is the only way to get a nested radius (pure-function tests). Then a layout test reads the toolbar group's `debug_bounds` inset from the window edge and checks the declared radius | Today nothing is concentric by construction: the toolbar's `rounded(5)` buttons at about 6 pt inset in a 34 pt bar under a system window corner (`toolbar.rs:464`) **[V values]**. Whether that *misses* by more than 0.5 pt needs L0's measured window radius **[I]**. A cleaner instance: the capture panel's inner `rounded(9)` (`capture.rs:665`) inside `sheet_radius` (`capture.rs:548`) is a hard-coded child ignoring its parent: portolan's sheet is 2, so the child is rounder than its parent **[V values; that this is visible is I]** | Windows 11 window corner from L0. GPUI may not round Windows windows **[I]** |
| **O5 No glass in content** | Only chrome (toolbar groups, sheets, popovers, toasts, the capture panel) may draw the material imitation | **A type, not a test**: `Material` has a private constructor reachable only from `app/chrome.rs`, so misuse doesn't compile (CLAUDE.md prefers a compile error to a row) | None yet, because there is no glass. That's another reason to make it a type rather than a row that can't show a failing instance | n/a |
| **O6 Accessibility display settings** | With Reduce Transparency, no chrome surface has alpha < 1. With Increase Contrast, O1's IC thresholds hold. With both, both hold | Pure palette and `Material` tests, plus `burrow-verify.sh run <scene> BLYGGER_INCREASE_CONTRAST=1 BLYGGER_REDUCE_TRANSPARENCY=1` shots across a theme × appearance matrix, diffed against baselines with `odiff` (MIT) or gpui-pre's `platform/visual_test.rs` (real Metal, deterministic); never dssim (AGPL) (00-resources) | The flags don't exist. Paper's `line`/`bg` is 1.24:1, so dividers vanish for low-vision users **[V computed]** | Map to Windows high contrast and "Transparency effects" off |
| **O7 Appearance follows the system** | For every theme setting a user can pick in Settings, a dark system appearance yields a dark-base palette unless the user explicitly pinned one appearance | A unit test on `Themes::pick` (`theme.rs:481`) over every built-in × `WindowAppearance` | `theme = cutaway`, system Dark → `cutaway` (light). Today that is documented behaviour (THEMES.md) **[V]**, so the law depends on Q3 | GPUI reports Windows light/dark through `WindowAppearance` **[I]** |
| **O8 Inactive window** | A window that isn't key draws its selection with the unemphasized ground, and draws no material | VisualTestContext: deactivate the window, then compare the selected row's ground with `Palette::unemphasized()` (needs `debug_bounds` plus a colour probe, or a palette getter on the view) | `app.rs:423–428` changes nothing visual **[V]** | Same |

| **O9 Apple's own audit (cross-check)** | Apple's accessibility audit finds no `contrast`, `hitRegion` or `textClipped` issues on the main scenes, in light, dark and Increase Contrast | An XCUITest target running `XCUIApplication(bundleIdentifier:)` plus `performAccessibilityAudit(for: [.contrast, .hitRegion, .textClipped])` (macOS 14+) against the fake-mode debug bundle (00-resources). Run it in CI's macOS job as non-blocking at first. It is authoritative but **sees only elements GPUI exposes to AX**, and today Burrow annotates none (00-resources: 0 `.role()` uses), so it depends on the accessibility planner's annotation work. O1–O3 stay the fast in-process laws; O9 checks that they measure what Apple measures | Expected to flag Paper's muted text and `src-disclose-*` once those nodes are exposed **[I]** | None. Windows would need Accessibility Insights instead **[I]** |

---

## 5. Gains

- **Legibility for every user, in the default theme.** Secondary text (dates, hints, counts) rises from
  3.6:1 to ≥4.5:1 in Paper. This is the most-seen surface in the app **[V computed]**.
- **Accessibility parity with native apps.** Increase Contrast, Reduce Transparency and the system accent
  are what low-vision users already set system-wide. Today Burrow ignores two of the three display settings
  and the accent **[V]**.
- **Safer future theming.** Radii, contrast and material become tokens with laws, so a user theme or a new
  built-in can't regress silently. That fits the repo's "a mistake twice gets a check" rule.
- **Looks current on macOS 26/27.** Grouped toolbar, concentric corners, the floating-chrome material and a
  layered icon make Burrow read as a contemporary Mac app beside Finder and Mail, without AppKit and with
  the same code on Windows **[I]**.
- **The icon no longer sits in the grey squircle** on macOS 26+ **[I]**, and it gets dark and tinted variants
  for free from the system.
- **Fewer near-misses.** Hit targets ≥20 pt fix the folder disclosure misclick and prepare for touch Macs
  (G11) **[V the size, I the benefit]**.

---

## 6. Open questions for the maintainer

> **Resolved 2026-12-13.** Every question here is answered in [README.md](README.md), "Decisions". Where an answer below conflicts with that file, the README wins.

1. **Q1 Default palette retune.** Paper's muted ink must darken (about #8a867c → about #6e6a61) to reach 4.5:1. That
   visibly changes the "cream paper" look of dates and hints. OK? Should the same be done to every built-in, or should
   muted be split into "muted text" (≥4.5) and "muted marks" (≥3, non-text)?
2. **Q2 How far toward macOS 26/27 should the look go?** (a) structure only: grouped, taller toolbar,
   concentric radii, no bar hairline; (b) (a) plus the glass-in-spirit floating chrome; (c) leave the
   34 pt compact bar. The themes' title-bar bands (`titlebar.band`: cutaway's meadow, aizome's indigo) conflict
   with "reduce toolbar backgrounds". Keep them, as content behind the bar, or retire them?
3. **Q3 Dark pairing.** Should a light woody or oceanic theme follow the system into a paired dark sibling by
   default (cutaway → fortress? kumiko → ?), or stay single-appearance with a one-line notice? The HIG
   favours following the system.
4. **Q4 System accent.** Should plain Paper and Ink take the macOS accent colour by default (`color-accent =
   system`), so the red `#a4271b` becomes a brand fallback?
5. **Q5 Window title without "Burrow".** Use the blyg's title, its host, or the screen name? (The HIG
   says the app name is never a good title.)
6. **Q6 App icon.** Is a real mark designed now (Icon Composer, layered), or does the placeholder `b`
   just get re-cut unmasked with variants? Who designs it?
7. **Q7 Window glass (A″/A′).** Should the 3-day native-glass spike run? If it holds, is an opt-in
   `material = glass` theme key (Blurred before macOS 26, Mica on Windows) wanted, given that it competes with the ornaments?
8. **Q8 Chrome font.** Keep Inter as the default chrome font, or use the system font (SF Pro / Segoe UI)
   for chrome at 10–12 pt, as `branding.md` suggests (brand font for headings, system for small text)?

### Libraries and tools (from 00-resources, not re-researched)

- **objc2-app-kit 0.3.2** (already a dependency): typed NSWorkspace accessibility flags and their change notification (M-D, M-E), and `NSGlassEffectView` / `NSBackgroundExtensionView` (L-G). macOS 27 SDK additions need an objc2 git dependency.
- **Rio `glass.rs`** (MIT): the reference for the L-G spike.
- **`debug_a11y_tree_json()`** plus `.role()` in gpui-pre 0.3.6: the exhaustive enumeration for O3. **XCUITest `performAccessibilityAudit`**: O9.
- **odiff** (MIT) or gpui-pre `visual_test.rs` for shot diffs (O6, O8, L-B, L-C). Avoid dssim (AGPL).
- **Icon Composer → `actool`**, scripted after tauri-bundler (L-D).
- **gpui-kit 0.13** (`TitleBar`, `Toolbar`, `Resizable`) is a breaking upgrade from 0.6.6. Nothing in this plan waits for it; L-B and L-F are built on what Burrow already has.
- Windows UISettings: the `windows` crate (already in the tree through GPUI) binds it; M-H's accent uses it. M-D and M-E read high contrast and transparency through Win32 and the registry.
