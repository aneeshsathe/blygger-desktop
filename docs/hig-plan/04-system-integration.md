# HIG plan 04: system integration and technologies

> Part of the HIG plan: start at [README.md](README.md). Task and oracle IDs are local to this file; the README prefixes them with the file number (e.g. `02:T7`).

Planner 4 of 4. Written 2026-12-13 against the HIG mirror in `docs/private/hig/` (fetched the same day)
and `main` of this repo. Planning only: no product code was touched, the app was not run.

**Revised after the resource scout (`docs/private/hig-plan/00-resources.md`)**: `objc2-app-kit 0.3.2`, already a
dependency, binds `NSSharingServicePicker`, the Services-requestor methods and `NSWritingToolsCoordinator`;
`objc2-core-spotlight` and `objc2-quick-look-ui` 0.3.2 exist; App Intents has no objc2 binding (Swift target in the
main app via swift-rs or swift-bridge, both Apache-2.0, or a URL scheme); Writing Tools also needs gpui issue #274
(editable-text accessibility). Sizes and dependencies below reflect this.

Markers: **[V]** = verified here (file:line, or the HIG page read). **[I]** = inference, not checked by
running anything (often Apple API behaviour from memory; check it in a spike before building).
HIG references read: `<page>.md` › heading.

## 0. What I found that shapes everything

1. **GPUI already wraps more of the OS than Burrow uses.** [V] In `gpui-pre-0.3.6` / `gpui-pre-macos-0.3.6`
   (what `gpui-kit =0.6.6` pulls in):
   - `MenuItem::os_submenu(name, SystemMenuType::Services)` (`gpui-pre-0.3.6/src/platform/app_menu.rs:118`),
     implemented on macOS (`gpui-pre-macos-0.3.6/src/platform.rs:468`).
   - `App::set_dock_menu` (`gpui-pre-0.3.6/src/app.rs:2537`), macOS `applicationDockMenu:`
     (`gpui-pre-macos/src/platform.rs:144`); on Windows it becomes the taskbar **Jump List**
     (`gpui-pre-windows-0.3.6/src/platform.rs:305,815`).
   - `App::on_open_urls` (`app.rs:273`, macOS `application:openURLs:` at `platform.rs:148`).
   - `App::show_system_notification` / `dismiss_…` / `on_system_notification_response` (`app.rs:1635–1650`),
     macOS through `UNUserNotificationCenter` (`gpui-pre-macos/src/system_notifications.rs`), Windows toasts
     (`gpui-pre-windows/src/system_notifications.rs`, needs `App::set_app_identity`, line 141–144).
   - `add_recent_document`, `reveal_path`, `open_with_system`, external file drag-out (`start_external_drag`,
     `gpui-pre-macos/src/window.rs:2328`).
   Burrow uses none of these except `on_reopen` (`crates/blyg-app/src/main.rs:211`) and file drops
   (`crates/blyg-app/src/app/writing.rs:377`). [V] by grep over `crates/`.
