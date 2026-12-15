# Reusable resources for the HIG work (scout report, 2026-12-13)

From a research subagent; V = it checked (gh api, crates.io API, local `~/.cargo/registry` source, Burrow's Cargo.lock/deny.toml), I = inference. `deny.toml` allows MIT/Apache/BSD/ISC/MPL/Zlib; GPL/AGPL are rejected.

## Facts that change the plan
- **Locked gpui-pre 0.3.6 already has `.role(accesskit::Role)` and `.aria_label()` on `Div`** (`elements/div.rs:1304/1326`) and **`Window::debug_a11y_tree_json()`** (`window.rs:6782`); accesskit 0.24.1 + accesskit_macos 0.26.3 are in the lock. Burrow uses 0 of them (415 `.on_click(`, 73 list uses). V. So annotation does **not** need the gpui-kit upgrade.
- **objc2-app-kit 0.3.2 (already a dependency) binds the macOS 26 APIs**: `NSGlassEffectView`, `NSBackgroundExtensionView`, `NSWritingToolsCoordinator*`, `NSSharingServicePicker`, NSToolbar, `NSWorkspace.accessibilityDisplayShould{ReduceTransparency,IncreaseContrast,DifferentiateWithoutColor,InvertColors}`, NSWindow restoration, Services requestor. objc2 master moved to the Xcode 27.2 SDK on 2026-12-10 (unreleased; macOS 27 additions need a git dep). V.

## By area
**Glass/toolbar/radii**
- objc2-app-kit glass bindings (V).
- Rio terminal `rio-window/src/platform_impl/macos/glass.rs` (MIT, active): `NSGlassEffectView` as window `contentView`, Metal view re-parented into it, corner-radius match, CGS-blur fallback; no Reduce Transparency handling. The technique is V; that it transfers cleanly to GPUI is I.
- GPUI `WindowBackgroundAppearance::Blurred` installs an NSVisualEffectView subclass, which works as a pre-26 fallback (V).
- gpui issue #172: a transparent window gets an accent-tinted glass gradient (open).
- gpui-kit TitleBar/Toolbar (GPUI-drawn).
- A native NSToolbar on a GPUI window has never been shown to work (I, high risk).
- liquid-glass-rs: reference only. window-vibrancy: old vibrancy only.

**Accessibility**
- GPUI role/label (above).
- `debug_a11y_tree_json()` as an in-process oracle; snapshot it with `insta`.
- `accesskit_consumer` for tree queries.
- **XCUITest `performAccessibilityAudit(for:)`** with `XCUIApplication(bundleIdentifier:)` (macOS 14+): contrast, elementDetection, hitRegion, sufficientElementDescription, textClipped, trait, action, parentChild. This is Apple's own audit, so it is the authoritative oracle.
- **AXorcist** CLI (MIT, Homebrew) for dumping the tree from outside the app. Avoid axcli (no licence) and axterminator (non-standard licence).
- gpui open issues: #274 editable text value/selection, #200 cached views drop nodes and focus falls to the window, #204 clipped nodes reported visible, #230 active descendant.
- gpui-kit 0.8–0.13 accessibility work: Inputs/Textarea exposed, dialogs named, menus numbered, LiveRegion, SidebarMenu as a tree, keyboard-only focus rings.

**Menus/Services/Share/Settings/undo/restoration**
- `MenuItem::os_submenu(.., SystemMenuType::Services)` is unused today (`main.rs:400`), so it is a quick win.
- Share: `NSSharingServicePicker`.
- Services requestor: GPUI's view lacks `validRequestorForSendType`; add it at runtime with objc2, or upstream it.
- gpui-kit Settings component (searchable); a ⌘, window is just a second GPUI window.
- Undo: wire GPUI actions to the menu; NSUndoManager isn't needed.
- gpui-pre-macos already restores the window frame; app state belongs in SQLite.

**System settings**
- NSWorkspace flags plus `NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification`, now read in one place, `crates/blyg-app/src/a11y_display.rs` (03:M-D/E), which `delight.rs`'s Reduce Motion asks too.
- Contrast tests: `palette` crate, or the ~20-line WCAG formula.

**Writing Tools**
- Apple samples: "Adding Writing Tools support to a custom NSView", "Enhancing your custom text engine with Writing Tools".
- Needs NSTextInputClient (GPUI has it) plus NSServicesMenuRequestor (GPUI lacks it); the full version needs `NSWritingToolsCoordinator`.
- Partly blocked on #274.

**App Intents / Spotlight / Quick Look**
- App Intents has no objc2 binding. It needs a Swift target in the main app, bridged with swift-rs or swift-bridge (both Apache-2.0) or through a URL scheme. This is the costly one.
- `objc2-core-spotlight` and `objc2-quick-look-ui` exist (V).

**Icons**
- Icon Composer `.icon`, then `xcrun actool`, then Assets.car plus the .icns fallback. Script it after tauri-bundler's `bundle/macos/icon.rs`; needs Xcode 26+.
- Today: `scripts/make-icon.sh` with iconutil.
- **SF Symbols**: macOS runtime only (`NSImage imageWithSystemSymbolName:`). Never bundle, never on Windows, never in the icon (I; terms not fetched). Keep Lucide as the default.

**Visual oracles**
- gpui-pre `platform/visual_test.rs` (real Metal, deterministic).
- `odiff` (MIT) CLI, or `image-compare` (MIT).
- **Avoid dssim (AGPL).**
- Existing `shotcheck.swift`.

## gpui-kit 0.6.6 → 0.13.0
- 0.13.0 pins gpui-pre =0.3.16 and accesskit 0.25.2. It is the renamed longbridge/gpui-component (Apache-2.0, active).
- It is not on upstream zed-industries/gpui 0.3.0.
- Breaking changes:
  - 0.8.1: `Modifiers::secondary(&App)`, static strings for `KeyBinding::new`, ScrollWheel→Scroll.
  - 0.9: non_exhaustive theme structs, executor-clock Animation.
  - 0.11: blanket IntoElement, non-generic Path, jiff.
  - 0.12: Wry 0.57.3 (affects `studio/webview.rs`).
  - 0.13: async `open_window`, `open_dialog`→`DialogId`, tree-sitter 0.27.
- gpui-kit 0.9.1 and gpui-pre 0.3.12 are in the registry, so an earlier upgrade was attempted.
- Component swaps:
  - Low risk: Sidebar/SidebarMenu, Menu/ContextMenu, Command, Dialog/Sheet, Settings, Tree.
  - Higher risk: List/VirtualList (perf-critical).
  - Keep: the composer.
- Annotating existing divs is cheaper than swapping and needs no upgrade.

## Ranked top 8
1. `.role()`/`.aria_label()` plus snapshots of `debug_a11y_tree_json()`.
2. XCUITest `performAccessibilityAudit` plus AXorcist.
3. Typed objc2-app-kit bindings.
4. Rio glass technique.
5. Upgrade to gpui-kit 0.13.
6. `SystemMenuType::Services` and standard menu items.
7. objc2-core-spotlight / quick-look-ui.
8. Icon Composer through actool.

## Gaps to build yourselves
- App Intents (Swift shim).
- A native NSToolbar on GPUI.
- Writing Tools (NSServicesMenuRequestor plus #274).

## Licence pitfalls
- Zed's title_bar/ui/settings_ui are GPL-3.0: read only, never vendor. `gpui` itself is Apache-2.0.
- dssim is AGPL.
- axcli and axterminator are unlicensed or non-standard.
- SF Symbols are restricted to macOS runtime use.
