# blyg-web (preview)

`crates/blyg-web` is Burrow in a browser and on a phone: Burrow's own Rust
(the omnibar and list rules, the counter, the Markdown preview and the
reading view-model) compiled to WebAssembly, drawn by a small page of plain
ES modules. At phone widths it has bottom tabs (Write · Read · Shelf ·
Blyg), a ＋ for quick capture and a paged bar above the keyboard; it
installs as an offline web app.

## Where things are

Every feature sits where you'd look for it, by name (an icon and a word),
not behind a corner menu:

| What | Desk (wider than 700px) | Phone |
|---|---|---|
| This post: shelve, preview, image, TK, versions, make draft, discard, withdraw, delete | the action row over the editor (each with its key) | 📚 Shelf · 👁 Preview · ⋯ Post in the editor's top bar; ⋯ Post and ✦ Write TK on the bar's last page |
| A post you read: quote, reply, hopper, copy [[id]], unread, fork, text size | the row over the post | the row under the post's top bar |
| Sources, subscribe, subscriptions, mentions, hoppers, peek, history | the sources pane, named at its top | the row under the Read tab's search |
| Your blyg's settings, mentions, hoppers, subscriptions, peek, history, shelf, theme (and the demo's offline switch and reset) | the ⚙ Blyg view (⌃3) | the Blyg tab |

Every keyboard shortcut still works; the desk's keys line lists them.
Destructive actions (delete, discard, withdraw, unsubscribe, deleting a
hopper, clearing history) still ask first.

It runs in one of two modes, and says which:

- **Live**, when it's served from a blyg at `/burrow/`, beside `/studio`
  (proposed upstream in blygger-studio#139). It works on your own posts and
  reading list through the owner API at `{mount}/api` (beside `{mount}/burrow/`; `/api` for a blyg at the host root, and never the host root's `/api` for a blyg under a path) on the same origin, signed in
  by your Studio session cookie. There's no token and nothing to configure.
  Signed out, it asks you to sign in at Studio.
- **Demo** everywhere else: invented sample posts kept in the browser
  (IndexedDB). Nothing is sent anywhere.

```sh
./crates/blyg-web/serve.sh               # build, then serve the demo on http://127.0.0.1:8787/
./crates/blyg-web/serve.sh --build-only  # just build crates/blyg-web/dist/
DEV=1 ./crates/blyg-web/serve.sh         # fast local build (no LTO; never ship it)
```

## How live mode works

- **Detection.** `GET /api/capabilities`: a contract 5 or 6 answer is a blyg; a
  401 with the blyg's `WWW-Authenticate` challenge is a blyg you aren't
  signed in to; anything else (a 404 from a static server) is the demo.
- **Requests.** Only same-origin `{mount}/api/…` paths, with
  `credentials: 'same-origin'`. The Worker refuses a cookie request whose
  `Origin` or `Sec-Fetch-Site` is cross-site; the page's own requests pass.
- **Contract 5.7.0.** Lists are read page by page to `nextCursor: null`
  and restarted on 409 `cursor-expired`, so a list is never partial. Edits
  are `PATCH /api/items/{id}` with `expectedRevision`; publishing is
  `POST /api/items/{id}/publish`, and only ever because you chose it. The
  request shapes and the error mapping are in `src/api.rs`, on blyg-core's
  wire types; the store and outbox in `src/live.rs`.
- **Offline and the outbox.** Every keystroke is in the store at once and
  persisted (IndexedDB key `live`, apart from the demo's `store`). After a
  pause the outbox sends what waits: edits (each with the revision it was
  based on), new drafts, draft deletes, read marks and hopper changes.
  Offline, they wait, survive a reload, and replay when the blyg answers.
- **Refreshing, contract 6** (studio 0.67 and later, no `/api/changes`).
  Every 60 s while the tab is visible, each list is asked with
  `If-None-Match`; one that didn't change answers a bodyless `304`, which
  the page reads as the body it kept (`cond_answer` in `src/live.rs`),
  never as an empty list. The reading list is asked only by its first page
  until that page moves or its safety net (below) is due. `/api/changes`
  is asked again every 3 hours, in case the blyg serves it again.
- **Refreshing, contract 5.** While the tab is visible, it asks `GET /api/changes`
  every 15 s, as Studio does. It also asks on start, as soon as the tab is
  shown again, and right after your own publish, restore, withdraw or
  delete. It reads again only the lists whose revisions moved since they
  were last read (`changes_plan` in `src/live.rs`, on the native sync's
  dependency map `live::LISTS`), so a hopper or thumb changed elsewhere
  reads only the hoppers or the thumbs. Each list is also read whole
  10 minutes after its last whole read, as a safety net; while that finds
  nothing new, its wait doubles up to 2 hours, as the native sync's does,
  and it never runs in a hidden tab. A hidden tab asks nothing. A
  429 waits its `Retry-After`, and a 5xx backs off from 30 s up to 30 min.
  Only one refresh runs at a time. Without a usable answer it reads
  everything, once a minute.
- **Conflicts.** A 409 `revision-conflict` fetches the blyg's copy and
  shows it beside yours: "Keep mine" sends yours over it, "Use theirs"
  takes it. Nothing is overwritten without that choice.
- **The service worker** caches only the app's own files under its scope
  and passes every other request, `/api/` and `/studio/` above all,
  straight to the network.
- The shelf syncs through `GET/PUT /api/shelf` when the studio advertises
  `getShelf` and `putShelf` (studio 0.61), and stays in the browser
  otherwise.

<!-- --- web-reading --- -->
## Reading: sources, subscriptions, mentions, hoppers

The Read side does what Studio's does (0.19.0):

- **Sources.** On a desk, a pane left of the stream; on a phone,
  ☰ Sources in the row under the Read tab's search, with a "Showing …"
  line under it (✕ shows everything again). The smart feeds (All unread, Today, More like this, All, Background) with
  their private counts, Mentions (posts that mention you, as the blyg's
  `GET /api/reading?mentions=true` lens says, else worked out from what is
  held), your hoppers and your subscriptions, each with a dot when there's
  something to read, and the Threads / Fragments lens. The rules are the
  app's `reading/sources_vm.rs`, compiled unchanged; withdrawn posts show in
  Background only, as in the app.
- **Subscriptions.** Subscribe with a preview (a blyg's or a feed's address;
  `wholeBlyg` on a 5.1+ studio, so a hopper's address follows the whole
  blyg), each subscription's state (checked when, paused, or "having
  trouble" with its failed checks and the last error the studio flagged),
  rename (or give it back its own name), pause and resume, blogroll on or
  off, Resync, unsubscribe, Resync all feeds, OPML import (a file
  you pick; the feeds you follow already are marked, and it subscribes to
  the rest one at a time, waiting out a 429) and OPML export.
- **Responses** (the studio's word; the desktop's Blyg › Responses). Inbound:
  responses to your posts, grouped under the post (newest
  first, a dot for new ones, never a count), each with its source and
  state; hide one or show it again. Outbound: what you sent (outbound
  Webmentions with their state and last error); and Accept Webmentions
  (`acceptMentions`).
- **Hoppers.** Create, rename, describe (280 characters), make public (with
  its `/h/{slug}/` page) or private, delete (its posts stay).
- **Thumbs.** 👍 / 👎 under a post you read (`PUT`/`DELETE
  /api/signals/{sub}/{id}`), shown at once and taken back if the blyg
  refuses; More like this lists the 👍 ones.
- **Peek.** A post's address on a blyg you don't follow opens in a panel
  (`POST /api/peek/links`, then `GET /api/peek`), with "Subscribe to …". A
  post you hold opens in the reader instead. Links in posts you read that
  are blyg posts open in Peek too (one `POST /api/peek/links` per post,
  after it's shown). Each peek is logged to the studio's history (`POST
  /api/browse`), which History lists and can clear.

In the demo the same screens change the sample data in the browser and
send nothing. None of it adds work on start or on a keystroke: a list is
read when its screen first opens (and again after a minute or so), the
sources pane is drawn only with the reading view, and the stream's filter
is one pass over the rows it already orders. The code is
`src/web_reading.rs` (rules, requests, answers) and `www/web-reading.js`
(drawing), with hook lines marked `--- web-reading ---` in the shared files.

The tabs are studio 0.68's, in its order: Feed (the All smart feed),
Mentions, Agentic feed (below), Saved (the shelf; its
`/api/shelf` routes keep their name), Background and Raw (everything that
came in, withdrawn posts too, newest first). The Feed is in the blyg's
`readerOrder`: pace-layered or chronological, switched in the sources pane
and saved to the blyg with `PATCH /api/settings`. A blyg without the
setting gets the studio's default, pace-layered, and a switch lasts only for that
tab. The order's rules are the app's `reading/feed_vm.rs`, compiled
unchanged (`src/web_feed.rs`).

**Not in the web app yet** (native 0.28.0 has them): syndication as native
has it now, full-text search, the spellcheck dictionary, and the Agentic
feed's writer (Burrow's own AI writing an edition). Discover isn't either:
the blygger.com directory is on another origin, and the web app calls only
its own blyg (`client-security`), so it waits for the studio to serve the
directory itself.
<!-- --- end web-reading --- -->
<!-- --- web-agentic --- -->
### The Agentic feed

The tab draws the edition the blyg serves (`GET /api/agentic/default`,
asked when the tab is shown and again after a minute, only where the
capabilities list `getAgentic`): a masthead (title, who wrote it, when, the
lede), then sections of cards. The assistant's words (headlines,
summaries, reasons, notes) are marked ✦ and set in italic; a held post's
title and opening words are its author's. Studio 0.75's built-in digest
also writes entries from outside what you hold: a verified mention of your
post (drawn from its receipt; it opens the page that mentioned you, and
"your post" opens yours) and the latest from a blyg it met (opened in Peek,
with ＋ Subscribe…, ⌃⇧U, through the Subscribe screen). j/k and ↑/↓ move
through the cards, ⏎ opens the one selected.

Who writes it is the blyg's `agenticDriver`: the built-in digest, an
external agent with a token, or off. While the digest writes it, Regenerate
now (⌃⇧E, gated on `regenerateAgentic`) asks for a fresh edition (`POST
/api/agentic/default/regenerate`, slow; one at a time); a 409 says the
digest doesn't write this feed and reads the settings again. The empty tab
says what each driver means. **Blyg › Agentic feed** sets the driver, the
digest's frequency (`agenticFrequency`) and hiding the tab while it's off
(`agenticHidden`), each shown only where the blyg has the key, with a
partial `PATCH /api/settings`; the sources pane and the phone's row leave
the tab out while it's off and hidden. Every text in an edition is drawn as
text, and links are http(s) only (`blyg_core::agentic`). The demo shows the
native fake's digest edition, with one mention and one met blyg. The code is
`src/web_agentic.rs` and the `--- web-agentic ---` part of
`www/web-reading.js` (not a module of its own: a cold start asks for no
more than it did).
<!-- --- end web-agentic --- -->
<!-- --- web-parity --- -->
## Studio parity

What the studio's own app does that the web app lacked (0.23.0). Each
needs the blyg to advertise the operation in `GET /api/capabilities`;
otherwise it's hidden or says why.

- **Mark all read** (`markReadBatch`). ✓ Mark all read… in the sources
  pane (⌃⌥A on a desk), ✓ All read on a phone: every unread post of the
  chosen source and lens, after a confirmation with the count. Read here at
  once, sent as `POST /api/reading/read` in batches of 500; a batch the
  blyg refuses is put back. Offline it waits for you to come back.
- **Filters in Posts.** All · Drafts · Unpublished changes · Public · Withdrawn, with
  counts, over the list (⌃⌥F steps through them). Worked out from the
  posts the app holds, so no request. A search ignores the filter, as the
  studio's does.
- **Stale Refs** (`listStaleThreads`, `getItemFreshness`, `refreshItem`).
  ⚙ Blyg › Stale Refs lists your threads whose quotes have newer versions
  (`GET /api/freshness`), each quote's state on demand (`GET
  /api/items/{id}/freshness`) and Refresh, one or all
  (`POST /api/items/{id}/refresh`, then the post is read again as after a
  publish). The rules are the desktop's (`blyg_core::upkeep`).
- **Client access** (`/api/authorizations`, the studio's own session
  only, so not in `operations`: the screen asks, and a 404 means the blyg
  has none). ⚙ Blyg › Client access lists what can act as you
  (Authorizations), creates a manual token (shown once, with Copy; never stored or logged; cleared
  when you press Done or close the panel) and revokes one or all, each
  after a second press.

The rules are `src/parity/` and the screens `www/parity.js`, drawn in the
reading panel through `wrExtend` (`www/web-reading.js`). A live check runs
them against two local studios: `crates/blyg-web/parity-check.mjs`.
<!-- --- end web-parity --- -->

### Studio 0.78

What studio 0.78 added, ported with the desktop's own code and words:

- **The unsubscribe trash** (`listSubscriptionTrash`,
  `restoreSubscription`, `purgeSubscriptionTrash`, each asked by name in
  `parity::offered`): `src/web_trash.rs` over `blyg_core::trash` (its
  types, order, lines and toasts), drawn by `www/trash.js` (`trashState`,
  judged by `oracles/trash.oracle.mjs`). The trash is one whole read
  (`GET /api/subscription-trash`); a blyg that doesn't list the operation
  is asked nothing.
- **The same blyg under two addresses**: the studio's 409 refusal is shown
  as it words it, and a `same-blyg` flag gives the desktop's line
  (`blyg_core::trash::same_blyg`).
- **The Aa row**: `src/web_format.rs` compiles the desktop's
  `crates/blyg-app/src/app/format_text.rs` unchanged and answers each press
  in UTF-16 units (`format_edit`); `www/format-row.js` applies the answer as
  one undoable edit (`oracles/format-row.oracle.mjs` checks it against the
  built wasm, and skips without one).
- **Discard in plain view** and **the TK position warning**:
  `src/web_editor.rs` (`vm::discard_changes`; `blyg_core::tk_order`).
- **Images resized before upload**: `www/image-shrink.js`, studio's rules,
  with the codec handed in so `oracles/image-shrink.oracle.mjs` judges it
  with a model codec.
- **Settings**: `socialAvatar`, `linksBlogroll` and `changeCategoryInNote`
  are shown only where the blyg reports them, and a save sends only what
  changed (`writing::settings_patch`); the avatar uploads through
  `POST /api/media`.
- **The [[ picker's order** (`pick_targets_by`), kept in `localStorage`
  (`burrow-web.pickSort`), as the desktop keeps it in `state.json`.

The new modules are loaded with `import()` when first used, so they add
nothing to the cold start's requests.

## Staying fast with thousands of posts

A blyg can hold hundreds of your posts and thousands to read, and a phone
has to stay cool with all of them. So:

- Only the screen you're on is drawn. The reading list and the post list
  are drawn a page at a time (`Burrow.reading_page` takes a limit and
  says how many match), with more as you scroll. `draw()` in `core.js`
  skips a redraw that would change nothing.
- Nothing under an open post is redrawn: a read mark landing on the blyg
  updates the counts, and the stream is redrawn when you go back to it.
- The store's snapshot (`live`) holds your posts, the outbox and your
  marks, and is written on every change. The reading list has its own
  (`live-reading`, `Burrow.reading_json`), written only when it changed:
  after a refresh read it, and when the page is hidden.
- A hidden page does no work: the 30 s redraw for relative times waits
  until it's on screen.
- The rows of named actions cost nothing on a keystroke: the desk's row
  over the editor is drawn from the view already in hand and replaced only
  when it changes, and the Blyg list is drawn only while it's on screen.

`crates/blyg-web/phone-check.mjs` checks the phone's Read tab in WebKit
with iPhone emulation: a page of cards, a post that stays shown after the
outbox's send, a redraw and a second open, nothing rebuilt under it, and
no long stall while it opens. Run it against the demo, or live against a
disposable local blyg (its header says how).

To develop against a disposable local blyg (never a real one), run the
Worker with throwaway state on port 8790, then
`python3 crates/blyg-web/dev-proxy.py`. It serves `dist/` at
`http://localhost:8791/burrow/` and forwards everything else to the local
Worker with the browser's own `Host` and `Origin`, so the same-origin rules
behave as on a blyg. Sign in at `http://localhost:8791/studio/login`.

The build is reproducible (byte-identical `dist/` from two clean builds)
with a pinned toolchain, `Cargo.lock`, wasm-bindgen and wasm-opt. Size
(wasm, `wasm-release` profile): about 1.2 MB gzip. The crate's
`README.md` has the details: what runs in Rust, the size breakdown, and how
to try it on a phone.

## Writing on your blyg

<!-- web-writing -->
The writing side of Studio, in both layouts. On a phone it's in the
editor's bar (🖼 on the third page; ⋯ Post and ✦ Write TK on the last), the
editor's `⋯ Post` button (this post's sheet), `⑂ Fork` in the row under a
post you read, and Settings on the Blyg tab. On a desk: the same bar, the
action row over the editor (⌃⇧Y opens the versions), `⑂ Fork` over a post
you read, and Settings in the ⚙ Blyg view (⌃3). The rules
are in `src/writing.rs` (`w_*`), the drawing in `www/writing.js`.

- **Images.** From the file picker (on a phone, the photo picker), a
  paste or a drop, with alt text. The upload is `POST /api/media`
  (multipart: `file`, `alt`, `inline=true`), unattached as the app's are;
  a numbered placeholder holds the place, and the answer's URL replaces
  it as `![alt](url)`. An image over the blyg's 5 MB, or of a type it
  doesn't take, is made a JPEG in the browser first. Uploads need a
  connection: offline (or in the demo) it says so and nothing is queued.
  The sandboxed preview can't send your cookie, so this session's uploads
  show there from a small `data:` copy.
- **Video clips** (`src/web_clips.rs`, `www/clip-poster.js`). The same
  picker (its `accept` is `w_upload_accept`: any image, MP4, WebM,
  QuickTime), a paste or a drop takes a clip. A QuickTime file (an
  iPhone's `.mov`) is checked for clips on and its size, then
  (`{plan: "whole"}`) read whole and handed to `w_clip_quicktime`, which
  walks its boxes (`video_clips::quicktime`, the studio's `videoCodec`):
  H.264 goes up as `.mp4`, HEVC is refused. Only MP4, WebM and QuickTime
  are clips; `.mkv` and `.3gp` are refused as the studio refuses them. `w_clip_plan` checks it with
  `blyg_core::video_clips::check_head`, the desktop's rule, on its first
  bytes and its length (type by sniff, `videoClipsMax` not 0, under
  `videoClipMb`, read from `GET /api/settings`), and refuses in the
  studio's words (`clip-check.ts`). The poster is the studio's
  `poster-frame.ts`, ported: frames at 10%, 25% and 50%, the one with the
  widest spread of brightness, at most 960 px, a JPEG under 256 KB; it
  goes only when `w_clip_poster_ok` says the clip and it still fit. The
  upload is `POST /api/media` (multipart `file`, `poster`, `inline=true`),
  and `w_upload_answer` puts `![](url)` where the placeholder was.
- **Versions.** `GET /api/items/{id}/versions` (paged) lists them with
  what each can do: view one as published or as a word diff against the
  text now (`GET …/versions/{v}`), restore it into the editor, pin it
  (`PUT …/versions/{v}/pin`, after typing *pin*: a pin is public forever),
  or fork it. Withdrawing (`POST …/withdraw`, with an optional note) is
  confirmed in the app; deleting a published post offers it instead.
- **Forking** a pinned version, yours or one you read, asks
  `GET /api/fork-options` for the pins and makes the new draft with
  `POST /api/items {mode: "fork", source}`.
- **TK.** The ✦ sheet lists the post's `[TK]…[/TK]` scopes and has the
  blyg write each one (`POST …/generate {scope, expectedRevision}`);
  the post is read again afterwards, as after a publish.
- **The publish sheet** offers an AI-drafted note (`POST …/note-draft`)
  and the change kind (`POST …/classify`) when the blyg is set up for them
  (`aiModelChangelog`, `aiModelClassify`) and the post is already out.
  You edit and confirm both; a drafted note you didn't change is sent as
  `noteGenerated`, the kind as `changeCategory`, and the kind leads the
  note when the blyg's `changeCategoryInNote` says so.
- **Settings.** The studio's Settings page, its sections and cards in its
  order (`web_settings.rs` `SECTIONS`; `web_settings_tests.rs` holds the
  studio's list and what the web leaves out, with why). Burrow gives the
  page the sections, each card only where `GET /api/settings` reports one
  of its keys, the form's values and every choice (themes, typefaces,
  `feedOrders`, your published threads, the models `GET /api/ai/models`
  lists per function, the compiled extensions from `/api/capabilities`),
  and `writing.js` draws one drawer per card id. Save sends `PATCH
  /api/settings` with only the keys that changed, each checked first
  (a choice from the list, `postsPath` by the studio's rules, `videoClipMb`
  up to `videoClipMbCeiling`, a front page or menu thread that is
  published). The dictionary card saves on its own, `PUT
  /api/dictionary/{source}` from the revision read, read again and tried
  once more on a 409, gated on `getDictionary` / `putDictionarySource`.
- **Custom theme.** Appearance › Theme offers Custom wherever the blyg
  reports `customTheme`; the editor (`writing.js` `drawCustom`) keeps the
  look being made and asks `web_theme.rs` for every rule: a preset's
  palette, a colour as typed, the contrast warnings, the pair switch and
  the share box both ways (`blyg_core::custom_theme`, the studio's
  `validateCustomTheme` and `parseShared`). Save sends `customTheme`,
  `customThemeDark` (`null` turns the pair off) and `customThemeName` only
  when changed, each checked, and the look as a whole (`site::pair_error`,
  a custom theme with colours).
- **Setup walk.** `web_setup.rs` and `www/setup-walk.js` (loaded when
  opened): the studio's setup walk and what's-new walk, from
  `blyg_core::setup_walk` (steps, `SINCE`, `offer`, `finished`). The hub's
  banner is `w_setup_offer`; a finish or a skip sends `setup` and
  `setupSeenVersion` where the blyg reports them, and on a finish only the
  settings the walk changed from what it found, checked by the sheet's own
  rules (`writing::settings_patch`, `w_site_patch`) or, for the reading
  ones, against their choices. Never the whole settings object.
- **Background judging.** ⚙ Reading's Background card ends with the
  studio's judging rows (`web_judging.rs`: `bgModelImported`,
  `bgInstruction`, `bgFlagDisagreement`), shown by
  `ServerAiSettings::judging` and each sent alone.
- **`@handle`s.** The `@` list offers your contacts (`GET /api/contacts`,
  read once after start) beside the blygs you read, and the preview shows
  a contact's `@handle` as the published page does: a link with its
  h-card.
<!-- end web-writing -->