2. **What GPUI does not do** [V by grep of `gpui-pre-macos-0.3.6/src`]: no `NSSharingService*`, no
   `NSUserActivity` / `application:continueUserActivity:`, no `validRequestorForSendType:` /
   `NSServicesMenuRequestor` (so Burrow can't *send* its selection to Services or, probably, Writing Tools),
   no Writing Tools coordinator, no print. Windows accept drops of **files only**:
   `registerForDraggedTypes: [NSFilenamesPboardType]` (`window.rs:1077`) and `external_paths_from_event`
   (`window.rs:3590`). A link or text dragged from Safari into Burrow does nothing.
3. **Packaging** [V]: Developer ID + notarization (`scripts/bundle.sh:7,111`), hardened runtime, **not
   sandboxed**, entitlements empty on purpose (`packaging/Blygger.entitlements`). `Info.plist.in` declares one
   system entry point, `NSServices` "Capture in @APP_NAME@" (`packaging/Info.plist.in`), served by
   `crates/blyg-app/src/capture_service.rs:145–210`. No `CFBundleURLTypes`, no `CFBundleDocumentTypes`, no
   `NSUserActivityTypes`, no `PlugIns/`. `MACOS_MIN=11.0` (`packaging/config.env`), so every API newer than
   Big Sur needs a runtime check. The whole bundle is built by shell + cargo: **there is no Swift or Xcode
   target**, which is the single biggest blocker for App Intents, Foundation Models, share extensions and
   widgets (all Swift-only or `.appex`-only [I]).
4. **The HIG mirror has no Writing Tools, Quick Look, Live Text, Handoff or Spotlight page** [V] (`grep -il
   "writing tools"` over the mirror: nothing). Quick Look and Spotlight appear only inside `searching.md` and
   `file-management.md`. So Writing Tools is an Apple-platform opportunity, not an HIG requirement per this
   mirror.
5. **App Shortcuts aren't supported on macOS** [V] `app-shortcuts.md` › Platform considerations › macOS: App
   Intents actions are supported and appear in the Shortcuts app; App Shortcuts (the phrase-bound kind) are not.
6. **The verify harness runs an unbundled debug binary** (`scripts/verify/burrow-verify.sh`), and GPUI's
   notification center refuses to start outside a bundle [V] (`system_notifications.rs:124`). Anything that
   needs Info.plist (Services, URL scheme, notifications) can't be screenshot-verified today without a
   bundled verify mode.

## 1. Requirements / opportunity table

R = requirement (HIG "must"/"never", or a clear rule for what Burrow already does); O = opportunity
("consider"/"prefer"); N/A = not applicable, reason given. Value is for a blog writer/reader.

| # | HIG (page › heading) | Kind | Burrow today | Value |
|---|---|---|---|---|
| 1 | `the-menu-bar.md` › App menu table: "Services (macOS only)" | R (standard app-menu item) | **Missing** [V] `main.rs:411–428`: Burrow menu has About…Quit, no Services, no Hide/Hide Others/Show All. Burrow *provides* a service (Info.plist) but its own menu doesn't list Services. | Medium: Services is how people find "Capture in Burrow" and system text services from Burrow. Hide items: overlap with the menu-bar planner. |
| 2 | `dock-menus.md` › Best practices ("prefer high-value custom items", "make them available elsewhere too") | O | **None** [V] (no `set_dock_menu`). | Medium: New Post / Quick Capture / Reading / Switch Blyg from the Dock when no window is up. Windows gets a Jump List for free. |
| 3 | `searching.md` › Systemwide search ("Make your app's content searchable in Spotlight") and `siri.md` › Sharing contextual information (donate entities to the Spotlight index) | O | **None** [V] (no CoreSpotlight). Posts live in SQLite + the blyg. | High for writers with many posts: ⌘Space "that post about X" opens it in Burrow. |
| 4 | `searching.md` › "Implement a Quick Look generator if your app produces custom file types"; `file-management.md` › Quick Look previews | N/A | Burrow has no document type [V] (no `CFBundleDocumentTypes`). | None until Burrow exports files (see #11). |
| 5 | `notifications.md` › Best practices, Content, Badging; `managing-notifications.md` › Integrating with Focus, Best practices | O (R once adopted: never in foreground, no sensitive info, badge = unread notifications only, error → alert not notification) | **None** [V] (no `show_system_notification`, no dock badge). In-app notices only (`server_notice.rs`, `newer_notice_tests.rs`). | High for readers/writers: "3 new responses to *Post title*" while Burrow is in the background; agentic edition ready; a scheduled publish done. |
| 6 | `activity-views.md` › Best practices ("Use the Share button to display an activity view"); macOS share via toolbar button or Share in context menu (› Share and action extensions) | O | **No Share** [V]. Custom paths instead: Post › Copy Link, Open on the Web, Copies Elsewhere… (`main.rs:486–490`). | High: share a published post to Messages, Mail, Mastodon apps, Notes, Reminders in two clicks. |
| 7 | `activity-views.md` › Share and action extensions ("In macOS, people access share extensions … Share button … or Share in a context menu") | O | **None**. Capture enters only via Services (selected text) [V] and the global hotkey (`capture.rs:19–47`). | High for a link-capture app: Safari's Share button → "Burrow" → capture panel with URL + title. Costly (appex). |
| 8 | `drag-and-drop.md` › Best practices ("support drag and drop throughout your app", multiple representations) | O | **Files in only** [V]: composer accepts dropped image files (`writing.rs:377–386`); quote-tray drops are internal (`tray.rs:603`). Links/text from other apps are refused by GPUI (§0.2). | High: drag a link from Safari into the composer (→ Markdown link) or into Reading (→ subscribe/clip). |
| 9 | `drag-and-drop.md` › Platform considerations › macOS ("let people drag content into the Finder … in a format your app can open later") | O | **No drag-out** [V]. | Low–medium: drag a post out as `.md`. Only worth it if Burrow can also *open* `.md` (then #4 matters). |
| 10 | `printing.md` › Best practices ("Make printing discoverable … Print item in your macOS app's File menu", "Present a printing option only when it's possible") | O (R if Print exists) | **No print** [V] (no `NSPrintOperation`, no File menu at all). The preview is a `WKWebView` (`studio/webview.rs`). | Medium: printing a draft to proofread on paper is a real writer habit. Cheap because the web view exists. |
| 11 | `file-management.md` › macOS › Custom file management; `the-menu-bar.md` File menu | O | No File menu [V] (Burrow/Edit/Post/Blyg/View/Help, `main.rs:411–659`). Export: OPML only. | Menu structure belongs to the menu-bar planner; listed here because Print/Share/Export land in File. |
| 12 | `app-shortcuts.md` › macOS; `siri.md` › Getting your app to work with Siri (App Intents, entities, app schema domains) | O | **None** [V] (no App Intents; `blygger +actions` exist but don't talk to the running app, `cli.rs:1–15`). | Medium: Shortcuts actions "New Burrow draft with text", "Capture URL", "Open post". Siri AI on macOS 27 via App Intents [I]. |
| 13 | `generative-ai.md` › Transparency ("Communicate where your app uses AI", never pass AI text as human) | R | **Largely met** [V]: provenance per TK scope, publish warning when the server can't record it (`docs/AI.md` › Provenance, Disclosure). Gap: **proofread is applied without disclosure** on purpose (`ai/palette.rs:2`, test `ai/view_tests.rs:264 proofread_is_applied_without_disclosure`). Gap: AI output isn't tinted in the editor (`docs/AI.md` › "Not done"). | High for trust: readers of a blyg get the disclosure. |
| 14 | `generative-ai.md` › Outputs ("refine or revert", "specific, reassuring feedback during generation", "alternate versions") | O | Partly [V]: esc cancels, shorten shows a word diff to accept/reject, undo exists. Status says "generating… (codex) · esc cancels" (`ai/view.rs:282`): generic, not what it's doing. No retry / alternatives. | Medium. |
| 15 | `generative-ai.md` › Privacy ("disclose how your app and its model use … personal information"; prefer on-device where it fits) | R (disclosure) / O (on-device) | Disclosure: not found by grep in `ai/settings.rs` [I: may live elsewhere]. On-device: no Apple model; Cloudflare/Anthropic/OpenAI/CLI providers (`docs/AI.md` › Providers). | High for privacy-minded writers: an on-device, free, offline provider for proofread/shorten. |
| 16 | Writing Tools (no HIG page; system feature) | O | Unknown whether it appears for GPUI text views [I]. GPUI implements `NSTextInputClient` but not `NSServicesMenuRequestor` [V §0.2]. | Medium; overlaps Burrow's own AI. Needs a 1-day spike. |
| 17 | `privacy.md` › Platform considerations › macOS ("Sign your app with a valid Developer ID", "Protect people's data with app sandboxing", fast user switching) | R (Developer ID: met [V]) / O (sandbox: not met, deliberate [V entitlements comment]) | Keychain for secrets [V] (`Blygger.entitlements` comment; `privacy.md` › Protecting data "Store sensitive information in a keychain" met). Sandbox would break the CLI AI bridges and `~/.config/blygger/config` [I]. | A documented decision, not work. |
| 18 | `privacy.md` › Requesting permission ("only when your app clearly needs access", not at launch) | R once notifications ship | N/A today (Burrow asks for nothing). GPUI asks for notification permission at the first `show` [V `system_notifications.rs:141–160`], so Burrow must not post until the user opted in. | Keeps the first-run clean. |
| 19 | `icloud.md` | N/A | The blyg *is* the sync store; Burrow web covers other devices. | — |
| 20 | `sign-in-with-apple.md`, `managing-accounts.md` | N/A / O | Blyg auth is the owner token + system-browser OAuth (`blyg-ai/src/lib.rs` `open_in_browser`, lint list). `ASWebAuthenticationSession` would keep sign-in in a system sheet [I]; low value. | Low. |
| 21 | `web-views.md` › "Avoid using a web view to build a web browser" | Tension | Burrow ships a browser pane with Back, Browsing History, content blocking (`main.rs:569–573,646–648`; `browser/rules.rs`). | A design decision for the maintainer, flagged not planned. |
| 22 | `widgets.md` (macOS: desktop + Notification Center, small–extra large) | O | None. | Low–medium (draft streak, new responses). Highest cost (SwiftUI + appex + app group). Defer. |
| 23 | Handoff / `NSUserActivity` (no page; `drag-and-drop.md` visionOS note only) | O | None. Burrow web ↔ desktop Handoff needs associated domains [I]. | Low. |

## 2. Native API, reachability, packaging, Windows

Reachability classes: **G** = already in GPUI, call it from Rust; **F** = objc2 FFI in a reviewed file
(add to `crates/blyg-core/tests/fixtures/lint-exceptions.txt`); **P** = needs a GPUI patch (fork or
upstream; the library planner should weigh it); **S** = needs a Swift target or `.appex`.

| Feature | Native API | Class | Info.plist / entitlements | Signing impact | Windows counterpart |
|---|---|---|---|---|---|
| Services submenu | `NSApp.servicesMenu` via `MenuItem::os_submenu` | G | none | none | none (Windows has no Services; the Windows menu panel skips it) |
| Dock menu | `applicationDockMenu:` via `cx.set_dock_menu` | G | none | none | Jump List via the same call [V]; how a Jump List item reaches the running app needs checking [I] |
| URL scheme | `application:openURLs:` via `cx.on_open_urls`; `CFBundleURLTypes` | G + plist | `CFBundleURLTypes` (scheme name: open question) | none | `HKCU\Software\Classes\<scheme>` in `scripts/package-windows.ps1`; needs single-instance forwarding of the URL to the running app [I: check whether Burrow is single-instance on Windows] |
| Notifications | `UNUserNotificationCenter` via `cx.show_system_notification` | G | none for local notifications [I]; usage-description string not required for UN [I] | none | Toasts via the same call once `set_app_identity` is set [V]; unpackaged apps need an AUMID + Start-menu shortcut [I] |
| Dock badge | `NSApp.dockTile.badgeLabel` | F (3 lines in `platform.rs`) | none | none | Taskbar overlay icon (`ITaskbarList3::SetOverlayIcon`) F |
| Share | `NSSharingServicePicker` (typed binding in objc2-app-kit 0.3.2) `showRelativeToRect:ofView:preferredEdge:` anchored to the window's `NSView` (same handle path as `main.rs:380–391`) | F | none | none | `IDataTransferManagerInterop::ShowShareUIForWindow` F |
| Print | `WKWebView printOperationWithPrintInfo:` (macOS 11+ [I]) on the preview web view, `runOperationModalForWindow:` | F (`studio/webview.rs` is already on the list) | none | none | WebView2 `ShowPrintUI` [I] |
| Drag in links/text | register `public.url`, `public.utf8-plain-text` and read them in `performDragOperation:` | **P** (GPUI only registers filenames) | none | none | GPUI Windows drop target likely files-only too [I] |
| Drag out `.md` | `start_external_drag` with a temp file | G | none | none | GPUI has the Windows side? [I] |
| Spotlight | `CSSearchableIndex`, `CSSearchableItem(AttributeSet)` via `objc2-core-spotlight` 0.3.2 (new dependency, library planner) + `application:continueUserActivity:restorationHandler:` to open the hit | F for indexing, **P** (or a runtime `class_addMethod` on GPUI's delegate class, fragile) for opening | `NSUserActivityTypes` not needed for `CSSearchableItemActionType` [I] | none | none worth doing (Windows Search has no simple per-app content index for unpackaged apps [I]) |
| Writing Tools | basic: `NSTextInputClient` (GPUI has it) + `NSServicesMenuRequestor` (GPUI lacks it; addable at runtime with objc2 per 00-resources); full inline: `NSWritingToolsCoordinator` (bound in objc2-app-kit 0.3.2) | F for the requestor, **P** for gpui #274 (editable text value/selection) | none | none | none |
| On-device AI | Foundation Models framework (Swift-only [I], macOS 26+, Apple Intelligence on) | **S**: a small Swift CLI `Contents/Helpers/burrow-fm` speaking the same stdin/stdout JSON the `claude`/`codex` bridges use (`blyg-ai/src/cli.rs`) fits the existing provider shape | none for the helper [I] | nested code signed inside-out with hardened runtime; `codesign --verify --strict` in `bundle.sh:160` already guards | none (Windows AI APIs exist on Copilot+ PCs only [I]; not planned) |
| App Intents (Shortcuts, Siri) | `AppIntents` (Swift; no objc2 binding per 00-resources; metadata extracted at build time by Xcode's toolchain [I]) | **S**: Swift target in the main app bridged with swift-rs or swift-bridge | `Metadata.appintents` in the bundle, or an App Intents extension [I] | new nested code | none (Windows has no Shortcuts equivalent; `blygger://` URLs serve Power Automate) |
| Share extension | `NSExtension` `com.apple.share-services` `.appex` | **S** | the appex **must be sandboxed** [I]; hand-off to the app by `blygger://` (no app group needed) | appex signed with its own entitlements; notarization covers it | Windows "Share target" requires package identity (MSIX) [I]: not planned |
| Widgets | WidgetKit + SwiftUI `.appex` | **S** | sandboxed appex + app group to read data [I] | as above, plus app-group provisioning questions on Developer ID [I] | none |

## 3. Work breakdown (one PR each; focused days; macOS first, Windows separate)

Each task starts with its oracle/test (repo rule: tests before code, `scripts/test-first.sh`).

| ID | Task | Days | Depends on | Status |
|---|---|---|---|---|
| T1 | Services submenu in the Burrow menu (`os_submenu`), with Hide / Hide Others / Show All if the menu-bar planner doesn't own them. Keymap table test (`main.rs` `menus_match_the_keymap_table`) must learn system submenus. | 0.25 | — | **start now** |
| T2 | Dock menu: New Post, Quick Capture, Reading, Switch To ›, built from the same actions as the menu bar. Windows Jump List from the same call. | 0.5 (+0.5 Win check) | — | **start now** |
| T3 | URL scheme: `CFBundleURLTypes` + `on_open_urls` + one `deeplink::parse` → `Route` (`capture?text=&url=&title=`, `new`, `open/<item>`, `reading`). Routes only open panels; nothing writes or publishes. Docs page with a Safari bookmarklet and a Shortcuts "Open URLs" recipe. | 1.5 | — | **start now** |
| T3w | Windows protocol registration in the installer + forward to the running instance. | 1 | T3 | after T3 |
| T4 | Share…: Post › Share… and a toolbar/context entry; `share::items_for(selection)` (published permalink + title; disabled for drafts); `NSSharingServicePicker` FFI. | 1.5 | — (T3 not needed) | **start now** |
| T4w | Windows Share UI. | 1 | T4 | after T4 |
| T5 | Notifications: opt-in in Settings (asks permission at the toggle, not at launch); `notify::decide` model; events = new responses to own posts, agentic edition ready; tag per item (replace, don't stack); suppressed while Burrow is active (GPUI presents banners in the foreground [V `system_notifications.rs:289–298`], so Burrow gates before posting); click → open the item (via `on_system_notification_response`, routed through T3's `Route`); dock badge = unseen responses. Errors stay alerts/toasts. | 3 | T3 (routing; can stub) | start now with the model; wiring after T3 |
| T5w | Windows: `set_app_identity`, AUMID shortcut in the installer, taskbar overlay badge. | 1 | T5 | after T5 |
| T6 | Print…: ⌘P (free? `cmd-shift-p` is taken at `keymap.rs:1350`, plain `cmd-p` not found [V]) on the preview web view; dimmed when there's no preview; Windows `ShowPrintUI`. | 1 (+0.5 Win) | menu-bar planner's File menu decision | start now (menu placement can move) |
| T7 | AI HIG gaps: decide proofread disclosure (or say in the palette that proofread is undisclosed); specific progress copy per helper ("Shortening to 1000…", "Filling the gap with codex…"); a "what is sent where" line per provider in Settings › AI and on first use; Retry on a finished TK. | 1.5 | the maintainer's answer on proofread | start now (copy + retry), proofread after answer |
| T8 | Bundled verify mode: `burrow-verify.sh` builds a throwaway `.app` (ad-hoc signed, own bundle ID suffix, fake mode) so Info.plist features can be exercised and the menu read through AX. | 1.5 | — | start now; needed to *see* T1/T3/T5 |
| T9 | Spike: Writing Tools in a GPUI text view (does it appear today; what `NSServicesMenuRequestor` on GPUI's view would give; coexistence with ⌘G). Output: a yes/no and a GPUI patch sketch. | 1 | — | start now |
| T10 | (a) GPUI patch for URL/text drops (2d) then composer link drop + Reading drop → subscribe/clip (2d); (b) Services requestor (`validRequestorForSendType:` / `writeSelectionToPasteboard:`) added to GPUI's view class at runtime with objc2, so Services can act on Burrow's selection (1.5d, no GPUI patch); (c) `continueUserActivity` hook, runtime-added or patched (1d); (d) Writing Tools basic on top of (b) (2d) | 8.5 | (a)(c) library decision; (b) none; (d) T9 + gpui #274 | (b) **start now**; (a)(c) blocked on GPUI route; (d) blocked on #274 |
| T11 | Spotlight (`objc2-core-spotlight`): index own published posts (opt-in to include drafts), title/summary/date/keywords; delete on withdraw; open on activation (needs T10c). | 3.5 | T10c, T3 | blocked |
| T12 | Swift build lane: a Swift target linked into the main binary via swift-rs or swift-bridge (library planner picks), plus `swiftc` for the `burrow-fm` helper; nested signing order, CI macOS job, Windows/`cargo run` paths unaffected. | 3 | the maintainer OK on a Swift toolchain in the build | **blocked** on decision |
| T13 | On-device provider: `burrow-fm` Swift helper on Foundation Models as a `LocalCli`-style provider; availability check (macOS 26+, Apple Intelligence enabled), clear "unavailable because…" text; doesn't count against the budget. | 4.5 | T12 | blocked |
| T14 | App Intents in the main app's Swift target: New Draft (text), Capture (URL, text), Open Post (entity), Search Posts; intents hand off via T3 routes (the URL scheme is also the no-Swift fallback the scout names). | 6 | T12, T3 | blocked |
| T15 | Share extension (Safari Share → capture panel via `blygger://capture`). | 5 | T12, T3 | blocked |
| T16 | Drag post out as `.md` (and accept `.md` drops as a new draft). | 1 | — | optional |
| — | Widgets, Handoff, Sign in with Apple, iCloud, Quick Look | — | — | not planned (reasons in §1) |

**Totals.** Recommended now (T1–T9 + T10b): macOS 13.25 d + Windows 4 d ≈ **17 d**. GPUI/#274 tier (T10a,c,d,
T11): **10.5 d**. Swift tier (T12–T15): **18.5 d**. Optional T16: 1 d. Everything planned ≈ **47 d**;
widgets would add ~8 d.

## 4. Oracles and tests to build before the work

All are ordinary Rust tests on existing infrastructure; the model-style ones follow
`blyg-core/src/sync/walk_model_tests.rs` (proptest). None needs the app to run.

| Oracle | Law (one sentence) | How to build | Fails today because | Windows |
|---|---|---|---|---|
| O1 Entry points | Every system entry point declared in `packaging/Info.plist.in` (`NSServices` `NSMessage`, `CFBundleURLSchemes`) has exactly one handler in code, and every handler is declared. | Read the plist template in a `blyg-app` test (string/XML scan; a plist parser crate if wanted, library planner); compare with a `const` list exported by `capture_service` and `deeplink`. | No URL scheme is declared or handled; the `captureInBurrow` selector ↔ `NSMessage` link is untested today (it holds, by hand). | Same law over the installer's protocol registration in `package-windows.ps1`. |
| O2 Deep links | For every URL, `deeplink::parse` returns a `Route` or a refusal, never panics, and no `Route` writes, publishes or sends; `parse(route.to_url()) == route`. | proptest over arbitrary strings + generated routes; a scan test that `Route` handlers call only panel-opening functions (a reviewed list, like `key_handlers_tests.rs`). | `deeplink` doesn't exist (compile fail counts as red under `test-first.sh`). | Identical; Windows passes URLs as argv. |
| O3 Notification policy | Given any sequence of (response arrives, item read, app active/inactive, pref on/off), Burrow posts at most one live notification per item, none while active or opted out, none whose text comes from a draft or private item, and the badge equals the unseen responses posted. | Pure `notify::decide(state, event) -> Vec<Effect>`; proptest model with a fake sink; GPUI `TestAppContext` for the wiring. | Module absent. | Same model; the sink differs (toast + overlay). |
| O4 Menus | On macOS the app menu has a Services system submenu, and every dock-menu item is also a menu-bar item (`dock-menus.md` › "available in other places, too"). | Extend `menu_bar_tests.rs` (was `main.rs` `menu_tests`); `menu_bar::dock` sits beside `menu_bar::bar` (`02:T13`). | No Services entry, no dock menu. | Windows: no Services; Jump List items ⊆ Windows menu panel items. |
| O5 AI disclosure | Every AI helper that writes post text records provenance, or is on a reviewed undisclosed list with a reason. | Scan of `ai/` call sites of the text-writing functions vs `save_with_provenance`, fixture list like `lint-exceptions.txt`; proofread starts as the one listed entry. | Passes once the list exists with proofread on it: the value is that a new undisclosed helper fails. | Platform-free. |
| O6 Share payload | `share::items_for` returns the permalink (and title) only for published, public items, and nothing (Share dimmed) otherwise. | Unit + proptest over item states from the fake backend. | Module absent. | Same. |
| O7 Spotlight set | The indexed set always equals published own posts (∪ drafts if opted in), after any sequence of publish, edit, withdraw, delete, switch blyg, disconnect. | Model test with a fake index sink; could be an IVM view (`blyg-ivm`). | Module absent. | No Windows. |
| O8 Availability | Every FFI call to an AppKit API newer than `MACOS_MIN` (11.0) is behind a runtime check. | Fixture of guarded selectors + scan of the reviewed FFI files. Inference that it's worth it: only once T6/T9/T13 add newer APIs. | N/A until then. | N/A. |

## 5. Ranked gains (user value per focused day)

1. **T1 Services submenu** (0.25 d): standard menu item; makes the existing capture and system text services reachable.
2. **T2 Dock menu** (0.5 d): New Post / Quick Capture from the Dock; Windows Jump List nearly free.
3. **T3 URL scheme** (1.5 d): bookmarklet capture from any browser today; the routing spine for notifications, Shortcuts, share extension and Spotlight.
4. **T4 Share…** (1.5 d): the standard way to send a published post anywhere.
5. **T5 Notifications** (3 d): responses to your posts reach you without Burrow in front; biggest new capability for an active writer.
6. **T6 Print** (1 d).
7. **T7 AI HIG gaps** (1.5 d): trust and transparency; proofread disclosure is a requirement-adjacent gap.
8. **T10b Services requestor** (1.5 d, runtime objc2, no patch): Services (and later Writing Tools) act on Burrow's selection.
9. **T10a link/text drop** (3 d patch + 2 d): high value, blocked on GPUI.
10. **T13 on-device provider** (3 + 4.5 d): private, free, offline AI; strong fit but needs the Swift lane.
11. T11 Spotlight, T14 App Intents, T15 Share extension: valuable, expensive, blocked.

## 6. Open questions for the maintainer

> **Resolved 2026-12-13.** Every question here is answered in [README.md](README.md), "Decisions". Where an answer below conflicts with that file, the README wins.

1. **Scheme name.** `blygger://` (matches the never-rename identifiers: bundle ID, binary) or `burrow://` (the display name)? Both? Changing it later breaks people's bookmarklets and Shortcuts.
2. **What notifies?** New responses to your posts only, or also agentic edition ready, new items in a hopper, scheduled publish done? Default off (my recommendation) or on after the first response?
3. **Proofread disclosure.** Keep proofread undisclosed (today's deliberate choice) and say so in the palette, or disclose it like the other helpers?
4. **Spotlight scope.** Published posts only, or drafts/private/scratch notes too (opt-in)? Reading items from others?
5. **Swift in the build.** Is a Swift toolchain step in `scripts/bundle.sh` and CI acceptable? It gates on-device AI, App Intents, a share extension and widgets.
6. **GPUI patches.** Carry a GPUI fork, or upstream (drop types, `continueUserActivity`) and wait? The Services requestor can be added at runtime with objc2 instead; is runtime method injection on GPUI's view class acceptable in the reviewed FFI list? (Library planner's area; this plan needs the answer.)
7. **Writing Tools vs ⌘G.** If Writing Tools can work in Burrow's editor, do you want it beside Burrow's own AI (whose output carries provenance, while Writing Tools output wouldn't)?
8. **Sandbox.** Confirm "not sandboxed, Developer ID" as a recorded decision (the HIG's macOS privacy section suggests sandboxing; it would break the CLI AI bridges). Any Mac App Store plans? (They change the sandbox, privacy-manifest and extension answers.)
9. **In-app browser vs `web-views.md`.** The browser pane (history, back, content blocking) is what the HIG asks apps not to build. Deliberate deviation to record, or rein in?
10. **Windows parity.** Must each macOS integration ship with its Windows counterpart in the same release, or may Windows follow?
