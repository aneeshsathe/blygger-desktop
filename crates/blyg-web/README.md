# blyg-web: Burrow in a browser, and on a phone

Try Burrow's main window in a browser tab, or Burrow as a phone app (any
window 700px wide or less, or the installed web app). The rules come from Burrow's own
Rust, compiled to WebAssembly: what the omnibar matches, what ⏎ does, the
counter, the labels, when a post may be published, deleted or discarded, and
the Markdown preview. A small page of plain ES modules draws the window.

Served from a blyg at `/burrow/`, it runs **live** on your own posts and
reading list (see [Live mode](#live-mode)). Anywhere else it's the
**demo**: the invented sample posts that `BLYGGER_FAKE=1` uses, stored in
this browser (IndexedDB), with nothing sent anywhere. The header says
which.

```sh
./crates/blyg-web/serve.sh            # build, then serve on http://127.0.0.1:8787/
./crates/blyg-web/serve.sh --build-only   # just build crates/blyg-web/dist/
DEV=1 ./crates/blyg-web/serve.sh          # fast local build (no LTO; never ship it)
WASM_OPT=1 ./crates/blyg-web/serve.sh     # also run wasm-opt -Oz (see Size)
```

To try the phone app on a phone, serve on your network (for example
`python3 -m http.server -d crates/blyg-web/dist 8787 --bind 0.0.0.0`) and
open it on the phone. Installing it and the offline copy need https, or
localhost.

You need the `wasm32-unknown-unknown` target (the script adds it with
rustup) and `python3` for the static server. The first run installs
`wasm-bindgen-cli` 0.2.128, pinned to the crate's `wasm-bindgen`, under the
cargo target dir. It installs nothing globally. The page loads a
WebAssembly module, so serve `dist/` over http. Opening it as `file://`
won't work.

## What runs in Rust

| Piece | Source | How it gets here |
|---|---|---|
| Model: `Item`, `Kind`, `Status`, `SyncStatus`, `plain_title`, `promotion_kind` | `blyg-core` | dependency, without the `keychain` feature |
| View-model: `ListModel` (omnibar/list), `counter`, `banner`, `pill`, `sync_label`, `version_label`, `highlight_ranges`, `relative_time`, `publish_decision`, `discard`, `discard_changes`, … | `crates/blyg-app/src/vm.rs` | compiled unchanged (`#[path]`), with a three-function `keymap` shim |
| Preview: `render_preview`, `article_html`, CSP, studio CSS, preview script | `blyg-render` | dependency |
| Quote resolver and snapshot sanitiser | `crates/blyg-app/src/studio/{resolver,sanitize}.rs` | compiled unchanged (`#[path]`) |
| Themes (all ten built-ins, with inheritance and derived colours) | `blyg_core::config::theme` | dependency |
| Reading view-model: order, visibility, titles, hosts, badges, dates, reading search, reply stubs, partial quotes, quote labels | `crates/blyg-app/src/reading/vm.rs` | compiled unchanged (`#[path]`), with small shims in `src/reading/mod.rs` |
| Sample posts | `crates/blyg-app/src/fake.rs` | ported to `src/seed.rs` |
| Sample reading (subscriptions, posts, hoppers) | `crates/blyg-app/src/fake/reading_seed.rs` | compiled unchanged (`#[path]`) |
| Shelf (📚, 50 at most, shelved first), read state, hoppers, reply stubs | the `shelf` branch's behaviour | `src/store.rs`, `src/read_api.rs` |
| Store (search, create, save, kind, scratch notes, publish, delete, discard) | `fake.rs`'s behaviour | `src/store.rs` |
| Live mode: owner-API requests, answers, paging, error mapping; the outbox and conflicts | `blyg_core::api` (wire types, `contract`, `imported_row`) | `src/api.rs`, `src/live.rs` (the page's `live.js` only fetches) |

`src/lib.rs` exports one class, `Burrow`, whose methods take and return
plain strings and numbers (JSON for views), so `cargo test -p blyg-web`
runs the bindings natively. Those tests and the included `vm.rs`,
`resolver.rs` and `sanitize.rs` tests are part of `cargo test --workspace`.

## What works

- The NV omnibar: live, case-insensitive filtering with matches highlighted;
  ↑/↓ move the selection and the editor follows; ⏎ opens, or creates a draft
  seeded with the query when nothing matches; esc clears.
- The editor saves on every keystroke. About 800 ms after typing stops, the
  store is written to IndexedDB. That write stands in for the push, so the
  status bar goes "saved in this browser", then "syncing…", then "synced".
- The status bar: `◦ fragment` / `≡ thread` (click it or press ⌘T), the
  1000-character counter (amber over 900, red over 1000), the "too long"
  banner, sync state and version.
- ⌘N opens a new post. It exists only after its first keystroke, as a
  scratch note. If you leave it empty, it's deleted. ⌘D makes it a draft.
- ⌘⏎ opens the publish sheet with a version note. An over-limit fragment
  shakes the status bar instead. Publishing makes vN on a pretend
  `blyg.example.com`.
- ⇧⌘⌫ deletes a draft after a confirmation sheet. Published posts are never
  deleted.
- ⌥⌘Z discards the unpublished changes on a published post.
- ⌘E shows the live preview beside the editor. It is `blyg-render`'s
  output in a sandboxed iframe under the preview CSP. Quotes of your own
  published posts and of the sample imported post resolve, and TK spans,
  YouTube facades and unresolved quotes show as they do in the app. While
  the preview is open, the status bar shows the preview's counts.
- ⌘L focuses the omnibar. A theme menu offers Burrow's ten built-in themes.
  The page also has stacked or side-by-side layouts, an offline switch
  ("offline · N changes waiting") and a reset to the sample data.
- **An action row over the editor** names what you can do with the open
  post, with its key in the tooltip: 📚 Shelve (⌥⌘B), 👁 Preview (⌘E),
  🖼 Attach (an image or a video clip), ✦ Write TK, and, when they apply, ✎ Make draft (⌘D),
  ⟲ Versions (⌃⇧Y), ↺ Discard changes (⌥⌘Z), ⊘ Withdraw… and ✕ Discard
  draft… (⇧⌘⌫). Destructive ones still ask first.

- Posts | Reading | ⚙ Blyg (⌃1 / ⌃2 / ⌃3). Reading lists what you read, newest first,
  with unread dots and lineage glyphs. Open a post to read it with its
  lineage (what it replies to, quotes or forks, and who drew on it). From
  there: ❝ Quote, ↩ Reply, ⊕ Add to hopper…, Copy [[id]], mark unread, A− / A+.
  Hold a sentence to quote, reply to or link just that passage. The
  sources pane starts with ＋ Subscribe, ☷ Subscriptions, ↩ Responses,
  ⊕ Hoppers, ⌕ Peek and ⟲ History.
- **Blyg** (⌃3) is one labelled list of what isn't about the post in front
  of you: your blyg's Settings, Responses, Hoppers, Subscribe,
  Subscriptions, Peek at a post, History, your shelf, the theme, and in
  the demo the offline switch and the reset (`www/hub.js`).
- The shelf: 📚 marks shelved posts, which come first, with a line under
  them. ⌥⌘B shelves or unshelves the open post, ⌘B lists the shelf. It
  holds 50 at most, others' posts too (+ Save in Reading, and the Saved
  source); the page calls it Saved, as the studio does. With studio 0.61 it syncs with your blyg (`src/shelf.rs`).
- ⌘K links a post at the caret, ⇧⌘K quotes one (threads only).
- The editor bar under the editor is the phone's, described below. It works
  with a mouse: drag or scroll it sideways, or use the ‹ › arrows.

Browsers keep ⌘N, ⌘T and ⌘L for themselves, so the page binds ⌃ (⌥ works
too) wherever Burrow uses ⌘, and every hint on the page says ⌃: the key
help, tooltips, the HUD and Blyg's list read one table, `www/keys.js`, and
the Rust's hints are spelled the same way (`src/keymap.rs`).

## On a phone

Under 700px wide the page is a phone app, after the approved prototype:

- **Bottom tabs** Write · Read · Shelf · Blyg, and a floating **＋** for
  quick capture. Capture is a bottom sheet with the 1000-character counter,
  **Keep as note** (a scratch note) and **Publish** (offline, it's kept).
- **Write**: a search box ("Search or start a post"; no match offers
  "＋ Start …"), the shelf strip, then Posts. Hold a post to shelve it.
- **The editor's top bar** names its buttons: 📚 Shelf, 👁 Preview and
  ⋯ Post (the post's sheet: image, TK, versions, withdraw, discard,
  delete).
- **The editor bar** rides above the on-screen keyboard. It's paged, like
  Apple Notes' tool screens: swipe it sideways and it snaps a page at a
  time, with dots under it, and Publish stays at the right.
  Page 1: [[ link · ❝ quote · ◦⇄≡ · TK.
  Page 2: bold, italic, heading, bullets, numbers, block quote.
  Page 3: code, code block, web link, image, rule, strikethrough.
  Page 4: ⋯ Post · ✦ Write TK · ⌄ Done (hides the keyboard).
  Tools don't take focus, so the keyboard stays up.
- **Read**: the stream. Under the search, a row of named buttons:
  ☰ Sources · ＋ Subscribe · ☷ Subscriptions · ↩ Responses · ⊕ Hoppers ·
  ⌕ Peek · ⟲ History. Swipe a card right to mark it read; swipe it left
  for ❝ Quote · ↩ Reply · ⊕ Hopper; tap to read. "● N unread" shows only
  unread. A post you read has a row of its own: ❝ Quote · ↩ Reply ·
  ⊕ Add to hopper… · Copy [[id]] · ● Unread · ⑂ Fork. **Hold a sentence** for
  ❝ Quote · ↩ Reply to this · [[ Link. A reply is a stub thread quoting
  just that passage.
- **Blyg**: the same labelled list as the desk's Blyg view, with the
  theme chosen in place.
- Text is sized in rem, so the system text size (Dynamic Type on iOS) and
  A− / A+ reflow the reader. Safe-area insets, 44px tap targets and
  `prefers-reduced-motion` are respected. The system back gesture closes
  the editor and the post.

The app pins itself to the `visualViewport`, which shrinks when the
keyboard opens on iOS Safari and Android Chrome. That keeps the editor bar
above the keyboard and hides the tabs while you type.

### Install and offline

It's an installable web app: `manifest.webmanifest` (standalone, the repo's
app icon at 192, 512 and SVG), Apple touch icon and status-bar tags, and a
service worker (`sw.js`). `serve.sh` stamps the worker with a hash of the
build and the list of files, so it caches the whole shell, the wasm, fonts
and icons, and each build replaces the last. Once opened, Burrow opens with
no network. Your posts stay in IndexedDB, not in the worker's cache.
Installing needs https, or `localhost` / `127.0.0.1`.

The worker caches only this app's files under its scope. It passes every
other request, `/api/` and `/studio/` above all, straight to the network
(a worker sees every fetch its pages make, wherever it goes, so scope alone
wouldn't keep the API out).

## Live mode

Served from a blyg at `{mount}/burrow/`, the page shares an origin with
the Studio (`{mount}/studio`) and the owner API (`{mount}/api`; the mount
is empty for a blyg at the host root, and is read from the page's own
path by `api::mount_of` and `net.js` `MOUNT`; studio 0.65 dropped the
host-root `/api` alias, so nothing assumes it), so it uses
the Studio's session cookie (`HttpOnly`, `SameSite=Lax`, `Path=/`): there's
no CORS, no token and nothing to configure, and the page never sees the
cookie.

- **Which mode.** `GET /api/capabilities` decides (`api::detect`): a
  contract 5 or 6 answer is a blyg (an older one says to update the blyg;
  a newer one is refused in `newer_contract`); a 401 with the blyg's `WWW-Authenticate`
  challenge is a blyg you aren't signed in to ("Sign in at Studio" opens
  `/studio/login` in a new tab; come back and the page catches up); any
  other answer (a static server's 404) is the demo. No answer at all, with
  a live store already in this browser, opens that store offline.
- **Only `/api/`.** Every request goes through `net.js`'s `call`, which
  refuses anything but a same-origin `/api/…` path, with
  `credentials: 'same-origin'`. The reads a start always makes go out from
  there as soon as the page arrives (see Start-up); they pass the same
  check. The Worker refuses a cookie request whose
  `Origin` isn't its own or whose `Sec-Fetch-Site` is `cross-site` (403);
  the page's own requests pass. Nothing logs a header.
- **Contract 5.7.0.** `src/api.rs` builds the requests and reads the
  answers on blyg-core's wire types (`WireItem`, `CursorPage`,
  `imported_row`, `contract`): errors are `{code, message, details}`
  (401 → sign in, 409 `revision-conflict`, 409 `cursor-expired`, 429
  with `Retry-After`, validation `details.issues`); lists are read page by
  page to `nextCursor: null` (`Pager`), and an expired cursor (409, or a
  400 `invalid-input` to a page that sent one) drops what
  was read and starts over (at most `CURSOR_RESTARTS` times), so a list is
  never partial.
- **What it reads.** `GET /api/settings` (`siteUrl`, for permalinks, and
  `readerOrder`, the Feed's order) on start. On a contract 6 blyg (no
  `/api/changes`; it's asked again only every 3 h after a 404), every
  60 s it asks each list conditionally (`If-None-Match`, the ETag of its
  last `200`): a bodyless `304` comes back as the kept body
  (`live::cond_answer`), never as an empty list, and a held reading list
  is asked only by its first page until that moves or its safety net is
  due. On a contract 5 blyg, `GET /api/changes` on start, every 15 s while the tab is
  visible (Studio's cadence), at once when the tab is shown again or
  reconnects, and right after your own publish, restore, withdraw or
  draft delete. It reads a list again only when its counters moved
  (`live::LISTS`, native sync's map): `/api/items`;
  `/api/reading/imported` with `/api/hoppers`; the hoppers alone
  (`/api/hoppers` and `/api/hoppers/{id}/memberships`); and the thumbs
  alone (`/api/signals`). A hidden tab asks nothing. A 429 waits its
  `Retry-After` and a 5xx backs off from 30 s to 30 min. Only one refresh
  runs at a time: a call made during one queues a single run after it.
  `scripts/browser-web-live-check.sh` checks all of this against a local
  studio.
- **What it writes.** `POST /api/items` (a new draft, or a reply stub
  with `stubOf`), `PATCH /api/items/{id}` (`expectedRevision`,
  `contentMd`, and `kind` until first published), `DELETE` a draft,
  `POST …/publish` (`expectedRevision`, `note`; only from the publish
  sheet or capture's Publish), `POST …/restore` (Discard changes),
  `PUT`/`DELETE /api/reading/{sub}/{id}/read` and
  `PUT`/`DELETE /api/hoppers/{id}/items/{sub}/{id}`. Scratch notes stay
  in the browser until ⌘D makes them drafts, as natively. The shelf syncs
  through `GET`/`PUT /api/shelf` (`getShelf`/`putShelf`), merging with the
  blyg's on a 409, and stays in the browser on an older studio.
- **The outbox** (`src/live.rs`). Every keystroke is in the store at once
  and persisted (IndexedDB key `live`; the demo's is `store`, so they
  never mix). The reading list is kept apart, under `live-reading`, and
  written only when it changed (after a refresh read it, and when the page
  is hidden), so a keystroke's save stays small however much you read.
  About 800 ms after typing stops, the outbox sends what waits:
  each edited item once, with the revision its edit was based on; then
  draft deletes, read marks and hopper changes. Typing while a save is in
  flight keeps the item pending for the next send. Offline (no answer, or
  the browser says so), the status bar says "offline · N changes waiting";
  the outbox survives a reload and replays when the blyg answers (the
  `online` event, the tab coming back, or every 20 s).
- **Conflicts.** A 409 `revision-conflict` stops that item, fetches the
  blyg's copy and keeps it beside yours: a banner over the editor shows
  its revision and opening words, with **Keep mine** (yours is sent, based
  on their revision) and **Use theirs**. Nothing is overwritten without
  that choice. A fresh list never overwrites an item with unsent edits; an
  item deleted elsewhere under an edit keeps your text as a new draft; a
  draft deleted here but changed elsewhere isn't deleted.

### Developing against a local blyg

Never against a real one. Run the Worker locally with throwaway state
(`wrangler dev` on port 8790), build, then:

```sh
./crates/blyg-web/serve.sh --build-only
python3 crates/blyg-web/dev-proxy.py      # http://localhost:8791/burrow/
```

`dev-proxy.py` serves `dist/` at `/burrow/` and forwards everything else
to the local Worker with the browser's own `Host`, `Origin` and
`Sec-Fetch-*` headers, so the same-origin guard behaves as on a blyg (a
cross-origin request is still refused). It refuses a non-loopback
upstream. Sign in at `http://localhost:8791/studio/login`. Publishing on
the local Worker still fetches the URLs a post links to (webmention
discovery), so publish test posts without links.

## What's missing

Profiles, folders, trails, the in-app browser, extensions, the app's own
preferences and the full editor's scroll sync aren't here. Conflicts offer
mine-or-theirs, not a merge. (Versions, withdraw, forks, TK generation,
images, the blyg's settings, `@` mentions, subscriptions, mentions, hopper
management, thumbs, peek and history are: see "Writing on your blyg" and
the reading sections in `site/src/dev/web.md`.)

## Why not the real GPUI window?

GPUI does have a browser platform. `gpui-kit` 0.6.6 pulls in `gpui-pre-web`
0.3.6, which draws to a single canvas with WebGPU, or WebGL2 as a fallback.
The native window still can't be compiled for the web:

- `gpui-pre-web`'s default `multithreaded` feature uses `wasm_thread`, which
  needs nightly Rust (`#![feature]`, E0554 on stable). It also needs atomics,
  `build-std`, and COOP/COEP headers on the server.
- `blyg-app` depends on crates that have no wasm build: `wry` (the preview
  and browser WebViews), `global-hotkey`, `ureq` (updates), `rusqlite` and
  `ureq` through `blyg-core`'s live backend, the Keychain, and the
  filesystem config. Separating them would need `cfg` gates through
  `app.rs`, the store and the live backend.
- `blyg-render`'s `page_shell` seeds its nonce from `SystemTime::now()`,
  which panics in `wasm32-unknown-unknown`. This crate builds the same
  document with a nonce from `crypto.getRandomValues`.

Of the GPUI-free crates, `blyg-render` builds for wasm32 unchanged.
`blyg-core` compiles once this crate turns on the browser backends of
`getrandom`, `ring` and `rustls-pki-types`. It doesn't link everywhere,
though: the C parts of SQLite and ring don't build for wasm32 with Apple's
toolchain. Nothing here opens the store or the network, so `serve.sh` links
with `--allow-undefined`. The five C functions that unused C-ABI exports
still name become `env` imports. `www/env.js` stubs them so they throw if
they're ever called. When `node` is installed, the build fails if a new
import appears without a stub.

## Start-up

Measured by `scripts/browser-web-perf-check.sh` (headless Chromium, two
local studios under `wrangler dev`, `dev-proxy.py`, 3,000 reading posts and
16 own posts; the studio is 0.60.0):

| | before | now | the studio |
|---|---:|---:|---:|
| Cold: first own-posts list | 950–1,100 ms | 145–370 ms | 495–499 ms |
| Cold: Reading shown | 1,050–1,220 ms | 240–470 ms | 742–743 ms |
| Cold: requests | 56 | 57 (30 of them Reading pages) | 30 |
| Cold: bytes on the wire | 4.1 MB | 1.2–1.3 MB | 0.53 MB |
| Warm: Reading shown | 220–240 ms | 170–210 ms | 232 ms |
| Scroll, 60 steps over the stream | 2–3 long tasks (65–87 ms) | none | none |

What a start does, in order:

0. The page links **one stylesheet**. The sources stay one per area
   (`www/style.css`, `www/phone.css`, `www/web-reading.css`,
   `www/writing.css`, `www/hub.css`, `www/agentic.css`); `serve.sh`
   concatenates them into dist/burrow.css in that order, the cascade's,
   because a `<link>` each was a request each in front of the first paint.
   `src/web_polish_tests.rs` holds the order, and what a cold start asks
   the host for all told (`COLD_START_REQUESTS`, lowered and never raised).
1. `index.html` asks for every module and the wasm at once
   (`modulepreload`, `preload`), and `net.js`, which imports nothing, runs as
   soon as it arrives: it sends the reads every live start makes
   (capabilities, settings, changes) and, on a first start in this browser
   (`burrow-web.live-held` unset), the first page of the posts, the reading
   list and the hoppers. `call` hands each answer to the first request for
   exactly that path, once, within 10 s; the first refresh drops the rest.
2. While the wasm compiles, IndexedDB is read (one connection for every
   read and write). `new_live` doesn't build the demo's sample posts.
3. The first refresh reads the lists side by side and draws each as it
   lands, before writing anything to IndexedDB. On a first start the first
   Reading page is drawn at once, in the list order, and the other pages
   are read behind it (one after another: they're cursor-paged, 100 at
   most). The page lists `/api/reading/imported` by when your blyg fetched
   each post and Burrow by the post's own date; when those disagree (a
   backfill whose posts were fetched out of date order), later pages can
   add rows above the first screen. They never reorder the rows shown.
4. The service worker registers after that, so its install (which reads
   every file of the build again, revalidated on a blyg) doesn't compete
   with the first lists.

A redraw doesn't work out the stream's order again (`read_api` `placed`,
kept until a row changes), and scrolling adds the next 100 cards below the
ones drawn (`reading_range`, `drawMore`) instead of drawing them all again.

## Size

`serve.sh` builds with the workspace's `wasm-release` profile
(`opt-level = "z"`, fat LTO, one codegen unit, `panic = "abort"`,
stripped). Measured on the module after `wasm-bindgen`:

| Build | raw | gzip -9 | brotli -11 |
|---|---:|---:|---:|
| `release` profile | 3,649,271 | 1,327,435 | 958,684 |
| `release` + `wasm-opt -Oz` | 3,361,353 | 1,341,089 | 980,660 |
| `wasm-release` (what `serve.sh` ships) | 3,056,642 | 1,104,967 | 832,204 |
| `wasm-release` with live mode (`api`, `live`) | 3,251,424 | 1,168,940 | 875,655 |
| `wasm-release` + `wasm-opt -Oz` | 2,762,061 | 1,153,243 | 866,324 |

`wasm-opt` (Binaryen 116, from the pinned `wasm-opt` crate) makes the raw
module about 10% smaller but the compressed one about 4% larger, at -Oz, -Os
and -O2 alike. That's why it is opt-in (`WASM_OPT=1`).

Measured again in November 2026 (the module has grown with the web features):

| Build | raw | gzip -9 | brotli -11 |
|---|---:|---:|---:|
| `wasm-release` (what `serve.sh` ships) | 3,847,132 | 1,384,852 | 1,031,640 |
| `wasm-release` + `wasm-opt -Oz` | 3,479,968 | 1,457,222 | 1,088,059 |
| `wasm-release` with `opt-level = "s"` | 4,276,540 | 1,543,531 | 1,119,545 |

So the profile stays as it is, and `wasm-opt` stays off. No feature can be
dropped from this crate's own manifest: the size is in `blyg-render`'s and
`blyg-core`'s dependencies (see below).

**Compression is the host's job, and it matters most**: 3.8 MB raw is about
1.0 MB as Brotli. A blyg on Cloudflare compresses the wasm, JavaScript and
CSS as it serves them (`application/wasm` is on Cloudflare's list), so the
release zip holds the plain files only. `dev-proxy.py` does the same
locally: Brotli from `.br` copies beside the files (`PRECOMPRESS=1
serve.sh` writes them; the service worker's list leaves them out), else
gzip, with an ETag and 304s. Another host should serve the files with
`Content-Encoding: br` or `gzip` and validators (ETag or Last-Modified).

What dominates, from `twiggy` on a build that keeps names: one data segment
of 1.25 MB (41%) and 1.8 MB of code. The data is lookup tables: HTML
entities (`html5ever`, `markdown-it`), Unicode classes (`regex-syntax`),
the legacy text encodings (`encoding_rs`, through `lol_html`) and IDNA
(`url`). By crate, the code is `regex-automata` 12%, `regex-syntax` 5%,
`fancy-regex` 5%, `aho-corasick` 4%, `html5ever` 5%, `lol_html` 4%,
`encoding_rs` 4%, `markdown-it` 4%, `serde_json` 3%, and Burrow's own
crates about 8%, with `core`/`alloc`/`hashbrown` generics making up most of
the rest. SQLite, ureq, rustls and ring don't appear: LTO drops them.

Ways to shrink it further, none of them done here: one HTML parser instead
of two (`ammonia`'s `html5ever` for the sanitiser, `lol_html` in the
renderer); `regex` without its Unicode tables where patterns are ASCII;
dropping `fancy-regex` for plain `regex`; and moving the sample data out of
the module.

The build is reproducible: two clean builds in different target dirs gave
byte-identical `dist/` trees (the wasm, the service worker's stamp and the
icons), and `wasm-opt` is deterministic too. Source paths are remapped, so
the module names no home directory or checkout. It stays reproducible with
the same Rust toolchain, `Cargo.lock`, `wasm-bindgen` and `wasm-opt`
versions and `sips` (the icons). Another toolchain, a lock-file update, or a
`CARGO_HOME` / checkout path containing spaces (which the flags don't
quote) would change the output or break the build.
