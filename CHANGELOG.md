# Changelog

All notable changes to Burrow (called Blygger Desktop up to 0.6.0) are
documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/). Before 1.0, minor versions may
break things.

Changes don't edit this file: each adds a fragment in `changes/unreleased/`
(its README has the format). To cut a release, run
`scripts/changelog-stitch.py stitch x.y.z`: it writes the fragments into a
new `[x.y.z] - YYYY-MM-DD` section below `[Unreleased]` and deletes them.
Then bump `version` in the root `Cargo.toml`, commit, and merge to `main`:
the release workflow sees the untagged version, tags the commit, and
publishes that section as the release notes. Add the release's section to
`site/src/releases.md` (what the app's "What's new" opens). If the release
teaches something new in the tour, set the newest entry's `version` in
`crates/blyg-app/src/onboarding/whats_new.rs` to the release's.

## [Unreleased]

Pending changes are fragments in `changes/unreleased/`; the release stitches
them in here.

## [0.41.0] - 2026-12-27

Scan Text and clips that play. On a Mac, Post › Scan Text… reads the words
in an image into your post with macOS's own text recognition (a Swift helper
the build compiles into the app); the desktop's Reader, quoted posts and
preview play video clips instead of linking to them; and the AI disclosure
notice comes only on the blygs where it is true. Checked on screen on macOS
for the new screens; see Not verified.

### Added
- **Writing: Post › Scan Text… reads the words in an image into your post,
  on this Mac.** Pick a photo, a screenshot or a scanned page, and macOS's
  own text recognition reads it (in your Mac's languages where it can);
  the image is never uploaded and nothing is fetched. The text goes in at
  the caret (or over a selection) as a paragraph of its own, with a blank
  line between it and any text beside it, as one edit you can undo, tidied
  as the web studio's scan tidies it: a word broken at a line's end is
  joined, a paragraph's lines become one, and blank lines between
  paragraphs stay. An image with no text, a file that isn't an image, or
  one that can't be opened says so. One image is read at a time: Scan Text
  while a scan is under way says so and starts no other. A reader that
  gives no answer in 2 minutes is stopped and says so (the first scan,
  while macOS loads its text recognition, has taken a minute and a half on
  a busy Mac; later ones take under a second). Mac only: the reader is a
  small Swift helper (`packaging/ocr/burrow-ocr.swift`) the build compiles
  into `Burrow.app/Contents/Helpers/`. The tour's Writing tour shows it.

### Changed
- **Reading: video clips play.** A clip in a post (studio 0.81 and later)
  is a player in the Reader, in a post quoted from another blyg, and in
  your own preview, instead of a "▶ Video" link: it has its controls, loads
  only its size and first frame until you press play, and never starts,
  loops or mutes itself. The Reading page loads clips over https only, from
  the hosts its images already come from; a clip with no https address
  shows its fallback link instead of an empty box. The web app's reader
  does the same. The demo scene `rd-clip` opens a post with one.

### Fixed
- **AI: the "no disclosure" notice appears only where it is true.** On a blyg
  that records disclosure itself (studio 0.73 and later), Burrow said text
  generated here would publish with no model and no sources. Since 0.36 that
  text is written in the form those blygs read (`[TK]impyrt …[/TK]`), so it
  is disclosed with its model, and from studio 0.83 with its sources too. The
  notice now comes only on a blyg before 0.83, once a save shows it didn't
  read the sources Burrow named, and says what is really lost there: text
  generated from other posts or pages publishes with no model and no
  sources, while text from its instruction alone keeps its model
  (`crates/blyg-app/src/server_notice.rs`, `Engine::sources_unread` in
  `crates/blyg-core/src/sync/mod.rs`).

### Development
- **Demo scenes: `cm-link` shows the link picker again.** The scene types
  `See also [[gar`, but since 0.21.0 a typed `[[` opens the picker only with
  `bracket-picker = on` (the default, `quotes`, leaves it as text, #53), so
  it showed none. The scene now plays with that setting on, as the tour's
  picker step says (`crates/blyg-app/src/composer/demo.rs`); the app was
  right. `crates/blyg-app/src/scenes_041_tests.rs` checks `cm-link` and
  `cm-quote` open their pickers.

### Not verified
- **On screen, macOS only.** The new screens were looked at through
  `burrow-verify.sh`: `rd-clip` (a player with its controls in the Reader),
  `scan-text` (the "Reading the text in …" notice), `scan-text-done` (the
  text read, as a paragraph of its own) and `tut-scan-text`. No clip was
  played on screen: the sample clip isn't served, so the player shows it
  can't load. Nothing was looked at on Windows, where WebView2 draws the
  player and Scan Text isn't offered.
- **Scan Text's universal bundle and Developer ID signing.** The helper was
  built, ad-hoc signed and run inside an arm64 `Burrow.app`; the release
  workflow's universal lipo and its Developer ID signature of
  `Contents/Helpers/burrow-ocr` run for the first time in this release.
- **Vision in CI.** `ocr::tests::vision::` reads a drawn page with the real
  helper. It passes here, but once failed under heavy load while Vision
  loaded (`CRImageReaderError`), and has never run on a CI runner.

## [0.40.1] - 2026-12-27

### Fixed
- **Background: "Followed within 3 minutes", as the studio measures it.** An
  item its blyg followed with a newer item goes to Background only when the
  newer one came within 3 minutes, the studio's window since studio#183;
  Burrow still said, and its sample data worked out, 15 minutes
  (`blyg_core::background::SUPERSEDED_WINDOW_MS`). The rule's name in
  Settings, its hint and its why badge say 3 minutes. The studio's own
  Settings still says 15; its rule is 3.

### Not verified
- **Nothing new on screen.** 0.40.1 changes a constant, its words and one
  sample post's time; the Background tests cover the window at 3 minutes
  exactly and one millisecond past, and the sample placing.

## [0.40.0] - 2026-12-27

Parity with Blygger Studio 0.86.0, which Burrow now targets (contract 7.10.0,
unchanged, so nothing changes in what a blyg needs). A browser sign-in lasts
while it is used: Burrow renews a grant past the end its token names and gives
it up only when the blyg refuses a renewal, and Client Access, on the desktop
and in the web app, says each grant's "last renewed" and "ends if unused" as
studio 0.84 does. The preview renders as studio 0.85 and 0.86 do (markdown-it
15.2.1, linkify-it 6.1.2; 363 parity cases). The tour has a step for it.
Nothing was looked at on a screen; see Not verified.

### Changed
- **Browser sign-in: a grant is renewed until the blyg refuses it.** Burrow
  no longer treats the end an access token names as final: a grant an older
  studio approved can be renewed past its old 30-day end on studio 0.84,
  and each renewal moves the end to 90 days later. Renewals keep the
  `offline_access` permission (Burrow sends no narrower scope), which studio
  0.84 requires.
- **Client access: each grant says when it ends in the studio's words.**
  From studio 0.84 an OAuth grant lasts while its client keeps renewing it
  and ends after 90 days without a renewal. Blyg › Client Access… and the
  web app's Client access now show a manual token's "expires" date, and an
  OAuth grant's "last renewed" and "ends if unused" dates, as the studio's
  own page does (`blyg_core::access_ai::Authorization::times`).
- **Preview: renders as studio 0.85 and 0.86 do (markdown-it 15.2.1,
  linkify-it 6.1.2).** A web address inside `^…^` stops at the closing
  `^`; a `>` indented four or more spaces continues the paragraph above
  it; the line after a link definition is a paragraph unless a block that
  may interrupt one starts there; `===` or `-` under a definition ends it;
  a backslash before a newline in a link address is no escape; and a `.`
  before `)` ends a linked address. The parity fixtures are regenerated
  from studio 0.86.0: 363 cases. `docs/RENDER.md` has the details.
- **Target studio: 0.86.0** (contract 7.10.0, unchanged from 0.83).

### Added
- **Tour: a step for sign-ins that last while used.** Help › Burrow
  Tutorial's Your blyg tour, and the What's new card after updating, open
  Blyg › Client Access… and say that a sign-in lasts as long as it's used,
  that Client Access shows when each was last renewed and when it ends if
  unused, and that a manual token still expires (`onboarding/steps.rs`,
  `grants-renew`).

### Development
- **e2e: a grant past the end its token names is asked about, and ends
  only when the server refuses it** (studio 0.84). Last green run: 153 core
  e2e, 6 multi-blyg, 1 app and 2 markdown-notes extension tests against
  studio 0.86.0 (`docs/CORE.md`).
- **e2e: the reply test compares the studio's Raw lens.** The studio
  places a reply in Background as `superseded` when its blyg publishes
  another within three minutes and the two `created` seconds differ, so
  its Feed named one of the two replies Burrow holds. The test now reads
  `/api/reading?raw=true` and checks that a reply missing from the Feed is
  in Background as superseded; its diagnostic no longer asks
  `/api/reading/imported` for a `sub` the contract doesn't take
  (`studio080::in_response_to_reads_as_the_studio_reads_it`).
- **Sample data: client access follows studio 0.84.** The fake blyg's
  browser sign-ins (`BLYGGER_FAKE=1`, the `aa-access` scene) say "last
  renewed" and end about 90 days out, and its manual token keeps a fixed
  30-day "expires"; Burrow's own sign-in said "ends if unused in 17 days",
  the old 30-day rule (`fake/access_ai_seed.rs`).

### Not verified
- Nothing in this release was looked at running: not Client Access's new
  dates on the desktop (the `aa-access` scene) or in the web app, and not
  the tour step. No grant was watched being renewed past an old 30-day end
  in the app; the e2e covers that path against a local studio 0.86.0.
- Not looked at on Windows or with a screen reader.

## [0.39.2] - 2026-12-27

### Fixed
- **Set Up Your Blyg…: each "current" line sits under its own setting.**
  "A line about you" had its line drawn under the links field, so two
  stood there and none under the bio.
- **Set Up Your Blyg…: every row says what it sets, and every field
  shows.** The checkboxes (Highlight generated text, Accept mentions from
  other blygs, Show responses under posts) were a bare "☑ on" with no
  setting's name; each now has its name over it and the studio's hint
  under it. The You step's fields no longer sit in a 380 pt box of their
  own, which hid the links field and what follows it under "Links about
  you": the sheet scrolls as one (`onboarding/blyg_setup.rs`).
- **Site… › Appearance: a theme's name is never cut.** "Same as public"
  read "Same as pu…" and "Solarized Light" "Solarized L…" under their
  swatches; a long name now goes onto a second line (`site/view.rs`).
- **Tour: "The studio's words" no longer ends a sentence "Blyg › Log
  Out….".** The menu items are named in an order that ends the sentence
  on a plain word, and a test refuses a full stop after an ellipsis in any
  step.
- **Tour: the toolbar step's ring goes round all three groups.** It was
  drawn round the toolbar's row and stopped at Publish's right edge, short
  of the last group's ground, and a second ring round Publish stood out
  past it. It now goes round the groups' grounds, and is the one ring
  (`toolbar.rs`, `onboarding/tutorial.rs`).

### Development
- **Demo scenes for 0.39's screens.** `site-studio-theme` (Site… ›
  Appearance scrolled to the studio theme), `blyg-setup-walk` and
  `blyg-whats-new-walk` (Blyg › Set Up Your Blyg…), `clip-refused` (an
  HEVC `.mov` and an oversized H.264 one handed to a draft, from sample
  files in a temporary folder) and `error-log` (Help › Error Log… with a
  sync error and that refusal), for `scripts/verify/burrow-verify.sh`.

### Not verified
- **Checked on screen this time.** 0.39.2's fixes were found by looking at
  the app, and each one was looked at again after it was fixed: the setup
  walk's first step and its what's-new step, Site… › Appearance's studio
  theme swatches, the clip refusal notice, the Error Log and the toolbar
  tour step. Windows wasn't looked at.

## [0.39.1] - 2026-12-27

### Fixed
- **Web app: it loads again.** 0.39.0's web app stopped at "Loading
  Burrow…" in every browser: `web-reading.js` declared `bgBusy` twice,
  so the browser refused the whole module graph. The Background judging
  switches' busy set is now `judgeBusy`. A new oracle,
  `modules-parse.oracle.mjs`, parses every module in `www/` as the
  browser does, so a module that can't load fails the checks.

## [0.39.0] - 2026-12-25

Studio parity, finished: the last of Blygger Studio 0.83's features that
Burrow lacked. On the desktop, an iPhone's `.mov` clip attaches (H.264 goes
up as MP4, HEVC is refused in the studio's words), every file in a batch is
judged before anything goes into the text, and what can't go is said last,
in one notice that stays; Blyg › Site… › Appearance sets the web studio's
own theme, and "Theme" is now "Public theme"; and Help › Error Log… is kept
across relaunches, hides more, and says which build met each error. The web
app gains the studio's setup walk and what's new (a banner in the hub), the
custom theme editor and Background judging in ⚙ Reading, and draws a stored
palette only once it checks. Nothing was looked at on a screen and no
browser was run; see Not verified.

### Added
- **Attach: an iPhone video goes up on the desktop.** A QuickTime `.mov`,
  picked with Edit › Attach Image or Video…, dropped or pasted, is read as
  the studio reads one (`clip-check.ts`): H.264 goes up as an MP4, and HEVC
  or a video the studio can't read is refused in the studio's words, with
  how to record one that works. A dropped file Burrow can't take is now
  named with the reason, as a picked one is (`app/attach.rs`, `app/upload.rs`).
- **Site…: the studio theme.** Blyg › Site… › Appearance sets the web
  studio's own palette, its reader included (`studioTheme`, studio 0.72),
  with the studio's choices and words: Same as public, Auto, each preset and
  your custom theme. Save sends it only when it changed. The public theme's
  heading now says "Public theme", as the studio's does (`site/studio_theme.rs`).
- **Error Log: kept across relaunches.** Help › Error Log… keeps its newest
  100 entries in `error-log.json` in Burrow's data folder, written a moment
  after a change and when Burrow quits, so a relaunch lists them again, as
  the studio's device log does. Only the redacted text is written, Clear
  error log empties the file too, and a file Burrow can't read is set aside
  (`app/error_log_file.rs`).
- **Web app: the studio's setup walk and what's new.** A new blyg, one
  that published before the studio had a setup walk, or one whose studio
  has settings newer than you last looked gets a banner in ⚙ Blyg. It walks
  the studio's steps one at a time, then Review; a finish sends only what
  the walk changed and marks it done, and a skip or Dismiss marks it done
  and nothing else. Settings offers Walk through setup again
  (`crates/blyg-web/src/web_setup.rs`, `crates/blyg-web/www/setup-walk.js`).
- **Web app: the custom theme editor.** Settings › Appearance › Theme ›
  Custom makes a look as the studio does: start from a preset, set each
  colour, add a dark version, name it, see a preview and its contrast
  warnings, and share or import it as JSON. Only what changed is saved
  (`crates/blyg-web/src/web_theme.rs`, `crates/blyg-core/src/custom_theme.rs`).
- **Web app: judging other blygs' changes.** ⚙ Reading's Background card
  has the studio's Judge other blygs' changes too, your instruction, and
  whether a note that understates a change keeps the entry in view, each
  saved on its own (`crates/blyg-web/src/web_judging.rs`).
- **Tour: a step for the studio theme.** Help › Burrow Tutorial's Your blyg
  tour, and the What's new card after updating, open Blyg › Site… and say
  what the studio theme is: the web studio's colours, not your public
  pages' and not Burrow's (`onboarding/steps.rs`, `studio-theme`).

### Fixed
- **Attach: a refused file changes nothing.** Files dropped, pasted or
  attached are judged before anything goes into the text, in the studio's
  order (`clip-check.ts:90-102`): clips turned on, then the size from the
  file's metadata (a clip over the limit is never read), then what's
  inside. A clip over the limit no longer leaves a placeholder behind or
  an `![uploading…]()` that Undo brings back. Files are read off the
  interface's thread, so a 40 MB `.mov` doesn't stall it
  (`app/upload_plan.rs`).
- **Attach: an upload that fails leaves no trace.** The placeholder goes
  with no undo step and no change to the spaces round it; an image that
  lands is one undo step, with no placeholder between (`app/upload_plan.rs`).
- **Attach: refusals are said last, and stay.** Whatever can't go is said
  in one notice after the batch's uploads, as the studio does
  (`authoring.tsx:741-747`), so "Image uploaded" no longer covers it; it
  stays until it's dismissed. A `.mov` that can't be read is named there
  with the rest, and files go up in the order they were dropped.
- **Attach: the studio's words for a clip too big.** "walk.mp4 is 9.2 MB;
  clips may be at most 7 MB. Trim it, or put it on a video service like
  YouTube and link to it.", under "Can't attach that", with where Burrow's
  Largest clip setting is. Burrow says what *it* can't read, and an
  iPhone's Dolby Vision or ProRes video names the Camera settings to change.
  The list of images Burrow takes is the true one (PNG, JPEG, GIF, WebP):
  HEIC and AVIF, which a blyg refuses, are refused before the upload.
- **Error Log: safer and sturdier.** The redaction hides a URL's userinfo
  (`https://owner:pw@host`), a quoted value after "token", the
  `x-blyg-owner` header, this computer's home folder wherever it is (a name
  with a space at the end of a message no longer leaves its last word), and
  a home on another volume. File names stay, without their folders, in an
  attach refusal and in "Couldn't read …" alike. Each entry names the
  Burrow version that met it, and the copy says it. One damaged entry no
  longer empties the log, and a file that can't be read is set aside as
  `error-log.json.bad`; the file is written 0600, a failed write isn't
  counted as one, and a run on the sample data (`BLYGGER_FAKE=1`) keeps no
  log in the real data folder unless `BLYGGER_DATA_DIR` says where
  (`app/error_log.rs`, `app/error_log_file.rs`).
- **Site: the studio theme says which studio.** Its hint names your blyg's
  web studio and its reader (in a browser), not Burrow, and says how to
  get a palette of your own (make one under Public theme). A blyg whose
  studio theme is custom with no palette saves an unrelated change again:
  the refusal waits for a save that touches the themes, as the studio's
  check does (`SiteConfig::error_against`).
- **Web setup walk: what the user test of 0.39.0 found.** The walk opened
  from the hub's banner reads the blyg's AI models, so its model menus
  list them. It reads the studio's version from the blyg's own
  `blyg.json`, so the walk's what's-new and the `setupSeenVersion` it
  writes follow the studio, not Burrow. An untouched walk closes without
  asking to discard (the quote-refresh start and the device's time zone
  are its own seeds, and a what's-new walk seeds no zone it doesn't show),
  and its button says Finish. Esc twice on the discard question puts the
  keys back in the walk, Walk through everything asks before it drops an
  edit, a step goes to its checked radio, and a step with nothing the
  blyg reports isn't shown.
- **Web Settings: links the blyg already has never block a save.** Links
  are read again only when they were changed, and a label may hold a `|`
  (the address is after the last ` | `). Discard changes, asked on the way
  to the setup walk, goes on to the walk.
- **Web theme card.** A palette started under Custom and left for a preset
  isn't sent; Custom with no palette yet starts the editor from Paper; a
  new paste clears the last import's error; a theme's name is counted as
  the studio counts it (UTF-16 units, also on the desktop's Site page).
- **Web ⚙ Reading › Background judging.** The instruction keeps what was
  typed when a save fails, is held to the studio's 500 characters, and
  isn't sent unchanged; the studio's own key names in an error keep their
  case ("bgInstruction"). A judging switch that is on can be turned off,
  one write at a time; the flag row shows as an instruction is typed, and
  only where the blyg reports it.

### Security
- **Web Settings: a stored custom palette is drawn only once it checks.** A
  blyg's `customTheme` or `customThemeDark` that isn't a palette the
  studio's own check passes reaches the Settings sheet as none, so the
  theme preview never writes it into a `style`; every colour a preview
  style is built from goes through one `#rrggbb` check
  (`crates/blyg-web/www/writing.js` `hex`, scanned by
  `crates/blyg-web/src/ut039_tests.rs`).

### Not verified
- **Nothing in this release was looked at on a screen** (the screen was
  locked while it was built and tested), on Windows, or with a screen
  reader. On the desktop, the studio theme's swatches in Site…, a `.mov`
  attached, dropped or pasted onto the editor, the single refusal notice
  (its length, its staying until dismissed), Undo after an upload, and the
  error log after a real relaunch are covered by the app's headless window
  tests only; the new tour step was not stepped through.
- **No browser was run.** The web app's setup walk and its hub banner, the
  custom theme editor, Background judging in ⚙ Reading, the user test's web
  fixes and the stored palette's check are covered by the Rust tests and
  source scans only, not tried in a browser or against a running studio.

## [0.38.0] - 2026-12-25

Studio parity: Burrow does what Studio 0.83 does, in its words. The desktop
and the web app take Blygger Studio 0.83's names for the acts both name
(Resync All Feeds, Add to Hopper…, Discard Draft…, Copy URL, Address Book…,
Log Out…, Inbound / Outbound, edit note; see Changed), and gain the studio's
writing commands (Copy + Link, Copy [[id]], Link from Clipboard, Clear Reply,
Mark Selection as Generated, Attach Image or Video…), its setup walk-through
for the blyg's settings, its backup and its error log; the web app gains the
studio's Settings page, reading screens and video upload. Burrow keeps Reply,
Saved, Agentic, "post" and ⌘K as Quote (SPEC, "Naming"). Nothing in this
release was looked at on a screen; see Not verified.

### Added
- **File › Download Backup…** The studio's backup (every post, version,
  setting and file, as one .tar; blygger-studio 0.83 `more.tsx:179-191`)
  opens in your browser, where you're signed in to your studio: the studio
  gives it only to that session, never to a token, so Burrow can't fetch it
  itself. Not signed in there, your blyg says "Sign in to download a
  backup."; the message Burrow shows says so first.
  `crates/blyg-app/src/app/backup.rs`.
- **Web app: Download backup** in the Blyg hub, a plain download of
  `{mount}/studio/backup` on the blyg's own address, which the owner's
  session reaches (`crates/blyg-web/www/hub.js`, `api::backup_url`).
- **Blyg › Set Up Your Blyg…: the studio's setup walk-through, for your
  blyg's own settings.** The studio's seven steps in its words (You, Mode,
  Look, Home page, Reading, Writing and AI, Others), one at a time, then
  Review: each setting shows what it is now, and "was …" with **Keep it**
  once you change it. Nothing is written until Review; **Save and finish**
  (or **Skip setup and keep everything as it is**) writes it once, through
  the same settings write Site Settings uses, marking setup done as the
  studio does (`setup`, `setupSeenVersion`). After a save, **Discover
  Blygs** finds a few blygs to read, as the studio's Read step does.
  Burrow sets the title, your name, bio and links, the canonical address,
  the time zone, Mode, picker typing, highlighting generated text, accepting
  mentions and showing responses; each step names the rest as your studio's
  settings. It's not Burrow's own tour, which teaches Burrow
  (blygger-studio 0.83 `setup.tsx:40-480`; `crates/blyg-app/src/onboarding/blyg_setup.rs`,
  `crates/blyg-core/src/setup_walk.rs`).
- **What's new in your blyg's settings.** After a sync, a blyg whose setup
  was never done is offered the walk once a launch, and one whose studio has
  settings newer than the owner last saw (`setupSeenVersion`, the studio's
  `whats-new.ts` table) is offered a walk of only those steps, each new
  setting marked new, with **Walk through everything** beside it. The
  offer never takes the place of a message already showing, such as the
  switcher's "Switched to …"; a later sync makes it.
- **Site Settings: Mode and picker typing, in the studio's words.** Blyg ›
  Site Settings… sets the blyg's **Mode** (Publish mode or Notebook mode:
  whether a version of a post that has never been public is public or
  private) and **Writing** (where you type to search after `[[` or `![[`:
  Automatic, The editor or The picker), each with the studio's hint
  (blygger-studio 0.83 `settings.tsx:408-455`). Each shows only on a blyg
  that reports it. `crates/blyg-app/src/reading/site_settings.rs`.
- **Help › Error Log…** The errors Burrow showed since it started, newest
  first, as the studio's device error log keeps them (blygger-studio 0.83
  `settings.tsx:1215-1294`, `error-log.ts`): the sync's (a core error, a
  sync that stops, a failing blyg, a refused sign-in) and every message that
  said something couldn't be done, with the config file's problems as they
  stand. The same failure within a minute is counted once; the latest 100
  are kept, in memory only. **Copy diagnostics** copies it with Burrow's
  version and system for a bug report; **Clear error log** empties it. A
  token, password or key and the home folder in a path are hidden before
  anything is kept. `crates/blyg-app/src/app/error_log.rs`.
- **Agentic feed: Open as a Thread.** When your blyg also wrote an edition
  as a private draft thread, the masthead offers **Open as a Thread**,
  which opens that draft in Posts, as the studio does
  (blygger-studio 0.83 `agentic.tsx:301-306`).
  `crates/blyg-app/src/reading/agentic.rs`.
- **Search: `is:public`, `is:withdrawn` and `is:changed`.** The studio's
  Writing filters (public, withdrawn, unpublished changes;
  `authoring.tsx:1091-1118`) are operators in the omnibar, beside
  `is:draft`. `crates/blyg-core/src/loose.rs`.
- **Tour: the studio's words.** A step in the Workspace tour, where What's
  new starts, names the renamed menu items (Resync All Feeds, Discard
  Draft…, Add to Hopper…, Address Book…, Log Out…) and Copy + Link, and
  opens the command palette, which still finds each command by its old
  name (`crates/blyg-app/src/onboarding/steps.rs`).
- **Web app: the studio's reading screens.** ⚙ Blyg has rows for
  **Catch up** (under a post that draws on another, the conversation it
  carries, oldest first, each card only that post's own words, with
  Whole conversation and the blyg's Summarize where it offers one; laid
  out by the desktop's own model, `blyg_core::catchup`), **Signals** (More
  like this, Less like this and Activity, with the studio's counts and
  Load more), the **Address book** (list, add, and remove after asking;
  the `@` list reads the same book), **Dictionary** (Settings, at the
  dictionary) and **Count as read** (the studio's "Count an entry as
  read", which the web reader now follows: under "Only when I mark it"
  opening a post leaves it unread). On Responses each post chooses Show,
  Hide or Site default for its page, and its link notices are listed apart
  under **Linked from**. The Agentic feed screen has the feed's prompt
  (`crates/blyg-web/src/parity/`, `crates/blyg-web/www/catch-up.js`,
  `signals.js`, `address-book.js`, `count-read.js`, `responses.js`).
- **Web app: your blyg's settings, as the studio has them.** ⚙ Settings now
  follows the studio's Settings page, section by section and in its order
  (General, Feed, Appearance, Links, AI, Housekeeping, Network,
  Extensions), and sets what it sets: Mode (Publish or Notebook), the
  dictionary (your words added or removed, an installed set looked at or
  removed after asking; saved at once), update alerts and the release
  feed, video clips (largest clip up to your blyg's ceiling, most clips),
  the home page's order, the front page and the address of your latest
  posts, the public theme and typeface, the main menu (where it sits, its
  threads in order, your links and the standard links), a model for each
  AI function with the TK house style, drafted change notes and the
  summaries' instructions, Webmentions, collection feeds, and the studio's
  extensions on or off. Each card shows only where your blyg reports its
  settings, and a save sends only what changed
  (`crates/blyg-web/src/web_settings.rs`). Not here: the studio's own
  palette, the custom-theme editor (a custom theme your blyg has can be
  chosen), and AI provider keys, which no API sets.
- **Web app: attach image or video.** The web composer uploads MP4 and
  WebM clips, as the studio's "attach image or video" does: 🖼 Attach in
  the action row (⋯ Post › Attach image or video… and the editor bar's 🖼
  on a phone), or paste or drop a clip. It's checked before anything is
  sent, by the desktop's rule (type by its bytes, clips on, its size under
  the blyg's `videoClipMb`), and refused in the studio's words when it
  doesn't fit. The browser picks a poster from inside the clip as the
  studio does, and the clip lands in the text as `![](url)`
  (`crates/blyg-web/src/web_clips.rs`, `crates/blyg-web/www/clip-poster.js`,
  `video_clips::check_head`).
- **Writing: the web studio's writing commands, in Burrow's menus.** Post ›
  **Copy + Link** copies a published post's text as plain text, a blank
  line, then its permalink (studio 0.83's "copy + link"; the text rules are
  `blyg_render::share_text`, a port of the studio's `plain-text.ts`). Post ›
  **Copy [[id]]** copies `[[id | label]]` for your published post or a post
  you're reading. Post › **Clear Reply** makes a reply stop replying (the
  studio's "clear stub", `PATCH /api/items/:id {stubOf: null}`,
  `Backend::clear_stub`); its text stays. Post › **Mark Selection as
  Generated** wraps the selection as `[TK]impyrt=…[/TK]`, asking first when
  it holds a gap. Edit › **Link from Clipboard** links the copied address
  over the selection with its trackers stripped (`blyg_core::links::clip`,
  the studio's `links.ts`, shared with the web app). Edit › **Attach Image
  or Video…** picks a file for the drop and paste upload, and names a file
  the blyg can't take in the studio's words. None has a key, as in the
  studio; all are in the command palette. `crates/blyg-app/src/app/`
  (`copy_text.rs`, `clip_link.rs`, `stub_clear.rs`, `mark_generated.rs`,
  `attach.rs`).

### Changed
- **Labels: Burrow uses Blygger Studio 0.83's words for the acts both
  name.** Blyg › Feeds › Check All Feeds Now is **Resync All Feeds** (a
  subscription's Check Now is **Resync**); Post › Put in Hopper… is **Add
  to Hopper…**; Delete Draft… is **Discard Draft…** (beside Discard
  Changes…, as the studio pairs them; its sheet asks "Discard this
  draft?"); Open on the Web is **Open Public Permalink**; Copy Link is
  **Copy URL**; Blyg › Contacts… is **Address Book…** and Add Author to
  Contacts… is **Add Author to Address Book…**; Blyg › Disconnect… and the
  switcher's Sign out… are **Log Out…** (it still forgets the token on
  this computer and can delete the local copy); Responses' Received / Sent
  are **Inbound / Outbound**; the publish sheet's version note is an
  **edit note**; Client access lists **Authorizations**, with **Create a
  Manual Token…** and "Revoke all client access?". Only labels changed:
  every action keeps its name, so a keybinding config that names one still
  works, and the command palette finds the renamed commands by their old
  names too (a subscription's Resync is on its menu, not a palette command).
  `crates/blyg-app/src/menu_bar.rs`, `keymap.rs`, `palette.rs`,
  `studio_words_tests.rs`.
- **Toolbar: the Discard Draft button says Discard,** and its tooltip
  "Discard draft or scratch note…", as Post › Discard Draft… does
  (`crates/blyg-app/src/keymap.rs`, `toolbar.rs`).
- **Error log: a failed message is kept as it is shown,** where every
  toast is shown (`show_toast_with`), not when the window draws it, so one
  replaced by the next before the window drew it is kept too
  (`crates/blyg-app/src/app/error_log.rs`, `chrome.rs`).
- **Web app: the studio's words.** The web app now names things as
  blygger-studio 0.83 does, in its own sentence case: ⚙ Blyg › Mentions
  is **Responses** (as on the desktop), with **Inbound** and **Outbound**
  where it said "Responses to your posts" and "What you sent"; Reading's
  Mentions source keeps its name. Access tokens is **Client access**
  (its list is Authorizations, and "Make a token" is **Create a manual
  token**); Read again is **Resync** and Check all now **Resync all
  feeds**; the hopper button is **Create hopper**, and ⊕ Hopper / "Put it
  in a hopper" is **Add to hopper…**; [[ Copy link, which copies the
  post's `[[id | label]]`, is **Copy [[id]]**; Delete draft is **Discard
  draft…**, asked as "Discard this draft? It was never published." with a
  **Discard draft** button (Discard changes' button now says **Discard
  changes**); the Changes filter is **Unpublished changes**; and the
  publish note is the **edit note** ("What changed? (optional edit
  note)"). Reply, Saved, Agentic feed and "post" stay Burrow's words
  (`crates/blyg-web/www/`, `crates/blyg-web/src/web_labels_tests.rs`).

### Fixed

What 0.38.0's user test found, before release.

**Desktop: setup and settings**
- **The setup walk and Site Settings no longer undo changes made
  elsewhere.** Skip, Save and finish, and Site Settings' Save wrote back
  every setting as they read it when they opened, so a title, a bio or a
  Mode changed meanwhile (in the studio on another device, or in Site
  Settings during the walk) was put back. Each now writes only what it
  changed, as the studio's walk does (`setup`, `setupSeenVersion` and the
  keys you changed; `setup.tsx:139-163`). A settings write names only the
  keys it sets, links included (`Settings::changes_from`,
  `crates/blyg-core/src/model.rs`, `setup_walk.rs`, `site_settings.rs`).
- **A `mailto:` link about you can be saved.** Links take the schemes the
  studio follows, `http:`, `https:` and `mailto:` (blygger-studio
  `src/util.ts:102`); a `mailto:` link used to stop every settings save, on
  the desktop and on the web (`crates/blyg-app/src/reading/vm.rs`).
- **The setup walk from the keyboard.** Tab reaches every control in the
  order it reads: the steps, the fields, each radio group (its arrows
  choose), the checkboxes, Keep it, Back, Next or Finish, and Skip; space
  presses one, and Return is Next (Finish on Review). A step's change puts
  the keys on its first control. Site Settings' Mode and Writing radios,
  checkboxes and Save are Tab stops too (`crates/blyg-app/src/sheet/stops.rs`).
- **Tab leaves the links field** in the walk and in Site Settings, instead
  of typing spaces.
- **Esc asks before the walk throws away what you changed** ("Discard your
  changes?": Return discards, esc goes back to the walk).
- **Walk through everything keeps what you chose and typed.**
- **A save that fails is said at once,** as a failed message is, and links
  that don't read take the walk back to the You step, with the field's
  keys.
- **The walk's offer comes back** at the next sync when another message took
  its place, until you open the walk or dismiss the offer, as the studio's
  banner stays.
- **Screen readers:** the step list says which step is current, a radio's
  hint is read as its description, and the walk's Mode asks Site Settings'
  question, "When you add a version of a post that has never been public,
  it is".

**Desktop: other**
- **Help › Error Log…: keys, export and what it hides.** Copy diagnostics,
  Export Error Log… and Clear error log are Tab stops (⏎ or space presses
  them). **Export Error Log…** saves the copy's text to a file through the
  save panel, as the studio's "export error log" does (`settings.tsx:1290`).
  The log now also hides credentials written as JSON (`"token":"…"`, any
  `…_token`, `…key`, `secret`, `password`), an `Authorization` header's,
  `name: value` and `name = value`, Bearer or Token after any whitespace,
  `x-api-key` and session cookies; a home folder ends at the next
  separator, so `/Users/x Y/z` is `~/z`; and an attach refusal is kept
  as "The file …", since the sheet promises none of your text
  (`crates/blyg-app/src/app/error_log.rs`).
- **Blyg › Address Book…: Tab reaches every button.** + Add contact and each
  contact's Edit, Check page and Remove are Tab stops inside the sheet; the
  search field says "Search the address book" (`crates/blyg-app/src/contacts/`).
- **Copy + Link and Copy [[id]].** Copy + Link on someone else's post says
  it is for your own published posts; Copy [[id]] on your post with
  unpublished changes takes its label from the published words, read from
  the blyg, not the editor's (`crates/blyg-app/src/app/copy_text.rs`).
- **Mark Selection as Generated** says "Marked as generated" (a polite
  message), and refuses a selection of only spaces with a reason, where the
  studio would mark it (`crates/blyg-app/src/app/mark_generated.rs`).
- **Reading: ⋯ More has the studio's entry commands.** Copy [[id]], Copy
  URL and Add Author to Address Book… (`reading.tsx:674, 680, 717`); the
  chips say **Open Public Permalink** and **Add to Hopper…**
  (`crates/blyg-app/src/reading/`).
- **Resync is a blyg's only, and counts.** A feed's menu no longer offers
  Resync (the studio offers it on a blyg only, `reading.tsx:1645`); a blyg's
  says "Resynced … · N changed" when the blyg counts
  (`Backend::check_subscription` now answers the count;
  `crates/blyg-core/src/api/mod.rs`, `live.rs`, `crates/blyg-app/src/reading/sources.rs`).
- **Client Access…** shows the studio's visible **Authorizations** heading
  and a **Revoke All Client Access…** button beside Create a Manual Token…;
  ⇧⌫ still does the same (`crates/blyg-app/src/access.rs`).
- **File › Download Backup…** carries the studio's beta note: it may fail on
  a large blyg, and `npm run backup -- --base <your blyg>` from the
  deployment's checkout makes the same archive (`crates/blyg-app/src/app/backup.rs`).
- **Search: the studio's filter names.** `is:drafts`, `is:changes` and
  `is:unpublished` are synonyms of `is:draft` and `is:changed`
  (`crates/blyg-core/src/loose.rs`).
- **The command palette finds more old names:** mentions, received and
  inbound find Responses; new token, Client access; what's new, Release
  Notes; mode, notebook and picker typing, Site Settings…
  (`crates/blyg-app/src/palette.rs`). "Open as a thread" finds nothing:
  Open as a Thread is the Agentic masthead's link, not a command.
- **Words.** A draft that couldn't be discarded says "Couldn't discard the
  draft" (and offline, "Discard the draft again…"); the Withdraw tooltip on
  a draft says it is discarded instead; the tour and Connect say "Create a
  Manual Token…"; the guide's Copy URL, Open Public Permalink and Discard
  (keys, writing, links and sharing, getting started); and 0.38.0's notes
  list the walk's Others step and the names still under review.

**Web** (`crates/blyg-web/src/ut038_tests.rs`)
- **A failed Settings save is heard.** Its error line, and every other
  error line in the web app's sheets and screens, is an alert a screen
  reader says (a scan holds every one to it).
- **An iPhone's `.mov` uploads.** As the studio does (`clip-check.ts`), a
  QuickTime clip is checked for size, read whole and its boxes walked: H.264
  goes up as `.mp4`; HEVC is refused with the way out ("Record with Camera →
  Formats → Most Compatible"). `blyg_core::video_clips::quicktime`. `.mkv`
  and `.3gp` are refused, as the studio refuses them, instead of being sent
  renamed. A clip attached before the settings were read says "Settings are
  still loading", not that the blyg needs studio 0.81.
- **The Settings sheet keeps your edits and the focus.** A tap outside it
  or Esc asks "Discard your changes to these settings?" when anything
  changed; it and the reading screens keep Tab inside them (core.js
  `trapTab`, judged by `crates/blyg-web/oracles/trap.oracle.mjs`); the focus stays after a
  dictionary Add or Remove and on Count as read's and the Address book's
  buttons while they save; and what Responses or Count as read saved shows
  in the sheet (and what the sheet saved shows there).
- **Dictionary** is in ⚙ Blyg only when the blyg serves one, and opens with
  the focus on its card.
- **Signals' empty lists name 👍 and 👎** (More like this, Less like this),
  not trend arrows the web doesn't have; its tabs have a tab panel.
- **Spoken names are words.** Glyphs (🖼, ⊕, ❝, ↩ …) are hidden from screen
  readers on the web's buttons and the post's ⋯ menu (a scan holds them to
  it); Count as read is a named radio group; the dictionary's Show / Hide
  says whether it's open.
- **The studio's words:** the Agentic hint says Blyg › **Client access**; a
  card's hopper button says **Add to hopper…**; the hold-a-sentence menu's
  "[[ Link" is **Copy [[id]]** (it copies the post's `[[id]]`); the avatar
  buttons are **Upload avatar** and **Clear avatar**; and Download backup
  carries the studio's beta note.
- Not changed here: the desktop still refuses a `.mov`
  (`crates/blyg-app/src/app/attach.rs`). `blyg_core::video_clips::quicktime`
  is the rule it can use.

### Development
- **The version check reads comparisons under any names.**
  `version_gates.rs` now also finds a function that orders versions it
  parses on their dots (an `Ordering` from `split('.')` and `.parse`), and
  every function that calls one, whatever their parameters are called; it
  found `setup_walk`'s `compare`, `newest` and `whats_new`, which choose
  which settings the setup walk shows as new and gate no feature, and are
  on its reviewed list with that reason.

### Not verified
- **The user test's fixes on screen.** The error log's and address book's
  Tab stops and their focus rings, Export Error Log…'s save panel, the
  ⋯ More menu's new items and Client Access's new heading and button are
  tested in the app's headless window tests (the accessibility tree's
  focus, the test platform's save panel) only; none was looked at on screen
  (it was locked), with a screen reader, or on Windows. A blyg's Resync
  count is tested against the fake and the API's parsing, not a running
  studio.
- **Set Up Your Blyg… and Download Backup… on screen and against a running
  studio.** The walk, its offer and the backup item are tested in the app's
  window tests on sample data, and the web hub's backup row by its source
  and `api::backup_url`; none was looked at on screen (the screen was
  locked) or run against a real studio's `PATCH /api/settings` or
  `/studio/backup`. Windows is checked only by its wording pass.
- **Web app: the user-test fixes in a browser.** The `.mov` upload, the
  Settings sheet's ask, the Tab trap, the kept focus and the hidden glyphs
  are tested through the Rust models, source scans and the trap's oracle;
  none was tried in a browser or with VoiceOver (the screen was locked).
- **Web app: the reading screens in a browser.** Catch up, Signals, the
  Address book, Count as read, a post's Show / Hide / Site default and
  Linked from, and the Agentic prompt are tested through their Rust models
  against hand-written contract 7.10 answers, not yet on screen or against
  a running studio (the screen was locked when they were built).

## [0.37.0] - 2026-12-24

The look (HIG Phase 4): a grouped toolbar with Publish as its one prominent
action and no bar behind it, a glass-like material on floating chrome,
corners that come from the theme and nest, a layered app icon, light themes
that follow the system into a dark pair (two new night themes), a posts list
you can drag wider, and chevrons. Nothing in this release was looked at on a
screen (the screen was locked); see Not verified.

### Added
- **Themes follow the system's appearance: every light theme has a dark
  pair.** With `theme = cutaway` alone, Burrow is Cutaway while macOS (or
  Windows) is light and Fortress while it's dark; `theme-dark` still wins
  when set. The pairs: Paper and Ink, Mac Light and Mac Dark, Cutaway and
  Kumiko into Fortress, Shola into the new **Shola at night**, Konkan into
  the new **Konkan at night**, and the square themes Portolan, Aizome and
  Saltspace into Fortress, so their corners stay square at night. Your own
  theme can name one with `pair = <theme>`; without it, it stays as it is.
  In Settings, ☾ Dark's first choice now says which theme that is
  ("Cutaway's pair: Fortress"; "System: Ink" for System), and ☀ Light's note
  says how to keep a light theme at night: choose it under ☾ Dark (HIG plan
  03, M-F). A step in the Workspace tour, and in what's new for 0.37.0, says
  so too.
- **Tour: the toolbar's new shape.** A step in the Publishing and
  versions tour, and what's new for 0.37.0, points at the three groups and
  the prominent Publish (⌘⏎).

### Changed
- **Toolbar: three groups, one prominent action, and no bar behind the
  row.** The title bar is macOS 27's unified toolbar height, 52 pt, with
  the traffic lights on its centre line (they sat at (12, 11) in a 34 pt
  bar). The toolbar's items, now 28 pt, lie in three groups, each on a
  ground of its own (a capsule in the round themes): the views (Write,
  Preview, Full editor); what you do to a post (New, Make draft, Generate,
  Discard, Delete or Withdraw, Quick capture); and Search, a new button
  for the omnibar (⌘L; on Reading it searches Reading, as ⌘F does there),
  Versions and Publish. Publish is the one prominent action: its ground is
  your accent colour, its label and symbol white or black, with a hover
  ground of its own. Screen readers hear each group by name (Views; Post;
  Search and Publish), Search as "Search posts" or "Search reading", and
  Quick capture by that name; under a sheet, Search says to close it
  first. The row drops its labels before it hides the title and the blyg
  switcher, so widening the window never hides them. The row itself has no fill, hairline or band any more: the title,
  the blyg switcher and the view tabs lie on the window's own colour, and
  the posts list (while it is scrolled) and the editor end the chrome above
  them with a short fade of their own ground, one height in both, instead of
  a line. `show-buttons = false` still gives the window with no toolbar
  (HIG plan 03, L-B; `crates/blyg-app/src/toolbar.rs`,
  `crates/blyg-app/src/app/scroll_edge.rs`).
- **Toolbar: Publish is the last tool to fold.** In a narrow window the
  tools the row has no room for go into » from the end, but Publish, the
  one prominent action, stays in the row as long as any tool does.
- **Windows: a lower toolbar row.** Under the system's caption the row is
  44 pt, its groups with 4 pt above and below, instead of the Mac's 52 pt
  unified-toolbar height.
- **Floating chrome: a glass-like material.** The toolbar's groups, sheets
  and floating cards, menus and popups (the hover card and the writing
  popups too), toasts and the quick-capture panel lie on one material: their
  old ground, a little see-through, with a 1 pt highlight along the top edge
  and a soft shadow close under it. Nothing is blurred (GPUI can't blur
  what's behind an element), so each is only as see-through as lets its
  text read over black and over white, whatever is under it: at most 15%,
  and none at all in a theme whose secondary text is already at the
  contrast floor. Content never takes it: the posts list's rows, the
  editor, the reader, the stream, quote boxes and the theme's ornaments
  stay solid. Under Reduce Transparency (Transparency effects off on
  Windows) the material is its colour made solid, the highlight kept;
  under Increase Contrast it is solid with an edge at 3:1 from it and the
  page; in a window behind another it is solid and flat, with no highlight
  or shadow (HIG plan 03, L-C; `crates/blyg-app/src/theme_ext.rs`,
  `docs/THEMES.md`).
- **Corners: every corner comes from the theme, and a nested one is
  concentric with what holds it.** A theme's `radius`, `sheet.radius`,
  `toast.radius` and `chip.radius` now derive every corner Burrow draws
  (`docs/THEMES.md`, "Corners"); about 240 hard-coded ones are gone. Square
  themes stay square throughout: portolan's buttons, badges, chips, menus
  and boxes lose the 4–6 pt corners they kept before (only dots and avatars
  stay round in every theme), and fortress's,
  saltspace's, kumiko's and aizome's shrink to their theme's own. In the
  round themes, title-bar buttons become capsules, as macOS 26 and 27 draw
  toolbar items; a title-bar menu's rows, the command palette's field and
  rows, and the capture panel's chips and buttons are their container's
  corner less the inset between them (the palette's rows go nearly square
  in the plain look, 2 pt). Tooltips take 6 pt (was 5), and boxes that were
  3 pt take 4 (HIG plan 03, L-A).
- **App icon: a layered Icon Composer icon.** `packaging/Burrow.icon` holds
  the mark as full-bleed, unmasked layers (the paper, the "b", the accent dot)
  with dark and tinted looks, so macOS 26 and later draw it with their own
  shape, highlights and appearances instead of in a grey squircle.
  `scripts/bundle.sh` compiles it with `actool` (Xcode 26 or later) into
  `Assets.car` plus an `.icns`, through `scripts/app-icon.sh`; without that
  Xcode it ships the flat `packaging/Burrow.icns` as before and says so. The
  artwork is still the placeholder mark, re-layered; `scripts/make-icon.sh`
  now draws the flat tile (`packaging/icon.svg`) from the layers. HIG plan
  03:L-D.
- **Posts: the list is as wide as you drag it.** The line between the posts
  list and the editor drags, between a minimum that grows with the text
  size and a share of the window that leaves the editor (or the preview)
  its own; a double-click puts the usual width back, and the width is kept
  across launches (`state.json`'s `list_width`). **View › Wider List** and
  **Narrower List** move it a step from the keyboard (no keys of their
  own). Screen readers see it as the "Resize the posts list" splitter, with
  its width in points; once focused, ← and → move it, esc hands the keys
  back, and its press puts the usual width back and says "Width reset"
  (`crates/blyg-app/src/app/list_width.rs`, HIG 03:L-F).
- **Icons: disclosures draw a chevron, and New is Compose.** The sources
  pane's folders, the blyg switcher, the View menu button, Stale Refs' runs
  and the checkpoint sheet's Details draw Lucide's chevron instead of a
  text triangle (▸ ▾ ▿), and a scan keeps text triangles out of
  disclosures. The toolbar's New post button draws the HIG's Compose
  metaphor (a pencil over a square) instead of a plus (HIG 03:L-E).
- **Themes: the title-bar band is retired.** Cutaway's meadow, Kumiko's
  lattice, Aizome's indigo, Saltspace's horizon and the other bands behind
  the title bar are gone with the bar's ground; the groups take the theme's
  `color-bar`. A theme file that still sets `titlebar.band` loads without a
  word, the line ignored (`docs/THEMES.md`).

### Not verified
- **The posts list's divider and the chevrons, on screen.** Checked by
  tests in a headless window only: not looked at on a screen, with
  VoiceOver or Narrator, or on Windows.
- **The floating material, Publish folding last and Windows' 44 pt row,
  on screen.** Checked by tests only (rule 7's composites over black and
  white for every built-in theme, Reduce Transparency, Increase Contrast,
  inactive windows, a scan keeping the material out of content, the
  title-row and fold tests): nobody has looked at the material over the
  posts list, the editor or the desktop, under either setting, with
  VoiceOver or Narrator, or on Windows.
- **The grouped toolbar, the prominent Publish and the scroll edges, on
  screen.** Checked by tests in a headless window and by the contrast,
  hit-target, text-scale, concentric and tour oracles only: nobody has
  looked at them on a screen, under Increase Contrast or Reduce
  Transparency, with VoiceOver or Narrator, or on Windows, where the row
  lies under the system's caption.
- **The night themes, the pairs and the app icon, on screen.** Shola at
  night and Konkan at night pass the contrast, material, Increase Contrast
  and inactive-window laws for every built-in, and the icon compiles with
  `actool` in a bundle; nobody has looked at either night theme, a switch
  of the system's appearance, or the icon in the Dock or Finder.

### Development
- **Checks: no built-in theme sets a retired key.** The toolbar retired
  `titlebar.band`, but seven built-ins still set it and were read past
  quietly; they no longer do, and a test fails on a built-in that sets
  any key in `RETIRED_THEME_KEYS`. User themes that set it still load.

## [0.36.1] - 2026-12-24

Verification tooling after 0.36.0: a blocking check on the release-profile test build, Settings'
scenes shot in the Settings window, and the removed bold-key hint's state flag gone. Nothing
changes in the app; nothing was checked on screen (the screen was locked).

### Removed
- **State: the Windows bold-key hint's flag.** 0.36.0 removed the hint;
  `state.json`'s `bold_key_hint_shown` went with it now. A state file that
  holds it still loads (unknown fields are skipped), and the next save
  leaves it out.

### Development
- **Checks: the release-profile test build has no warnings.** The timing
  job builds the tests in release, where `debug_assertions` is off, and
  eleven helpers only debug-only tests use (in `a11y_tests.rs`,
  `reading/ax_sent.rs` and `lineage_strip.rs`) were dead code there. Each is
  now gated as its users are, and `scripts/check.sh clippy-release` (clippy
  with `-D warnings` in the release profile, in the default run and in CI's
  blocking `clippy-release` job) fails on a new one, where the non-blocking
  timing job's log was the only place it showed.
- **Demo scenes: a scene that opens Settings is shot in the Settings
  window.** Since 0.36.0 Settings is a window of its own, but the scenes
  that open it still sized the main window behind it, a `BLYGGER_SNAPSHOT`
  frame saved the main window, and the redraws a window nobody brought
  forward needs went to the main window. `demo::scene_window` now picks the
  Settings window when a scene leaves it open, for the snapshot (one
  `snapshot_later`, the tour's copy gone), the redraws and
  the draw before a scene scrolls the page; `BLYGGER_SNAPSHOT_WIDTH` sizes only the
  main window, since Settings keeps its own size.
  `scripts/verify/burrow-verify.sh shot` already captured every window the
  app owns, so its runs of these scenes had both; its selftest now holds
  that (`the_verify_script_shoots_every_window_the_app_owns`), and the
  feature map's Settings page says which is which.

## [0.36.0] - 2026-12-24

Apple HIG Phase 3 and parity with studio 0.83 (contract 7.10.0). Burrow's menus and keys now
match a Mac app's, with find and replace, undo for commands, Settings in its own window and
restoration at relaunch. It adds `blygger://` links, Share, Print and opt-in notifications.
Generated text names its sources in the `impyrt` form, and video clips are supported. Nothing
was checked on screen: the screen was locked for the whole cycle (see Not verified).

### Added
- **Find in a post.** ⌘F (Edit › Find › Find…) opens a find bar over the
  post: every match is marked, ⏎ or ⌘G goes to the next, ⇧⏎ or ⇧⌘G to the
  one before, esc closes it with the match selected. ⌘E uses the selection
  for Find, ⌘J jumps back to the caret, and ⌘G and ⇧⌘G find the next and
  previous match with the bar closed too; AI's Generate and Shorten moved to
  ⌃⌘G and ⌃⇧⌘G (`app/find.rs`).
- **Edit and Help menus complete.** Paste and Match Style (⌥⇧⌘V, Ctrl+Shift+V
  on Windows) pastes the text alone; Delete; Spelling and Grammar › Check
  Document Now (⌘;) goes to the next misspelled word with its suggestions.
  ⌘. cancels a sheet as esc does. Help has Burrow Help (⌘?, F1 on Windows),
  Keyboard Shortcuts, Release Notes, the tutorial and Report an Issue…, each
  opening the documentation site or GitHub (`app/edit.rs`, `menu_bar.rs`).
- **Settings: a window of its own.** ⌘, (Ctrl+, on Windows) opens **Burrow
  Settings** beside the main window instead of a page over it, with the same
  rows. It can't be minimised or zoomed, a second ⌘, brings it forward, esc
  or ⌘W closes it, and it reopens where you left it, after a relaunch too
  (unless a size was being tried or the interface size changed). It grows
  wider with the interface's text. Settings › Help's tour and
  onboarding buttons leave it for the main window
  (`crates/blyg-app/src/app/settings_window.rs`, HIG plan 02:T10).
- **Undo for commands: Edit › Undo and Redo.** ⌘Z takes back the last read
  mark (one post's or Mark All Read's), Save to or Remove from Saved, Put in
  or Take out of Hopper, and Add to or Remove from the Tray; ⇧⌘Z (Ctrl+Y on
  Windows) does it again. The menu names the command (*Undo Mark All Read*),
  and undo scrolls to what it restored and marks it for a moment (with no
  motion under Reduce Motion); its toast says *Undone: Mark All Read* and
  how to redo it. A text field keeps its own ⌘Z
  (`crates/blyg-app/src/app/undo.rs`, HIG plan 02:T11).
- **Mark All Read no longer asks first.** ⇧R and every Mark All Read mark
  at once (the menus drop the "…"), and the toast says ⌘Z undoes it.
- **A relaunch reopens where you were.** The screen, the post open in the
  editor, the reading source and the reading post open in it, and the row at
  the top of the posts and reading lists come back on the same blyg. A
  source since removed reopens as the Feed, and a reading post you'd marked
  unread is chosen in the list, not opened (opening would mark it read)
  (`crates/blyg-app/src/app/restore.rs`, HIG plan 02:T9; kept in
  `state.json`).
- **`blygger://` links.** Another app, a bookmarklet or a Shortcut opens
  Burrow at a place: `blygger://capture?text=…&url=…&title=…` opens quick
  capture holding the text as a quote, `blygger://new` a new post,
  `blygger://open/<id>` your post, `blygger://reading` Reading. A link only
  opens something; nothing is saved or sent until you do it. The docs have a
  Safari bookmarklet and a Shortcuts recipe (`deeplink.rs`,
  `site/src/links-and-sharing.md`).
- **Share… and Print….** Post › Share… hands a published post's address and
  title to the system's share sheet, opened at the window's centre, and a
  reading post's right-click menu has it too, for the post's page. On a
  draft or a private post it says there's nothing to share. File › Print…
  (⌘P) prints the preview, and says to show the preview first while there
  is none; the command palette dims both with the same reasons. Share… is
  macOS's alone: Windows has no share sheet yet, and Post › Copy Link does
  what it would (`share.rs`, `app/system_entry.rs`).
- **Notifications, if you want them.** Settings › Notifications turns on a
  notification when someone responds to one of your published posts, or a
  regenerated agentic edition is ready, only while Burrow is in the
  background (`notifications = true` in the config file). macOS asks for
  permission when you turn it on, not at launch, and Settings says so; if
  it's refused, the setting goes back off and Settings says to allow Burrow
  in System Settings › Notifications. On Windows nothing is shown yet, and
  Settings says that too.
  One notification per post; clicking it opens the post; the Dock icon counts
  the posts with unread responses (`notify_sink.rs`, `blyg_core::notify`).
- **Studio 0.83 parity: generated text names its sources.** Text Burrow's
  own AI writes is saved in the `impyrt` form, naming the model and the
  posts and pages it came from, so a contract 7 blyg (which takes no
  provenance from an app) discloses it and, from studio 0.83, records the
  sources (`blyg_core::impyrt`). Proofread's fixes are disclosed too, and
  a reply names the post it answers. A name the blyg couldn't resolve is a
  quiet note in the status bar, never a refusal. Older blygs keep working.
- **Video clips (studio 0.81-0.82).** MP4 and WebM clips upload from the
  composer with the JPEG beside them as a poster, checked against the
  blyg's limits first. Settings › VIDEO CLIPS sets the largest clip and how
  many the blyg holds, and shows its ceiling. The reader and preview show a
  poster and "Video" that open the clip; the web app plays it. blyg-render
  draws clips as studio 0.83 does (parity 355/355).
- **"More like this" / "Less like this"** name the thumbs, as in studio 0.81.
- **Posts are dated from their first publish** (studio 0.82.3): a pull now
  takes the blyg's `created`, so a draft started long ago shows and sorts by
  when it was published.

### Changed
- **Menus and keys: the Mac's standard ones.** The menu bar is in the HIG's
  order: Burrow, File, Edit, Format, View, Blyg, Post, Window, Help. File has
  New Post, Quick Capture, Open… (⌘O, any address), the OPML import and
  export, and Close Window; Format is its own menu; Connect and Disconnect
  are in Blyg, and Blyg and Post group their items in submenus (Feeds,
  Subscribe, Agentic Feed, Upkeep, Tangle). On Windows the Menu button has
  its own tree: File holds Settings, Check for Updates, the config file and
  Exit, and Help ends with About Burrow (`menu_bar.rs`).
- **Keys that moved (macOS).** ⌘B and ⌘I are bold and italic; Saved is
  ⌃⌘B, the profile ⌃⌘I, the preview ⌃⌘E, fragment or thread ⌃⌘T, lineage
  ⌃⌘J, Open on the Web ⌃⌘O, Subscriptions ⌃⇧⌘S, focus mode ⇧⌘F, and Open…
  is ⌘O (was ⇧⌘O). ⌥⌘F goes to the search, as ⌘L does. On Windows bold and
  italic are Ctrl+B and Ctrl+I, Saved Alt+B, the profile Alt+I, Open Ctrl+O
  and Open on the Web Ctrl+Shift+O; the one-time "Bold is Alt+B" hint is
  gone (`keymap.rs`).
- **Menus show their toggles' state.** Formatting Buttons, Thread, Preview,
  Focus, Quiet Writing, Notes, Nearby Thoughts, the Sources Pane and Browsing
  History have a check mark when on; Save to Saved / Remove from Saved and
  Show / Hide Browser Pane say what choosing them does. Windows' Menu panel
  draws the check marks too (`menu_bar::Toggles`, `windows_menu.rs`).
- **More like this and Less like this.** The Reader's Thumbed and Thumbed
  down feeds are named as the studio names the signal, with empty states in
  words; their kept names (`smart:thumbed`, `smart:disliked`) are unchanged
  (`reading/sources_vm.rs`).
- **The tour and what's new for 0.36.0.** New steps for the find bar (⌘F),
  the keys that moved (with Help › Keyboard Shortcuts), ⌘Z after Mark All
  Read, and Settings in its own window; the end cards point at Help › Burrow
  Tutorial (`onboarding/steps.rs`, `onboarding/whats_new.rs`).

### Fixed
- **Copy Link in Reading** copies the post's page, made absolute against its
  blyg (it copied nothing for a page given relative to the blyg)
  (`upkeep/mod.rs`).
- **Find and Replace in a post.** Edit › Find › Find and Replace… opens the
  find bar with a replace field: Replace puts the text over the match and
  goes to the next, Replace All changes every match as one undo step. ⇥
  goes round the fields and the bar's buttons, esc closes it. ⌘F keeps
  what you typed unless you selected something since. Windows: Ctrl+H; the
  Mac has no free key for it, so it's in the menu (`app/find.rs`).
- **⌘G with the find bar closed says when there's nothing further.** "No
  more matches", or that it went round to the first; and ⌘G inside a
  `[TK]` with nothing to find says once that Generate is now ⌃⌘G.
- **Settings by keyboard.** ⇥ and ⇧⇥ go through every control of Settings
  in the order drawn, each scrolled into view with a ring; ⏎ or space
  presses it. The appearance rows keep their arrow keys. One esc closes
  Settings, unless a look is being tried (`settings_walk.rs`).
- **Writer: the AI disclosure reads quietly.** `[TK]impyrt …[=]` and
  `[/TK]` are drawn faded in the editor (they stay in the text, as the blyg
  needs them), and proofread fixes a few characters apart on a line are
  one disclosed scope, not one per word.
- **Proofread applies only what you saw and kept.** Every fix is listed
  (the list scrolls), each kept to start with: ↑/↓ move, space or a click
  keeps or skips one, ⏎ applies the kept ones. It used to show twelve and
  apply them all.
- **Shorten on a short post** says it's already within 1000 characters,
  instead of asking the model for a rewrite no shorter.

### Security
- **ammonia 4.2.7** (RUSTSEC-2026-0716: a `set` tag's `href` inside MathML
  could carry a `javascript:` link). Burrow's sanitizer allows neither tag,
  so it wasn't open to it; the update keeps `cargo deny` clean.

### Not verified
- **Settings window, undo and restoration on screen.** Checked by the test
  suite only (the screen was locked): the Settings window's look, its
  dimmed minimise and zoom buttons, its width following the interface size,
  the tour's Quiet writing and Interface size steps beside it (the tour's
  card stays in the main window, with no ring around Settings' row), the
  undo mark's look, and all of it on Windows. Moving folders and
  subscriptions, drag-moves, and Delete Draft aren't undoable yet; Delete
  Hopper still asks first.
- **Links, Share, Print and notifications on screen.** The share sheet (and
  where it opens), the print panel, the permission prompt and what a refusal
  does, a posted notification, the Dock badge
  and a `blygger://` link from Safari weren't seen running: the screen was
  locked, and Info.plist features need a bundled app. Windows has none of
  them yet: no scheme registration or hand-off to a running Burrow (04:T3w),
  no share UI (no Share… there: Copy Link instead, 04:T4w), no toasts or taskbar badge
  (04:T5w); Ctrl+P prints through WebView2's own dialog, untried.
- **On screen, on Windows and with VoiceOver: the find bar's Replace row,
  Settings' keyboard walk and its ring, the faded impyrt markers and the
  proofread list.** Checked by tests only; the screen was locked, so no
  verification shots were taken, and the Windows keys (Ctrl+H) were checked
  in the keymap tables, not on Windows.

## [0.35.0] - 2026-12-15

This release lets you make all of Burrow's text larger, opens the app to
screen readers, moves the keyboard between its panes with ⇥, and follows your
system's display settings and accent colour. On a Mac, its menus, keys and
window are closer to other apps', and three keys moved: the command palette is
⌃⌘P, Publish Trail is ⇧⌘T and Clip Page is ⌃⌘K. VoiceOver can't read embedded
web pages yet, and writing with a screen reader hasn't been tried.

### Added
- **Interface size.** Settings (⌘,) › Interface size makes the interface's
  text larger, from 100% to 200%: the toolbar, lists, sheets and Settings, in
  every window at once. The arrow keys try a size on the whole window before
  you keep it. In the config file it is `ui-text-size`. ⌘+, ⌘− and ⌘0 still
  change the size of the posts you write and read, which Settings now calls
  Writing size.
- **Accessibility: the whole app is exposed to screen readers.** Every
  button, row, tab and field in the main window, its sheets and popovers,
  Settings, the reading screens, the palette, the drawers, profiles,
  contacts and onboarding has a name and a role that VoiceOver, Voice
  Control and Full Keyboard Access (and Narrator on Windows) can read.
  - **The toolbar and the side tabs.** A toolbar button has its name even
    when only its icon shows, and a disabled one says why. The view buttons
    and the Notes and Nearby tabs say whether they are on, and the drawers'
    edges are splitters.
  - **Lists and trees.** Rows are named by their posts or blygs and say
    which is selected. Where the list itself holds the keyboard, the chosen
    row is the screen reader's focus. The sources pane is a tree whose
    folders say whether they are open; their triangles are now 20 pt to
    click.
  - **Sheets and choices.** Sheets and dialogs are named by their titles,
    and a confirm sheet carries its question. One choice among several is a
    group of radio buttons, and an on/off option is a checkbox or a switch.
    A sheet's key hints (`⏎ connect`, `esc cancel`) are buttons.
  - **Fields.** Every text field has a name. A key, token or password typed
    into one is never read out.
- **Accessibility: Tab moves between the panes.** Tab and Shift-Tab go
  round the panes and fields: on the Posts screen the omnibar, the Posts
  list (↑/↓ move the selection, Return opens the post, Esc goes back to
  the search field) and the editor; on
  the Reading screen the sources, the reading list, the open post and the
  compose box. The
  editor keeps Tab for a tab character, as before; Control-Tab and
  Control-Shift-Tab leave it (on Windows too). Settings, the contact form
  and a profile keep their own Tab, and a sheet or dialog keeps Tab inside
  itself. A pane that has the keyboard from Tab shows a ring in the accent
  colour (only after a key, not a click, and not while the window is in
  the background). A click in the empty margin of a sheet no longer stops
  Return and Esc working there, and Tab does nothing while a menu is
  open over the pane. Tabbing into the editor from a search that matches
  nothing starts a new post without creating it; typing creates it. When
  a pane with the keyboard is hidden (the sources pane, Full Editor, a
  narrow window), the keyboard moves to the search field, the editor or
  the reading screen instead of going dead. In the Reader, ← and → move the
  keyboard focus with the pane.
- **Themes: Mac Light and Mac Dark (`mac-light`, `mac-dark`), which look like
  one of the Mac's own apps.** System greys, the system's accent, SF Pro for
  the interface and New York for writing (Segoe UI and Georgia on Windows), and
  a selected row that is an inset rounded rectangle. To have them follow
  macOS, choose Mac Light under Settings › Theme › For: Light and Mac Dark
  under Dark, or write `theme = mac-light` and `theme-dark = mac-dark`. The
  defaults are still Paper and Ink.
- **Accessibility: announcements.** A screen reader now hears the results
  that matter without the focus moving there, once each and without being
  flooded. Toasts are said as they come; a failed publish is said at once,
  a published one when the screen reader is free. The sync state is said as it goes
  offline or fails and as it recovers, no longer at every change of the
  waiting count. An AI helper that writes at the caret says it's done. In
  the lists the keyboard drives from a field (Posts from the omnibar, the
  command palette, the mention popup, the link picker), ↑/↓ say the row
  reached ("Harbour notes, 3 of 20"), and typing says how many are left
  ("4 posts") once it pauses.
- **Accessibility: marks and small pictures say what they mean.** A screen
  reader now hears a row's state first, in its name: a reading row's
  "Unread", "Edited since you read it" or "Withdrawn", and a Posts row's
  "Saved", "Unpublished edits" or "Has a stale quote" (its published
  status is its description). It also hears the lineage glyph's counts by
  kind in words, the lineage line's glyph (in the line's name) and its
  columns, the lineage map's authors and relations and its "+N more", and
  the status bar's activity sparkline ("3 posts in the last 14 days, 1
  today"). Theme ornaments stay out of the tree. Focus mode's sync dot now
  has a shape for each state (filled, ringed dot, dashed ring, hollow ring,
  square), so it isn't colour alone, and is named by the sync state.
- **Accessibility: Burrow follows Reduce Transparency and Increase Contrast.**
  With macOS's Reduce Transparency on, or Windows' Transparency effects off,
  floating chrome (sheets, popovers, toasts, tooltips, chips, the capture
  panel and the toolbar's hover) is opaque; the veil behind a modal card
  stays a light dim. With macOS's Increase Contrast or Windows' high contrast
  on, every theme, your own included, draws small text at 7:1 or better
  (large or bold text at 4.5:1), lines and control edges at 3:1, a solid text
  selection, and no ornaments; the reader keeps a blyg's own stylesheet where
  it has one. With macOS's Differentiate Without Colour on, unread and edited
  marks in the Stream are told apart by shape. Burrow notices when a setting
  changes, without a restart.
- **Menus: the Mac's standard items.** The Burrow menu has Services, Hide
  Burrow (⌘H), Hide Others (⌥⌘H) and Show All. A File menu has Close Window
  (⌘W), which closes the main window (not while a sheet is up); the Dock
  icon opens it again. In quick capture ⌘W keeps the note, as esc does. View
  ends with Enter Full Screen (⌃⌘F), which reads Exit Full Screen while the
  window is full screen. A Window menu has Minimize (⌘M), Zoom and Bring All
  to Front, then the open windows; they're greyed out while About is in
  front. Windows keeps its own Menu, without them.
- **Dock menu.** Right-click Burrow in the Dock for New Post, Quick
  Capture, Reading and Check All Feeds Now. Each opens the main window if
  you closed it.
- **Window: Burrow reopens where you left it.** The main window's size and
  place, and the display it was on, are kept in `state.json`
  (`window_frame`) when it moves or resizes (once the drag stops) and when
  you quit, and the next launch opens it there, on the same display. On
  Windows a maximized window reopens maximized. A window whose display is
  no longer connected reopens on the main one, and one too big for its
  display shrinks to fit. Which screen and post the window shows still
  starts on Reading.
- **Themes: `row.selected = inset`** gives a theme of your own that row: a flat
  rounded rectangle in `color-sel`, in from the posts list's sides.
- **Tour: the interface's size.** "Larger text, all over" ends the Workspace
  tour and is what's new in 0.35.0. It names the Mac Light and Mac Dark themes.

### Changed
- **Keys: three commands leave keys Mac apps use for standard commands.**
  On a Mac the command palette is now ⌃⌘P (was ⇧⌘P, Page Setup's key), Blyg ›
  Publish Trail… is ⇧⌘T (was ⌥⌘T, Show/Hide Toolbar's) and Post › Clip
  Page to Draft is ⌃⌘K in the browser pane (was ⇧⌘C, Show Colors'). The
  menus, the tour and the docs show the new keys. Windows keeps Ctrl+Shift+P,
  Ctrl+Alt+T and Ctrl+Shift+C.
- **Themes: Paper and Ink take your system's accent colour.** Links, the
  caret, marks, selected text and the post you're reading follow the accent
  chosen in macOS's or Windows' settings, and change with it without a
  restart. On a Mac set to Multicolour, they keep Burrow's own red and coral.
  **On Windows, which has no such setting, Paper and Ink now take the Windows
  accent, which is blue unless you changed it**; to keep Burrow's red or
  coral, set `color-accent = #a4271b` or `#e0775a`. The woody and
  oceanic themes keep their own. The new `color-accent` config key
  decides for every theme: `system` makes any theme follow, and a colour
  (`color-accent = #a4271b`) wins over the system. A colour that wouldn't
  read is darkened or lightened just enough, with Increase Contrast and in
  windows behind others too. With a blue or grey accent, the unread and
  edited dots take shapes of their own, as they do under Differentiate
  Without Colour. See `docs/THEMES.md`.
- **The toolbar has a » menu.** Where the window has no room for every
  toolbar button, the last ones go into », each with its name, its key, a
  tick when it is on, and why it can't be used when it can't. If there is
  still no room, the four views fold into one button. At the usual text size
  you meet » only in a narrow window.
- **The interface makes room for larger text.** The bars, icons, avatars and
  one-line boxes grow with the words beside them. Above 100%, rows of buttons
  wrap, the compose bar's buttons go under its field, and in a narrow window
  the Blyg settings' sections go above the section. In Background, why a post
  is there gets a line of its own above the title. A hint with no room is left
  out whole.
- **Accessibility: secondary text reads in every built-in theme.** Dates,
  hints, counts and labels now reach 4.5:1 against their ground, as small
  text should. Paper's muted grey is a little darker and Ink's a little
  lighter: both are now the greys the reader already used. The woody and
  oceanic themes' muted greys move slightly, and the links in Cutaway,
  Aizome, Saltspace and Konkan are a shade deeper. Error text is a touch
  darker on the light themes and lighter on the dark ones.
- **Accessibility: warnings, errors and "Saved" read wherever they appear.**
  Warning, waiting, error and success text is darkened (or lightened) just
  enough to read on the page, in panels and on selected, hovered and chosen
  rows. The sync dot keeps its colour.
- **Accessibility: hovered and focused rows keep their text readable.**
  This covers Sources rows under the pointer or focused, menu rows, and the
  title bar's active buttons. Labels on a coloured title or status bar no
  longer fade below readable, and the "new" badge reads on its own wash.
  Placeholders in fields reach 4.5:1 too.
- **Your own themes are adjusted too.** In a theme of your own, secondary
  text, title-bar text and status-bar text are now adjusted to read, as
  links and error text already were.
- **Writing size goes to 38 px** (`font-size`), twice the usual 19. It
  stopped at 32. The search box grows with it: from 30 px its text was cut.
- **Interface: no text below 10 pt.** The smallest print is now at 10 pt: the Notes and Nearby tab labels on
  the right edge, the switcher's ▾, the sources sidebar's folder
  triangles and letter avatars, the Profile sheet's tags, the
  neighbourhood map's author line, and the captions in Settings' theme
  preview. Text drawn smaller than the font size (the switcher's avatar
  initial, the Saved mark in the posts list, quoted posts, the reading
  stream's and split view's post text, an excerpt's code line, the
  Settings preview) now stops at 10 pt at the smallest font sizes. The right-hand
  tab bar is 6 pt wider (40 pt) so "Nearby" still fits at the new size.
- **The window's title names what's open, not the app.** The Window menu,
  Mission Control and VoiceOver now call the main window by the post open
  in the editor (`Untitled` when it's empty), or, with nothing open, by
  your blyg's title (its address when it has none). On Reading it's the
  post being read, else "Reading"; the other screens say their name. On
  Windows the taskbar reads "<title> - Burrow".
- **Windows: a window behind another looks inactive.** When the main window,
  About or the capture panel isn't in front, it draws in a quieter version of
  its theme. The selected row and the sidebar's accent marks are greyed, with
  their lightness kept, and the title-bar ink is muted (Paper's title is
  already its muted grey and stays as it is). Links keep their colour.
  Bringing the window to the front restores its colours, and text still
  reads in every built-in theme and in themes of your own. With Increase
  Contrast on, the quieter version still meets its higher contrast.
- **Small controls are easier to hit.** Some eighty small buttons and links
  now take clicks over at least the macOS minimum of 20×20 points: the × that
  closes Nearby, the notes, a split or the browsing history, or drops a post
  from the tray or a trail; a post's author and date in the Stream, its
  lineage mark, "Read more", the status bar's words and notices, and others
  like them. Most look as they did. In Site, the arrows that order the
  threads are wider, so they sit 6 to 14 points further left and a thread's
  title has 16 points less room. A few rows and chips are a point or two
  taller or further apart: the lineage list under the editor, the link
  preview's buttons, and a blyg's author and client in Discover where they
  wrap.
- **Long lines may wrap at different places.** Text wraps by Unicode's
  line-breaking rules, which changes where URLs, paths, words joined by `-`
  or `/`, brackets and Chinese, Japanese and Korean text break.
- **In the Mac's Low Power Mode Burrow draws fewer frames a second.**
- **The menu shows Delete Draft's key as ⇧⌘⌫,** the key that runs it.
- **The web app** starts in the same Paper greys and error red.

### Fixed
- **Accessibility: the text of a post can be read in Reading.** A screen
  reader reached a post's title and buttons and none of its words. In the
  Stream each card now says its body in order: headings, text, list items,
  quotes, pictures by their description, and links. On macOS the Reader's
  post does too: it's a web view, which VoiceOver couldn't reach at all, so
  Burrow says it from the same page, changes with the post on screen, and
  scrolls the page when VoiceOver asks to see a part of it. A link pressed there goes
  where a click on it goes. Headings are exposed as headings on macOS, for
  the rotor. A closed `<details>` says its summary and opens from there,
  and a post of thousands of parts stops with "The rest isn't read here".
  A quote in the Stream is no longer a link with another link
  inside it, and is named by what it quotes.
- **A screen reader gets past the last row in view** in the Stream, the
  Reader's list, Posts and Catch up: scrolling to a row brings the next one
  in with it. They stopped at the window's edge. A post taller than the
  window shows its top, each of its texts scrolls itself into view, and a
  last stop, "End of the post", brings in the next post.
- **Accessibility: a control out of view can be reached and pressed.** When
  a screen reader asks for a control that is scrolled out of view, in
  Settings, a sheet, the Reader or a list inside a page, Burrow now scrolls
  to it, no further than it takes. A press on one scrolls to it first and
  then presses it; before, it could press whatever was drawn at that place
  instead. A control under a sheet isn't pressed through it. Buttons that
  can't be used now, and rows that do nothing when clicked, no longer offer
  a press. Nothing changes for the pointer or the keyboard. Text fields
  don't answer a request to scroll to them yet.
- **VoiceOver and Narrator: buttons say what they do, and which one they are.**
  Names no longer read out the symbols drawn on a button: "Kind: fragment",
  "Notes", "Add to trail", "Version 5, current". What you see is unchanged.
  Buttons repeated in a list say which row they belong to: "Pause Ada",
  "Unsubscribe from Ada", "Restore …", "Subscribe to …", "Read more: …". A
  post's lineage button says whose lineage it is and what it holds, instead of
  "Lineage" every time.
- **Accessibility: VoiceOver finds what's under the pointer.** On the Mac,
  anything that asks for the element at a point (VoiceOver's mouse tracking,
  Hover Text, Accessibility Inspector) got the whole window for everything
  Burrow draws itself: tabs, the toolbar, lists, fields and buttons. It now
  gets the element. Web pages and a post's text in the Reader already
  answered.
- **Reduce Motion: animations that slide, resize or repeat now fade or
  hold still.** With Reduce Motion on (System Settings › Accessibility ›
  Motion), the syncing dot, an AI job's dot
  and the tour's ring hold still instead of breathing; the status bar
  flashes its over-limit colour instead of shaking; toasts, quick capture,
  the Publish, Site, Reading and extension sheets, the reading slots and a
  profile fade in where they rest instead of sliding; the notes pane opens
  at its width and fades; and the browser pane's page appears at once. With
  it off, nothing changes. Windows' own setting isn't read yet.
- **An open post always has room to be read.** In a low window, what stands
  above and below a post in the Reader (its header, "Edited since you read",
  notes) scrolls instead of taking the whole pane, and Reply, Quote and the
  rest stay in view under it where there is room. Each post starts at its top. And a web view keeps to
  its pane: it was drawn across the status bar when it had no room, and over
  the browser pane's page in the tour.
- **An address or a title from elsewhere stays in its one link.** A quote's
  source line, a link captured from the omnibar, the browser's link for your
  notes, a mention and the web app's links take an address and a title from a
  feed, a page or another blyg. A space, a line break, `<`, `>`, a backslash,
  a backtick or a `$` in either could end the link early and leave the rest in
  your note as Markdown, a link of its own included. Those characters are now
  encoded or escaped, so the link goes where the address said and the title
  reads as written. A link you paste over your own words keeps your words'
  Markdown.
- **Capture in Burrow (macOS Services) keeps the sending app's address in
  its link too.** One with unusual characters (anything but plain
  printable ASCII, or a `<`, `>`, backtick or backslash) is left out, and the
  quote arrives alone.
- **A click on a link inside a quote in the Stream follows only the link.**
  It opened the quoted post as well.
- **Fonts: New York is New York (macOS).** Chosen in Settings, in the config
  or by a theme, it was drawn as Helvetica in the editor, the compose field and
  the lists; only the reader's page had it. `font-family-writing = New York`
  needs no change.
- **Publishing: ⏎ is the sheet's prominent choice**, and "Publish privately" a
  plain one. The keys do what they did.
- **Posts: the mark of unpublished edits shows in every theme.** It was 1.6:1
  in Konkan's selected row and 1.2:1 in Cutaway's list.
- **Catch up's posts and the Agentic feed's cards** no longer hold their
  links inside a line of text or another link.
- **Settings › Housekeeping: "How often" and "Re-bakes per run" are named radio
  groups**, so a screen reader says what is being chosen and that only one can
  be.
- **The status bar's character count can be read by a screen reader** ("214 of
  1,000 characters"). It isn't announced as you type.
- **macOS: headings are headings to VoiceOver**, with their level, so its
  headings list finds them.
- **Cross-post: escaped characters read as themselves.** A backslash
  before punctuation (`\_`, `\*`, `\&`, `\[`) was copied into the
  cross-posted text, in a link's text and outside one; it now gives the
  character alone, as the post itself shows it. A link whose address is
  wrapped in `<…>` (one with parentheses) no longer leaves `>)` behind,
  and a link whose text holds escaped brackets reads as its text.
- **Themes: titles and dates read over a sidebar's ornaments.** Shola's
  moss, Cutaway's roots and Konkan's contour lines are fainter behind the rows
  of the posts list and the Reader's sources, and as strong as ever below the
  last one. Shola's
  cushions lie side by side instead of piling up, and Cutaway's rows start
  under its strip of grass. Shola's mist at the foot of a list clears as you
  reach the last row, and where the last row would lie in it; under a short list
  it stays.
- **Themes: small colour fixes.** Reading's search, and the fields in the
  contacts, subscription, hopper, trail, site and upkeep sheets, take the
  theme's colours for their placeholder, caret and selected text; they were
  the same grey and near-black in every theme. The outline of the `draft`
  chip in the posts list shows in every theme, over a sidebar's ornament too
  (Aizome's waves swallowed it). The wash on the Reader's selected post is a
  touch lighter in Paper, Cutaway, Shola, Portolan and Aizome, so its date
  reads at 4.5:1. On macOS the capture panel's corners are as round as its
  window's, so its border no longer breaks there.
- **Increase Contrast: what's selected stands out.** Selected rows, the
  active view tab, pressed toolbar buttons and chosen menu rows have a thin
  edge at 3:1. The active tab in Konkan and Aizome, which got fainter with
  the setting on, is as strong as without it.
- **Themes: a theme with its own unread and edited marks keeps them**
  (Fortress's `*` and `Δ`) when your accent colour is close to its edited
  colour. With Differentiate Without Colour on, shapes replace them as before.
- **Themes: rows in sheets read under the pointer.** Hovering a row in the blyg
  switcher, Saved, the server AI settings, app access, signals, stale quotes
  and the extension actions, a link in the lineage strip, or an item in the
  Windows menu drew it on the selected row's colour. In Konkan that is dark, so
  the row's text all but vanished (1.4:1), and in Aizome it is the page's own
  white, so nothing showed. Hovered rows now have a faint tint of their own, and
  a selected row keeps its colour under the pointer.
- **Themes: all of a selected row reads in sheets.** In Konkan the tick, the
  key caps and "Sign out…" in the blyg switcher, Saved's key caps, the "this
  Burrow" badge, the buttons and warnings in Stale Refs and the extension
  actions were dark on the dark selected row (1.4:1 to 2:1). They take the
  row's own colours now.
- **Increase Contrast: a theme of your own keeps its page readable.** In a
  light theme with a dark selected row or quote box (or the other way round),
  the page's text took the colour that reads in the quote box and all but
  vanished from the page, and in a window behind another its lines and control
  edges did too. The page's text now reads on the page first, and a quote box,
  editor, notice or diff mark at the other end is lightened or darkened until
  that text reads there as well. The built-in themes are as they were.
- **Themes: a strong `color-sel` in a theme of your own no longer hides text.**
  In a light theme with a dark selected row, or a dark one with a pale row,
  the active view tab's label and the text in quote boxes could vanish into
  that colour. The tab now takes a faint wash of ink there, and a quote box a
  tint of the page. The selected row's title, its published chip and its
  "unpublished edits" mark are lightened or darkened until they read.
- **Themes: a dark `color-side` or a pale `color-toast` in a light theme needs
  no text colours of its own.** The sidebar's and the toast's text, left to
  their defaults, are made to read there. Colours you set yourself
  (`color-quote-bg`, `color-sel-ink`, `color-side-ink`, `color-toast-ink`) are
  kept, and the built-in themes are as they were.
- **Command line: a `blygger:` address only starts the app.** An argument that
  looked like a `+action` beside one could run that action. Nothing
  registers such addresses yet, so no link reaches Burrow this way today.
- **Format row: the blockquote button finds code blocks after list items
  as the Markdown renderer does.** It's refused inside a fenced code block,
  and it misread where a list item ends in three cases: a bare `>` line
  under an item (which ends the item), a `>` line indented under it (which
  doesn't), and a line right after the item's own closed code block (which
  ends it). A code block after such a line was then placed in the wrong
  block, and one opened in a quote inside a list item (`- item`, then
  `` > ``` ``) wasn't seen at all, so the button could write `>` into code
  instead of saying a quote can't go inside a code block.
- **The active blyg is in the » menu** where the window has no room for the
  title: the item names it and opens the switcher. Where there is no », it is
  in the folded views' menu.
- **Tour: its cards fit the window at every interface size.** A card and the
  tours' chooser grow with the text, stop at the window, and scroll their
  words, so the title, the step's key and the buttons stay in view. The ring
  goes round the sheet or the Stream | Reader switch where it is drawn, the
  conflict sheet included, and the card keeps off a sheet's keys where the
  window has room.
- **Tour: the steps add up and hold.** A card counts its steps as the list of
  tours does ("1 of 9", where it said "1 of 10"), the Stream step is true in
  both orders, and seven steps no longer say twice which key to press.
- **Reading's menus: the row under the pointer reads** when the menu opens
  under a pointer that hasn't moved.
- **Settings: a theme has one name** (Paper and Ink, as in the preview), the
  notes say what a choice does and not what it writes, and the interface's
  size says that posts have their own.
- **Windows: more places say "this PC"**, the conflict sheet and the hover
  card among them, and the capture key's example is one Windows has.

### Development
- **GPUI: gpui-kit 0.6.6 → 0.13.0** (gpui-pre 0.3.6 → 0.3.16, with taffy
  0.16, resvg 0.49 and accesskit 0.25.2). Windows open on the event loop's
  next turn, so `open_main` hands back a task. Animations follow GPUI's
  executor clock: in tests they move only while a test waits
  (`test_wait::settle`, `still`).
- **Checks for Apple's Human Interface Guidelines.** The tests hold names
  and roles, contrast, 20×20 pt click targets, concentric corners, Reduce
  Motion, menus and standard keys, toggle states, window restoration, the
  interface's layout at 150% and 200%, entry points for outside addresses,
  notifications and AI disclosure. Where the app still misses one, the
  misses are a reviewed list that only shrinks (`crates/blyg-app/fixtures/`,
  `crates/blyg-core/tests/fixtures/`). Interface text comes in one scale
  (`type_scale.rs`), and clippy refuses GPUI's own text sizes.
- **`scripts/verify/burrow-verify.sh` reads the running app's accessibility
  tree** (`ax`, `ax-all`) and menu bar (`menu`), and can run the app as a
  throwaway bundle (`--bundle`) for what only a bundle has. `blygger
  +toolbar` and `blygger +list-menus [mac|windows]` print the toolbar and
  the menus without starting the app.

### Known issues
- **Accessibility: what a screen reader doesn't get yet.** On a Mac,
  VoiceOver can't read web pages inside Burrow (the browser pane, a post on
  its author's site, the editor's preview). In the quote picker (⌘K), ↑ and
  ↓ don't say which post they reach. Keys aren't announced with the buttons
  that have them.
- **Larger text: the lineage and neighbourhood drawings.** At the largest
  interface sizes their words may not fit their shapes.

### Not verified
- **Accessibility: mostly checked by tests, not by listening.** VoiceOver has
  read posts in Reading, once; how it does with headings, links and stepping
  back wasn't reported. Writing with a screen reader hasn't been tried.
  Scrolling to a control out of view and pressing it was checked through the
  Mac's accessibility interface, not with VoiceOver.
- **Windows: nothing in this release was tried by hand on a Windows
  computer,** Narrator and the Windows accent colour included.
- **Themes: the system accent changing while Burrow runs** hasn't been watched
  on a Mac. Reading it was checked for every accent.

## [0.34.0] - 2026-12-13

Parity with blygger-studio 0.80.0, on the desktop and the web. Blyg › Stale
Refs… (was Stale Quotes…) shows your blyg's scheduled quote refresh: its
runs, Run now, a refresh per row, Refresh All, and a queue of the quotes
whose source is gone, with a notice, a mark or a withdrawal for each.
Settings › Housekeeping sets how often it runs and how much a run
re-bakes. A reply in Reading leads with what it answers, the [[ picker and
hover cards show a post's opening as written, the editor's Aa row has a
blockquote and a code-block button, and the preview renders as studio 0.80
does. Every end-to-end suite passes against studio 0.80.0.

### Added
- **Core: studio 0.80 (contract 7.7.0) is the target.** blyg-core reads
  quote refresh's runs list and runs it now (all stale threads, or chosen
  ones), reads and partly writes its schedule and per-run limit
  (`quoteRefresh`, `quoteRefreshLimit`, every other setting left as it
  is), and reads the editorial queue with its dismiss and its notice,
  mark and withdraw actions (results per thread, in the order sent).
  Each is asked only where the blyg lists its operation
  (`crates/blyg-core/src/quote_refresh.rs`, `crates/blyg-core/src/editorial.rs`).
- **Sign-in: asks for `owner:editorial`** where the blyg offers it, so the
  editorial queue can be read. A sign-in made before keeps working; the
  queue is absent there until you sign in again.
- **Quote refresh: a blocked republish names each quote's class** (source
  withdrawn, source gone, quoted passage removed, ambiguous source) from
  studio 0.79's refusal, instead of one sentence.
- **Reading: "in response to" for a reply**, read from what this Mac holds
  as the studio reads it from what it holds: the target's heading, its
  opening when the reply quotes nothing, and where it reads here
  (`crates/blyg-core/src/in_response_to.rs`). The reading list gains an
  index for it (schema v26), so labelling a reply costs the target, not
  the list.
- **Editor: no TK position warning on a blyg that keeps each record with
  its scope** (studio 0.79.1+), on the desktop and the web. Older blygs
  still warn.
- **Stale Refs, and quote refresh** (studio 0.79). Blyg › Stale Quotes… is now
  **Blyg › Stale Refs…**. On a studio that runs quote refresh, every row has its
  own refresh, which republishes that thread or says it needs your judgment;
  Refresh All says what it will do (threads ready, quotes re-baked, threads
  needing judgment, threads with unpublished edits left alone) and asks first;
  and the latest outcome stays at the top. A Quote refresh section shows the
  schedule, Run now and the last run (a click shows 30, each with its largest
  gap). Re-baked quotes wait as flags with a before-and-after word diff
  (Fine, Open the thread), and threads whose quoted source is gone show why in
  the warn colour and take a notice, a mark for editing or a withdrawal (which
  asks), one thread or several at once, each saying what happened.
- **Settings › HOUSEKEEPING** (studio 0.79): how often quote refresh runs (Run
  now only, every hour, every 6 hours, daily at 07:00, Mondays at 07:00) and how
  many threads one run may re-bake. Hidden on a studio without it.
- **A reply in Reading says what it answers** (studio 0.79): "↩ in response to
  …" on its card and in its full view, with about two lines of what it answers
  when it quotes none of it. A click opens it. Only the cards on screen ask.
- **Openings as written** (studio 0.80): the [[ picker's rows and the hover
  cards on links show a post's opening with its formatting (strike,
  superscript and subscript, maths, images), leaving out blocks quoted from
  other posts unless the post is only a quote.
- The unused `unicode-general-category` dependency is gone from blyg-render.
- **Editor: a blockquote button and a code-block button on the Aa row**
  (studio 0.80), on the desktop and the web. Blockquote puts `> ` before each
  selected line, or the caret's line; pressed on lines that are all quoted, it
  takes one level off. It's an ordinary quote, not a verified quote of an item:
  it always leaves a blank line above the quote, so the `>` lines can't attach
  to a `![[id]]` line above as a partial quote of it, and one below, so the next
  paragraph doesn't run into it. Inside a code block it's refused, and says
  why. Code block puts the selected lines between fences (longer ones when the
  selection holds backticks), or starts an empty block with the caret inside.
  Each is one undo step, and both are in Edit › Format and the command palette.
  The transforms are shared by the two apps
  (`crates/blyg-app/src/app/text_blocks.rs`).
- **Web: Stale Refs** (was Updates; the screen's name only). A row's
  Refresh runs quote refresh on that thread and says what it did, kept on
  the row and at the top; Refresh All says first what it will do and asks;
  Run now; the schedule and the last 30 runs. Each part is shown only
  where the blyg lists its operation; an older blyg keeps the one-thread
  refresh (`crates/blyg-web/src/parity/stale_refs.rs`).
- **Web: the editorial queue.** Flags with their quote's words before and
  after as a word diff, and Fine; blocked threads named by class in the
  warning colour, with notice, mark and withdraw (one at a time), the
  first two in bulk; notice and withdraw ask first.
- **Web: Settings › Housekeeping**: how often quote refresh runs and how
  many threads per run, sent as a partial write.
- **Web: "↩ in response to …"** on a reply's card and full view, worked out
  from the copies the browser holds with blyg-core's rule; the target's
  opening is rendered and passed through the sanitizer. It opens the held
  copy, or peeks at an unheld one.
- **Web: excerpts as written** (studio 0.80.0): quoted blocks left out, a
  quote-only post keeps its quote, struck text and images stay visible.
- **Web: reply to a selected passage**: the blyg makes the stub
  (`createItem` `selection`); one it can't match falls back to the whole
  post with studio's note (`crates/blyg-web/www/stub.js`, oracle
  `crates/blyg-web/oracles/stub.oracle.mjs`).

### Changed
- **Titles keep their formatting** (studio 0.80). In the posts list, the
  Reader's rows, the Stream's headings, hover cards and the [[ picker, a
  title's `~~struck~~` words are struck, `x^2^` is raised, `H~2~O` lowered
  and `==noon==` highlighted, instead of showing the marks. A link's or
  quote's label is still written with the marks as typed. A marked title
  is no longer shown a second time as the post's first line in the Stream.
- **Preview: renders as blygger-studio 0.80 does.** The studio moved to
  markdown-it 15 and linkify-it 6, and Burrow's renderer follows: a
  `[[id]]` link's label leaves out the quotes a post transcludes and shows
  `[image: alt]`, `~~struck~~`, `^sup^` and `~sub~` where plain text lost
  them; a quoted mail name (`"a b"@example.com`) is no longer linked;
  `_example.com_` is emphasis, not a link; links keep an IPv6 host's
  brackets; a backslash before a space is a literal backslash; and a code
  span of only spaces keeps them. `docs/RENDER.md` lists every change.

### Fixed
- **Web: the 0.34.0 user-testing pass.** On a phone, "↩ in response to" in
  a reply's full view opens what it answers instead of going back to the
  list, and the toolbar's ↩ Reply quotes the text you selected. Toasts show
  above open panels and the settings sheet. A passage stub that falls back to
  the whole post leaves studio's note showing. A card's title shows its
  formatting (struck, superscript, subscript, highlight) instead of the
  marks. A reply's full view names what it answers once, and says "your
  post" when it is yours (`crates/blyg-web/www/web-reading.js`,
  `crates/blyg-web/www/stub.js`, `crates/blyg-web/src/read_api.rs`).
- **Web: Stale Refs.** Run now, Refresh All and the queue's actions leave
  their outcome at the top of the page, and an action says what it did.
  **Change** opens Settings at Housekeeping and comes back to Stale Refs.
  A question keeps your place and focus. A flag whose passage didn't change
  says so. An off schedule reads as studio's does, and a blocked row names
  its reason once. Rows open their thread, and tap targets are larger on a
  phone (`crates/blyg-web/src/parity/stale_refs.rs`,
  `crates/blyg-web/www/parity.js`).
- **Web: subscribing no longer redraws the Feed twice.** The new
  subscription's posts went on top for one draw and pushed the page's last
  cards off, then the blyg's rank, read right after, put them back. A list
  that moved now keeps what it shows until its rank is in, for at most
  1.5 s (`crates/blyg-web/www/web-reading.js` `rankEnsure`,
  `crates/blyg-web/src/web_feed.rs` `wr_rank_plan`). The same happened
  when a sync brought posts in. A list drawn again also keeps every card
  it showed: posts that came in above no longer push the last cards off
  the page for a frame (`crates/blyg-web/www/core.js` `keptDepth`).
- **Web: a sync reads the Feed's rank once.** A rank read that started
  while the sync checked the reading list's head went stale when the list
  came in, and was read again.
- **Web: a sync no longer works out every card's excerpt again.** Each
  excerpt renders the post's Markdown; they are now kept by the text
  they're made from, so only new or changed posts are worked out.

## [0.33.0] - 2026-12-11

Parity with blygger-studio 0.78.2, on the desktop and the web. Unsubscribing
now moves a source to your blyg's trash for 30 days, with Restore and Delete
now; the editor has studio's **Aa** formatting row, shows Discard where
studio does, shrinks big images before they upload and warns before an edit
would move a generated TK's AI label. Reading now lists in studio's own order
(ties included), the web app's Feed takes your blyg's pace-layered ranking,
its lists no longer jump on a refresh, and it opens on Reading. Every end-to-end
suite passes against studio 0.78.2.

### Added
- **Writing: the formatting row (Aa).** As in studio 0.78's editor, **Aa ▾**
  at the top of the editor (with the toolbar on) opens a row of buttons:
  bold, italic, link, strike (`~~…~~`), superscript (`^…^`), subscript
  (`~…~`), highlight (`==…==`), a task list (add the boxes, tick them,
  clear them), a table (a skeleton, or selected tab-separated lines made a
  table) and the size of the image under the caret (`{width=33%}`,
  `{width=66%}`, full width). Each is one undo step, and each is in **Edit ›
  Format** and the command palette, with **Formatting Buttons** to show or
  hide the row; it stays open or closed on this Mac (`app/format_row.rs`,
  the transforms in `app/format_text.rs`).
- **Writing: Discard shows where studio shows it.** The toolbar's Discard
  button now appears while a published post has unpublished edits, as
  studio 0.78 shows “discard changes” beside “save draft”; a draft has
  Delete in its place (`toolbar::visible`).
- **Images: big ones shrink before they upload.** As studio 0.78 does, a
  JPEG, PNG or WebP over 2400 px on its longest side, or over 5 MB, is
  scaled to fit and saved again (photos as JPEG at quality 85, PNG without
  loss), in the editor, scratch notes and the avatar. It's turned upright
  from its EXIF orientation first, and the new file has no EXIF, so no GPS
  position goes up. GIF and SVG go up untouched, and so does anything the
  resize can't make smaller. Where studio writes WebP lossy, Burrow writes
  it lossless, or as a JPEG when that is what makes it smaller
  (`image_fit.rs`).
- **Preview and Stream: studio 0.78's formatting.** The preview renders
  `x^2^` as a superscript, `H~2~O` as a subscript (no spaces inside, so a
  stray `~5` stays as typed) and `==this==` highlighted; a list item that
  starts `[ ] ` or `[x] ` shows ☐ or ☑; and `![alt](url){width=33%}`,
  `{width=400}` or `{height=200}` right after an image sizes it (anything
  else in the braces stays text). The Stream highlights marked text, hangs
  a task's box where the bullet goes, names an image's size in its
  placeholder, and draws superscripts and subscripts in Unicode's raised
  and lowered letters where every character has one (`x²`, `H₂O`), as
  written otherwise. Byte-identical to blygger-studio 0.78.2 on all 338
  parity cases (`crates/blyg-render`, `docs/RENDER.md`).
- **Links: an AI-disclosed post keeps its heading.** A `[[id]]` link to a
  post whose generated block opens with a heading shows that heading, as
  the studio does since 0.78, instead of a quoted excerpt.
- **Blyg › Site…: two studio 0.78 settings.** "Use the avatar in link
  previews of posts with no image" (under the avatar) and "Each blog in
  your blogroll as its own link" (under the OPML file), each shown only
  where your blyg reports it, and saved alone (`site/view.rs`,
  `blyg_core::site`).
- **Writing: the [[ picker remembers newest or oldest first** across a
  restart, on this Mac (`state.json`'s `pick_sort`; `composer/picker.rs`).
- **Subscriptions: unsubscribing moves a source to the trash for 30 days
  (studio 0.78).** On a blyg running studio 0.78 or later (contract 7.5.0),
  Unsubscribe moves the source to the trash at the end of the Subscriptions
  screen (⇧⌘S): its posts leave Reading, and its hopper picks, thumbs and
  read marks wait with it. Restore, or subscribing to it again, brings it
  back with its marks; Delete now (asked twice) forgets it for good; the
  blyg deletes it after 30 days. A source unsubscribed or restored from
  another studio follows on the next sync. On an older studio Unsubscribe
  deletes at once, as before. (`blyg_core::trash`, `store/trash.rs`,
  `reading/trash.rs`; `Backend::subscription_trash`, `restore_subscription`,
  `purge_subscription`.)
- **Subscriptions: the same blyg under two addresses.** Subscribing to a
  blyg you already follow under another address shows your blyg's reason,
  naming the subscription that follows it; a subscription the blyg flags
  `same-blyg` says so in full on the Subscriptions screen.
- **Tour: the trash.** A step in the Reading tour (“Unsubscribed, not
  gone”) lands on a sample source in the trash.
- **Writing: a warning before an edit moves a generated TK's label.** Your
  blyg keeps each generated scope's AI label by its place among the post's
  scopes (blygger-studio#226), so a scope typed in front of a generated
  one would publish your words labelled as generated and the model's
  without a label. The editor now says so above the text as soon as an edit
  would do it, naming the scopes, and suggests adding new scopes after the
  generated ones. It's a warning, never a dialog, and it stays quiet while
  the generated scopes keep their places (`app/tk_position.rs`,
  `blyg_core::tk_order`).
- **Web app: studio 0.78's additions.** On blygger-studio 0.78 or later the
  web app has the unsubscribe trash (⚙ Blyg › Subscriptions ends with
  **Trash · N**, "deleted after 30 days": each source with what it kept and
  the days left, **Restore** and **Delete now**, asked twice; hidden while
  empty, and no buttons for a sign-in that can't restore or delete); the
  studio's refusal of a blyg you already follow under another address, and
  the same-blyg line on a flagged subscription; the **Aa** formatting row
  under the editor (the desktop's own transforms, each one undo step, open
  or closed per browser); **Discard** in plain view while a published post
  has edits; images resized before upload as the studio does (over 2400 px
  or 5 MB; GIF and SVG untouched; kept only if smaller), the avatar too;
  the TK position warning; the avatar, "Use the avatar in link previews",
  "Each blog in your blogroll as its own link" and "Start the change note
  with the label" in Settings; and the [[ picker's newest/oldest order,
  kept in the browser (`crates/blyg-web/src/web_trash.rs`, `web_format.rs`,
  `web_editor.rs`; `www/trash.js`, `www/format-row.js`,
  `www/image-shrink.js`).
- **Web app: opens on Reading.** A plain load of `/burrow/` lands on
  Reading (the Feed), on a desk and a phone, as the studio and the desktop
  app do: opening to read a post takes one input instead of two. An
  address that names a view, or the place a reload keeps, still wins
  (`www/app.js`). A first start draws the Feed once its list and rank are
  in (at most 1.5 s), instead of moving cards as it fills, and reads the
  rank once.

### Changed
- **Blyg › AI on Your Blyg…: “Start the change note with the label” shows
  without a classifier.** As in studio 0.78, the switch can be turned on or
  off with no decision model; its note says what it does then (a drafted
  note judges the change itself and starts with the label; notes you write
  are left alone) (`server_ai::category_row`).

### Fixed
- **Reading: lists in the studio's order.** Chronological lists, Raw and the
  posts that answer one of yours now order as blygger-studio 0.78 does
  (`reading-data.ts`): someone else's post at the earlier of its date and
  when your blyg saw it, to the whole second; dated alike, a blyg's post
  before your own, then by subscription and post id, ascending (Burrow
  broke such ties the other way). `blyg_core::order`.
- **Reading: your posts take their place when you publish them.** Your own
  post is placed by when it was last published, in Chronological and in the
  pace-layered Feed, not by when its draft was made, and an edit you haven't
  published doesn't move it (`own::published_at`).
- **Feed: a blyg's new post enters at its publishing.** In the
  pace-layered Feed, a first version from a blyg whose changelog Burrow
  hasn't fetched entered when its draft was made; it now enters when it was
  published, as the studio's changelog says (`pace::RowFacts`).
- **Reading: nothing floats.** A post edited since you read it keeps its
  place in every list (hoppers, Private, Mentions, the smart feeds); its dot
  and "edited" badge say it changed, as in the studio. Private follows the
  Feed's order (pace-layered or chronological), as Mentions already did.
- **Titles: pasted generated text names a post.** A heading that opens a
  `[TK]impyrt=…[/TK]` scope (pasted generated text, and the form a fork of
  a generated post comes back in) is the post's title and `[[id]]` label,
  as a model's output already was, and its words count toward the length.
- **Web: the list you're reading stays put.** A sync, a read mark or a new
  order no longer moves the card you're looking at: posts that came in above
  it wait under a small "N new ↑" that takes you to the top. Each source,
  lens and order keeps its own place when you switch away and back, on the
  desk and the phone (`crates/blyg-web/www/core.js` `drawList`).
- **Web: the Feed's pace-layered order is your blyg's own.** The page reads
  the studio's ranked list (`GET /api/reading?order=pace-layered`), and a
  source, Background, Mentions and Private keep that order; posts that came
  in since go on top until the next read, without reshuffling the rest. The
  order is still the one your blyg keeps.
- **Web: Pace-layered · Chronological is on the list's header** (desk and
  phone), with ⌃⇧O to switch; Chronological says what the studio says, "By
  when each item or version arrived".
- **Web: a hopper lists in the order its posts went in**, newest first, as
  the desktop and the studio do (`crates/blyg-core/src/hopper_order.rs`).
- **Web: the Mentions screen is in the studio's order** (verified newest
  first, then last seen, then id).
- **Web: a post you read in an unread-only view stays** until you leave the
  view (the phone's unread toggle, All unread).
- **Web: a reload reads only the head of your reading list** when it's as
  held, not every page again, and the loading note never flashes.
- **Web: a post whose id holds a slash can be marked read.** An encoded
  slash is allowed in an API path when, read as a slash, it makes no dot or
  empty segment (`crates/blyg-web/www/net.js` `apiPath`).

### Security
- **Web app: requests stay on your blyg's owner API.** The check every
  request passes through (`crates/blyg-web/www/net.js`, `apiPath`) now
  refuses paths that a browser would have resolved to somewhere else on
  the same site, with your Studio session attached. Nothing Burrow builds
  itself made such a path; the check no longer relies on that.
- **An id made only of dots is never sent.** A request naming such an id
  would have reached a different address than the one it named. The
  desktop app now refuses it with an error before anything is sent, and
  the web app's check refuses its path. Ids your blyg mints never look
  like that.

### Not verified
- **Images shrinking before upload** is checked by `image_fit.rs`'s tests
  and the web's image-shrink oracle, not yet by hand in the app's editor.

### Development
- **IVM oracle: fixed seeds, a replay line, and a declared reach for every
  state.** Each property in `crates/blyg-ivm/src/tests/oracle/` now runs as
  a campaign (`oracle/campaign.rs`): seeds 1, 2 and 3 and one random seed, a
  quarter of the budget each. A failure prints
  `PROPTEST_RNG_SEED=<seed> cargo test -p blyg-ivm --locked <path> -- --exact`,
  which runs that seed alone. Every state the census counts and every
  refusal has a history built to enter it (`oracle/reach.rs`), checked by
  the census, and the laws run over these and the other hand-written
  histories (`oracle/fixed.rs`) on every run. The oracle files now hold laws
  only: fifteen example tests moved to `ops_tests.rs` and
  `history_tests.rs`. Each law names the doc comment that is its authority
  and what it does not check.
- **Web oracles.** `crates/blyg-web/oracles` holds the web app's
  JavaScript oracles, on `@tanstack/oracles` (pinned in
  `crates/blyg-web/package.json`): laws the page's door to the network
  keeps, judged with fixed seeds and one random seed. `scripts/check.sh
  web-oracles` runs them (and the default run does, where node is
  installed), as does CI's `web oracles` job. Its README says how to add
  one. `enc`'s encodings are pinned in one table that both Rust copies and
  the JS model are checked against.
- **Web oracles: the list's place and the widened API path.**
  `oracles/list-anchor.oracle.mjs` (A1 the card in view stays, A2 the new
  count) with authored mutants in `oracles/mutants/list-anchor.json`; the
  API-path oracle's L1 also reads `%2F` and `%5C` as slashes and L3 owes
  ids holding them. The ranked Feed's laws (R0–R2) are seeded property
  tests in `crates/blyg-web/src/web_lists_tests.rs`, a hopper's order is
  proptested in `crates/blyg-core/src/hopper_order_tests.rs`, and the flow
  pass's `sync-reading` journey (desk and phone) fails when the card in view
  moves past `listJumpPx`.

## [0.32.1] - 2026-12-07

A maintenance release. Burrow's tests against a real studio now pass
against studio 0.77 again, every suite and nothing skipped, and the web
app's live parity check passes too. Nothing changes in the app on a real
blyg. One known issue is new: on studio 0.77, a TK scope typed in front of
one the blyg generated moves its AI disclosure (see below).

### Fixed
- **Sample data: stale quotes list threads only, as the studio does.** With
  `BLYGGER_FAKE=1`, the Stale Quotes sheet's "Needs you" sample was a
  fragment, a row no studio lists (its freshness reads public threads
  only), so the counts line disagreed with the list. A sample post given
  quotes is now a thread (the post list and status bar hear it), and the
  thread count is every public thread.

### Development
- **E2e: generation provenance tested as contract 7 has it.** Studio 0.77
  refuses a client's `provenance`, so nine e2e tests that recorded it from
  the client failed there. Where the subject still exists, the tests now
  generate on the blyg with a local stand-in model (it records the
  provenance itself); where it was Burrow writing provenance, they check
  what contract 7 does: the text saves, nothing is disclosed,
  `provenance_available()` turns false, one refused request and no error.
  The old checks still run on a studio that takes a client's provenance
  (`takes_client_provenance` in `crates/blyg-core/tests/it/e2e/mod.rs`).
  `scripts/e2e-wrangler.sh` raises the local studio's AI call budgets, and
  `skills/real-server-testing` says how to build the scratch studio with
  the stand-in model.
- **Web e2e: Reading compared as the clients and the studio list it.** The
  web e2e's model of native Burrow's Reading built your rows from your
  published posts alone, so the private posts the core e2e leaves on the
  local blyg read as rows the web listed and native didn't. Native, the web
  and the studio's reader all list them. One function now builds your rows
  (`blyg_core::own::reading_rows`, with the private row in
  `own::private_row`, no longer copied in the app and the web), and the test
  checks them against the studio's own `GET /api/reading`. That check also
  showed the test reading neither the capabilities nor the Background lens,
  as `live.js` and `reading_with_own` do, nor listing a withdrawn post of
  yours given the Foreground choice, as `with_background` and the studio's
  reader do; it does all three now, and turns the
  studio's Background rules off while it runs (`RulesOff` in
  `crates/blyg-web/tests/e2e.rs`), since its posts, made seconds apart, are
  what those rules put in Background.
- **Web parity check: run against studio 0.77, 28 of 28.** Including
  Updates' counts line and stale-now section.
  `crates/blyg-web/parity-check.mjs` now expects the Feed (the studio's name
  for the All source since 0.68) and prints what the page asked when its
  mark-all check fails.

### Known issues
- **A TK scope typed in front of one generated on the blyg moves its AI
  disclosure.** Studio 0.77 keeps a generated scope's provenance by
  position and doesn't realign it when the words change, and contract 7
  takes no provenance from a client, so Burrow can't correct it: the
  published post marks the hand-written scope as generated and the
  generated one as not. Until the studio fixes it (blygger-studio#226), add a
  new TK scope after the generated ones.

## [0.32.0] - 2026-12-07

Studio 0.77.0 parity (contract 7.4.0). Stale Quotes now says what needs
you before what a refresh can fix, and Burrow keeps reading after a blyg
upgrades to 0.75.1 or later, whose new cursors refuse the old ones.

### Added
- **Stale quotes: studio 0.77's Updates page.** On a studio from 0.77
  (contract 7.4.0), Blyg › Stale Quotes… opens with a line of counts, every
  quote in your published threads by status ("12 threads, 9 quotes: 7
  current · 1 refreshable · 1 passage removed"), then **Needs you**, the
  threads a republish would fail on, each saying why ("quoted passage
  removed"), then **Stale now**, the rest, stalest first. The web app's
  Updates screen does the same. An older studio keeps the one list
  (`crates/blyg-app/src/upkeep/stale.rs`, `blyg_core::upkeep::StaleSummary`).

### Fixed
- **Sync: a list whose cursor the blyg stopped accepting starts again from
  its first page.** Since studio 0.75.1, a cursor minted before the blyg
  was upgraded is refused with `400 invalid-input`. Reading kept such a
  cursor across pulls and sent it again on every pull, so it stopped
  updating until Burrow was restarted; other lists failed instead of
  reading again. A 400 `invalid-input` to a request that sent a cursor now
  restarts the list as a `409 cursor-expired` does (at most three times,
  never pruning on a partial list), in the app and the web app
  (`crates/blyg-core/src/api/mod.rs`, `crates/blyg-web/src/api.rs`).
- **Browse: a page's item link is found by protocol 0.4's locating floor.**
  Following a link to a blyg page, Burrow reads the page's `<link>`
  attributes in order, so an `href=` written inside another attribute's
  quoted value (a `title`, say) is no longer taken for the link, and it
  decodes numeric character references in `href`, so a WordPress page that
  writes `&#038;` for `&` names its item document correctly. Spec 0.4
  §15.4 step 1 (decision #124, blygger-spec#48);
  `crates/blyg-core/src/browse/probe.rs`.
- **A private item's version history loads however long it is.** The read
  counted pages against its restart limit, so a history of more than four
  pages never loaded, and a cursor that expired part-way ended the read
  instead of starting it again. It now reads every page and restarts like
  every other list; `crates/blyg-core/src/api/mod.rs` (`private_versions`).

## [0.31.2] - 2026-12-07

A security release with one change: serde_json 1.0.157, which clears two
advisories in its `RawValue` handling. Burrow's code never uses `RawValue`,
but GPUI turns the feature on, and Burrow parses JSON from its blyg and AI
providers into `Value`. So a crafted response could likely have crashed
Burrow (reckoned from the advisory, not reproduced). Nothing changes on screen.

### Security
- **Dependencies: serde_json 1.0.157.** Clears RUSTSEC-2026-0649 (a
  `RawValue` deserialized from a `Map` skipped JSON validation) and
  RUSTSEC-2026-0650 (input naming serde_json's private `RawValue` token got
  past the nesting limit and could overflow the stack). Burrow's own code
  never uses `RawValue`; GPUI turns the feature on. A `Cargo.lock` change
  only.

## [0.31.1] - 2026-12-05

### Added
- **Web app: the Agentic feed tab shows the edition, and says who writes
  it.** The tab reads your blyg's edition (`GET /api/agentic/default`,
  where the blyg offers `getAgentic`): a masthead, then sections of cards,
  the assistant's words marked ✦. As in studio 0.75 and Burrow 0.31.0, the
  built-in digest's entries from outside what you hold show too: a
  verified mention of your post (opens the page that mentioned you; "your
  post" opens yours) and the latest from a blyg the digest met (opens in
  Peek, with ＋ Subscribe…, ⌃⇧U). j/k and ↑/↓ move through the cards, ⏎
  opens the one selected. While the built-in digest writes the feed,
  Regenerate now (⌃⇧E) asks it for a fresh edition and says
  "Regenerating…" while it works. An empty tab says what the built-in
  digest, an external agent or an off feed means for it.
  `crates/blyg-web/src/web_agentic.rs`, `crates/blyg-web/www/web-reading.js`.
- **Web app: Blyg › Agentic feed.** Who writes the feed (the built-in
  digest, an external agent, or off), how often the digest writes it, and
  hiding the tab while it's off, each shown only where your blyg has the
  setting and saved with a partial `PATCH /api/settings`. The tab's name
  (`agenticTitle`) is there too. Reading leaves the tab out while the feed
  is off and hidden, on the desk and on a phone.
- **Burrow web says what came in.** A refresh that brings reading posts in
  now says "N new to read", as the desktop tells you what there is to
  read; before, posts appeared with no word at all. It counts posts this
  browser hasn't seen and you haven't read, never your own, says it once
  per post, and says nothing for the posts a start fills the list with. A
  browser opened on a list it held from a last visit says what arrived
  while it was away (`crates/blyg-web/src/live.rs` `reading_news`,
  `reading_news_seen`; `www/live.js`).
- **Burrow web: Notebook mode.** The web app does what the desktop's 0.30.0
  does with private posts (blygger-studio 0.73-0.75, contract 7). Reading's
  sources pane lists **Private**, with how many private posts you have,
  under Your blyg: on a blyg that publishes privately by default, or
  whenever you have one. A private card is marked `private` and offers no
  public link, reply, quote, fork or `[[` link. **Make public** asks first,
  naming the public hoppers the post will join, then publishes it publicly
  as v1. The Publish button and sheet say what the blyg will do, from its
  `defaultVisibility`: **Add version** ("Add a private version of “…” (p2)")
  on a notebook, **Publish publicly** on a private post, **Publish**
  otherwise, and **Publish privately** (⇧⏎ in the note field, or a click)
  for a never-published post on an ordinary blyg. A publish names a
  `visibility` only when you chose one. The refusals (a published post made
  private, text drawn from a private post, a sign-in that can't write
  private posts, text naming a private post) say what happened and what to
  do, and never offer to publish publicly instead
  (`crates/blyg-web/src/parity/notebook.rs`, `www/writing.js`,
  `www/web-reading.js`).

### Changed
- **Burrow web asks for one stylesheet, not five.** A start asked the
  blyg's host for 32–34 things before it drew anything, five of them
  stylesheets. The sources stay one per area; `crates/blyg-web/serve.sh`
  concatenates them into one file in the cascade's order, and
  `crates/blyg-web/src/web_polish_tests.rs` holds what a cold start asks
  for (28, lowered and never raised) so it can't drift back.

### Fixed
- **A private publish's toast says what happened.** Publishing privately
  (⇧⏎ on the publish sheet) said "Published v0" with a link and "⌘O opens
  it", though no public page serves a private post. It now says "Kept
  privately as p1" (the post's private version) and that nothing was
  announced, as the web app does (`crates/blyg-app/src/app/publish.rs`).
- **Burrow web stops re-reading the Background lens for your own posts.**
  The lens is `GET /api/reading?background=true`, read page by page, and
  it is worked out from the reading list, the subscriptions and the
  settings — never from your own posts, as native sync's
  `BACKGROUND_DEPS` has it. The browser marked it stale whenever your
  posts were installed, so it read the whole lens again on every start and
  after every publish, restore, withdraw or draft delete. Now only a
  reading list that moved does (`crates/blyg-web/src/read_api.rs`
  `place_reading_rows`, `live.rs` `live_reading`).
- **Burrow web: a thread's card reads its title once.** A card whose title
  held any Markdown ("# A *third* view", a labelled link, inline code) read
  the title again at the start of its excerpt: the excerpt skipped the
  heading only when the line matched the title as written, not as the plain
  text the title is (`crates/blyg-web/src/read_api.rs`).
- **Burrow web: Drafts no longer lists private posts.** A private post's
  public version stays 0, so the Posts list's Drafts filter counted it as
  never published; it was published, to the notebook. Drafts now holds
  drafts and notes only, and All still lists private posts
  (`crates/blyg-web/src/parity/filters.rs`).
- **Burrow web: a studio message in a toast reads as a sentence.** The
  studio writes its messages lowercase ("invalid url"), and Copies
  elsewhere spliced one straight in, so a toast read "Your blyg refused
  that address. invalid url" — or ended in a dangling space when the blyg
  said nothing. One helper capitalises them for every line of the page's
  text now (`crates/blyg-web/src/api.rs` `capitalised`,
  `syndication.rs` `sentence`).

### Not verified
- **Burrow web's start-up numbers were not measured again.** The request
  count is held by a static check over the page's own files
  (`crates/blyg-web/src/web_polish_tests.rs`); the browser passes
  (`scripts/browser-web-perf-check.sh`, `scripts/browser-web-flow-pass.sh`)
  were not re-run, so `coldRequests` in
  `scripts/browser-web-perf-check.mjs` still says 30 and should be lowered
  once a run confirms the new figure. Nothing of the Background lens, the
  "N new" notice or the one stylesheet has been seen in a browser.

## [0.31.0] - 2026-12-05

Parity with blygger-studio 0.75. Your blyg now says who writes its Agentic
feed — its built-in digest, an external agent (Burrow's own AI is one) or
nobody — and Burrow follows it: Regenerate now for the digest, the digest's
mentions and newly met blygs as cards you can walk with j/k and subscribe to,
and Burrow's writer standing aside when the blyg writes the feed itself.
Discover says who writes each blyg and which client publishes it. The tour
has a step for the Agentic feed's driver, and What's new starts there.

### Added
- **Agentic feed: who writes it (studio 0.75).** Blyg › AI on Your Blyg…
  › Agentic feed chooses the built-in digest, an external agent (Burrow's
  own AI is one) or off, how often the digest writes (every hour, every day
  at 7:00, every Monday at 7:00), and, while off, hiding the tab in Reading.
  Each is sent alone (`agenticDriver`, `agenticFrequency`, `agenticHidden`),
  and shown only where the blyg has it.
- **Agentic feed: Regenerate now.** While the built-in digest writes the
  feed, ⇧⌘E (Ctrl+Shift+X on Windows; Blyg › Regenerate the Agentic Feed
  Now, or the chip under the masthead) asks the blyg for a fresh edition,
  saying "Regenerating…" while it works. Asked only where the blyg's
  capabilities list `regenerateAgentic`. Off, the tab says so.
- **Agentic feed: entries from outside your reading.** The digest's verified
  mentions of your posts ("Ada quoted your post", opening their page, and
  "your post" opening yours) and the latest from blygs it met (opening the
  post read live, with Subscribe…, ⇧⌘U, Alt+U on Windows). j/k stop on
  these cards between your posts, ⏎ opens one, and ⇧⌘U follows the selected
  card's blyg (with none selected, a peeked post's). `reading/agentic.rs`,
  `blyg_core::agentic`.
- **Agentic feed: Burrow's writer defers to the driver.** ⌥⌘E writes an
  edition only while an external agent writes the feed; with the built-in
  digest it says so (and Regenerate now's key), and while off, where to
  turn it on.
- **Discover: each row says who writes the blyg and which client publishes
  it.** "by Ada · client blygger-studio/0.75.0" under the address, from the
  directory's `author`, `generator` and `generatorUrl` (studio 0.75). A name
  with an https link opens in your browser by a click, or **a** (author) and
  **c** (client) on the selected row; the keys row shows them when the row
  has the link. An older directory without these fields shows rows as before
  (`crates/blyg-core/src/discover.rs`, `crates/blyg-app/src/reading/discover.rs`).
- **Extensions: Manage says why a capability isn't granted.** "Waiting for
  you to allow (Allow…)" while the extension is on, "Asks to, once you turn it
  on" while it's off, instead of "Not allowed". The tour's sample folders are
  named "the tour's Notes folder" in the Manage, permission and library
  sheets, not by their path in the data folder
  (`crates/blyg-app/src/extensions/words.rs`).
- **Tour: the card keeps clear of what its step rings**, a web view up or
  not (`crates/blyg-app/src/onboarding/tutorial.rs`).

## [0.30.0] - 2026-12-04

Notebook mode, the private half of studio 0.75. A blyg can publish
privately by default, and Burrow now shows what that means everywhere you
publish and read: a Private source in Reading, cards marked private, a
publish button and sheet that say what your blyg will do, and Make public
for raising a post on purpose. The tour has a step for it in Publishing and
versions, and What's new starts there. The Agentic driver moves to 0.31.0.

### Added
- **Notebook mode.** A blyg can be private by default, and a post goes public only when you say so. Reading's sources pane lists **Private**, the reader view of your notebook, with how many private posts it holds. A private post is an ordinary post of yours everywhere else — it shows in the Feed and under Your blyg — and nothing sends it to Background.
- Private cards are marked `private` and offer no public link, no reply and no quote: no public route serves a private version, and a published post that quoted one would be refused.
- **Make public** on a private card asks first and names the public hoppers the post would appear in. Raising is a fresh publish at v1, never an edit of a status, and it cannot be undone.
- The Publish button says what your blyg will actually do: **Add version** on a blyg that publishes privately by default, **Publish publicly** on a private post, **Publish** otherwise. The publish sheet offers **Publish privately** (⇧⏎ in the note field, or a click) for a post that has never been published.
- A publish that names a private post, a blyg whose default this sign-in may not write, an attempt to make a published post private, and text drawn from a private post each say what happened and what to do — and never offer to publish publicly instead.
- `BLYGGER_FAKE_NOTEBOOK=1` makes the sample blyg a notebook with one private post, for looking at these screens.

## [0.29.4] - 2026-12-04

A security release with one change: the updater checks a release's signature
with `ed25519-dalek` 3 and `curve25519-dalek` 5.1.0, which clears
RUSTSEC-2026-0620. Burrow 0.29.3 was not exposed to it, for the reasons
below, and recorded it in `deny.toml`. This release removes that record by
removing the cause. Nothing changes on screen, and the key and signature
formats are unchanged, so every installed copy keeps updating as before.

### Security
- **The updater's signature check moves to `ed25519-dalek` 3, which clears
  RUSTSEC-2026-0620 at the root instead of recording it.** The advisory is an
  arithmetic bug in `curve25519-dalek`'s AVX-512 backend, where a scalar
  multiplication over an attacker-chosen point can give a wrong answer, so a
  valid signature under an attacker-chosen public key can read as invalid.
  Burrow was not exposed: 4.1.3 selects that backend only on a nightly
  compiler, `rust-toolchain.toml` pins stable, and no build asks for an
  `avx512` target feature or `-C target-cpu=native` (which matters for the
  Intel half of the universal Mac build and for Windows, the builds where
  AVX-512 exists); the updater also checks against a public key built into
  the binary rather than one an attacker supplies. The fix
  (`curve25519-dalek >= 5.1.0`) is out of reach for `ed25519-dalek` 2, which
  requires `^4`, so
  `crates/blyg-app/src/update/verify.rs` now verifies through
  `ed25519-dalek` 3 and `curve25519-dalek` 5.1.0, and `deny.toml` no longer
  carries the advisory's id.
- **Nothing about a published release changes, and a check now says so.** The
  key format (a raw 32-byte Ed25519 public key, base64, in
  `RELEASE_PUBLIC_KEY_B64`) and the signature format (the raw 64 bytes of
  `SHA256SUMS.sig`, as OpenSSL 3 writes them) are unchanged, so every
  installed copy keeps verifying every release it could verify before.
  `update/verify_tests.rs` holds that to fixed committed bytes: the embedded
  key's 32 bytes come back out identical, a signature made by
  `ed25519-dalek` 2 over a fixed `SHA256SUMS` line still verifies, and a
  tampered `SHA256SUMS` or a signature from another key is still refused.

## [0.29.3] - 2026-11-29

A fix release, led by a privacy fix. When the AI filled a `[TK]` gap, a
`[[id]]` (or a link to its address) naming your own draft, private post or
withdrawn post was read and sent to the configured AI provider as a source.
The studio refuses all three, and Burrow now does too, and says so at the
checkpoint. The same change makes AI generation read `[TK]` scopes through the
renderer, so a scope quoted inside code is an example again rather than the
gap that gets filled.

Deleting a draft or scratch note in the Posts list is instant, and the list
patches the one row a change moved instead of reading every post again. The
preview words its TK and transclusion refusals as studio 0.75.0 does. A
publish leaves the visibility to your blyg's own default unless you chose one,
and a settings change no longer drops the blyg's `defaultVisibility` or
`setupSeenVersion`. Nothing new to learn: the rest is groundwork — the
incremental engine (`crates/blyg-ivm`) behind the Posts list, and blyg-core's
private-items API that 0.30.0's Notebook builds on, which no screen uses yet.

### Fixed
- **AI: a post of your own is a generation source only once it is published.**
  A `[[id]]`, or a link to its address, naming your own draft, private post
  or withdrawal used to be read and fed to the configured AI provider. The
  studio refuses all three (`resolveTarget`), and Burrow now does too,
  saying which it is at the checkpoint so you can go on without it
  (`crates/blyg-app/src/ai/generate.rs`).
- **AI: a `[TK]` written inside code is an example, not a scope.** The TK
  generation path read the grammar with a second parser of its own, so a
  scope quoted in a code span shifted which scope a generation filled. It
  now reads scopes through the renderer, the one implementation of the
  studio's grammar (`crates/blyg-render/src/tk.rs`): a nested scope says
  what the studio says ("mark the text around the inner scope instead"), a
  `![[id]]` only the output names is no longer sent to the model as a
  source, and an `impyrt` scope — text generated elsewhere and pasted in —
  is refused instead of written over.
- **The blyg's `defaultVisibility` and `setupSeenVersion` round-trip.** A
  settings change from Burrow no longer leaves either behind.

### Changed
- **Posts: deleting a draft or scratch note is instant.** The row leaves the
  list the moment you confirm, instead of after the write has been to the
  store (and, for a draft the blyg has, to the blyg). If the write is refused
  the row comes back exactly where it was, with the same selection, and the
  toast says why. The list is no longer read again afterwards either, so what
  a delete costs doesn't grow with how many posts you have
  (`crates/blyg-app/src/app/posts_index.rs`).
- **The Posts list is kept, not read again, when a change says what moved.**
  The emitters that know which row moved (`create_scratch`, `create_stub`,
  `fork`, `promote`, `delete_draft`, `withdraw`, `set_responses`,
  `set_highlight`) send it with what it was, and the window now patches that
  row into the list it already holds through a `blyg-ivm` ordered index
  (`crates/blyg-app/src/vm.rs`, decided in
  `crates/blyg-app/src/app/posts_index.rs`) instead of searching the store
  again and re-sorting every post. Measured on the real store: a precise
  change costs 66 SQLite steps whether you hold 25 posts or 400, where
  reading the list again costs 1,589 and 21,089. Every other change — a sync
  that merged rows it didn't diff, a shelf move, anything with a search typed
  — still reads the list, as it must. The loose-ends line above the list is
  unchanged and still reads every post on a background thread: whether
  nothing points at a post depends on every other post, which no index here
  can do incrementally.
- **The preview follows studio 0.75.0.** A nested `[TK]` scope now says what
  to do about it ("mark the text around the inner scope instead"), marking a
  selection as generated works when the selection already holds a scope (each
  stretch around it is wrapped on its own, so nothing nests), and a quote or
  link naming a post that was published privately is refused with the
  studio's own reason, "item is private"
  (`crates/blyg-render/src/tk.rs`, `crates/blyg-render/src/transclusion.rs`).
- **A publish names a visibility only when you chose one.** With nothing
  chosen, the blyg's own `defaultVisibility` decides, so a notebook that
  publishes privately by default keeps doing so through Burrow. A publish
  that default makes private is never answered by publishing publicly.
- **Clearer refusals around private posts.** Text that quotes or links a
  private post is refused with the directive you wrote and the blyg's
  reason, not one flat message; a published post says to withdraw rather
  than reporting a conflict; text a generated passage drew from a private
  post may only publish privately; and a sign-in that can't write private
  items says which permission is missing, and whether the blyg's default or
  your own choice made the publish private.

### Security
- **RUSTSEC-2026-0620 (curve25519-dalek) does not reach Burrow's update
  signature checks, and is recorded rather than worked around.** The advisory
  is an arithmetic bug in the AVX-512 backend: on that backend alone, a
  scalar multiplication over an attacker-chosen point can give a wrong
  answer, so a valid signature under an attacker-chosen public key can read
  as invalid. The `serial`, `fiat` and AVX2 `simd` backends are unaffected.
  Burrow reaches the crate at 4.1.3 through `ed25519-dalek` 2, which
  `crates/blyg-app/src/update/verify.rs` uses to check a release's signature,
  and **4.1.3 selects the AVX-512 backend only on a nightly compiler** —
  `rust-toolchain.toml` pins stable 1.100.0, no build passes
  `-C target-cpu=native` or an `avx512` target feature. (An earlier
  version of this entry also said the macOS builds are ARM; the Mac release
  is universal and includes an Intel build, so that reason never held, and
  the two above are the ones that do.) The updater also verifies
  against a public key built into the binary, not one an attacker supplies.
  The fix is `>= 5.1.0`, published the same day, which `ed25519-dalek` 2
  cannot take (it requires `curve25519-dalek ^4`, and 4.2.0 is yanked), so
  moving to it means `ed25519-dalek` 3 — a major bump of the crate that
  verifies signatures, which belongs in its own change rather than riding
  along with an unrelated one. `deny.toml` carries the advisory's id with
  that reasoning until then, and `cargo deny` fails again once the entry
  stops matching.

### Development
- **Private items: the core of a notebook.** blyg-core can publish a post
  privately (contract 7.0.0's `visibility`), keeps its private history
  (p1, p2, …), lists the private items it holds and refuses what the blyg
  would refuse — before sending it. The surface for it:
  `Backend::publish_privately`, `private_state`, `private_items`,
  `private_versions`, `private_history_served`, `item_hoppers` and
  `default_visibility` (`crates/blyg-core/src/backend.rs`), answered by the
  store in `crates/blyg-core/src/store/private.rs`. No screen calls it yet:
  only the sample data (`crates/blyg-app/src/fake/private.rs`) does. The
  Notebook UI that uses it comes in 0.30.0.
- **Tests: a case in a GPUI property test closes its window, and the app's
  globals are set once.** The reading list's read-mark agreement oracle
  (`crates/blyg-app/src/reading/read_mark_agreement_tests.rs`) runs 128
  histories twice over in one GPUI app, and left every case's window open
  and re-ran `bind_keys` per case — so a refresh drew every window a case
  had ever opened, through a keymap each case made one table longer, and
  every case's `LiveBackend` (two SQLite connections and a writer thread)
  stayed alive. A case cost 271 ms at the start of the run and 1,080 ms
  thirty-two cases in; it now costs the same at both ends, the test goes
  from 264 s to 32 s, and blyg-app's suite from ~264 s (bounded below by
  this one test) to 75 s. Same 128 cases, same six properties, same
  histories. Closing the window also drops the backend, and so both SQLite
  connections, before the case's `TempDir` is removed, and joins the typing
  writer: 256 of each used to stay alive to the end of the test, with the
  databases' files unlinked under them.
- **The same oracle's calibration now has a case that is certain, not
  merely likely.** The fault it was calibrated on — `r.refilter()` gone
  from `MainView::read_marked`, which leaves All unread listing a post it
  has just marked read — was caught by three of four runs of the drawn
  histories and missed by the fourth, because the runner is seeded from
  entropy and reaching the state needs All unread to be picked *and* a
  later mark to raise a listed row. The minimal history it shrinks to (one
  held row, two events) is now
  `a_mark_in_all_unread_stops_listing_the_row_it_read`, which runs every
  time and asks the same six properties through the same path. The search
  still draws 128 fresh histories; nothing was narrowed to make the
  calibration repeatable.
- **Known residual, Windows.** The per-case setup that is left is
  `crate::test_wait::settle`'s twenty 2 ms sleeps (15 s of the test's 32 s
  on macOS, 10 s of it real sleeping). `std::thread::sleep` on Windows
  honours the system timer period, typically about 15.6 ms, so the same
  twenty rounds cost roughly 0.3 s a run there instead of 0.04 s — about
  80 s over the test rather than 15 s. Left alone deliberately: `settle`
  waits for background work that has already started, and no cheaper
  condition for "the view's startup work has landed" was identified.
- **Known issue, Windows: the 128-case agreement search does not run there.** It
  hangs and takes the whole test binary with it — CI showed 631 tests completing
  in the three minutes before it started and none after, then the 90-minute job
  timeout. The written case runs on both platforms, so the fault this oracle is
  calibrated against stays covered; what Windows loses is the random search. The
  suspected cause (unverified) is `remove_window()` waiting on a platform event a
  headless runner never delivers.
- **`app.rs` shrinks: core events move to `app/core_events.rs`.** The first pull
  after connecting, the core-event batch handling (`coalesce_core_events` and
  its tests) and the signed-out flow now live in their own `impl MainView`
  file, and `shake_offset` joins the chrome in `app/chrome.rs`. `app.rs` fell
  from 1167 to 909 lines and `APP_RS_MAX_LINES` with it, with no slack left
  over: a ratchet with room to grow is the thing it exists to prevent. No behaviour change.
- **A test build's timestamps never tie, so a work count can be asserted as
  an equality.** `blyg_core::util::now_iso` is millisecond-granular, and a
  loop that seeds posts writes far faster than that: 200 posts through
  `create_draft` came out on **7** distinct `updated` values. Burrow's Posts
  list sorts by `updated` (`crates/blyg-app/src/vm.rs`'s `place`), so the
  length of the ordered index's run of equal sort keys — and with it what a
  step costs — was a function of how fast the machine ran. Two work-count
  equalities went red on it, `[22, 20]` and `[26, 30]`, both on a loaded
  runner and neither reproducible on an idle one. A build with
  `test-support` now stamps with `max(now, last + 1)`
  (`blyg-core/src/util.rs`'s `stamp_ms`), so nothing a process writes ties.
  A shipped build keeps the real clock: there, tied rows order by local id,
  which rises with the clock too, so the order comes out the same and only
  the cost of the tie-break moves. The fix is at the clock rather than in
  the tests because one of the two keys was the product's own, which a test
  cannot change without giving up what it is checking.
- **Three claims that had gone backwards.**
  `crates/blyg-core/tests/it/crate_graph.rs` said nothing depended on
  blyg-ivm and described its input as "batches of weighted changes" — the
  design that crate explicitly rejected; it now states the derivation
  (`delta.rs`), and that blyg-app and blyg-web depend on it. The docs site's
  architecture page said "a workspace of four crates" and listed four of
  twelve. And `doc_paths.rs` now says in its own module docs that `docs/` is
  outside what it reads, so the backticked paths in `docs/SPEC.md`,
  `docs/IVM.md` and their siblings are on trust, and why widening it is a
  job: those pages name around sixty of the reference Worker's own sources.
- **The FTS-upkeep test waits for the last thing an upkeep writes, not the
  first.** `Store::fts_upkeep` records which thread it ran on before it
  weighs anything and writes `fts.weighed_at` only after weighing every
  table, so a test that waited for the thread name and then asserted the
  weighing had happened was racing the typing writer across the whole weigh
  loop. It passed locally and failed on a loaded CI runner
  (`crates/blyg-core/src/store/fts_tests.rs`).
- **Conformance re-run at blygger-spec `f74e484`** (the toolkit at spec
  revision 25 and studio 0.75.0): the reader suite's 112 cases and the
  schemas suite's 28 grammar cases, with the parity corpus re-generated
  against blygger-studio v0.75.0 (`docs/CONFORMANCE.md`, `docs/RENDER.md`).
- **CI's Windows-wording pass runs the tests Windows never runs, and those
  only.** It ran blyg-app's whole suite a second time with every UI string
  spelled as Windows shows it: 1302 tests, 220s, the same 220s the `check`
  job had just spent on them. A test that runs on both platforms already gets
  Windows' wording from the `windows` job, which runs the same `cargo test`
  natively, beside the macOS job and minutes earlier; what only this pass can
  read is the Windows spelling of a test Windows never runs — the updater's
  notices, whose tests drive `ditto` and `codesign`. There are 30 of those, so
  the pass now names them on its command line (3.2s locally against 66.6s for
  the whole suite) and `crates/blyg-core/tests/it/wording_scan.rs` walks
  blyg-app's module tree for `#[cfg]`s macOS keeps and Windows drops and fails
  when one of them isn't named. The keymap tests Windows doesn't compile moved
  into `keymap::mac_only` so the pass covers new ones with no command to edit.
- **The cache-prune job no longer waits for the timing reports.** It reads
  nothing they produce, and it can't delete a cache that isn't saved yet, so
  waiting only moved the prune seven minutes later — into the window where a
  lockfile change has two generations of caches alive at once. Shortening
  that window is the whole of the change. How near the peak comes to
  GitHub's 10 GB is deliberately not claimed here: one generation measures
  6.12 GB today, the second generation's sizes are not measured yet, and
  whether the documented limit is decimal or binary moves the answer by
  more than the margin it is being compared against. What is measured is
  the eviction order — LRU by last access, and the two release caches are
  the least recently touched, because only a release run restores them
  (`scripts/ci-cache-prune.sh`).
- **How to write a test that bounds work, not just results**
  (`skills/work-counting/SKILL.md`). The counter has to live in the type
  that performs the work: a count the code under test reports about itself
  passes on the very defect it was written to catch. Two cases a week apart
  say so. Proving `source_note`'s lazy `SyncState` kept the store off the
  keystroke path needed the count taken inside the backend — the
  closure-call count passed on the eager version — and holding
  `crates/blyg-ivm`'s index to the change rather than the collection needed
  the count inside the element's comparison, because `iter().nth(k)` walks
  every element while reporting one row touched. The skill also asks a cost
  test to be calibrated by putting the slow shape back and watching it fail,
  to bound work per bit of collection size where a logarithm is real rather
  than asserting a flat equality correct code would break, and to state what
  the bound cannot see.
- **Live queries: an incremental-view-maintenance engine, `crates/blyg-ivm`.**
  Batches of keyed changes in, the changes they caused out, so an edited row
  costs the change rather than a walk of the collection on screen. It
  depends on nothing, and what proves it on its own is its oracle — a law
  against from-scratch recomputes over generated histories, with
  deliberately-wrong operators to show the law can fail. `delta.rs` is the
  change itself (what a row was, what it became, and the canonical form
  that holds one change per key and is therefore safe to apply in any
  order); `ops.rs` holds a filter, a value rewrite, a
  one-row-to-many-groups fan-out, a group count, an ordered index that
  answers `len`, `at`, `rank` and `range` for a virtualised list, an inner
  and a left join, a union, a winner-per-group and a filter whose predicate
  the caller can change; `history.rs` holds the two orders that are
  functions of the history rather than of the latest collection;
  `work.rs` counts what a step cost, from inside the element type so that
  an operator cannot flatter itself.
- **The instant delete is a layer, not an edit.** `blyg-ivm` grew an
  optimistic overlay (`crates/blyg-ivm/src/overlay.rs`): the pending row and
  the confirmed row are two rows under one key, a `Union` and an `ArgMax` pick
  the pending one, and so a confirmation publishes nothing at all and a
  failure is the confirmed row the overlay never threw away. Every pending
  change ends confirmed, superseded or rolled back — nothing can stay pending
  for ever (`crates/blyg-ivm/src/overlay_tests.rs`).
- **The optimistic overlay grew transactions.** Several proposed changes can now
  be shown, confirmed and undone as one unit
  (`crates/blyg-ivm/src/overlay.rs`): `Overlay::transact` admits them whole or
  not at all, publishes one batch with a delta per row, and a failure puts back
  every row the transaction still holds in one more batch, so a list never
  shows half a user action. A one-row transaction *is* a proposal — `propose`
  is that door with one ask — so there is one path and not two. Each row still
  settles against the collection on its own, because the authority arrives one
  row at a time and holding a known-stale row on screen to wait for the rest
  would be worse; the overlay's module docs argue that against the
  alternatives. Every transaction ends confirmed, superseded, rolled back or
  retired by a whole read, and nothing can stay pending for ever
  (`crates/blyg-ivm/src/overlay_tests.rs`).
- **Nothing in the app deletes more than one post**, so no multi-row action is
  wired to it: `ListModel::propose_deletes` is the door `propose_delete` is one
  ask of, and `crates/blyg-app/src/app/optimistic_tests.rs` drives two writes
  through it as one transaction against a real store.
- **Core events carry the changed row.** `CoreEvent::ItemRows` names
  exactly the item rows a change moved, each with what the row was and
  what it became (`crates/blyg-core/src/row_change.rs`), so a consumer can
  maintain a view without reading the list again. The coarse
  `ItemsChanged` and `ReadingChanged` stay and still mean "read it again",
  which is all a sync that merged rows it didn't diff can honestly say;
  `CoreEvent::coarse` pairs the two so a consumer that re-reads handles
  both alike. Eight emitters in `crates/blyg-core/src/live.rs` are precise
  (new notes and stubs, forks, promotion, deletion, withdrawal, the
  responses and highlight choices); every other emitter, and the whole
  reading list, stays coarse. `crates/blyg-app/tests/ivm_events.rs` keeps
  a `crates/blyg-ivm` pipeline from nothing but these events and checks it
  against a from-scratch recompute.
- **blyg-ivm: the note on why keyed deltas beat a weight per row is
  re-derived for the operators the crate now has, and the property it rests
  on is checked.** `delta.rs` argued that a weight bought nothing because,
  with no join, no union and no re-keying, a row could never arrive twice.
  All three premises are false — `Join`, `LeftJoin`, `Union` and the
  re-keying `FlatMapKeys` are in `ops.rs` — and the conclusion holds for
  another reason, which is now what the paragraph says. Every operator's
  output key either keeps the input key, **extends** it (`FlatMapKeys`
  publishes `(group, key)`, `Join` `(left key, right key)`, `Union`
  `(side, key)`), so the re-keying is injective and two input rows cannot
  land on one output key, or names a **group**, where one row per group is
  the answer and the multiplicity is in the value: `CountBy`'s value *is*
  the count, so the crate does have a weight — in a row, where it can be
  read, retracted and refused (`Illegal::CountBelowZero`). `ops.rs`'s
  module docs hold that as a table, and `ops_tests`'s
  `every_operator_says_what_key_it_publishes` keeps it true of the file: a
  new `pub struct` there fails until it names the type its step publishes
  and which of the three its key is, with the classification checked
  against the type rather than taken on trust. The shape that would break
  the argument is a key that *projects* the input key over a collection of
  input rows, and `the_group_alone_could_not_be_the_key_and_canonical_is
  _where_it_would_show` is that loss, constructed. No operator was
  changed and no behaviour with it; `two_rows_in_one_group_keep_their_own
  _output_keys` is the case `FlatMapKeys` had no test for, two keys
  meeting in one group rather than one key moving between groups.
- **The same table, and the same guard, over `history.rs` — and the
  guard's own scope is now derived rather than conventional.** The scan
  read `ops.rs` alone, so it classified nine of the crate's eleven
  operators and said nothing about `history.rs`, which is where the next
  ordered or paced operator would go. `KeepOrder` and `PaceLayered` are
  now rows of a table in their own module docs, publishing
  `Batch<usize, (K, V)>` under a fourth word, **ranks**: a rank is an
  index into the order the step publishes, so it holds one row by
  construction, and the delta's value carries the row's own key, so a
  consumer can still say which row a rank now holds. Both halves are
  checked — a `Batch<usize, V>` is refused. On top of that,
  `no_operator_lives_outside_the_scan` walks the crate's `src/` and
  refuses any product file outside the scan that declares `pub fn step`,
  or that publishes a `Batch<…>` from a `pub fn` return or a `pub type`
  under any key but the input `K`. A file added before it is even wired
  into `lib.rs` fails, which is how it was calibrated. What it proves in
  passing is worth saying: `overlay.rs` publishes batches without a
  `step`, and does so under the input key — checked, not exempted.
- **The oracle said six laws and states seven.** `enum Law` has (a) to
  (g) plus the refusal precondition, so three claims in
  `tests/oracle/mod.rs` were stale — refusal as "a precondition of all
  six, not a seventh law" (wrong twice: all seven, and it would be an
  eighth), and the enum's own two. Two others that say "six" are right
  and stayed: `laws_of_stage` really checks (a) to (f), and the replay
  law really is six, because the history operators have no
  `reparameterise` and (g) is not a claim that can be made about them.
  Both now say *which* six, so the next reader cannot take either for the
  crate's total. One more in `fault_tests.rs` was stale the same way.
- **`Law::all()` is now derived from the declaration.** `Law::bit`'s
  exhaustive `match` forces a new law to be *acknowledged*, but nothing
  forced it into `Law::all()` (a literal array) or into `Laws::ALL` (a
  literal `0xff`) — and a law missing from the first has no control
  calibrated against it, while one missing from the second is checked by
  no property run at all, both with every test green. That is `FAULTS`'s
  failure in another shape, so `every_law_is_one_the_harness_asks_on_its
  _own` reads the variants out of the `enum Law` declaration and asserts
  `Law::all()` lists each one, and that `Laws::ALL` has every law's bit.
  No count was raised or lowered to make anything agree.
- **A `next(self) -> Option<Self>` chain is checked for its shape, not its
  length** (`crates/blyg-core/tests/it/chain_scan.rs`). Two agent waves
  each added five faults to blyg-ivm's oracle and each raised its `FAULTS`
  ratchet 13 → 18; git merged the two identical constants with no conflict
  at all, the union of the two chains ended twice, and `Fault::all()`
  walked the first wave's tail, counted 18 and agreed with the constant —
  five faults uncontrolled with 153 tests passing. The scan requires one
  head, one tail, no fork and a walk that reaches every variant the match
  names, which is not a quantity a merge can satisfy by moving both sides
  at once. `the_merge_that_spliced_two_tails_is_caught` holds that merge
  verbatim.
- **How to use the incremental-view-maintenance engine**
  (`skills/burrow-ivm/SKILL.md`). When to keep a view instead of re-reading
  it and what adopting that costs; the **whole operator inventory**, which
  exists because two agents in a row reasoned about the engine from the
  part of it they had read, concluded `blyg-ivm` has no join, and committed
  that as a fact — it has `Join` and `LeftJoin`, both with fault controls;
  what each of the laws (a)-(g) and the replay law asks of someone writing
  an operator, and why (d) is the only one that can see a leak; the real
  path from a precise `CoreEvent` carrying a previous value through
  `blyg_core::row_change` to the one function that decides step-or-re-read
  (`crates/blyg-app/src/app/posts_index.rs`) and the tests that prove it;
  the optimistic overlay as `Union` -> `ArgMax` -> `MapValue` -> `Filter`,
  where the exact undo is `ArgMax` naming the runner-up and a confirmation
  is a no-op because `MapValue` drops a no-op update; and the calibration
  discipline — neuter your own fix and watch the named test fail. Each trap
  carries the instance that earned it, including the clock-derived sort key
  that turned `main` red and the `FAULTS` ratchet two agents raised to 18
  when the truth was 23, which a clean git merge and 153 passing tests both
  agreed with.
- **The incremental engine is in the instructions an agent reads first.**
  `CLAUDE.md`'s crate list named blyg-core, blyg-ai and blyg-app and left
  `crates/blyg-ivm` out, so a crate with 170 tests that two crates depend
  on was invisible in the file every agent is told to read first. It has a
  line there now, pointing at `docs/IVM.md`: what the engine is, why a
  change is a keyed delta rather than a row and a weight, what the laws
  (a) to (g) each catch that the others cannot, why an operator is never
  the authority on its own answer, why being right and being cheap are two
  claims, and what was deliberately not built — weights, a count's
  reparameterise, most of the studio's pace-layered inputs, an optimistic
  anything but the delete, an incremental loose-ends summary.

## [0.29.2] - 2026-11-28

Burrow speaks blygger-studio's API contract 7, which studio 0.73 to 0.75 serve.
Nothing here is new to use. Contract 7 moved a blyg's private posts behind a
permission of their own, `owner:private`, and this release is about what the
absence of that permission meant: a sign-in made before studio 0.73 hasn't got
it, and such a sign-in doesn't meet a refusal — a private post is simply
*absent* from the blyg's lists, which is exactly how a deleted one looks. So
Burrow no longer deletes a post of yours for being missing from a list; Saved
syncs again for sign-ins made before studio 0.73; and a sign-in that can't see
your private posts says so and offers to sign in again, instead of advising an
update that wouldn't have helped.

The Background lens is read when the blyg has moved rather than on a timer,
which takes the reads of the one route a studio doesn't short-circuit down by
about 30x while Burrow sits open and idle, and about 5x while you are reading —
your own read marks move the list, and that is a change worth following. Saved
holds 1,000 entries now, not 50. And two browsing fixes let a minified page's
link, and a page whose CMS offers oEmbed, name their item again.

### Added
- **Burrow says when your sign-in can't see your private posts, and what to
  do about it.** A blyg on studio 0.73 or newer keeps private posts behind a
  permission of its own, and a sign-in made before that studio hasn't got it:
  the posts aren't refused, they're simply absent, so Burrow stops removing
  anything of yours on a list's word. It now says so once a session, and
  names the fix — sign in again from Connect… in the Burrow menu allowing
  every permission, or make a token with the private permission in Blyg ›
  Client Access…. Only when your blyg actually offers the permission, which
  Burrow reads from the blyg's sign-in metadata rather than from any version
  number.

  One name for that permission throughout, too — the word your blyg's own
  Client access page prints. In one sign-in you could meet it three times
  over: the blyg's refusal named the wire scope (`owner:private`), the notice
  called it "the private permission", and the line saying what a token needs
  ran "…manage, and `reading:state` and private where offered", with two
  `and`s in a row. A refusal now names the permission the way the page you're
  sent to does, and the Connect sheet asks for the same list as that refusal
  rather than a second copy of it that had never heard of `private`.

### Changed
- **Burrow speaks blygger-studio's API contract 7** (studio 0.73 to 0.75), and
  asks a blyg for the `owner:private` permission at sign-in. A studio that
  doesn't offer it is unaffected: Burrow only asks for the permissions a blyg
  lists. A blyg's saved posts are kept on Saved up to 1,000 now, not 50.

### Fixed
- **Studio 0.73 and newer: a post of yours missing from the blyg's lists is no
  longer deleted here.** Contract 7 moved private items behind a permission of
  their own, `owner:private`, which a sign-in made before studio 0.73 doesn't
  have. Without it a private item isn't refused, it is simply absent: left out
  of item lists, the counts, search, your own reader sources and hopper
  memberships, and answering like an id no post has. Burrow reads the
  permissions its sign-in holds (`scopes` in `GET /api/capabilities`) and, while
  that permission is missing, removes nothing of yours on the word of a list
  (`api::hides_items`, `crates/blyg-core/tests/it/private_scope.rs`). Sign in
  again and the next check starts pruning without a restart.
- **Saved keeps syncing on studio 0.73 and newer, and never says it synced
  something it kept here.** Burrow held back the removals a blyg's lists would
  make for two different reasons — the studio speaks an API contract Burrow
  doesn't know, or the sign-in hasn't got the permission the blyg keeps private
  posts behind — and told them apart nowhere. So a sign-in made before studio
  0.73 was treated as a blyg from the future: Saved stopped sending the blyg
  anything, said "Changed here · kept on this computer until Burrow is updated"
  (an update would not have helped), and, where a queued change drained without
  being sent, said "Synced with your blyg." about a change that never left the
  computer.

  The two reasons are now one decision that carries which it is (`api::Held`),
  so each surface says the true thing. Saved is *sent* on any contract Burrow
  knows, whether or not the sign-in can see every entry: the contract has `PUT
  /api/shelf` keep the entries a sign-in cannot see in their places, so a
  replace from such a sign-in can't drop another device's private entry. And
  Saved never reads "Synced with your blyg." while the list here isn't the one
  the blyg agreed.
- **Reading › Saved says whether Saved reached your blyg.** The four lines
  that say where Saved stands — synced, syncing, kept here until Burrow is
  updated, kept here because this sign-in can't change it — rendered in
  exactly one place: Saved's own sheet (⌘B), which lists your own posts.
  Reading › Saved, where the posts you save from other blygs are and where
  you go to look at Saved, showed no sync state at all, so the fix above was
  invisible precisely where people keep Saved. The line is under the Saved
  header in the Reader now, and it is the same line, from the same place
  (`reading::shelf_lens::source_note`), so the two can't drift apart.
- **Burrow lets the blyg's own poll set the pace, instead of a timer.** A
  studio short-circuits a conditional read only for the operations in its
  allow-list; `GET /api/reading`, which the Background lens is read through, is
  deliberately left out, because the lens can depend on an import that
  advances no counter. It is built and hashed in full before the `ETag` check,
  so a 304 saves the body and costs the blyg every row it walked — about 16,000
  on a small node. Read once a minute, that was roughly a million database rows
  an hour while Burrow was open, enough to spend a free Cloudflare D1 tier in a
  few hours.

  Burrow now watches with a read the studio *does* short-circuit (`GET
  /api/reading/imported`, which costs the blyg nothing when nothing changed),
  and reads the lens only once that says the list has moved — so about as often
  as the blyg's own half-hourly poll of the blygs you follow lands something,
  and never oftener than every five minutes (`sync::BACKGROUND_GAP`; fifteen on
  `sync-cadence = low`). Your own moves still show at once, Sync now still
  re-reads everything, and new posts still arrive within a minute of the blyg
  having them.
- **A blyg that records AI disclosure itself is asked once a session, not once
  a save.** Studio 0.73 stopped accepting a client's generation provenance,
  because the studio owns it now. Burrow used to meet that refusal with a
  four-step retry ladder and two saves — up to six requests where one would do,
  a bound counted off the ladder rather than measured, on every save of a post
  with generated text. A body that refuses the field
  outright is now told apart from one that refuses its contents, and the answer
  is kept for the session (`api::refuses_key`). A blyg that takes disclosure
  again is believed at the next launch, so one refusal can't end disclosure
  there for good.

  The notice it raises says it in the writer's words. It used to read "…so a
  blyg a scope drew on is never told", which asked someone in the middle of a
  draft to know that a gap's instruction is called a scope. It now says that
  the blygs the text read get no credit and no mention.
- **A notice that waits for you can be dismissed from the keyboard, and says
  how.** Three notices stay on screen until they're dismissed — your blyg
  runs a newer studio, this sign-in can't see your private posts, this blyg
  records AI disclosure itself — and a click was the only thing that cleared
  any of them, which nothing on the card said. esc clears one now, and the
  card's last line says so. With no notice up, esc still does exactly what it
  did before: the key goes straight back to whatever was going to handle it.
- **Browsing: a link to a minified blyg names its item again.** A static-site
  minifier leaves off the quotes a value doesn't need, so a Hugo-built page's
  item link reads `<link rel=alternate type=application/json href=…>`
  (§5.8). The probe that classifies a link read a value only when it was
  quoted, so such a blyg's posts were never recognised behind a link, and
  nothing said why. It now reads a value in each of HTML's three forms —
  double-quoted, single-quoted or unquoted, which ends at whitespace or `>`
  — as protocol 0.4 §15.4 step 1 asks and the studio's own reader does
  (`crates/blyg-core/src/browse/probe.rs`).
- **Browsing: a link to a page with an oEmbed link names its item again.** A
  page whose CMS offers oEmbed autodiscovery carries
  `<link rel="alternate" type="application/json+oembed" …>`, usually before
  the item link. The probe that classifies a link took any `type` beginning
  with `application/json`, so it read the oEmbed answer, found no blyg item
  in it, and remembered the link as naming none for a week. `type` is now
  compared as a media type with its parameters set aside, as protocol 0.4
  §15.4 step 1 asks: `application/json; charset=utf-8` counts,
  `application/json+oembed` doesn't
  (`crates/blyg-core/src/browse/probe.rs`).
- **Sample data: the sample conversation's quotes read as quotes in the
  Reader.** The four-post conversation the tour's Catch up step opens, and
  Lin's “Worth rereading”, showed `![[id]]` as text; their HTML is baked
  as a blyg bakes it now.
### Development
- **The e2e suite tests pruning again.** Its token asked a studio for five
  permissions and never gained `owner:private`, so against a studio 0.73 or
  newer every list removal was withheld and every assertion about a row going
  away passed without testing anything. It asks for six now, down a ladder for
  older studios — six, then without `owner:private` (before studio 0.73), then
  without `reading:state` (before 0.39) — the way `oauth::Discovery::scope`
  keeps only what a blyg's `scopes_supported` lists
  (`scripts/e2e-wrangler.sh`).
- **Sample backend: each feature's answers live in its own file.** The
  sample backend's `Backend` methods are inherent methods in
  `crates/blyg-app/src/fake/<feature>.rs`, beside its sample data
  (`fake/<feature>_seed.rs`), and `crates/blyg-app/build_forwarding.rs`
  writes `impl Backend for FakeBackend` from the trait. A required method
  with no answer fails the build, naming it. A new `Backend` method no
  longer touches `fake.rs`.
- **Check: sample HTML is what a blyg would serve.** `fake/sample_html_tests.rs`
  walks every sample reading row, the Background lens and the pinned
  versions, and fails on a raw `[[`, `![[` or `[[+` outside code.
- **Timing reports run one at a time.** CI's `timing` job ran every report
  in a test binary at once (four in blyg-core's perf target, six in
  blyg-app), so each report timed the others: over 29 runs every measure
  spread 2.4x to 5.6x, the measures moved together, and four of them
  overran, the worst in 10 of those runs. `scripts/check.sh timing` now
  passes `--test-threads=1`, and `crates/blyg-core/tests/it/timing_scan.rs`
  keeps it there, holding on what the command does rather than on the label
  above it. The first serialised job overran one budget, by 0.3%.
- **A report step whose runs are samples of one quantity is read against
  its fastest run.** `blyg_core::wait::Budget::fastest` runs a step three
  times and takes the quickest, so one descheduled run no longer fails a
  report: an unchanged merge, a row's facts, the neighbourhood map and the
  sources pane go through it. A step that leaves something behind for the
  next run to find is timed once instead, a cache inside what it calls
  included — every `Store::reading()` here fills one, and after a write
  only the first call does the refresh its label names. A fastest-of line
  prints the runs it chose from and says so when they fall rather than
  sitting together, which is what tells the two apart.
- **Opening a post is budgeted at 230 ms.** Its awake time varies about 2x
  between runs, more than anything else in its report, because the poll
  rounds it needs depend on how soon the thread writing the read mark is
  scheduled; the budget is 1.5x the worst of three serialised figures.
- **The reorder report no longer re-times the quadratic scan it replaced.**
  That cost 7.8 s of every timing run to re-prove a settled fact; that the
  two agree is `keep_order_matches_the_pairwise_scan`, which runs in the
  blocking job on every pull request.
- **Opening a post is budgeted on work, not waiting.** The reading screen's
  report measures the time its thread spent awake rather than the wall
  clock it spent waiting on the thread that writes the read mark — the
  pauses a wait makes are a fixed cost of waiting, and budgeting them made
  this the report that overran most often.
- **The subscribe-guard scan reads Burrow in a browser's e2e too.** Every e2e
  subscription has to be bound to a drop guard that names it, so a test that
  panics first doesn't leave it behind for whatever runs next to meet as a 409
  "already subscribed". The scan read blyg-core's e2e directory and nothing
  else, so neither subscribe in `crates/blyg-web/tests/e2e.rs` had a guard: in
  the studio 0.75.0 run its Shelf test panicked before its own `unsubscribe`,
  and the only other test in that file then failed with a 409 that said nothing
  about its own cause. Each source now has its own test in
  `crates/blyg-core/tests/it/e2e/subscribe_guard.rs`, because the guards a file
  may use live in its own test binary, and the web e2e keeps an `Unsub` of its
  own. `crates/blyg-app/src/switcher_e2e.rs` stays out of the scan and the
  module says why: its subscribe is made only when the blyg isn't already
  followed, and the subscription is kept when it was, so there is nothing for a
  guard to name.

### Not verified
- **The cheaper Background lens doesn't help a blyg whose imported reading
  list is empty.** The saving above comes from watching `GET
  /api/reading/imported` and reading the lens only once that says the list has
  moved. Where the imported list is empty — a blyg that follows nobody, or
  whose first imports haven't landed yet — no page of it carries a row, so the
  walk records no mark, starts whole on each pull, and reports the list as
  moved every time: the lens is read exactly as often as before. Such a blyg's
  lens still holds its own posts, so it isn't cheap by default. This is cost,
  not staleness — Background is never stale there, only re-read — and it is
  left as it stands, with nothing pinning the present behaviour in a test,
  because that behaviour may itself be the bug
  (`crates/blyg-core/src/sync/walk.rs`, `crates/blyg-core/src/sync/mod.rs`).

## [0.29.1] - 2026-11-24

The release attaches Burrow in a browser again, as a signed zip, so an owner
can put it on their blyg without building it. The desktop app is unchanged.

### Added
- **Releases: the web app's zip is back.** Each release again attaches
  `Burrow-web-<version>.zip` (and the version-less `Burrow-web.zip`), one
  `burrow/` folder covered by the signed `SHA256SUMS`, so an owner can serve
  Burrow in a browser from their blyg without building it
  (`site/src/web-self-host.md`). 0.26.0 to 0.29.0 had none;
  `.github/workflows/release.yml` builds it with `crates/blyg-web/serve.sh`.

## [0.29.0] - 2026-11-24

Burrow writes your Agentic feed's edition with its own AI, Burrow in a browser
is back and was tuned against the studio's own pages until it felt as smooth,
and a usability pass taken on an unlocked screen fixed what 0.28's missed:
narrow windows, unreadable accent text, Windows key names and the tour.
Generating now reads a gap's links first (studio 0.70–0.71), extensions can
add picker tabs, and Retry reads re-reads the lists on screen.

### Added
- **Agentic feed: Burrow's own AI writes the edition.** Your blyg's own
  assistant isn't built yet, so the tab stayed "No edition yet". Now ⌥⌘E in
  the Agentic feed tab (Ctrl+Shift+J on Windows; Blyg › Write an Agentic Feed
  Edition Now; or the line above the tab) has the provider you set up in
  Settings › AI write one: a title and lede, a lead, sections and briefs, each
  post with a headline, a summary and why it's there, signed "Burrow ·
  <provider>". Settings › Agentic feed (`agentic-writer = after-sync`) writes
  one in the background after a sync that brings new posts, at most every 3
  hours (`agentic-writer-gap`), with `agentic-writer-provider` and
  `agentic-writer-model`. Off by default. It sends the titles and opening
  words of up to 60 unread or new posts, and your blyg's Agentic feed prompt,
  to that provider, and the edition to your blyg, only where your sign-in may
  write one (`putAgentic`). A reply it can't use is said, and nothing is sent.
  `crates/blyg-core/src/agentic_write.rs`,
  `crates/blyg-app/src/reading/agentic_writer.rs`.
- **Burrow in a browser is back.** The web app (`crates/blyg-web`), removed
  in 0.26.0, is served again by your blyg at `{mount}/burrow/` and speaks
  studio 0.69 (contract 6; contract 5 still works). It finds the API beside
  itself at `{mount}/api`, so a blyg under a path works without the
  host-root `/api` that studio 0.65 dropped. With no `/api/changes`, it
  refreshes by conditional reads: each list asked with `If-None-Match`, an
  unchanged one answering a bodyless 304 that the page reads as what it
  already holds, and the reading list asked only by its first page until
  that moves. Reading has studio 0.68's tabs: Feed (in the blyg's reader
  order, pace-layered or chronological, chosen in the sources pane), Mentions,
  Agentic feed, Saved (the shelf), Background and Raw. Not in the web app
  yet: syndication as native 0.28 has it, full-text search, the dictionary and
  the Agentic feed's helpers (`site/src/dev/web.md`).

- **Picker: extension tabs (studio 0.71's picker sources).** An extension's
  manifest can add `[[picker-sources]]` tabs to the `[[` / `![[` popup and
  ⌘K's quote panel, after Burrow's own "items". Burrow asks the extension
  (`extension/picker.search`) 150 ms after the last key; its results are
  item ids only (others and repeats are dropped, at most 50), and ⏎ writes
  `[[id | label]]`. A tab is shown only for the forms it declares, the one
  you pick is remembered for the session, and an extension's error is said
  in the picker. `crates/blyg-ext/src/picker.rs`,
  `crates/blyg-app/src/composer/picker.rs`, `docs/EXTENSIONS.md`.
- **Reading: Retry reads, which also re-reads the lists (studio 0.71).** A
  read that failed (Responses, a post's history) now says so with **Retry
  reads** beside it, and **Blyg › Retry Reads** does the same from anywhere.
  It asks your blyg again (a pull), reads again what failed on screen, and
  re-reads every list on screen: your posts, the reading rows and the unread
  counts, as the studio's "retry reads" now reloads the page's lists too. One
  runs at a time; one that fails again says why.
  `crates/blyg-app/src/reading/retry_reads.rs`.
- **AI: Burrow's own providers read a gap's links first (studio 0.71).**
  ⌘G with codex, Claude Code, a CLI or an API key now does what your blyg
  does since studio 0.70: before writing, Burrow reads the links you placed
  in the instruction or the post. A `[[id]]` link, or the address of a post
  on its own blyg, is the post Burrow holds; any other http(s) address is
  fetched (at most 8 pages and 8 linked posts, 15 s and 4 MB a page, HTML
  and plain text only, no cookies), its text cut at 30,000 characters and
  given to the model fenced as untrusted material, with the studio's "Web
  pages" rule added to the system prompt. A link that can't be read stops
  at the same checkpoint ("1 of 2 links in this TK could not be read.
  Generate anyway?"); ⏎ goes on without it. The pages read are recorded
  with the gap (`pages`), and listed under the preview and in the Publish
  sheet. A post a gap only links is given to the model but not cited, since
  Burrow's provenance check (`tk::validate`) accepts only quoted sources.
  `crates/blyg-ai/src/hydrate.rs`, `crates/blyg-app/src/ai/generate.rs`,
  `site/src/ai.md`.
### Changed
- **Release notes open with the installer.** An unnotarized build's notes now
  start with how to install it on macOS: the one-line Terminal installer
  itself, which Gatekeeper doesn't block. Before, they pointed at the README
  in a note at the very bottom.
- **Web: smoother to use, measured against the studio's own UI.** A check
  of the blyg while you type no longer sends the post you're typing once
  per pause (one sentence went as 18 saves); it goes once typing stops, and
  read marks still go at once. A reload keeps your place (Read on the phone,
  Reading on the desk) in the address. The phone's Read screen has a row of
  the smart sources (Feed, Agentic feed, Saved, Background, Raw): one tap
  each, where it took ☰ Sources and a sheet. The stream shows placeholder
  cards until its first page arrives instead of flashing "Nothing to read
  yet", and "Loading Burrow…" appears only when the start is slow. A sync no
  longer reads the reading list's first page twice. A Subscribe look-up that
  fails says why in the form. A thread's card no longer repeats its title
  in its excerpt, the blyg's messages start with a capital, and the Agentic
  feed's empty state says where its setting is (Burrow desktop's Settings ›
  Agentic feed). WebKit (Safari) no longer downloads the app twice on
  every open. `crates/blyg-web/www/`.

### Fixed
- **Reading: the Agentic feed's note wraps.** On a blyg with no edition yet,
  the tab's explanation ran off the reading pane on one line and couldn't
  be read. Reading's empty and muted notes now wrap within any pane, and a
  long word or link no longer widens it. The demo scene
  `rd-agentic-unwritten` shows the tab with no edition.
- **Editor: the edge cases of studio#168.** Bold or italic over several
  lines no longer counts a line of only asterisks (`**`, a rule) as already
  formatted, so it no longer strips it; formatting a selection of only
  spaces puts the markers after the spaces, not around them; ⌃⌘M over a
  displayed `$$…$$` formula leaves it alone instead of wrapping it again;
  and a save that fails with no message says "Couldn't save (no reason
  given)" instead of an empty toast. Formatting a selection whose edge
  falls inside an emoji or an accented letter takes exactly the selection.
  The studio's other cases don't apply to Burrow: it has no code-block
  command, hard-break button, Tab list indent, link URL cleanup, read-only
  editor regions or React state, its keys are read by the GPUI keymap, and
  its toasts already replace each other.
  `crates/blyg-app/src/app/format.rs`,
  `crates/blyg-app/src/editor_edges_tests.rs`.
- **Reading: ⌥⌘B saves the post in front of you.** On the reading screen
  the Save key saves the opened (or selected) reading post, not the Write
  post behind it; with neither it says so.
- **Reader: a quote shows as a quote.** A reply quoting another post shows
  the quoted passage in its box, as the Stream does, not the raw `![[id]]`.
- **Reading: formulas read as formulas in lists.** Reader rows and both quote
  pickers say "e^(iπ) + 1 = 0" instead of the TeX source.
- **Themes: Konkan's contour ornament stays out of rows.** Its sounding
  numbers no longer print over the post list.
- **Themes: accent text and toolbar icons are readable in every theme.**
  Accent-coloured text (the Agentic feed's italic among it) meets 4.5:1 on
  its background, and the toolbar's icons use the ink colour.
- **Agentic feed: the byline names the model once.** "by Burrow · Codex
  (local) · demo-model", not "Codex (local) (demo-model)".
- **Tour: steps show what their caption says.** Catch up, Generated and
  Several posts into a hopper find their posts when the list fills after the
  step begins; Quiet writing scrolls its row into view; the tour's last card
  closes the conflict sheet the walk left open.
- **Tour: the card moves off what the step points at,** to another corner
  when it would cover the ring; its header no longer runs "SAMPLE DATAEnd
  tour" together, and a key chip or chord never breaks across lines.
- **Windows: keys named in words.** Hints say Enter, Tab and Backspace
  rather than ⏎ ⇥ ⌫; the text-size keys read "Ctrl+Plus Ctrl+Minus Ctrl+0";
  menus' key columns use the same spelling as the hints.
- **Lineage: the action ring reads at 800 px.** In a narrow window the
  panel beside the graph goes under it, and each answer ("yes, as a
  reply") wraps under its question instead of standing one letter per line.
- **Reader: Browsing history leaves the post room.** The panel has its own
  ground, and in a narrow window the list column, then the sources, make
  way so the post keeps a reading width (`reading/pane_fit.rs`). The
  author's own site gets the same room.
- **Header keys are whole or gone.** The keys in the Reading, Responses and
  Subscriptions headers drop whole hints, last ones first, when the header
  is short, instead of cutting one mid-word with "…".
- **Side panels leave the editor room.** Beside ⌘Y's history, the notes
  drawer or the preview, the posts list makes way rather than squeezing the
  editor or the version's text to a sliver. In a window under 1000 px the
  notes drawer takes at most 42% of it. A browser pane too narrow for a page
  fills its room, and its toolbar no longer draws over the notes drawer.
- **Toasts wrap and stay clear.** A toast ends left of the native preview
  (it used to run under it, cut mid-word), and sits above the editor's
  footer and Reading's compose bar.
- **Sheets fit the window.** Sheets stop above the status bar and scroll.
  Site settings and AI on your blyg keep Save in view. Client access shows
  when each grant ends, the conflict sheet says its texts scroll, and
  Settings › AI says "↓ more below" while it has more below.
- **Web: your own posts in Reading are yours.** They keep their place in the
  Feed by date, as the studio's Feed has them, but no longer offer ● Unread,
  a swipe to mark read, or ↓ Background. A post of yours with edits you
  haven't published says "unpublished edits" on its card and in the reader,
  instead of showing the working copy as the public version
  (`crates/blyg-web/src/read_api.rs`).
- **Web: one name, Saved.** The button is "+ Save", the phone's tab, the
  sheet and Blyg's row say Saved, and Saved's empty state names a button
  that exists.
- **Web: › and ‹ draw as themselves** in the ET Book theme (the page now
  serves the desktop's fixed ET Book faces, as 0.25.1 did for the app),
  and bold ET Book is drawn, not made up by the browser.
- **Web: tables in posts** have cell padding and rules and scroll sideways
  when wide; **a wide code block** shows its scroll bar.
- **Web: the status bar tells the truth.** A scratch note says "on this
  device only", never "synced". A post changed elsewhere says "edited
  elsewhere · choose a copy" in amber beside the Keep mine / Use theirs
  banner, not a red "sync error".
- **Web: an over-long fragment shakes** at ⌃⏎ instead of opening the publish
  sheet, and ⌃D says when keeping it makes it a thread.
- **Web: the Agentic feed's empty state** says what writes an edition and
  what's coming, without a studio version number.
- **Web: Subscribe and Peek take a bare address** ("blyg.example.com"):
  Burrow adds `https://` and says its own error, not the browser's.
- **Web: key hints say the keys the page binds** (⌃, not ⌘, which browsers
  keep), in tooltips, the key help, the HUD and Blyg's list, from one table
  (`crates/blyg-web/www/keys.js`; the Rust's hints spell them the same way).
- **Web: Reading by keyboard.** Tab from the search goes to the list, ⏎ opens
  a card and ↑↓ move between cards; the search says ↑↓ step through posts.
- **Web: no `/api/changes` on a blyg without it.** The page asks only when
  the capabilities list `getChanges`, so a contract-6 blyg logs no 404 on
  every start.
- **Web: smaller things.** Toasts sit where they don't cover Publish or the
  search box, and a toast's link is readable; the Feed's order control says
  what each order does and keeps its place; the reader pane clears when you
  choose another source; Publish dims on a post with nothing new; the Posts
  list is taller; phone tap targets are 44 px; the phone's filter chips fade
  at the edge to say they scroll; "In your reader, show" reads as English.

### Security
- **Someone else's post can't reach the app's own hooks.** The reader's
  sanitizer (`crates/blyg-app/src/studio/sanitize.rs`, shared by the desktop
  reader and the web app) keeps only the classes and `data-*` names the
  renderer emits, so a post can no longer carry the attributes and classes
  the pages listen for or draw as buttons. In the web app, the links it
  draws from your blyg's answers (a mention's source, a sent Webmention's
  target, a peeked post's page) are http(s) only; a page whose address
  doesn't give a plain mount refuses to run; owner-API paths refuse encoded
  dots and slashes; and the page loads under a Content-Security-Policy.

### Development
- **Tests: a test's extension processes end with it.** GPUI's test
  contexts never drop the app, so a window's extension host was never
  dropped in a test, and every extension child (the test binary run as
  `reading_time_child`, `inspect_child`, `markdown_notes_child`,
  `cross_post_child`, …) lived until the whole test binary exited: one
  `cargo test -p blyg-app` had 135 alive at once. In a test the host is now
  stopped when the test's thread ends (`extensions/test_hosts.rs`), which
  brings the peak down to four per test thread, and
  `extensions/children_tests.rs` checks it on macOS and Windows. The tour
  tests whose steps don't show the sample extensions no longer start them,
  and a test without a `Launch` global gets no extension host at all.
- **Scenes: the Settings BACKGROUND scenes reach their row by name.**
  `settings-background-keys` tabs until the cursor is on BACKGROUND (READ
  MARKS sits above it now); `settings-background-locked` presses no key (a
  locked rule is no tab stop) and scrolls to the greyed row.
- **Scenes: one Agentic empty scene, and `+` tour scenes only where they act.**
  `rd-agentic-empty` and `-narrow` are gone (`rd-agentic-unwritten`, with
  `BLYGGER_SNAPSHOT_WIDTH`, shows the same); `tut-<id>+` exists only for a
  step whose key the scene does (`DEMO_ACTS` in `onboarding/tutorial.rs`).
- **Checks: Windows wording, contrast and accent text.** The
  `platform_text.rs` scan also catches ⏎ ⇥ ⌫ in prose; a test computes the
  toolbar icons' contrast in every theme; another refuses accent text not
  drawn through `accent_text()`.
- **Verification: no shots of a locked screen, and no blank ones.**
  `scripts/verify/burrow-verify.sh` refuses to launch or capture while the
  Mac is locked (`IOConsoleLocked`), and a shot that is one flat colour
  (`scripts/verify/shotcheck.swift`) is renamed `*.BLANK.png` and fails the
  shot. The 0.28 user-testing pass took its shots while locked and missed
  obvious layout bugs. `crates/blyg-app/tests/verify_script.rs` runs both
  checks through the script's selftest.
- **Verify: shots skip off-screen windows.** `scripts/verify/winid.swift`
  lists only on-screen windows. A run with a web view also owns a blank
  500×500 pt window that is never on screen, which the blank-shot check
  failed on (`rd-raw`, `rd-feed`, `rd-versions`, `rd-stream-copies`, …).
  Users never see that window.
- **Web: the flow pass.** `scripts/browser-web-flow-pass.sh` runs ten
  journeys (first open to reading, catching up, quote and publish, a draft
  revised, subscribe, switching sources, a sync while reading and while
  typing, phone back and scroll, the phone keyboard) at desktop and phone
  size in Chromium and WebKit, on Burrow web and on the studio's UI, against
  local studios with 300+ invented posts. Each step is timed to a quiet page
  and checked for layout shift, flicker, short spinners, empty flashes,
  duplicate requests, focus and lost text or scroll; Burrow's numbers must
  stay within `scripts/web-flow-budgets.json`.
- **Web usability pass on a path-mounted blyg.** `scripts/browser-web-ux-pass.sh`
  also starts a studio with `MOUNT=/notes` and walks the app at
  `/notes/burrow/` (desktop and phone), and seeds posts a second apart so the
  Feed's orders can be judged. `crates/blyg-web/dev-proxy.py` takes `--mount`.
- **Capability gates: `Guards::Retired`** for an operation the current
  contract no longer has (the web's `getChanges`), checked to be absent from
  it (`crates/blyg-core/tests/it/capability_gates.rs`).

### Known issues
- **The web app's limits** are listed on its page
  (`site/src/web-self-host.md`): reading is watched by its first page until
  the hourly safety net, the pace-layered Feed is worked out without pinned
  version history, and a newer contract is refused where the desktop app
  keeps syncing.

## [0.28.0] - 2026-11-23

Burrow 0.28.0 syncs to blygger-studio 0.71 (contract 6.3.0). It reads the
studio's tabs, the pace-layered Feed, the Agentic feed's edition and your
blyg's dictionary; asks before ⌘G on your blyg generates past a link it
can't read, and lists what each generation read; and lets you choose what
counts an entry as read. It fixes a data loss where editing a post whose
generated text read a web page dropped that disclosure on a 0.70+ blyg, and
lets you keep typing while your blyg generates.

### Added
- **Cross-post automatically, per post.** The Publish sheet has **Then
  cross-post to** with a chip per granted cross-post site (Substack Notes,
  Bluesky, Farcaster). Tick one, and every time that post is published
  Burrow starts that cross-post by itself, one site after another. ⇧⌘P with
  the post open has **Cross-post automatically to <site>: on/off** rows to
  turn each one on or off. The choice is remembered per post (in
  `state.json`, never on your blyg), and other posts are unaffected. It only
  starts the run: each one still shows the text and posts only when you
  click Post. Cancelling one skips to the next. A run that leaves the page
  to you stops the rest, and its toast names the sites still to do. Each
  site posts once per post: a later publish skips a site the post's copies
  elsewhere already list, and a run that posted without recording its copy
  turns that site off for the post
  (`crates/blyg-app/src/extensions/auto_crosspost.rs`). Thanks to @patwater
  ([#83](https://github.com/aneeshsathe/blygger-desktop/pull/83)).
- **Docs: cross-posting on Windows, step by step.** The extensions guide has
  a numbered path for Windows: turning cross-post on from Menu › Post ›
  Extensions…, choosing the sites in the consent sheet, signing in to each
  site once in the pane, and the two sheets with their Windows keys. The
  install guide links to it, and says how Esc works on Windows. Thanks to
  @patwater ([#83](https://github.com/aneeshsathe/blygger-desktop/pull/83)).
- **AI: ⌘G on your blyg asks before generating past a link it can't read**
  (blygger-studio 0.70). With the blyg as the provider, a sheet says how many
  links in this TK could not be read and asks whether to generate anyway.
  Details names the failed links (open by itself when three or fewer failed;
  `d` shows or hides it). ⏎ generates anyway, esc leaves the draft alone and
  says to remove or replace the link, and ⏎ while another AI job runs keeps
  the sheet and says why. Local providers are unchanged.
  `crates/blyg-app/src/ai/checkpoint.rs`.
- **AI: what each generation read** (blygger-studio 0.70). Under the
  preview and in the Publish sheet, each TK lists the posts it drew on (by
  title, opening on a click; never by id) and the web pages it read. Only
  entries that tell someone are marked. Posts you read list the same, under
  the same TK numbers, when their publisher disclosed it. Long lists show
  the first 50 entries and scroll, so the Publish sheet's keys stay on
  screen. `crates/blyg-app/src/ai/read.rs`, `crates/blyg-app/src/studio/reader.rs`.
- **Reading: Count an entry as read** (blygger-studio 0.70). Settings ›
  READ MARKS offers the studio's choice (when I see it, when I open it, only
  when I mark it), each with what it means, reachable by ⇥. Your blyg keeps
  it: connecting or switching blygs puts the blyg's choice in force at once,
  and a change made in Studio on the web is picked up when Burrow's window
  comes back to the front. "When I see it" uses the studio's rule and sends
  marks in batches; marks still waiting are written when Burrow quits, the
  window closes or the blyg changes, always to the blyg they were seen on. A
  value Burrow doesn't know reads as "when I open it". Without the setting,
  Burrow's earlier marks hold. `crates/blyg-app/src/reading/count_read.rs`.
- **Reading: a card's date opens its post** in the stream's side pane, and a
  Reader row's date opens it too; both underline on hover.
- **Tour: "When your blyg can't read a link"** in the AI and TK tour, the
  first step What's new shows: ⌘G on the tour's sample blyg stops at the
  checkpoint sheet, with Details (d), ⏎ and esc live, and lists what it read
  under the preview (`crates/blyg-app/src/onboarding/tutorial.rs`).
- **Tour: "Open a post from its date"** in the reading tour highlights a
  card, has you click its date, and points to READ MARKS.
- **Reading: blygger-studio 0.68's tabs.** The Reader's sources now have the
  studio's Feed (the All feed, renamed), Agentic feed (a placeholder, as
  upstream; its prompt is Settings › AI's *Agentic feed prompt*), Saved,
  Background and Raw (what came in, newest first, with nothing moved to
  Background or folded). Burrow's other sources stay
  (`crates/blyg-app/src/reading/feed.rs`, `reading/sources_vm.rs`).
- **Reading: the pace-layered Feed.** The Feed is pace-layered by default,
  ported from the studio's reader order: new posts arrive on top and sink as
  others come, more slowly the more their blyg pinned them, and a new version
  climbs one place. Chronological is newest first. The choice is in the
  reading header and in Settings › READER ORDER, and is saved on the blyg as
  `readerOrder` (studio 0.68), else on this computer
  (`crates/blyg-core/src/pace.rs`, `order.rs`). Mentions and Background
  follow it too, as in the studio. The order approximates the studio's: it
  is worked out on this computer, a version counts as maintenance (and
  doesn't climb) only when your blyg's Background says so, so switching
  such a rule off makes those versions climb, and a post you haven't opened
  counts as its first and latest versions. By default, posts edited since
  you read them are no longer listed on top: a new version climbs one
  place. Chronological keeps the old order, edits on top.
- **Background: four more rules (studio 0.68).** Quotes refreshed, Including
  rewritten quotes, Small edits and Followed within 15 minutes, each with its
  badge and a switch in Settings, on by default; Including rewritten quotes
  acts only while Quotes refreshed is on (`crates/blyg-core/src/background.rs`,
  `change_size.rs`).
- **Reading: the shelf is called Saved**, as studio 0.68 calls it: “+ Save” and
  “✓ Saved” under a post, Post › Saved… (⌘B) and Post › Save / Remove from
  Saved (⌥⌘B; Ctrl+B and Ctrl+Shift+A on Windows), with the toast “Added to
  Saved”. Display only: nothing stored or synced is renamed.
- **Reading: the Agentic feed shows its edition (blygger-studio 0.69).** When
  an assistant has written an edition on your blyg (`PUT
  /api/agentic/default`), the Agentic feed tab draws it as Studio does: a
  masthead with the edition's title, its lede and who wrote it ("✦ written
  by your assistant"), then its sections, each post as a card with the
  assistant's headline, summary and reason. Posts not yet on this computer
  say so and arrive with the next sync. The tab takes the blyg's name for it
  (`agenticTitle`). Burrow reads editions only; it never writes one
  (`crates/blyg-app/src/reading/agentic.rs`, `crates/blyg-core/src/agentic.rs`).
- **Catch up: the blyg's summary first.** On a studio offering
  `summarizeCatchUp`, Catch up's summary (s) is asked of your blyg's text
  helpers model, written once per set of versions and kept there; Burrow's
  own AI writes it when the blyg doesn't offer one, can't write it, or
  "whole conversation" is on (`crates/blyg-app/src/reading/catchup.rs`).
- **Blyg › Dictionary…: your blyg's spellcheck words.** On studio 0.69 the
  blyg keeps a dictionary shared with Studio and other clients. Burrow's
  spellcheck accepts every word in it, Learn Spelling in the editor adds the
  word there too, and Blyg › Dictionary… lists your words, adds and takes
  them out (a write that meets another client's merges onto it; one made
  offline waits on this computer and is sent when the blyg is back, and only
  to that blyg). A word Burrow's Learn Spelling taught this computer is
  unlearned here once it leaves your blyg's dictionary, here or in Studio;
  words this computer learned any other way are never touched. A sign-in
  that can read the dictionary but not change it keeps Learn Spelling's
  words on this computer, and the sheet says so. Installed sets are listed
  by name (`crates/blyg-app/src/dictionary.rs`,
  `crates/blyg-core/src/dictionary.rs`).
- **Blyg › AI on Your Blyg…: studio 0.69's settings.** A text helpers model,
  the Agentic feed tab's name, and, under the change classifier, judging
  other blygs' changes (with an optional instruction, and keeping a post in
  view when its note understates the change). Each shows only where the
  studio has its key, and saving sends only what's shown
  (`crates/blyg-app/src/server_ai.rs`).

### Changed
- **Responses: a response opens its post in Burrow.** On the Responses
  screen (⇧⌘M), clicking who responded, or ⏎ on the row cursor, opens the
  post that mentioned yours in the reader, as a blyg link in a post does,
  rather than in the default browser. Its ↗ now opens the post's page in
  Burrow's browser pane (where links go; the default browser if the pane is
  off), not straight in the default browser; **o** on the row cursor still
  opens the default browser, and the header says so ("⏎ open · o open in
  browser ↗"). **On “…”** above each group opens your own post, the one
  those responses point at, in Posts, and underlines on hover as a link does
  (`crates/blyg-app/src/reading/mentions.rs`).
  Thanks to @patwater
  ([#83](https://github.com/aneeshsathe/blygger-desktop/pull/83)).
- **Quotes read text as the spec defines it** (blygger-studio 0.71, spec §2,
  decision #118). A partial quote's text now breaks at the start and end of
  every block: list items and lists, table cells and rows, definition lists,
  `div`s, figures, sections, `details` and `summary`, as well as paragraphs,
  headings, `br` and `hr`. A tight list item and the list nested in it are
  two lines, so a quote of both keeps the nesting, and table cells are
  quoted one per line. A draft quoting a parent item and its nested item as
  one line, or a table row as one line, now shows "quoted passage not found"
  until the quote is split into lines; a quote highlighted in the Reader
  across table cells comes in as an ordinary blockquote. An unlabelled
  `[[id]]` link's excerpt no longer runs table cells together
  (`crates/blyg-render/src/links.rs`).
- **A partial quote of list items keeps its bullets** (blygger-studio 0.69,
  spec §16.15, decision #114). Quoted lines that are list items in the
  quoted post bake as list items, in a list like the original's: an ordered
  run keeps its first number, and nesting is kept where both lines are
  quoted. The structure comes from the quoted post, never from the markers
  you type. Before, they baked as paragraphs
  (`crates/blyg-render/src/transclusion.rs`). The preview's parity fixtures
  come from Studio 0.71 (`docs/RENDER.md`).
- **Tour: the automatic cross-post step shows what it teaches.** The tour
  runs a sample cross-post, opens the sample's published post set to
  cross-post to Bluesky, and waits for ⇧⌘P, whose rows for the post (one on,
  two off) are the ones the caption describes. Its macros and "Open <site>"
  rows say what they would do and load nothing (`extensions/tour.rs`).
- **Publish sheet: the line under the "Then cross-post to" chips names the
  keyboard's way to them.** "Or ⇧⌘P and type “automatically” to pick one by
  keyboard" (Ctrl+Shift+P on Windows): the palette's "Cross-post
  automatically to <site>" rows reach every site. The chips themselves are
  clicked (`extensions/auto_crosspost.rs`).
- **Extensions palette: a long list scrolls under its heading,** with the
  key row always in view; ↑/↓ keep the chosen row in view, and the tenth row
  has a key (0). A macro whose title names its site no longer repeats it
  ("Cross-post to Bluesky…", not "Cross-post to Bluesky… ↗ Bluesky").
- **A blyg on a newer studio: the toast speaks plainly.** No contract number;
  it says the blyg's studio is newer than this Burrow, and on Windows, where
  there's no updater, that the newest Burrow is on the Releases page on
  GitHub (`server_notice.rs`).
- **Windows: the browser pane's first Esc says what it did.** "Keyboard back
  in Burrow · Esc again closes the pane", so that Esc no longer looks like it
  did nothing. The guides say "closes" for the second Esc throughout.
- **Shorter Dictionary intro; AI on Your Blyg puts studio 0.69's rows
  first.** The text helpers' model and the Agentic feed's tab name come right
  after TK, and the header says where models and keys come from without
  "models.json" or "wrangler". The sample Catch up summary is about the
  sample thread (quotes and links).
- **Development: `BLYGGER_TEST_SPELLING=windows` works in debug builds.** A
  `burrow-verify.sh` scene shows the app's text as Windows spells it (read
  through `DevFlags`); release builds ignore it.
- **Reading: one name for the reader order.** Settings › READER ORDER now
  says what the reading header says, in the same order: Pace-layered and
  Chronological (the studio's words), not "Newest first"
  (`crates/blyg-app/src/reading/feed.rs`).
- **Agentic feed: the edition is a page.** With no post open, the edition
  (masthead, sections and cards) takes the reading pane in larger type, as
  the studio sets it, rather than the list column beside an empty pane. A
  card, or j/k, opens its post with the edition beside it; esc brings the
  page back (`crates/blyg-app/src/reading/agentic.rs`, `reading/list.rs`).
- **Reading: formulas in cards read as text.** Agentic feed cards and stream
  cards showed TeX (`$e^{i\pi}$`, `\int_0^1 …`). A formula now reads as
  text, `e^(iπ)` or `∫₀¹ x² dx = 1/3`, in the post's words, the
  assistant's headline and summary, and the stream; the Reader still draws
  it (`crates/blyg-app/src/reading/maths_text.rs`, `reading/stream.rs`).
- **Saved: the empty list names the key.** "Nothing saved yet. ⌥⌘B or
  “+ Save” on any post puts it here" (Ctrl+Shift+A on Windows)
  (`crates/blyg-app/src/reading/sources_vm.rs`).
- **Reading: copies elsewhere show on every stream card.** When an author
  lists where else they posted something (`syndication`, studio 0.67.1),
  each stream card says "the author says it is also at …" under its source
  line, and so does the full view, however it was opened. The wording is
  Studio's. A click on a copy opens it and leaves the card alone
  (`crates/blyg-app/src/syndication_ui.rs`).
- **Sync: studio 0.67+ without `/changes`.** The real-studio e2e now checks
  sync on a studio that has removed `GET /api/changes` (contract 6.0.0):
  one 404, then conditional reads only, an idle pull that reads only the
  reading list's first page, and settings writes that keep `readerOrder`
  and the new Background rules (contract 6.1.0). Copies elsewhere follow
  the released `getSyndication`/`putSyndication` shapes
  (`crates/blyg-core/tests/it/syndication_contract.rs`).
- **Mentions read in natural grammar** (blygger-studio 0.66). On a blyg that
  turns `@handle`s into contact cards and runs Studio 0.66 or later,
  `@lin's notes` and an `@lin-driven agenda` both name Lin in the preview: a
  handle that names no contact falls back to the longest part before a `-`
  or `_` that does, and an exact or longer handle still wins. There, picking
  a contact from the `@` popup writes `@handle ` with a space, as Studio
  does; a possessive, hyphen or closing punctuation typed straight after the
  pick takes the space's place, and one undo takes it back to the pick (a
  dead key or input method leaves the space, as in `@lin '`). On
  Studio 0.56 to 0.65, which publish `@lin-driven` as plain text, the preview
  and the pick work as before, as they do until Burrow has seen which Studio
  the blyg runs (it remembers that across launches).
- **The `[[` / `![[` picker stays shut in a finished reference** (blygger-studio
  0.66). Retyping a bracket of a `[[id | label]]` or `![[id]]` that a `]]`
  already closes no longer opens the picker, and the picker closes once you
  type a label's `|`. Shift+Enter stays a plain new line, as Studio now has
  it.
- **A fragment's quote line says what to do instead** (blygger-studio 0.67).
  The publish refusal, the status bar and the preview warning for an
  own-line `![[id]]` in a fragment now say "make this a thread, or link it
  with [[id]]", as Studio does, which now refuses the line too. The preview's
  parity fixtures come from Studio 0.68 (`docs/RENDER.md`).
- **Sync: a blyg on a newer studio keeps syncing.** When a blyg's studio moves to
  an API contract newer than this Burrow knows (or one that isn't a number),
  Burrow no longer stops syncing until it's updated. It syncs what the blyg's
  capabilities offer, sends your posts and changes as usual, and says once a
  session "Your blyg runs a newer studio". Until Burrow is updated it removes
  nothing on this Mac on that studio's word: items, reading posts,
  subscriptions, hoppers, thumbs, read marks, contacts and Saved posts it
  doesn't list stay here (`api::Contract::Newer`, `api::Prune`,
  `sync/newer.rs`). The contract is checked again while Burrow runs, so a
  studio upgraded mid-session is seen before anything is removed. Saved is
  read but not written to such a blyg: a change to it waits until Burrow is
  updated. Your own removals still apply at once: unsubscribing takes that
  blyg's posts off this Mac. Connecting to such a blyg works too.
- **Features follow what the blyg lists, not its version number.** Contacts,
  changelog summaries and sent-mention groups are offered when the blyg's
  capabilities list their operations (`listContacts`, `summarizeChangelog`,
  `listMentionGroups` and `getMentionSummary`), so a newer or unnumbered
  contract gets them too (`api::offers`). Changelog display settings follow
  what the blyg's settings show, so a token that can't draft still sees them.
  Following a whole blyg (`wholeBlyg`) is sent to every studio but the
  oldest, and asked again without it only when the blyg refuses that key.
- **A read-only sign-in sees Background and Saved.** The Background lens is read
  with `listReading` and Saved with `getShelf`, both owner:read; placing posts
  needs `setReadingPlacement` and writing Saved needs `putShelf`. With read access
  only, Background shows without its chips, and a change to Saved is kept on this
  Mac, which Saved now says (as it does on a newer studio) instead of "syncing".

### Fixed
- **Preview: a quote that leads back to the post is refused before
  publish.** When a thread quotes one of your own threads that quotes it
  back, the preview now shows that quote as unresolved ("circular
  transclusion") and blocks publishing, as the studio does (spec §10.2).
  Before this fix, the cycle showed only as a marker one level down, and
  publishing failed on the server (`crates/blyg-app/src/studio/resolver.rs`).
- **Preview: numbered lists keep their first number.** A thread's list that
  starts at 3, or a quoted list that starts at 7, now keeps that number,
  as studio 0.69 does (spec §16.15, decision #114).
  Before this fix, it restarted at 1 (`crates/blyg-render/src/sanitize.rs`).
- **Ctrl+click works on Windows as ⌘-click does on a Mac.** In the
  Reader, Ctrl+click picks a post instead of opening it. In the stream,
  Ctrl+click on a link to a blyg post keeps it a link and opens it in the
  browser pane over the whole reading area. Clicks used to read the
  Windows key, which Windows keeps for itself. A Mac turns Ctrl+click into
  a right-click (the post's menu) before Burrow sees it, so nothing changes
  there (`keymap::secondary_held`).
- **⌘⏎ (Ctrl+Enter on Windows) saves Blyg › Site….** Publish's ⌘⏎ took
  the key first, so the sheet's own handler never ran, on either
  platform. It's now a keymap row for the sheet (`SiteSheet`) and its
  fields, listed in the shortcut reference.
- **Windows: Esc closes sheets, palettes, the Menu and the pane, even after a
  click in a web page.** A WebView2 that has the keyboard (the browser pane's
  page, the preview, the reader's post) keeps every key from the app, so
  after a click in a page Esc did nothing to an open sheet, palette or the
  pane. Each web view now passes Esc on: the keyboard comes back to the app
  and Esc is handled there, as on the Mac. In the browser pane the page
  still sees the key too (a site's own pop-up closes), so there the first
  Esc only takes the keyboard back and closes an open sheet or palette, and
  never closes the pane, which could hold a half-written post; a second Esc
  does. A page in full screen keeps Esc to leave full screen. The Menu
  button's panel closes on Esc before the search field can take the key. A
  click anywhere in the window (outside a page) takes the keyboard back from
  the web views, as clicking the app does on the Mac
  (`crates/blyg-app/src/app/esc.rs`, `webview2_host::on_escape`). Thanks to
  @patwater ([#83](https://github.com/aneeshsathe/blygger-desktop/pull/83)).
- **Reading: a post whose current version is pinned can be forked.** The
  version pill shows such a version once, as the current one, so Fork stayed
  greyed out and its tooltip pointed to a pin there was no way to reach (or
  said the post had none). Fork is now live there: ⋯ More lists it as **Fork
  this pin**, and the pill reads `📌 vN · current`
  (`ActionCtx::current_pinned` in `crates/blyg-app/src/reading/vm.rs`).
  Thanks to @patwater
  ([#88](https://github.com/aneeshsathe/blygger-desktop/pull/88)).
- **Full editor: the live preview no longer jumps when you start a new
  line.** Pressing ⏎ moved the caret before the preview had re-rendered, so
  the preview scrolled by the old line numbers, often to the next paragraph,
  and then back once the render landed. It now waits for the render
  (`Studio::renders` in `crates/blyg-app/src/studio/mod.rs`). The wait is
  longest on Windows, where the preview renders more slowly. Thanks to @patwater
  ([#88](https://github.com/aneeshsathe/blygger-desktop/pull/88)).
- **Ctrl+click on Windows follows a link in the editor and keeps the
  command palette open.** A ⌘-click (Ctrl+click on Windows) on a link in
  the editor opens what it names, and on a palette row runs it and keeps
  the palette open, as ⌘⏎ does. Both now read the held keys through
  `keymap::secondary_held`, as the Reader's clicks do, so the tests check
  the Windows Ctrl+click on a Mac too.
- **A cross-post started by hand no longer turns off an automatic one.**
  After a publish, an automatic cross-post counts as running while its
  text is still being prepared, before anything shows in the browser
  pane. A cross-post run by hand that ended in that moment, having posted
  without its copy being recorded, was taken for the automatic one, and
  turned that site off for the published post. The end of a run is now
  matched to the post and site it was for
  (`crates/blyg-app/src/extensions/auto_crosspost.rs`).
- **Sync: a post whose generated text read a web page keeps that
  disclosure.** Studio 0.70 records the web pages a `[TK]` scope's model
  read as `{url, cited}` sources (decision #117). Burrow read such a scope
  as having no provenance, so an edit that moved the post's scopes sent it
  back as `null` and the blyg lost the disclosure. Web-page sources now read
  into `ScopeProvenance::pages` (posts stay in `sources`, and a remote
  post's `cited` is kept too), follow their scope through edits, and go
  back to the blyg as they came. A followed post's `generated` reads the
  same way (`ReadingItem::generation`). A web page tells no one and is no
  lineage (`ScopeProvenance::notifies`).
- **⌘G on the blyg: typing while it generates no longer loses the
  generated text.** An edit typed during the request was pushed over the
  words the blyg had just written (their provenance stayed). Now what you
  type elsewhere in the post is merged with the generated text and pushed,
  also for a post you left meanwhile. A keystroke inside the scope the blyg
  filled ends in the conflict sheet, at once, so neither text is lost
  (`crates/blyg-app/src/ai/generate.rs`, `crates/blyg-core/src/live.rs`).
- **A link to a post with a formula reads the formula as TeX.** An
  unlabelled `[[id]]` link whose target holds a formula now shows it as
  `$e^{i\pi}$`, as Studio does, instead of the formula's symbols run into
  its source (`crates/blyg-render/src/links.rs`).
- **Provenance: a refused citation keeps the scope's web pages.** When the
  blyg refuses the provenance of an edit (a cited post that no longer
  resolves), Burrow retries without the posts and keeps the pages first,
  before it drops every source (`crates/blyg-core/src/sync/mod.rs`).
- **Provenance: sources and fields Burrow doesn't know are kept.** A source
  of a new kind, a page without its citation, a post whose version isn't a
  number, or a field Burrow doesn't know on a scope or a source no longer
  drops the whole scope's disclosure (pushed back as `null` on the next
  edit); each is written back as the blyg served it
  (`crates/blyg-core/src/model.rs`).
- **Settings: locked Background rules don't act like buttons.** For a
  sign-in that can read Background but not change it, the greyed rules no
  longer take a keyboard stop (where space did nothing), a pointer cursor or
  a hover (`crates/blyg-app/src/reading/background.rs`).
- **Windows: Settings › NEARBY says "this PC"**, not "this Mac".
- **Saved no longer says "until Burrow is updated" before it has checked.**
  Opened offline with a Saved change waiting, Saved said the change was held
  for a newer Burrow. Until the blyg's contract is checked, the change now
  waits as "syncing" and nothing is removed (`Store::newer_contract`).
- **A studio upgraded mid-session removes nothing between safety nets.**
  On a blyg without change counters, every pull lays your items, thumbs,
  hoppers and read marks over what's held here. A removal on a check from an
  earlier pull now reads the contract again first (`Engine::lay_list`).
- **A read-only sign-in follows Saved.** It now merges the blyg's Saved list
  three ways, as a writer does, without sending anything: a post another
  device took off comes off here too, and what you took off here stays off.
- **A post taken off Saved stays off with no sync behind it.** On a fresh
  install on a newer studio, or a sign-in that has only ever read Saved, what
  you take off is recorded as you take it off (`shelf::TAKEN_OFF_META`).
- **Background on studios 0.49.12 to 0.60 is asked once.** A studio that
  ignores the Background filter is judged on the lens's first page, and
  remembered for that studio's contract version, not just the session.
- **Background rules are greyed for a sign-in that can't change them**, with
  the reason shown, instead of failing when turned.
- **On a newer studio, a Saved list, a hopper the blyg can't find, and the
  contact book remove nothing here.** Each now takes the remove-or-keep
  decision itself (`Store::apply_shelf`, `Store::hopper_not_found`,
  `Store::take_served_contacts`) rather than relying on its caller. A hopper
  your blyg answers "not found" for while saving an edit stays, with its
  waiting changes, until Burrow knows the contract.
- **A post's version history keeps its versions on a newer studio.** A
  version list that reads short or empty there adds and updates versions
  but removes none held here.
- Changelog display is read once a pull rather than on each call.
- **Sync: a list that keeps changing no longer fails the sync.** While a
  new subscription's posts are being imported, a studio changes its reading
  list with every post, so a long read of it (the Background lens, the
  hoppers, the signals) could be cut off every time it was tried, and the
  whole sync failed with an error. Burrow now keeps what it holds of that
  list and reads it again on the next sync; nothing is removed. A list
  cut off three syncs in a row waits a few syncs before the next try
  (doubling, up to 32; Sync now still reads it), and Burrow says once
  what that means for the list: for Background, newly imported posts may
  show in the Feed until it settles (`crates/blyg-core/src/sync/churn.rs`).
- **Windows: Ctrl+W closes the About window, and Ctrl+A picks every post in
  the Reader.** Both read the ⌘ modifier, which on Windows is the Windows
  key, so they did nothing there although the Reader's header says Ctrl+A.
  They are keymap actions now (`CloseAbout`, `PickAll`), bound in the About
  window's and the reading screen's key contexts; the Reader's search field
  keeps its own Ctrl+A (`keymap.rs`).

### Security
- **cookie 0.18.3 (RUSTSEC-2026-0594).** A private cookie nonce could repeat
  in a process that forks. Burrow takes the fixed release.

### Development
- **Conformance: three suites run at blygger-spec fbc3f62 (protocol 0.4
  r21, studio 0.69.0), and every case passes.** The reader suite passes
  110 of 110 (35 of them without `links[]`, which the studio computes).
  The schemas suite's §10.1 grammar corpus passes 28 of 28, through the new
  adapter `scripts/conformance/schemas-adapter.mjs` and
  `scripts/schemas-conformance.sh`. The pace-layered order's nine RFC-3
  fixtures pass too. They are vendored in
  `crates/blyg-core/tests/fixtures/feeds/` and run in every `cargo test`;
  `scripts/feeds-conformance.sh` checks the copy against the spec. The pin
  lives in one place, `scripts/conformance/spec.sh`. `docs/CONFORMANCE.md`
  has the results, the deviations and how to re-run.
- **Contract coverage: a label no longer counts as a parameter.** A path or
  query parameter in the studio's contract is covered by a test holding its
  name in the contract's own case, or by a query string that sends it
  (`?raw=` or `&raw=`); header names still match in any case. The Raw tab's
  label `"Raw"` had counted as the `raw` query parameter, which Burrow never
  sends, so the parameter's exemption is back in `contract-coverage.toml`
  (`crates/blyg-core/tests/it/contract_coverage.rs`).
- **Contract coverage: the vendored contract is one Burrow accepts.** The
  same file's `burrow_accepts_the_vendored_contract` fails when
  `openapi-current.json` carries a contract version that `api::contract`
  refuses. Release 0.28.0's first commit vendored contract 6.1.0 while the
  guard accepted major 5 only.
- **`skills/burrow-pr-gate`: a test drives the path the app runs.** A
  test-only twin of a production function proves the twin only.
- **Store: a served subscription list can't replace the table without the
  prune decision.** `Store::take_served_subscriptions(list, prune)` is the
  one way in for a list the blyg served; the wipe-and-rewrite beneath it is
  private, and a subscription made here goes through
  `Store::add_subscription`. A scan (`tests/it/list_prune_scan.rs`, with
  `tests/fixtures/list-prune-allow.txt`) fails when a function that deletes
  rows of a list table neither names `api::Prune` nor is private nor is on
  the reviewed list.
- **Checks: a contract property's anchor must be a real one.**
  `blyg-core/tests/it/contract_coverage.rs` let a plain-word property count
  as covered next to its schema's name matched as a substring, so a test about
  `AgenticEditionInput` anchored `AgenticEdition`'s properties; the owner now
  has to appear as a whole identifier. It also let common words anchor each
  other as siblings (`origin`, `version`, `source`, `label`, `partial` sit
  together in unrelated reading and lineage rows), so `CatchUp.cards[].id`
  looked tested by `crates/blyg-ext/tests/reading.rs`; the plain words listed
  in `COMMON` no longer count as siblings. The catch-up card properties
  Burrow doesn't read moved into the existing catch-up exemption group.
- **Checks: a contract property named by one plain word needs an anchor.**
  `blyg-core/tests/it/contract_coverage.rs` counted a schema property as
  covered when any test held its name in quotes, so an unrelated JSON key
  `"why"` made `SpellcheckIssue.why` look tested, its honest exemption failed
  as stale and was deleted. A property whose name is one lowercase word
  (`why`, `raw`, `id`, `kind`) is now covered only by its quoted name within 6
  lines of its schema's or operation's name (or the operation's path), or of
  a sibling property that is not itself a short plain word. A failure for such
  a property says what the test must hold. Names like `ifNoneMatch` keep the
  bare rule.
- **Checks: a covered contract item says where and by what.**
  `blyg-core/tests/it/contract_coverage.rs` now keeps each test file's path
  and reports, for an item a test covers, the file, line and anchor that
  counted (`crates/…/file.rs:522 ("html" near sibling "…")`). The failure for a
  stale `[[exempt]]` or a covered `[[pending]]` prints it and says to report a
  line that is about something else as a false cover instead of deleting the
  entry: twice an honest exemption was nearly deleted because the message only
  said "stale".
- **The caret and edit-keys scan skips raw string literals.** A scan
  self-test that holds a sample `simulate_keystrokes("… cmd-shift-z")` call
  as data in an `r#"…"#` literal was read as a real call and failed
  `tests_dont_send_macos_only_caret_keys`. The scan now blanks raw strings
  (`r"…"`, `r#"…"#`, `br#"…"#`) before it reads a file, and still reads
  ordinary string literals, where real keystrokes are written
  (`crates/blyg-app/src/platform_text.rs`).
- **Check: a `BLYGGER_*` variable the build ignores is said at startup, and
  every name has a class.** `crates/blyg-app/src/dev_flags.rs` lists each
  `BLYGGER_*` name in `CLASSES` as read in every build, read by debug builds
  only, read only by the test suite, or read elsewhere (another crate, or a
  script that exports it). A tester who set `BLYGGER_TEST_SPELLING=windows`
  against a build that ignored it saw Mac wording and was told nothing; a
  misspelt name (`BLYGGER_FAKEE=1`) or a debug-only name set against a
  release build did the same. What a developer sees now: a debug build
  refuses to start when such a variable is set, and prints each name with why
  (not a variable Burrow reads, with a "did you mean" when one name is a
  single edit away; read only by the test suite; read only by debug builds),
  then exits with code 2. A release build starts, and says each one once on
  stderr. Values are never read or printed. A new variable cannot be added
  without a class: the test `every_blygger_name_has_a_class` fails first.
  The check runs only when `main` has decided to start the app, after
  `cli::run`, so `blygger --version`, `--help` and every `+action` are never
  blocked or delayed by it. `tests/cli.rs` removes the test-only names from
  the environment of every `blygger` it spawns, reading them from the table.
- **Key handlers: a modifier read outside the keymap is on a reviewed
  list, and none reads the platform key alone.** `platform` is Cmd on a Mac
  and the Windows key on Windows, so a chord tested on it is dead there
  (About's close and the Reader's select-all were; the Publish sheet's
  Alt+1 to Alt+9 lost to the keymap's own Alt+1 on Windows). A scan in
  `crates/blyg-app/src/key_handlers_tests.rs` fails a condition that reads
  `modifiers.platform` without `modifiers.control` or `secondary()`, and a
  function that reads a modifier with no line in
  `crates/blyg-app/fixtures/key-handlers-allow.txt` (guard, mouse, chord or
  mac-only, with a reason). Each chord line is checked against the Mac and
  Windows key tables. The platform-key check is red on the sites it found;
  their owner fixes them.
- **Check: every e2e subscription is dropped by a guard that names it.**
  `blyg-core/tests/it/e2e/subscribe_guard.rs` now reads the e2e sources
  recursively, skips comments and strings, and requires each `.subscribe(`
  to be bound with `let NAME = …;` and followed, within three lines of the
  statement's end, by an `Unsub(…)` or `ApiUnsub(…)` that names `NAME`. A
  guard for a different subscription, or a subscribe whose result isn't
  bound, fails with the fix spelled out. Self-tests run the scan on the
  unguarded site from the studio 0.68 run and on guarded, multi-line and
  mismatched forms.
- **Tests: none holds the platform key by hand.** `platform` is the cmd key on a
  Mac and the Windows key on Windows, so a test that built a cmd-click as
  `platform: true` (or `Modifiers::command()`) failed on Windows CI only. A
  scan in `crates/blyg-app/src/key_handlers_tests.rs`
  (`tests_dont_hold_the_platform_key_bare`) fails on such a test unless it is in
  the `Platform::Mac` arm of a `match` or says `the platform key itself` in a
  comment; write `Modifiers::secondary_key()` for a cmd-click. It also fails a
  hand-written `simulate_keystrokes("cmd-...")`; keys go through `keymap::keys`.
- **test-first: `--run` skips test commits that add no test function.** A
  commit that only touches a fixture or a vendored file under `crates/*/tests/`
  counts as a test change for the order check, but `scripts/test-first.sh --run`
  now names it (`test-first: <short> changes test files but adds no #[test];
  skipped`) and runs the first test commit that does add a `#[test]`, instead of
  dying on the fixture commit. It exits 1 when no test commit on the branch adds
  a test function, and when the first one that does comes after product code
  (so its tests can't be red before the feature).
- **Checks: no feature gated on a version number, and read gates on read-scope
  operations.** `blyg-core/tests/it/version_gates.rs` scans product code for
  functions that read the studio's `contractVersion` or parse a version they
  are handed, and fails on any that isn't in its reviewed list (the major
  check, the `wholeBlyg` floor rule, the natural-grammar studio version).
  `blyg-core/tests/it/capability_gates.rs` now lists every capability gate
  with whether it guards a read or a write, fails on an operation constant
  that isn't listed or a gate that asks for a bare string, and checks each
  read gate's operations against the scopes in `openapi-current.json`: one
  that needs more than `owner:read` isn't listed to a read-only token, so
  the feature would vanish for it. The skills' sentences these checks replace
  are gone (`skills/capability-gating`, `skills/spec-client-build`,
  `skills/upstream-sync`).
- **Checks: a test may not send a redo key as a literal.** The scan in
  `crates/blyg-app/src/platform_text.rs` (`tests_dont_send_macos_only_caret_keys`)
  now reads every keystroke literal a test sends, also through
  `keymap::keys("...")`, and fails on `cmd-shift-z` or `ctrl-shift-z`: the
  Windows text field binds only Ctrl+Y for redo, so such a test passed on the
  Mac and failed on Windows CI. Tests call `platform_text::redo_keys()`, which
  `composer/assist_tests.rs` now does.
- **Studio 0.71 (contract 6.3.0) in blyg-core.** The vendored contract and
  `[target]` move to studio v0.71.0. Generating on the blyg
  (`Backend::generate_on_blyg`, `Api::generate`) answers
  `blyg_core::generate::GenerateOutcome`: the text, or studio 0.70's
  checkpoint (`read` of `total` links, and the ones that failed, with why),
  which saves nothing; `proceed` generates past it. `readerMarkRead`
  ("Count an entry as read": seen, opened, never) is read and written alone
  (`Backend::load_reader_mark_read`, `save_reader_mark_read`,
  `reader_mark_read`; `blyg_core::mark_read`), offered only by a blyg whose
  settings have it. The UI for both comes next.
- **Core: generating on the blyg keeps its provenance here.**
  `Live::generate_on_blyg` adopts the blyg's recorded provenance for the
  new text, so the writer lists what it read and later edits carry it
  (`crates/blyg-core/src/live.rs`; e2e `studio071.rs`).
- **Scenes:** `ai-checkpoint`, `ai-checkpoint-details`, `ai-tk-read`,
  `ai-tk-read-preview`, `settings-count-read`, `rd-stream-date`,
  `rd-gen-read`. The fake blyg's `without_reader_mark_read()` stands for a
  blyg before studio 0.70; a reading perf step measures the seen batch.
- **`scripts/test-first.sh --run`: the old commit builds in a target
  directory of its own.** The first test commit's tests, and the e2e step
  through `scripts/e2e-local.sh`, build under
  `${CARGO_TARGET_DIR:-<repo>/target}/test-first`, kept between runs. They
  built into the caller's target directory before, and the stale test binary
  left there made the next e2e run from the working tree report 20 failures
  that weren't real (`crates/blyg-core/tests/it/test_first_script.rs`).

### Not verified
- **Windows Esc:** the WebView2 accelerator-key hook and the Menu panel's Esc
  have not been run on Windows; the tests drive them with stub web views on
  macOS, and the Windows code is checked by Windows CI only.
- **Automatic cross-posting** was tested with the bundled cross-post
  extension running for real and a stub browser pane, up to its Preview
  sheet; no run went past it, and none reached a live site.
- Forking a pinned current version and the preview's new-line fix are
  covered by headless tests; neither has been tried by hand in the running
  app on Windows or macOS.

## [0.27.3] - 2026-11-22

A fix for blygs on blygger-studio 0.67 or later, and a security update.

### Security
- **The URL library is updated to 2.5.9 (RUSTSEC-2026-0592).** In 2.5.8 a
  URL made of thousands of nested `blob:` prefixes overflowed the stack when
  its origin was taken, and Burrow takes the origin of links it reads.
  `Cargo.lock`

### Fixed
- **Sync: a blyg on blygger-studio 0.67 or later syncs again.** Studio 0.67
  moved to private API contract 6, whose only change Burrow meets is that
  `GET /api/changes` is gone, which sync has done without since 0.27.0.
  Burrow 0.27.2 and earlier refused any contract but 5 and stopped syncing
  with "doesn't speak yet". `crates/blyg-core/src/api/mod.rs`

## [0.27.2] - 2026-11-20

A speed update: searching from the omnibar and opening an unread post do much less work at large reading lists. Nothing changes in what you see. The rest is development process.

### Changed
- **Typing a search in the omnibar asks the database less.** A search of three or more characters now reads only which posts match and takes them from the posts already loaded, instead of reading every matching post again; what is found, and in what order, is the same.
- **Reading: opening a post no longer rebuilds the reading list.** Opening
  an unread post (or a stream card counting as seen) marks that one row
  read in place: its dot, the header's "N to read", the status bar and the
  sources pane's counts follow at once, without reading every post again
  (about 43 ms at 10,000 posts before). All unread still drops a post read
  elsewhere; in the Stream, a card counted as seen stays listed (the Stream
  lists every post, whatever source the Reader last had); a read mark is
  applied only as this blyg's own store holds it, so one from a blyg just
  switched away from changes nothing; a read state from another device
  still refreshes the list.
  A local read mark is now `CoreEvent::ReadMarked` with the rows it raised
  (`blyg-core/src/model.rs`); `crates/blyg-app/src/reading/read_mark.rs`.

### Development
- **`scripts/pr-watch.sh` reads non-blocking jobs as non-blocking.** A failed job with `continue-on-error: true` (the timing reports) is listed when the run finishes but doesn't fail the watch or stop `--merge`, as GitHub doesn't fail the run for it.
- **Timing budgets are set from CI's runner.** Each `timing_…` report's budget is now about 1.5x the worst figure CI's macOS runner printed for it, so the `timing` job is green until something really slows down (the rule is in `wait::Budget`'s doc). The job prints every report's figures, passing ones too (`--show-output`), and the reading report's "open a post" no longer times `settle`'s fixed pauses.
- **Tests count work instead of timing it.** Tests that guard an algorithm now assert on SQLite steps (a test-only counter behind blyg-core's `test-support` feature) instead of wall-clock budgets, so a slow or loaded machine no longer fails them. The remaining timings go through one `wait::Budget` helper and run in CI's non-blocking `timing` job (`scripts/check.sh timing`, release build, macOS only). A scan refuses new hand-rolled time asserts.

## [0.27.1] - 2026-11-20

A security update: the library that cleans HTML from blygs you follow is updated past four advisories. The rest is development process.

### Security
- **Desktop: safer cleaning of HTML from other blygs.** Burrow cleans the HTML of posts it shows from blygs you follow before displaying them. The library that does it, ammonia, is updated from 4.2.0 to 4.2.5, which fixes four advisories, one of them a way to slip script past the cleaning (RUSTSEC-2026-0533, RUSTSEC-2021-0157, RUSTSEC-2021-0158). rustls, rustls-webpki and webpki-roots, used for HTTPS, are updated past their advisories too.

### Development
- **Changelog fragments.** A change adds `changes/unreleased/<slug>.md` instead of editing `CHANGELOG.md`, so parallel branches no longer conflict over it; `scripts/changelog-stitch.py stitch <version>` writes them into the release's section and deletes them. The workspace tests check the fragments' format.
- **One gate, run by CI and by hand.** `scripts/check.sh` runs what CI runs; every CI step calls it. A `cargo deny` job checks licences and sources on every PR, and RustSec advisories when dependencies change, weekly and on main. A PR that only adds or changes screenshots skips the Rust jobs. There's a PR template.
- **New checks.** Unsafe code is forbidden outside `blyg-app`; `std::process::Command` only in modules that say why; one reviewed list of the files with those exceptions; every silenced lint gives a reason; every crate takes the lint config; a personal-data scan; a test pinning the names existing installs depend on; backticked paths in the developer docs must exist; e2e signs in and waits out a 429 in one place.

## [0.27.0] - 2026-11-19

Studio parity with blygger-studio 0.64.1 and 0.65.0 (contract 5.14.0). The floor stays 0.49.12 (`MIN_STUDIO`); each feature below is asked for only where the blyg offers it.

### Added
- **Writing: tangling** (studio 0.63/0.64.1). In a thread, `![[+ passage]]` (from a line's start to a line's end, over paragraphs if need be) becomes a new item the thread quotes, and an inline `[[+ idea]]` a new item it links. The preview draws a span as a dashed "NEW ITEM" quote and a placeholder as a dashed link. Publishing asks first ("This will publish N new items and this thread", the items listed; ⏎ publishes all, esc goes back), then the editor takes the blyg's rewrite (`![[id | first words…]]`, `[[id | text]]`) as an undo save point, so ⌘Z can't bring the spans back and mint the parts twice; publishing the same spans again right after warns first. The toast adds "· and N new items". A span in a fragment is caught in the publish sheet, which names ⌘T and holds ⏎; more than 10, or a malformed span, is refused before sending, in the studio's words. A placeholder carries a "NEW ITEM" tag in the preview. `[[+` and `![[+` don't open the picker. `blyg_render::tangle`, `sheet/publish.rs`, `app/publish.rs`, `blyg_core::grammar::tangle_error`.
- **Writing: maths** (studio 0.62). `$…$` inline and `$$…$$` display formulas are drawn in the preview as MathML; money (`$5 and $10`), `\$` and code stay text. A formula that doesn't parse shows red with its reason, and the publish sheet names it ("⚠ This formula doesn't parse: … Fix it to publish.") and holds ⏎ until it parses. List titles show a formula as its TeX, without dollars (`plain_title`), and in Reading a quote-only post is titled "Quotes: …" after its quote. A passage quote can't cut through a formula ("A passage can’t include a formula. Quote the whole post, or the prose either side of it."). `blyg_render::math`.
- **Writing: Bold, Italic and Formula keys:** Edit › Format › Bold ⌃⌘B, Italic ⌃⌘I, Formula ⌃⌘M (Alt+B, Alt+I, Alt+M on Windows), as the studio's format shortcuts; pressing bold or italic again takes the markers off, and a formula over whole lines puts `$$` on lines of their own. The palette finds Formula by maths, math, latex, tex or equation (Bold by strong, Italic by emphasis). On Windows the first Ctrl+B while writing says once "Bold is Alt+B; Ctrl+B opens the Shelf". `app/format.rs`.
- **Writing: comments to self** in the preview: `/* … */` notes are left out, as publish removes them, and a comment that would stop a publish shows as a ⚠ line at the preview's end. `blyg_render::comments`.
- **Reading: formulas in others' posts** are drawn from each `<math>` element's TeX annotation (never kept as sent); the Stream's cards show the TeX.
- **Reading: Background's new rules** (studio 0.64): Parts published with a thread, Posts with no words of their own, Republished unchanged, beside Your own minor changes; Settings shows the ones your blyg offers. Each Background post says why on a badge ("published with ‘‹thread title›’", "no words of its own", "republished unchanged"). The rules work by keys: ⇥ past THEME reaches them, ←/→ pick, space or ⏎ toggles; chips read "✓ label" / "○ label off", withdrawn is a fixed chip, and a toast confirms ("… are back in your lists" / "… go to Background again").
- **Reading: "+N parts".** A thread published with its parts lists them as "+N parts" on its row, under its stream card (click to unfold) and under the open thread ("−N parts" folds them). `p` folds or unfolds them (the open thread, else the selected stream card) and 1–9 open a listed part.
- **Responses by keys:** j/k (↓/↑) move a row cursor through responses and link notices, h hides or unhides, r replies, o or ⏎ opens ↗; the header lists the keys.
- **Responses: link notices** (studio 0.64, contract 5.13). A post's `[[id]]` links from other blygs are listed after its responses, under "Linked from · only you see these", with ↗, Reply and Hide; they're never counted or listed as responses. No counts line (no social counts).
- **Sync: conditional reads** (studio 0.65, contract 5.14.0). Reads carry `If-None-Match`, and a `304` hands back the body kept from the last `200`, never an empty list; `read-batch` children too. When `/api/changes` is gone (studio 0.67) sync polls each list conditionally every 60 s. `api/conditional.rs`, `api/read_batch.rs`.
- **Sign-in: a blyg mounted under a path** whose old sign-in studio 0.65 refuses (the host-root `/api` alias is gone, studio#151) gets a message saying why, and the new sign-in finds the mounted API; changes are kept.
- **Toasts:** a long publish failure stays until clicked.
- **Tour:** Writing-tour steps for tangling (`tangle`) and formulas (`maths`), a Reading-tour step for a thread's parts (`parts`), all new in 0.27.0, and a what's-new entry.
- **Docs:** a Writing syntax page (`site/src/syntax.md`: maths, `![[+ …]]`, `[[+ …]]`, comments to self, labelled quotes); writing, reading, FAQ and SPEC sections for everything above.

### Changed
- **Preview and reader rendering follow studio 0.64.1:** a labelled quote's attribution line leads with the label; a quote inside a quote gets its own smaller line; an unmarked line straight under a passage's `>` line belongs to the passage. The render parity fixtures are re-synced to 0.64.1 (`docs/RENDER.md`).
- **Docs:** Background's rules are under Settings › BACKGROUND (there's no Reading heading in Settings).

### Development
- **e2e against the real studio** for tangling, maths, Background, link notices and conditional reads (`crates/blyg-core/tests/it/e2e/*.rs`, one file per package), and the newest contract (5.14.0) vendored as `openapi-current.json`.
- **User-testing pass** (`skills/user-testing-pass`): agents act as users of the reader and the writer after every update; their flow tests are `flow_tests.rs` and `writer_flow_tests.rs`.
- `skills/list-order-and-refresh`: `/changes` is deprecated in studio 0.65 and gone in 0.67; Burrow falls back to conditional reads.

## [0.26.0] - 2026-11-19

### Added
- **Desktop: try themes, fonts and sizes before keeping them.** In Settings, hovering an option (90 ms) or moving along a row with the arrows applies it to the window without writing config; ⏎/click keeps, esc or leaving reverts. A Preview specimen at the top of Settings is drawn with the real list row, editor paper, quote frame, chips and status bar. The palette previews theme and font rows as the selection moves. The theme row gains a Light/Dark slot switch for `theme` / `theme-dark` (and fixes choosing a theme in dark mode writing `theme` with no visible change). `crates/blyg-app/src/pref_preview.rs`.
- **Desktop: Quiet writing** (`quiet-writing = true`, Settings, View › Quiet Writing, the palette). It hides the lineage line, the loose-ends line and Nearby thoughts together, and stops their background work. ⌘J still opens lineage, the omnibar's `is:`/`has:` operators still filter, and ⌥⌘U opens Nearby for the sitting without changing the saved layout. It's off by default. There's a new Writing-tour step (`quiet-writing`). ⌘J on a draft no longer misses its first press while the line is being built.
- **Reading: Mark All Read…** for a source (⇧R on the reading screen, Blyg › Mark All Read…, a subscription's, folder's or hopper's menu, the sources menu, the palette). It confirms with the count, skips your own posts, sends one `set_read` batch (synced via `reading:state`), and with a search covers what's shown.
- **Reading: a 3-second hold before the Reading compose box posts** ("Posting in 3 s · esc cancels · ⌘⏎ posts now"); esc, Cancel or an edit stops it before anything is sent.
- **Burrow › Connect…** in the menu and palette; after skipping setup, the empty list offers Connect and sample data, and the status bar's "not connected" opens Connect.
- **Tour: `more-menu`**, a 0.26.0 Reading step on ⋯ More; the author's-site and compose captions are updated.
- **Config: retired keys load quietly.** A removed key (`chat-*`, `terminal*`) in the config file is skipped with no warning and no typo hint.

### Changed
- **Reading: one row of chips under an open post.** Quote, Reply, Catch up and Background/Foreground stay in the row. Hopper, Add to shelf, Add to trail (new as a menu item), Fork, Link post, AI reply, Open on web, → Notes, Clear my choice and the whole-blyg moves are under **⋯ More**. Keys are unchanged. The Stream uses the same grouping. reading.md gains "Which one do I use?".
- **Reading: the author's site takes the whole reading pane**, under the browser pane's own toolbar (back, forward, reload, address, shields, open in browser), instead of sitting between Burrow's header and the chips. It's still a separate web view of the browser's kind, so links set to open in the app still use the slide-over. Windows now docks it too (WebView2), where it used to open the default browser.

- **Reading: one unread number.** The list header, All unread and the status bar all count posts never read or edited since read, outside Background and not held only by a hopper (`ReadingItem::to_read`, `Store::unread_count`).
- **Plain labels** (from a usability review): Reply / AI reply instead of "· new stub"; "replied to this", "↳ reply to"; the Mentions tab is now **Responses** (Reading's Mentions source keeps its name); one "On the post's page: Show · Hide · Site default" control; Add to Shelf / Remove from Shelf everywhere; ⋯ More shows each item's key; Discover's "high activity"; Stale Quotes names the quoted post; the Reply hint says "Write your reply below the quote"; Settings' Quiet writing text is plainer.
- **Loose ends** say "posts not linked yet" and "threads with outdated quotes", with a tooltip each; posts younger than 7 days don't count, for the line and for `is:orphan`.
- **Stream search** marks matches and shows "N found · esc clears"; in the Stream's side pane 👍👎 stay at the right of the chips and the post title is a heading.
- **Getting started:** the Welcome card explains what a blyg is (blygger.org) and offers sample data; Connect, setup, About and server notices take the studio floor from `MIN_STUDIO` (0.49.12), with a test against stale floors in the UI and docs; the first publish says the post goes public and can be withdrawn, not deleted.

### Fixed
- **Windows: nine shortcuts no longer type AltGr characters** on German, Polish, French or Hungarian layouts: Quote into a thread is Ctrl+Shift+Q, Link post Ctrl+Shift+I, Quote tray Ctrl+Shift+T, Nearby Ctrl+Shift+U, Stream Alt+1, Reader Alt+2, Sources pane Alt+S (and in fake mode, offline Ctrl+Shift+F11, conflict Ctrl+Shift+F12). About 70 toasts, tooltips and hints that showed Mac key glyphs on Windows now spell Windows keys.
- **Sync: reading lists over 2,000 posts no longer re-download every pull.** The walk stopped at its 20-page budget, never completed, so the reading revision was never accepted and every pull (~40 s) re-read the newest 2,000 rows (~24 MB) before merging, and pruning never ran. Pulls now read the head newest-first, merge each page as it arrives and stop at known posts (`sync/walk.rs`); whole walks continue past the budget from their cursor and prune only when complete (`Store::prune_reading_except`); the reading walk keys on the `reading` counter alone, since the studio bumps `subscriptions` on every feed poll. A real-studio e2e with 2,150 posts covers it.
- **API responses are compressed** (ureq `gzip` + `brotli`; AI streams ask for `identity`). A 100-row reading page drops from ~528 KB to ~81–107 KB.
- **Search indexes stay compact:** the writer's idle tick weighs each FTS index every 6 h and compacts it in bounded steps once it passes 3.5× its text (`store/fts.rs`).
- **`blygger --version` (and `-V`, `--help`, `-h`) no longer starts the app**: they print and exit before any config, data or window work, and any other `--option` is refused with exit code 2.

### Development
- **`SwitchBackend` forwarding is generated** from the `Backend` trait at build time (`crates/blyg-app/build_forwarding.rs`), so a new backend method can't silently fall back to its default in the real app.
- **Tests wait for conditions, not fixed sleeps:** one test-only `crate::test_wait` module replaces about 20 local `settle` helpers and counted loops; `std::thread::sleep` is banned in blyg-app by `clippy.toml`.
- **`skills/verify-burrow`** and `scripts/verify/burrow-verify.sh`: launch a demo scene on sample data in a throwaway dir, check it's ready, capture only its own window, stop it by PID; a feature map for writing, reading, notes, Settings and the switcher.
- **`skills/burrow-code-shape`** and a rule → enforcer table in CLAUDE.md: how a correction becomes a check, and how to shape code so a change needs little context.
- **Typed dev flags:** every `BLYGGER_*` variable is parsed once into `DevFlags` (`dev_flags.rs`); `clippy.toml` bans `std::env::var` elsewhere in blyg-app. A bad value exits with code 2.
- **Demo scene registry** (`scenes.rs`): 171 scenes plus the tour families named once; handlers match enum variants; an unknown `BLYGGER_DEMO` exits with near matches; `blygger +scenes` feeds the verify script.
- **The reading walk is a pure step machine** (`walk::Read`) with a proptest model of the studio's reading list (`walk_model_tests.rs`); it found that a 1-page budget could starve a walk behind a 409, now fixed (every pull gets at least 2 page requests). docs/SERVER.md has its statechart.
- **The sleep ban covers blyg-core, blyg-ai and `blyg-ext*`**, through one reviewed `blyg_core::wait` module.
- **Sheets are one module** (`sheet/`): each of the 20 sheets owns its state, keys and render behind one dispatch; the enum is private, so matching a sheet kind elsewhere doesn't compile (236 scattered matches removed).
- **The disconnected backend is generated** from the `Backend` trait, like `SwitchBackend`; 18 defaults that could hide a missing implementation (writes, read marks, sync flags, shelf reads) are now required.
- **A post's subscription id and remote id are separate types** (`SubId`, `RemoteId` in `blyg-core/src/ids.rs`) through the `Backend` trait, the store and the reading UI, so swapping them doesn't compile; wire and database forms are unchanged (tested byte for byte).
- **`app.rs` is split by feature** (3,617 → 1,160 lines): connect, looks (config, theme, fonts), chrome (title bar, status bar, toasts), writing, publish, upload, and the Posts list live in `app/<feature>.rs`; a test caps `app.rs` at 1,170 lines.
- **Crate boundaries are a test** (`crate_graph.rs`): GPUI and blyg-app only in blyg-app; each crate depends only on what its runtime allows.
- **Platform wording is checked:** UI text is built through `keymap::hint` / `platform_text::Text`; a scan fails on bare ⌘ ⌥ ⇧ ⌃ (it found about 70 that Windows showed as Mac glyphs, now fixed). Windows key tables are tested for AltGr characters and clashes, and tour captions for real keys, menu items and labels.
- **Tests check both platforms' wording on any machine:** `platform_text::spelled_as(Platform::Windows, …)` spells one test's text as Windows does, and CI's macOS job runs blyg-app's suite again with `BLYGGER_TEST_SPELLING=windows`, so a test that expects Mac glyphs fails before Windows CI does.

### Removed
- **#thicket chat** (the experimental Libera.Chat tab, crate `blyg-irc`): not enough use.
- **The terminal pane** (experimental, crate `blyg-term`, ⌃` and ⇧⌘T): it needs more work before it ships again.
- **The web app ("Burrow in a browser")**: crate `blyg-web`, the `Burrow-web-<version>.zip` / `Burrow-web.zip` release assets (and their lines in the signed `SHA256SUMS`), the "Burrow on your own blyg" self-host page and the web developer page, CI's wasm build, the web browser checks (`scripts/browser-web-*-check.*`), the web e2e in `scripts/e2e-local.sh` and the `burrow-web-handoff` skill. It wasn't working well; the desktop app on Mac and Windows is Burrow. Older releases' signed sums, which list the web zip, still verify.

### Not verified
- The docked author's site and the reading chips on a real Windows machine.

## [0.25.1] - 2026-11-16

### Changed
- **Desktop: less work on the UI thread while reading.** A burst of sync updates now refreshes the reading list once instead of once per update. The ⌘Y history pane no longer reads the database on every frame; it keeps the post and its responses and refreshes them in the background when they change. Each post-list row scans a post's labels and builds its tooltip once per frame instead of twice.
- **Development: faster builds and checks.** CI runs the web build and the Windows release build beside the tests instead of after them, skips debug info in test builds, and keeps wasm-bindgen-cli in its cache instead of compiling it every run. Local builds keep only line tables for dependencies (smaller `target/`, faster links). The onboarding tests run one tour per test, and each crate's integration tests build into one binary instead of up to 14. `DEV=1 ./crates/blyg-web/serve.sh` builds the web app without LTO for quick local iteration; releases still build `wasm-release`.

### Fixed
- **Desktop: › and ‹ no longer show as “ffl” and “ffi” in the ET Book theme** (in “Hopper ›”, menus and elsewhere). The bundled ET Book fonts had the ligatures in those characters’ places; they now carry real single guillemets.
- **Desktop: the Writing tour's shelf step could ring nothing.** Moving on from “Back to writing” with Next instead of ⌘1 left the full editor up, so the list the step points at wasn't on screen. The step now brings back the list and editor itself.

### Not verified
- The reading changes are covered by tests on a real SQLite store, not tried by hand in the running app; release-mode timings were taken on a heavily loaded machine.

## [0.25.0] - 2026-11-16

### Added
- **Web app: post to post.** An open post has ‹ › for the previous and next post, in the list's order as you saw it; on a phone or iPad, swipe sideways across the post (left for the next, right for the previous). ↑ ↓ on the desk follow the same order, so reading a post no longer reorders the walk.

### Changed
- **Desktop: Settings is a full page, and nothing in it is cut off any more.** ⌘, opens it over the whole window below the title bar instead of a pop-up, and every row of options and every explanation wraps to fit, at any window width and font.
- **Web app on a laptop or iPad: it now fills the page.** On your blyg the app is no longer drawn as a window inside a page (no frame, traffic lights or width cap). Theme and layout moved into the title bar, and **Keys** opens the keyboard list. The sample-data demo keeps its window.

### Fixed
- **Reading › Mentions showed a full list for a moment, then shrank to a few.** It now lists both what your blyg's mentions lens finds
  and what Burrow finds itself (quotes, replies, forks and links to your
  blyg), and each row has a small tag saying why: named you, quoted you,
  replied, forked you or linked you. The lens's last answer is kept, so the
  list is whole from the start. The web app lists and tags them the same
  way. (Desktop rows show the strongest reason; web cards up to two.)
- **Web app on a phone: swiping back from a post played the slide twice.** The system's back swipe already moves the views, so after it the app no longer slides them again (`hasUAVisualTransition`, or a touch that began at the screen edge).

### Not verified
- The phone's back swipe and the sideways post-to-post swipe were tested with simulated touches in headless Chromium, not on an iPhone or iPad.
- Settings at full page was checked on macOS only, not Windows.


## [0.24.0] - 2026-11-15

Background and Foreground, a shelf that syncs with your blyg and holds anyone's posts, and Discover on the desktop, all as blygger-studio 0.61 has them.

### Added

- **Background and Foreground** in Reading, from blygger-studio 0.61. The Background list is now your blyg's own: posts you moved there, blygs you moved there, your own minor changes (a version the change classifier calls a typo, minor or refresh) and, as before, withdrawn posts. Every other list, Mentions and the counts leave them out. Under an open post, **↓ Background** (**b**) / **↑ Foreground**, **↺ Clear my choice** and **⇊ / ⇈ Blyg to Background / Foreground**; Settings › Reading › Background turns the minor-change rule off or on (saved on your blyg). The web app has the same under an open post and in ⚙ Reading. Needs a studio that advertises `setReadingPlacement`; on an older one, Background lists withdrawn posts as before and offers none of this.
- **The shelf syncs with your blyg** (studio 0.61): the studio, the web app and your other computers share one shelf. A change made in two places at once is merged, not lost, and a shelf you kept before the first sync is joined to the blyg's. An older blyg keeps the shelf on this computer, as before; the ⌘B sheet says which.
- **Others' posts on the shelf**: **+ Add to shelf** among a post's chips in Reading, on the desktop and the web app, and a **Shelf** lens in Reading's sources that lists the shelf in its order, as the studio has them.
- **Discover blygs** (desktop), as the studio has it. **Blyg › Discover Blygs…** (or **Discover…** on the Subscriptions screen) lists the blygs on blygger.com's public directory that you don't follow yet, newest listing first, five at a time (**m** shows more), each with its address and how active it is. Blygs listed since you last looked say **new**; your blyg keeps that mark (`discoverSeenAt`, written on its own), so the studio and Burrow agree. j/k move, ⏎ subscribes, **o** opens the blyg in your browser, esc closes. Burrow reads the directory only when you open Discover, signed in to nothing, and shows its text as plain text. Not in the web app, which talks only to your own blyg. Needs blygger-studio 0.60 or later for the **new** marks.

### Changed

- **Mentions leaves Background out**, as the studio's does: a mention that's withdrawn or moved to Background is listed under Background instead.
- **The tour teaches Background, the shelf in Reading and Discover.** The Reading feature tour has four new steps on the sample data: **b** on a post (Background), **+ Add to shelf**, the **Shelf** lens, and **Discover…** on the Subscriptions screen. What's new runs them after the update. The Writing tour's shelf step says the shelf syncs with studio 0.61, and the Reader step lists Shelf.

### Fixed

- **The tour's Catch up step** no longer hides the conversation behind the tour card: while a tour card shows, reading sheets sit to its right.
- **Web app: the Mentions lens** asked `GET /api/reading` for 100 entries a page, more than its 50; it now asks for 50.
- **Web app: capabilities read twice at start.** The shelf's first sync asked `/api/capabilities` again after the start-up check had read it; the answer is now kept.
- **Background read too often**: every edit to one of your drafts made elsewhere read the whole Background lens again. It's now read when `reading`, `subscriptions` or `settings` moves; the studio moves `reading` whenever one of your posts' status, version or Background reasons changes, so nothing is missed.

- **The shelf sheet (⌘B, and the web app's) said "Nothing on your shelf yet"** when the shelf held only others' posts; it lists your own posts, so it now says so and points to Reading › Shelf for the rest.
- **After the blyg's change counters reset**, the Background list is read again with the rest.

### Not verified

- **Windows**: nothing in this release was run on Windows. The new keys and chips are plain (**b**, clicks); Windows CI builds and tests it.
- **Discover** was checked against the bundled sample directory and a local fixture, not against blygger.com's live directory.
- **The shelf sync's merge** of a change made in two places at once was tested against a real local studio, not across two real computers.
- **Two lists can disagree on a withdrawn post you shelved**: the studio drops a withdrawn post from its Shelf lens; Burrow's Shelf matched it in the real-studio test, but a withdrawn post kept by a pin was not tried.

## [0.23.0] - 2026-11-15

Catch up on a conversation, oldest first, and the web app gains the studio's Mark all read, Posts filters, Updates and Access tokens, keeps Reading in order and up to date, and starts faster.

### Added

- **Catch up** on a conversation. ⇧C on the reading screen (or the **Catch up** chip under a post that quotes, replies to or forks another, Post › Catch Up…, or ⇧C in the lineage view) lays out the conversation that leads to the post, oldest first: each post's author, date, how the next one uses it, and its own words, with its quotes shown as "↪ quotes Ada" since the quoted post is the card above. j/k move, ⏎ opens a post in the reader, **w** adds side replies (Whole conversation), and **s** asks your AI provider for a short in-order summary, shown at the top as "AI summary" and never put into a post (esc cancels). Posts this Mac doesn't hold show what was cited of them, and nothing is fetched until you open one. It goes back at most 8 steps and 60 posts.
- **Web app: Mark all read**, as the studio has it. ✓ Mark all read… in the sources pane (⌃⌥A), ✓ All read on a phone: every unread post of the chosen source and lens, after a confirmation, sent to your blyg in batches of 500 and put back if the blyg refuses. Needs a studio that advertises `markReadBatch`.
- **Web app: filters in Posts**: All · Drafts · Changes · Public · Withdrawn, with counts, over the list on a desk and a phone (⌃⌥F steps through them), as the studio's compose page has them. A search still looks through every post.
- **Web app: Updates** (⚙ Blyg › Updates): your threads whose quotes have newer versions, stalest first, what changed in each quote, and Refresh (one, or all that can be) with a version note, as the studio's Updates tab and the desktop's Stale Quotes… do. Needs a studio that advertises `listStaleThreads` (and `refreshItem` to refresh).
- **Web app: your own posts in Reading**, as the desktop and the studio show them (never unread, no thumbs, nothing sent).
- **Web app: Access tokens** (⚙ Blyg › Access tokens): what can act as you on your blyg, a manual token for a tool (shown once, never stored), and revoke one or all, each confirmed, as the studio's Client access page does.
- **Development skills** in `skills/`: the checks reviewers used to make in PRs, now plain-Markdown checklists that any coding agent (or person) can follow while working. They cover the release, the tutorial, Windows + macOS, the pre-PR gate, agent cohorts and the web hand-off. Spec-level skills cover capability gating, real-studio testing, list order and refresh, client security, conformance and upstream sync. `AGENTS.md` and the README say how to use them. Thanks to @patwater for the idea.

### Fixed

- **Web app: Reading was in the wrong order.** The web kept the order the server sent, which is by fetch time and the same for a whole backfill, so posts came out shuffled. Every client now sorts with one function in blyg-core (newest first, ties by source then id, descending). Your posts list compares real times, not text, then the server id. A test against a real local studio checks the web, the desktop and the studio agree. On the desktop, reading posts with the same date may swap places once (ties now break descending).
- **Web app: posts didn't update while the tab was open.** It now asks `/api/changes` every 15 s while visible (the studio's pace), checks right after you publish, restore or withdraw, stops while hidden, backs off on 429 and 5xx, and runs one refresh at a time. Hopper and thumb changes made elsewhere now show too. The occasional full re-read backs off like the desktop's (10 min, doubling to 2 h while nothing changes). Checked by `scripts/browser-web-live-check.sh`: every change shows within about 15 s.
- **Web app: starts faster than the studio.** On a first start, the first page of Reading is drawn as soon as it arrives, with the rest paging in behind. Posts, Reading and hoppers load in parallel, and scrolling adds cards instead of redrawing the list. With 3,000 reading posts on localhost, Reading shows in about 0.25–0.35 s (it was about 1.1 s; the studio takes 0.74 s), and scrolling has no long tasks. Checked by `scripts/browser-web-perf-check.sh`.

### Changed

- **The tour teaches Catch up.** The Reading feature tour has a Catch up step on the sample four-post conversation (⇧C), and What's new runs it after an update. The lineage step says ⇧C catches up from the lineage view.

### Not verified

- Catch up's AI summary (**s**) was tested only at the prompt level (the request it builds and how its answer is shown), not against a live AI provider.
- The web app's phone layout was not walked screen by screen for the new parity features (Mark all read, Posts filters, Updates, Access tokens).

## [0.22.0] - 2026-11-15

The browser pane and cross-post on Windows.

### Added

- **The browser pane on Windows.** Links in posts open in the pane beside your reading, as on the Mac: a WebView2 (through wry), hosted like the preview, with its own persistent profile (`%LOCALAPPDATA%\Blygger\browser\webview2`), so sign-ins survive a relaunch and stay apart from the preview's. The same keys, written with Ctrl: Ctrl+click opens it over the whole reading area, Alt+click goes to your default browser, Ctrl+Shift+B hides it and brings it back, Ctrl+L edits the address, Ctrl+[ / Ctrl+] / Ctrl+R go back, forward and reload, and Ctrl+Shift+C clips the page. The page has no bridge to the app, as on macOS. New-window links navigate the pane, and downloads go to your default browser. The Menu button's panel hides the pane while it's open.
- **cross-post on Windows.** All three sites (Substack Notes, Bluesky, Farcaster), each its own permission, with the same two confirmation sheets, run in the Windows pane. The palette's **Open Substack Notes / Open Bluesky / Open Farcaster** rows now appear there too, to sign in by hand. Windows has no trusted paste, so the text goes in through the editor's own insert command (or a script paste event); a composer that takes neither leaves the text on your clipboard and says so. `macro.log` is in `%LOCALAPPDATA%\Blygger\extensions\cross-post\`.

### Changed

- **Content blocking and "Open posts on the author's site" remain macOS only.** The block lists compile to WebKit content rules, which WebView2 doesn't read. On Windows the pane's 🛡 is greyed out and says so, and `content-blocking` has no effect there.
- Tooltips and messages in the browser pane and the macro sheets (back, forward, reload, → Notes, → Draft, ✂ Clip, the folded-run notice, ⌘⏎ continue, "paste it (⌘V)") show Windows keys on Windows.

### Not verified

- This release was built and checked on Linux only. The Windows code was type-checked and linted with the MinGW target (`x86_64-pc-windows-gnu`). Every crate's tests ran on Linux, the app's with wry's Linux backend switched on locally (a change that isn't committed). The app's 13 failures there fail the same way on unmodified 0.21.0: Linux keystroke and clipboard behaviour, and one flaky layout test. Burrow was **not** run on a Windows or macOS machine, and none of the three cross-post recipes was run against its live site on any platform, so their `tested` values are unchanged (Substack Notes 2026-10-09, Bluesky and Farcaster `unverified`).

## [0.21.0] - 2026-11-14

Protocol 0.4's latest revisions (blygger-spec decisions #95–#104), copies elsewhere, cross-posting to Bluesky and Farcaster, and a sync that reads far less from your blyg.

### Added

- **Copies elsewhere** (decision #98, `syndication`). Post › Copies Elsewhere… lists where else a published post appears: each entry is an https link plus the version it copies, saved on your blyg in place, so no new version, changelog line or feed entry. A cross-post adds its copy's link for you (Substack, Bluesky, Farcaster), and when the link can't be found a **Record copy** button in the browser pane does it in one click. In reading, other blygs' copies show as plain "Also posted at {host}" links: Burrow never fetches them, folds posts together or infers who posted them. The web app shows them too, and own posts get Copies elsewhere… in the ⋯ menu. Needs a studio that serves it (Burrow checks for `putSyndication`); until then the menu item stays hidden.
- **cross-post posts to Bluesky and Farcaster too.** **Cross-post to Bluesky…** and **Cross-post to Farcaster…** run in the browser pane where you signed in by hand, with the same two confirmation sheets as Substack Notes, and no API key, app password or signer. Each site is its own permission (`extension-allow = cross-post browser.automate:https://bsky.app`, `…https://farcaster.xyz`), so allowing one never offers another. The note fits each site's limit (Bluesky 300 characters, `bluesky-max-chars`; Farcaster 320 bytes, `farcaster-max-bytes`, or 1024 for a long cast) without cutting inside a character. Thanks to @patwater ([#69](https://github.com/aneeshsathe/blygger-desktop/pull/69)).
- **Open posts on the author's site** (Settings › Reading, off by default). An opened post shows its own page as its author styled it, right where Burrow's reader was (macOS; elsewhere the page opens in your default browser). j/k, Space and the reading actions keep working, and the post still counts as read. A **Burrow reader | Author's site** switch above the post changes that one view, a subscription's menu can always or never open its posts this way, and a post with no page of its own falls back to Burrow's reader. The web app has the same choice under ⚙ Reading: a post also opens its page in a new tab, with "Read … here instead" per blyg.
- **Changelogs** (blygger-studio 0.58+, decision #95). An opened post, yours or a blyg's, can show its latest note, its full history, or an **AI summary** of its notes, written only when you open it and labelled with the model and "not the author's words" (Settings › Reading › Changelog, which also chooses what your own post pages show). Desktop and web. In the publish sheet, **Summarize the full history so far** makes Draft a note cover every version so far.
- **`sync-cadence = low`** in the config file, for blygs on Cloudflare's free D1 plan or with large reading lists: change checks every minute, the reading list at most every 10 minutes, and the safety-net sync from an hour up to six.
- **`lang`** in the config file (default `en`): the language the preview and reading pages are marked with, for screen readers and spell-check.

### Changed

- **Sync reads much less from your blyg** ([#71](https://github.com/aneeshsathe/blygger-desktop/issues/71)). A thumb or hopper changed on another device no longer re-reads the whole reading list (thumbs come from `GET /api/signals`); read marks and new imports re-read it at most once a minute; and the 10-minute safety-net sync backs off to every 2 hours while it finds nothing new.
- **A server error backs off.** When the blyg answers 5xx (including D1's daily limit), Burrow waits 30 s, doubling to 30 minutes, and shows a quiet grey "blyg unavailable" (or "over its daily database limit") instead of retrying every 2 minutes. Queued changes wait and go when it's back.
- **`bracket-picker` defaults to `quotes`** ([#53](https://github.com/aneeshsathe/blygger-desktop/issues/53)): typing `[[` is plain text, so brackets in prose and TK scopes never pop anything up. `![[` at the start of a line still opens the picker for a quote, ⌘K always opens it, and `bracket-picker = on` brings back the typed `[[` link trigger.
- **Burrow remembers the permissions you decline** for an extension, across launches, and asks again only when the extension asks for something new. Manage extensions › Allow… still grants them later.
- **A fragment can't quote** (decision #102): a `![[id]]` line of its own in a fragment, outside code, is refused at publish, with a note saying to quote from a thread or put the line in code. Posts already published still read as text.
- **The tour is a quick tour plus feature tours.** Its first screen (the "Take the tour?" card, Help › Burrow Tutorial, Settings › Help › Take a tour…) offers a **Quick tour** of the essentials (⏎, nine steps), nine **feature tours** (1–9: Writing; AI and TK; Publishing and versions; Reading; Hoppers, lineage and quotes; Notes, browser and capture; Extensions and cross-post; Your blyg; Workspace), each with its step count and a ✓ once walked (`state.json`, `tours_done`), and Skip (esc). A feature tour ends on a card with **Back to the tours** and **Done**; the quick tour's last card lists the feature tours. **Show me what's new** runs only the new release's steps, and **Choose a tour…** replaces Take the whole tour. Every step sets up its own screen, so any tour can start cold.
- `![[id@vN | label]]` on its own line is refused like `![[id@vN]]`; inline, both are plain text.
- A quote's label is baked into the quote as `data-blyg-label`, as plain text.
- A `[[id]]` link to a post whose blyg gives no page address points at the post's item document, not a guessed address.
- Relative links and images in your posts are made absolute against your blyg's address, and a quoted post's against its own blyg.
- Generated (TK) text no longer wraps a quote inside it: the highlight stops before the quote and resumes after.
- **Unicode on the wire** (decision #103). Text you write is cleaned before it's saved: control characters other than tab and line breaks are removed, and accented letters are stored composed (NFC), in posts, notes, hopper names and subscription titles. Imported posts are never changed.
- Quoting part of a post matches even when your selection's accents are encoded differently from the post's.
- Shortened titles and excerpts never cut an emoji or accented letter in half.
- Burrow writes and compares blyg addresses in the protocol's one spelling (lowercase, no default port, uppercase escapes, a final `/`).
- An internationalized blyg address shows in Unicode with its `xn--` form beside it, so look-alike hosts can be told apart.
- Quotes and other blygs' names are isolated for right-to-left text, so they can't reorder the words around them.
- The Rust toolchain is 1.100.

## [0.20.0] - 2026-11-07

### Added

- Each release includes the web app as `Burrow-web-<version>.zip`, covered by the signed `SHA256SUMS`, and a new page, "Burrow on your own blyg", walks an owner (or their AI agent) through serving it at `/burrow/` on their own blyg: verify, unzip into the Worker's static assets, deploy, check.
- **Burrow in a browser: nothing hides behind a corner menu.** On a phone a fourth tab, **Blyg**, lists your blyg's Settings, Mentions, Hoppers, Subscribe, Subscriptions, Peek, History, your shelf and the theme by name; the Read tab has a row of named buttons under its search (☰ Sources, ＋ Subscribe, Subscriptions, Mentions, Hoppers, Peek, History); a post you read has ❝ Quote, ↩ Reply, ⊕ Hopper, [[ Copy link, ● Unread and ⑂ Fork in a row; the editor's top bar says 📚 Shelf, 👁 Preview and ⋯ Post. On a desk a **⚙ Blyg** view (⌃3) holds the same list, an action row over the editor names Shelve, Preview, Image, Write TK, Versions, Make draft, Discard, Withdraw and Delete (each with its key), and the sources pane starts with Subscribe and the rest. Every shortcut still works, and destructive actions still ask first.
- **Notes stay open while you write.** The notes drawer is now a pane docked at the window's right edge, beside the editor and the reading screens, instead of an overlay: clicking or typing in your draft no longer closes it. esc puts the keyboard back in your draft and leaves the notes open; ⇧⌘N moves back into them, and closes them from inside; × closes them too. A markdown-notes note stays open where you were in it, Quote into post / Copy verbatim put it in your draft at the caret, the text keeps a readable line length, the pane's left edge drags (a double-click resets it), and whether it's open and how wide are remembered across launches.
- **Side tabs: Notes and Nearby.** A slim tab bar at the window's right edge opens the notes and **Nearby thoughts**, which is now a drawer too: closed until you open it (its tab or ⌥⌘U), open until you close it, resizable, and remembered. A tab leaves the keyboard in your draft; Nearby's keys, hover cards and click-to-pick work as before. Focus mode hides the tab bar.
- **Resize the editor and the preview.** The divider between the editor and ⌘E's preview drags (each keeps a usable minimum); a double-click centres it, as it now does in split view, and Burrow remembers where you left it.

## [0.19.0] - 2026-11-07

Studio parity: Burrow runs your blyg as Studio does, on the desktop and in a browser.

### Added

- **Client access.** Blyg › Client Access… lists every app and token that can act as you on your blyg (browser sign-ins, MCP apps, manual API tokens) with what each may do and when it ends; Burrow's own sign-in is marked "this Burrow". `n` makes a manual token (a name, REST API or MCP, its permissions): it appears once with Copy and Burrow never keeps it. ⌫ revokes one and ⇧⌫ revokes them all, after a confirmation that warns when this Burrow would be signed out. Your blyg serves client access to its own sign-in only, so with a browser sign-in or a token Burrow asks for the studio password once and keeps that sign-in in memory until it quits. The docs no longer send you to the studio for this.
- **AI on your blyg.** Blyg › AI on Your Blyg… sets your blyg's own AI as the studio's Settings › AI does: a model per function from the studio's model list (TK generation, change notes, the change classifier, Smart Feed scoring), each provider's key status, the house style added to every `[TK]` generated on the blyg, automatic change notes, and whether the classifier's label starts the note. Separate from Burrow's own providers (Settings › AI), as the sheet says.
- **Your blyg's AI in the publish sheet.** From a post's second version on, when your blyg offers them: "Draft a note" (⌥⌘N, Post › Draft a Change Note; Ctrl+Shift+E on Windows) fills the version note from what changed, and the change classifier labels the change typo, minor or major, quietly under the field (a click changes or clears it). You edit and confirm; nothing blocks publishing. A note published exactly as drafted is marked as generated, and the label you keep is stored with the version, privately.
- **Blyg › Site…: your blyg's public site, as Studio sets it up.** The reading theme (Studio's presets, or a custom palette with Studio's theme editor: eight colours, a name, a dark companion, contrast warnings) with a preview, the typeface, the home-page order, a static front page, the posts path, the main menu (position, threads, your links, standard links), the avatar (upload and set), the author and site URLs, collection (hopper) feeds, studio update alerts and the studio's extensions. Nothing is sent until Save, and only what changed; a refusal shows the blyg's words. While your blyg's studio has a newer release (and its update alerts are on), the status bar says so quietly.
- **Contacts** (Blyg › Contacts…, studio 0.56): search, add, edit and remove the people in your blyg's address book, and **Check page** to have your blyg read their `rel=me` links. **Post › Add Author to Contacts…** fills in a reading post's author, and subscribing to a blyg offers to add it.
- **`@handle` in the preview** shows as the contact's link, the same h-card your blyg publishes.
- **Mentions › Sent:** the Webmentions your blyg sent for your posts, and where each delivery stands (sent, pending, failed with the reason, no endpoint). **Reply** on a received response opens a stub of it, or offers to subscribe to its blyg first. Received mentions are ordered by your post, as your blyg groups them.
- **Subscriptions show their poll status:** when your blyg last polled each one, failed polls in a row, and any flag it raised.
- **Stale quotes.** A thread whose quoted posts have newer versions gets a quiet ↻ in Posts, and `is:stale-quote` lists them (a loose end too). Blyg › Stale Quotes… lists them stalest first with what changed in each quote ("v1 → v3 at its blyg"); ⏎ refreshes one, ⇧⏎ all that can be: a new version with the same words and the quotes brought up to date (blygger-studio's Updates tab and Refresh).
- **What changed between versions.** In ⌘Y, **Changes from vN** shows a word diff of a version of your post against the one before it.
- **Signals.** Blyg › Signals… lists your likes, your dislikes and your private activity log (thumbs, hoppers, stubs, forks, quotes). Never published, never counted.
- **Threads, Fragments and Thumbed down** smart feeds in the Reader (Studio's lenses and disliked list).
- **Alt text for images.** After a pasted or dropped image uploads, Burrow asks what it shows and writes it as the image's alt text.
- **The tour** teaches the new Blyg menu: Site…, Contacts…, Stale Quotes… and Client Access…, from the what's-new card.
- **Copy Link** (Post › Copy Link): the open post's address, yours or the one you're reading.
- **Burrow in a browser reads as Studio does.** The Read side gets its sources: on a desk a pane left of the stream, on a phone ☰ on the Read tab. Choose a smart feed (All unread, Today, Thumbed, All, Background), Mentions, a hopper or a subscription, and Threads or Fragments; a line under the phone's search says what shows. Withdrawn posts show in Background only, as in the app.
- **Subscriptions in a browser:** subscribe with a preview, see how each one is doing (checked when, paused, or having trouble and why), rename, pause and resume, put it on your blogroll, read it again, unsubscribe, check all now, and import or export OPML.
- **Mentions in a browser:** responses to your posts grouped under each post (hide one, or show it again), the Webmentions you sent with their state, and Accept Webmentions.
- **Hoppers in a browser:** make, rename, describe, make public or private, and delete one. **Thumbs:** 👍 / 👎 under a post you read.
- **Peek in a browser:** open a post from a blyg you don't follow by its address, or by tapping a link to it in a post you read, without subscribing; History lists what you peeked at.
- **Burrow in a browser writes like Studio** (live on your blyg, phone and desk):
  - **Images**: from the file picker, the phone's photo picker, a paste or a drop, with alt text, uploaded to your blyg and placed where the caret was. Large images are made smaller first.
  - **Versions** of your post: the list, each one as published or as a word diff against now, restore, and pin (confirmed by typing *pin*). **Withdraw** is here too, confirmed, with an optional note.
  - **Fork** a pinned version, yours or one from a blyg you read, into a new draft.
  - **TK generation** on your blyg, from the ✦ sheet.
  - The **publish sheet** drafts a change note and suggests the kind of change when your blyg has the models set; you edit and confirm both.
  - **Settings**: your blyg's title, author, bio, links, addresses, time zone and writing defaults, saved when you press Save.
  - **`@handle`s**: your contacts in the `@` list, and the preview shows a contact's mention as the published page does.

## [0.18.1] - 2026-11-07

### Changed

- **What's new after an update** is a short card with a link to the new [release notes](https://aneeshsathe.github.io/blygger-desktop/releases.html) on the docs site, which the status bar's "What's new" link opens too, at the release's heading. The card used to list everything, and a big release no longer fit on it (it didn't scroll).

- **Burrow in a browser is fast with thousands of posts to read**, and no longer heats a phone. Measured live on a local blyg with 300 posts and 4,000 to read (WebKit, iPhone emulation): opening a post takes 43 ms (was 3.9 s), the Read tab 80 ms (was 1.3 s), going back 52 ms (was 1.3 s), and a second start shows your posts in 0.2 s (was 0.9 s). Idle, with the processor slowed four times to stand in for a phone's, it uses 0.2 s of CPU a minute (was 4.5 s).
  - Only the screen you're on is drawn, and the reading list and post list a page at a time, with more as you scroll (the window's reading list too). A redraw that changes nothing changes nothing on the page.
  - The reading list's excerpts are made once per post version, and it is ordered without copying every post.
  - The store's snapshot holds your posts, the outbox and your marks (120 KB, was 8 MB); the reading list has its own, written only when it changed and the page is hidden. A snapshot from 0.18.0 moves over on its own.
  - A refresh asks the blyg's `/api/changes` first and reads only the lists that moved, as the app does (with the app's full read every 10 minutes as a safety net). The outbox no longer redraws after every send.
  - Hidden (another app, a locked phone), the page does no work: the 30 s redraw for relative times waits until it's on screen again.

### Fixed

- **Burrow in a browser:** live mode finds the owner API at `{mount}/api` beside `{mount}/burrow/`, so it works on a blyg served under a path, not only at the host root (where it leaned on the deprecated host-root `/api` alias).
- **Nearby thoughts: the keys work after a click.** Clicking a rail row handed the keyboard to the window, so ⌥↑/⌥↓, ⌥⏎ and ⌥⇧⏎ did nothing until you clicked back into the text. A click now chooses the row and leaves the editor in charge.
- **Nearby thoughts: hover a row to see the post.** Resting the pointer on a row shows a card left of the rail with the post's title, who wrote it and its first lines, like the editor's link hover cards.
- **Nearby thoughts: no stuck or misleading status.** When building the index failed (an endpoint that was down, say), the footer switched to "By meaning" at the next pause with no index behind it and never tried again. It now keeps saying "Shared phrases only: why" and retries at most every 30 seconds while you write. Settings › Nearby says "Starts when you write in a post" before anything is loaded, and an empty rail with nothing to match says so.
- **Burrow in a browser, on a phone:** opening a post in Read no longer goes blank after a second. About 800 ms after a post opened, the outbox's send redrew the whole app three times, rebuilding every card in the reading list under the open post (4,000 cards, 64,000 elements), and wrote the whole store, every post's HTML included, to IndexedDB twice. That held the page for seconds and, on an iPhone, left the post view blank, every time the post was opened. Nothing under an open post is redrawn now.

## [0.18.0] - 2026-11-07

### Added

- **The shelf.** ⌥⌘B keeps a post you keep updating (a /now page, a reading log) at the top of the Write list, marked 📚, in your order. ⌘B opens the shelf: 1–9 or ⏎ opens a post, ⌥↑/⌥↓ reorder, ⌫ takes one off. Any post of yours can be shelved. The shelf is kept on this computer for now (store schema v17); syncing it waits on blygger-studio#135. On Windows the keys are Ctrl+B and Ctrl+Shift+A.
- **Lineage while you write.** A quiet line under the editor shows the open post's lineage glyph, "draws on N · drawn on by M" and the posts it links to. A click opens the lists, and a row opens that post (yours in the editor, others in Reading). ⌘J on Posts opens the lineage sheet for your published post, or the lists for a draft.
- **The neighbourhood map.** In the lineage sheet, − zooms out to two hops each way, nodes coloured by relation (fork, reply, quote), the second hop dashed and your own posts shaded. Arrows move, ⏎ re-centres, ⌫ walks back, o opens, + returns to the list. Read from what this Mac holds and capped, so it stays fast.
- **Hover cards and ⌘-click.** Resting the pointer on a `[[id]]`, `[[id | label]]` or `![[id | label]]` in the editor shows the post's title, author, version and first lines, with "label it" for an unlabelled link. ⌘-click (Ctrl-click on Windows) opens it. The stream's quote boxes and links show the same card. Withdrawn posts show as withdrawn; other people's unpinned past versions are never shown.
- **#thicket chat (experimental; it may be removed).** A tab beside the views (⇧⌘I, Blyg › #thicket Chat) keeps you in #thicket, a channel for Burrow users on Libera.Chat (IRC). Setup signs in with an existing Libera.Chat account (SASL PLAIN over TLS), or creates one (NickServ REGISTER, then the emailed VERIFY code); nothing connects until you do. The password goes in the Keychain (`irc:libera:<nick>`), the nick in `chat-nick`, and Burrow signs in on its own after that, reconnecting with backoff. The tab has the log (joins and parts kept quiet, `/me`), a user list with operators first, an unread dot and count, a stronger @ mark and a system notification when you're mentioned (`chat-notifications`). Settings › Chat hides it (`chat-tab`, on by default). The protocol is the new `blyg-irc` crate, written for Burrow (no tokio, no GPL code). On Windows the key is Ctrl+Shift+I, and only the tab's marks show for mentions.
- **Burrow in a browser, and on a phone (preview).** The new `blyg-web` crate compiles Burrow's own Rust (the list and omnibar rules, the counter, the Markdown preview, the reading view-model) to WebAssembly behind a small page: the main window at desktop widths, and at phone widths bottom tabs (Write · Read · Shelf), a ＋ for quick capture, swipe to mark read or quote, hold a sentence to quote or reply to it, and a paged bar above the keyboard with Markdown tools. It installs as an offline web app. For now it runs on the invented sample posts, kept in the browser; nothing is sent anywhere. Serving it from your own blyg at `/burrow` is proposed upstream (blygger-studio#139). See `crates/blyg-web/README.md`.
- **A terminal pane (experimental).** ⌃\` (View › Terminal) opens your login shell in a row at the foot of the window, under your posts, for a CLI agent (`claude`, `codex`…), `git` or `wrangler dev`; ⌃\` again hides it, and the shell keeps running until you end it. ⇧⌘T (Post › Send Selection to Terminal) pastes the editor's selection into it as a quote. Drag to select, ⌘C / ⌘V, 5,000 lines of scrollback, your theme's colours, bold, underline and 256/24-bit colour. Point an agent at your blyg's own MCP server to have it read your posts and write drafts (see the docs' "The terminal pane"). The shell gets your environment minus everything of Burrow's (no `BLYGGER_*` variable, no token), and there's no bridge into the app: Burrow and the shell meet only at the terminal. The engine is `alacritty_terminal` (Apache-2.0) on `portable-pty` (MIT), in the new `blyg-term` crate: libghostty-vt 1.0 has no crates.io package that builds without Zig or a download, so its bindings are written but kept behind an off-by-default build feature. `terminal = false` turns the pane off; `terminal-shell` runs another program. On Windows the keys are Ctrl+\`, Ctrl+Shift+T and Ctrl+Shift+C / V, and the shell is `%COMSPEC%`.
- **The command palette.** ⇧⌘P (View › Command Palette…) finds any action, theme, font, blyg, hopper or post of yours by typing part of its name, with aliases ("undo edits" finds Discard Changes). Each row shows its key; an action that can't run now stays listed with the reason. ⏎ runs it, ⌘⏎ runs it and keeps the palette open, and the empty field shows your last ten. Extension commands are its Extensions group. On Windows it's Ctrl+Shift+P.
- **Focus mode.** ⌥⌘F (View › Focus) leaves just the editor: the line you're typing on held at `focus-line` (default 0.45 of the height), other paragraphs dimmed (`focus-fade = paragraph | off`), and a hairline with the sync dot and a word count for this sitting (never stored). esc leaves; ⌘L still reaches the omnibar. On Windows it's Ctrl+Shift+F.
- **Serendipity (off by default).** `serendipity = own` (or Settings › Serendipity) makes ⌘N's empty editor show one of your published posts, weighted to ones nothing links to and to this week in another year, never the same one within a month: q quotes it, l links it, o opens it, r shows another, and typing dismisses it. `serendipity = on` includes posts from your subscriptions.
- **Small motion, optional sound.** A published post's row settles, the sync dot and the counter ease between colours, the list crossfades when you switch blygs, and focus mode's hairline slides in, all under 300 ms and none with Reduce Motion on (or `BLYGGER_REDUCE_MOTION=1`). `sounds = quiet` plays a quiet macOS system sound on publish and on quick capture; off by default, never on typing, nothing on Windows.
- **Trails.** On the reading screen `t` adds the post to a trail with a one-line why (⏎ keeps it, esc skips); ⇧T starts another trail. A trail bar shows the stops and "stop 2 of 4"; the Reader's sources pane lists trails, and a trail as the source lists its stops in order, so j/k walk it. ⌥⌘T (Blyg › Publish Trail…) writes the trail as a thread draft (`# name`, then `![[id | why]]` per stop); nothing is published. `h` on that sheet makes a private hopper of the stops. Kept on this Mac (store schema v19); withdrawn posts stay as "withdrawn" and are left out. On Windows: Shift+T, Ctrl+Alt+T.
- **Drag to quote, and the quote tray.** Drag a stream post, Reader row or lineage row into the editor: a quote on its own line in a thread, a `[[id | label]]` link in a fragment, where the pointer is. Dropped on the omnibar it starts a new thread quoting the post; on the reading post box it's quoted there. `q` on Reading or ⌥⌘K (Post › Put on Quote Tray) keeps a post on a tray above the status bar, per blyg in `state.json`; the `[[` / ⌘K picker lists the tray first, and placing a post (or ⌫) takes it off. ⇧⌘Q was left alone (it's the system's Log Out). On Windows: Ctrl+Alt+K.
- **Split view.** ⌥⌘⏎ (Post › Open Beside) opens the selected post beside the one you're writing: your own in a second editor with its own autosave and status, anyone else's read-only in native blocks. ⌥⌘[ / ⌥⌘] (View › Left Post / Right Post) move between them (⌘[ / ⌘] are taken by outdent/indent); the divider drags and is remembered. The mock's "Join into left" isn't built. On Windows: Ctrl+Alt+Enter, Ctrl+Alt+[ / ].
- **Nearby thoughts.** A rail on the editor's right shows up to five of your own published posts and the posts you hold that say what the paragraph under the caret says: ⌥↑/⌥↓ choose, ⌥⏎ links the shared phrase in place (`[[id | phrase]]`), ⌥⇧⏎ quotes the post on a new line (threads only), ⌥⌘U shows or hides the rail (Alt+Up/Down, Alt+Enter, Alt+Shift+Enter, Ctrl+Alt+U on Windows). It matches shared phrases through the search index by default. Settings › Nearby (`nearby-embedder = local`) adds potion-base-8M (MIT, about 31 MB, pinned and checksum-checked, run in pure Rust by the new `blyg-embed` crate) to match meaning offline; `endpoint` uses an Ollama or OpenAI-compatible server you run; `nearby-rerank = on` lets your AI provider order the best ten. The index is store schema v20, updated post by post in the background; withdrawn posts never appear and nothing is fetched to suggest. New keys: `nearby`, `nearby-embedder`, `nearby-endpoint`, `nearby-endpoint-model`, `nearby-rerank`.
- **Loose ends.** The omnibar reads operators: `is:orphan` (published, and nothing points at it), `is:draft`, `is:stale` (a draft untouched for a month), `is:leaf`, `has:tk` (an ungenerated TK), `links:` and `quotes:` (an id or a host), `kind:thread|fragment` and `v:<n>`; other words search as before, and operators alone never start a post. With the search empty, a muted line over the list says what's loose, in words ("2 orphans · 1 ungenerated TK"), and a click filters. Never a social count.
- **Capture from anywhere.** On macOS, Services › Capture in Burrow opens quick capture with the selected text quoted, and the page's address under it when the app sends one (an `NSServices` entry in the bundle's Info.plist). On Windows, quick capture offers text copied in the last ten seconds as a "quote clipboard" chip, never inserted on its own. A web address pasted into the omnibar offers "⏎ start a fragment with this link", titled from the page (fetched once, without the token); a blyg post you hold is quoted, `![[id]]`, in a thread instead.
- **Studio 0.56 parity.** Your blyg's contacts (`GET /api/contacts`, contract 5.7) come first in the @ popup, kept on this computer; where the blyg rewrites `@handle` on publish, picking a contact writes `@handle`, and publish's `unresolvedHandles` shows in the toast. Reading has a **Mentions** smart feed under All unread (`/api/reading?mentions=true` when served, else the posts you hold that quote or link to you): a list with dots, never a count. Older studios are never asked.
- **Burrow on the web, on your own posts.** Served from your blyg at `/burrow/` (beside `/studio`), the web and phone app now runs on your real posts and reading list instead of the sample data, through the same-origin owner API and your Studio session cookie (no token, nothing stored; signed out, it asks you to sign in at Studio). Edits are kept in the browser at once and sent after you pause, with the revision they were based on; offline they wait in an outbox and replay when the blyg is back; a post changed elsewhere shows both copies until you choose ("Keep mine" or "Use theirs"), never overwriting. New drafts, edits, publishing (only when you choose it), deleting drafts, discarding changes, read marks and hoppers go to the blyg; the shelf stays in the browser. Anywhere else it's the demo, labelled as such. `crates/blyg-web/dev-proxy.py` serves it beside a local `wrangler dev` blyg for development.

### Changed

- **⇧⌘P is the command palette.** The Extensions palette it used to open is Post › Extensions… (and the palette's Extensions group).

- **Typing and searching stay smooth at any size.** A keystroke no longer waits on the local database: your text is saved on a background thread, the search index catches up after a pause, and the preview and the omnibar's search run off the main thread. In a 20,000-character thread with the preview up, over 2,000 posts, a keystroke went from 30–50 ms of main-thread work (over 100 ms at worst) to about 1 ms; an omnibar keystroke from 20–35 ms to under 1 ms. Your own posts are read through a second database connection, so the Write screen never waits on a sync, and a big reading-list pull is merged in small steps, so the Reading screen waits tens of milliseconds behind one rather than seconds (store schema v18).

### Fixed

- Switching blygs no longer writes the editor's older text back over newer text the post already had (an edit saved elsewhere, or merged by a pull just before the switch).
- Typing now takes 0.18.0's background save path in the app itself (the blyg switcher didn't pass it on), and local images in scratch notes are no longer refused with "local images aren't supported here".

## [0.17.1] - 2026-11-03

### Fixed

- **Subscribing to a blyg's public hopper page or feed follows the whole blyg.** On studio 0.50 and later, that address can otherwise give a subscription to just that hopper, which Burrow can't show yet. Burrow now asks for the whole blyg in the preview, in the subscription itself, and in OPML imports. It only asks studios that understand the request (contract 5.1 or later), so studio 0.49 is unaffected.

## [0.17.0] - 2026-11-02

### Added

- **`bracket-picker = on | quotes | off`.** `quotes` lets only `![[` at the start of a line open the post picker, so `[[` in prose and TK scopes stays plain text; `off` stops typed brackets opening it at all. ⌘K always opens it. ([#53](https://github.com/aneeshsathe/blygger-desktop/issues/53))
- `scripts/reader-conformance.sh` runs Burrow's renderer against the blygger-spec reader conformance suite at a pinned commit; see `docs/CONFORMANCE-READER.md`.
- **Put several posts in a hopper at once.** With posts picked in the Reader (⌘-click, ⇧-click, ⌘A), **h**, ⌥⌘P and a picked post's **Hopper ›** menu act on all of them. A hopper holding some of them shows a dash.

### Changed

- **Burrow stays quick with thousands of posts in Reading.** A sync that finds nothing new no longer rewrites every post (it held the store for 8–15 s on a 4,000-post reading list; now well under 0.1 s), the reading list is kept parsed in memory, keeping the list's order is no longer quadratic, the unread badge no longer copies every post, and search narrows as you type. The store's write-ahead log is trimmed back after each checkpoint. Store schema v16 (the search index re-indexes a post only when its text changed).
- **The reader follows Burrow's theme**, not the Mac's: with `theme = light` under a dark macOS, the reader and the editor's preview no longer render dark.
- **A hopper lists its posts in its own order**, the most recently added first, as on your blyg, not by post date.
- Reading your hoppers is quicker: up to four are read at once, and they're still read only when something in them changed on your blyg.
- **A hopper change that crosses another one on your blyg is tried again.** When the blyg says the hopper changed while a rename, description or Make Private was being saved, Burrow reads it again and sends the change once more. Make Public is sent again only if the page keeps the address Burrow showed you; otherwise Burrow says why. Putting posts in or out is retried the same way.

### Fixed

- Switching blygs: events from the blyg you left (status, conflicts, sign-out) no longer reach the one you switched to, and reopening a blyg waits for its own folder, not one guessed from its public address.
- Signing in to a second blyg on the same host as one you already have (another port or path) is refused, instead of replacing the first one's sign-in and taking over its posts. ([#58](https://github.com/aneeshsathe/blygger-desktop/issues/58) tracks supporting it.)
- Windows: Ctrl+Shift+digit shortcuts, including the blyg switcher's, never fired; bindings now follow the keyboard layout. The switcher sheet is Ctrl+Shift+L on Windows.

## [0.16.0] - 2026-11-02

### Changed

- **Burrow now needs blygger-studio 0.49.12 or later** (its API contract 5). On an older blyg nothing syncs, and Burrow says "Your blyg needs updating". Your posts stay on this computer and are sent once the blyg is updated. Connecting to an older blyg is refused with the same message, and a blyg newer than Burrow understands asks you to update Burrow. This includes stock studios 0.46–0.49.11 and patched Worker forks.
- **Saving checks the post's revision.** Burrow sends the revision it last saw with every change instead of checking the post before each save. If the post changed on your blyg as well and you haven't edited it here, the change stops and the blyg's text shows. If you have edited it here, the post goes into conflict and you choose, so the blyg's text is never overwritten. A change only to something else on the post, such as an attachment added elsewhere, is retried.
- **Lists are read in pages.** Burrow reads up to 20 pages of 100 per pull and removes nothing locally until it has read a whole list to its end. A list that changes while it's being read is read again from the start, and a longer reading list is completed on the next pull.
- The blyg's API is found through its capabilities, under the blyg's own path, so a blyg mounted under a path works without a host-root `/api`. Sign-ins issued for the older host-root address keep refreshing.
- Media URLs are absolute.
- A post marked unread on another device is unread here too.
- The tour has a step on posts edited in two places.

### Removed

- Support for older studio API shapes: offset paging with totals, the Worker-fork extension routes (client provenance, the stock reading walk, `before`-paged imported reading) and the 0.47 labelled-links fallback.

### Known issues

- Burrow can only remove attachments it uploaded itself. Removing an attachment needs the post's revision, and the studio's media API doesn't say which post an attachment is on. Reported upstream as blygger/blygger-studio#103.

## [0.15.0] - 2026-11-01

### Added

- **Hoppers.** Your blyg's hoppers, its collections of posts, are listed under **Hoppers** in the Reader's sources pane, below Your blyg, each with its count and a globe when it's public. Pick one to list its posts. Press **h** on the reading screen, ⌥⌘P (Post › Put in Hopper…), or choose **Hopper ›** from a post's chips or right-click menu to put the post in a hopper or take it out; **New Hopper…** makes one and adds the post. Your own posts go in hoppers too. Adds and removals show at once and are sent in the background, so ones made offline are sent later. A hopper's right-click menu renames it, sets its description, makes it public (it gets its own page on your blyg; Burrow asks first) or private, and deletes it without touching its posts. Blyg › New Hopper… and the sources pane's menu make one.

### Fixed

- The check for a studio API contract Burrow doesn't speak refreshes an expired sign-in like any other request, and a sign-in the blyg refuses now stops the check instead of passing it.

## [0.14.0] - 2026-11-01

### Added

- **Several blygs, one click apart.** Sign in to more than one blyg and switch between them from the title bar: click the blyg's name, or press ⌃⌘0 (Blyg › Switch Blyg…), and pick one, or jump with ⌃⌘1–⌃⌘9 (Ctrl+Shift+digit on Windows). **Add a blyg…** signs in to another without signing out of the first; **Manage…** signs out of one, keeping or deleting its local copy. Each blyg keeps its own posts, drafts, reading and sign-in, and changes waiting on one blyg sync when you switch back to it. Your current blyg's data stays where it is. In the config file, `blyg` lines list your blygs and `blyg-url` is still the active one. CLI: `blygger +list-blygs`, and `--blyg <host>` on the OPML commands.
- **Follow the thicket from the reader** (Blygger Studio 0.49). In the reading pane, every quoted layer, quotes inside quotes included, says whose it is and opens in the reader. So do a stub's "responds to" line and any ordinary link that points at a blyg post: Burrow asks your blyg which links name posts (studio 0.49), or checks the linked pages itself on an older blyg. A post from a blyg you don't follow opens as a peek, read from its own blyg with nothing saved, under "You're not subscribed to this blyg — subscribe?". Links that aren't blyg posts open in the browser, so you keep your place. A breadcrumb above the post shows the path you took, and **⌘[** or "‹ back" steps back one post at a time.
- **Browsing history** (⇧⌘H, Blyg › Browsing History, or "history" above the post). A pane beside the reader lists this walk and earlier ones, as the tree they were, each step opening its post, with "clear history". It's private to you: kept in your blyg's own browsing log on studio 0.49, or on this Mac with an older blyg, and never published.
- **Background.** Withdrawn posts, the blygs' and your own, are listed under a new Background smart feed and nowhere else, so a retraction stays findable without crowding what you're reading.
- **Write while you read.** A post box runs along the foot of the reading screen, under the Stream and the Reader alike, so you can post without losing your place. `c` (with the list focused) or ⇧⌘K (Blyg › Compose While Reading) puts the caret in it; ⌘⏎ posts a fragment (a thread when it quotes a post or runs long), ⌘D keeps a draft, ⤢ moves it into the editor, and **❝ Quote** drops the open post's `![[…]]` in. Unsent text survives switching screens and restarts. The Posts screen is unchanged.
- **A revised post leads with what changed.** In the stream, a post past its first version opens with its latest changelog note, "V3: …", read from the author's changelog, or "V3: No changelog entry available" when they left none.

### Changed

- **Burrow opens on Reading**, not Posts, and the tour ends there too unless you started it while writing. It stays on Posts during first-run setup and when there's no blyg to read from.
- **A stub's passage is chosen in the editor's preview** (Blygger Studio 0.49). Select text inside the stub's quote in the preview and press **❝ quote only this** (or ⇧⌘D): the passage goes under that quote, whichever of several it is. **Quote another passage** adds a whole-post quote after the caret to select from. The separate passage chooser is gone.
- Burrow refuses to sync with a blyg whose studio speaks a newer private-API contract than it does (the 2.0+ contracts in Blygger Studio's pending API rework), saying so, rather than misreading it. Nothing local is touched.

### Fixed

- **A sync conflict you closed without resolving is no longer a dead end** ([#52](https://github.com/aneeshsathe/blygger-desktop/issues/52)). Publishing or withdrawing the post shows the conflict sheet again instead of “resolve the sync conflict first”, and while the post is open the status bar says **sync conflict · resolve…**, which opens it too.
- On a stock blyg whose reading list leaves withdrawn posts out (studio 0.49), withdrawn posts are no longer forgotten on a full refresh.
- Withdrawn posts no longer count toward the Reading screen's unread mark.

## [0.13.1] - 2026-10-19

### Fixed

- **Labels render as Blygger Studio 0.48 renders them.** The preview now matches studio 0.48.0, which fixed six label bugs that Burrow had copied on purpose from 0.47.0: a label in a generated block is escaped once (not `&amp;lt;`), a backtick in a label no longer turns a later link on the line into plain text, a `&` in a labelled link inside a web address is escaped in the link, a label made of `]` characters can no longer cut a link short, and choosing a passage in a stub keeps the quote's note (`![[id | note]]`).

## [0.13.0] - 2026-10-18

### Changed

- **Labelled links need Blygger Studio 0.47.** The `[[` picker writes labelled links, `[[id | label]]`, which an older studio shows as literal text or a broken link. On an older blyg everything syncs as usual except posts whose text has a labelled link or quote (outside code, generated text included): they wait until the blyg is updated or the labels go. Publishing one offers **⏎** to write the links bare (`[[id]]`) and publish. Withdraw and pin always go, since they don't send the text. On such a blyg the pickers write the bare form. Burrow says "Your blyg needs updating" once, on connecting or at launch, keeps a status-bar notice with an **Update your blyg** link, shows the same in About, and a waiting post's pill says why on hover. Burrow reads the version from the blyg's `blyg.json` `generator`. For another server it checks whether search results carry a `label`, and when it can't tell, it doesn't hold anything back. The "older than 0.40" limits sheet and its About section are gone, since every blyg that would have seen them now gets this notice. [Server requirements](https://aneeshsathe.github.io/blygger-desktop/server.html).
- **The `[[` and `![[` pickers write labelled links.** A pick writes `[[id | label]]` (a quote, `![[id | note]]`), studio 0.47's grammar: the label is the link's text on the published page, so editing the words after `|` renames the link, and a quote's note is only for you. The label is the post's heading, else its title, else a quoted excerpt. Picking a post with no heading labels the link with its title, `[[id | Title]]`, rather than a quoted excerpt (a deliberate difference from the studio). Quote into a thread from Reading writes the labelled form too. The preview renders labels as studio 0.47.0 does.
- The `[[` and `![[` pickers lead each row with the post's title again; a link's row adds "links as “…”" when the label differs from the title.
- The picker footer says what a pick writes: "⏎ inserts [[… | label]]", "⏎ inserts ![[… | note]] on its own line".
- Hovering "unpublished edits" in the status bar, or the edit mark in Posts, says how to publish (⌘⏎) or discard (⌥⌘Z) them.
- Unpublished edits have their own mark in Posts (`marker.edited`): a dot in the theme's edited colour, Δ in Fortress. The published and pinned marks have tooltips.
- Fortress's status bar shows your last two weeks of posts as a block-character strip instead of the z-level. Themes naming z-level still load, with a warning.

### Added

- **Discard changes.** A published post with unpublished edits can go back to the version it has published: ⌥⌘Z, Post › Discard Changes…, the toolbar's Discard, or "Discard changes…" on the current version in ⌘Y. A sheet asks first, then "Back to vN as published". The public post doesn't change. The toolbar's Discard button is an eraser.
- **Your own posts in Reading and Posts.** "Your blyg" is a Reading source: your published posts sit in All, Today and the stream by date, and alone under Your blyg, and they are never unread or counted. A published post in Posts has a row of chips above the text: Reply · new stub (⌥⌘R), Quote into a thread (⌥⌘Q) and Link post · new fragment (⌥⌘L), also in the Post menu. Your own post forks only from ⌘Y, with Fork this pin on a pinned version.
- **Windows wording in newer app text.** Lineage, the stub bar, the sources pane, Subscriptions, the stream, the notes drawer and About say Windows keys and "this PC" where they said ⌘ or "this Mac".
- Windows: Discard changes has no default key (Ctrl+Alt+Z is AltGr+Z). Use the Post menu or the toolbar.

### Fixed

- Fixed a run of spaces in the "still marked unpublished" toast.

## [0.12.0] - 2026-10-13

### Changed

- **Works with a stock blyg.** Burrow now runs fully against an unmodified Blygger Studio (0.40 and later, checked against 0.46.1), with no server patches. Reading syncs from the studio's own imported feed (`GET /api/reading/imported`, paged by cursor), read marks sync through its read-state routes, and lineage, citations, the full author and disclosed generation sources come with each post. Servers running the older owner-API extensions keep working. [Server requirements](https://aneeshsathe.github.io/blygger-desktop/server.html) and `docs/SERVER.md` describe what's needed.
- **Sign in with a studio token or the browser.** The server owner token from the old extensions is gone from sign-in. Use Sign in with browser, or a token from Studio → More → Client access (allow `reading:state` so read marks sync). If your blyg dropped the old owner token, Burrow opens the sign-in sheet after updating; sign in once and everything queued is sent.
- **Preview matches the studio 0.46.1 renderer.** Embeds are no longer baked into the HTML (the poster still shows), and `[TK]`, `[=]` and `[/TK]` inside code anywhere in a scope are plain text (studio 0.41.1).
- **"Drew on this".** A mention whose relation is `source` (a post that used yours as a generation source) shows as "drew on this".

### Added

- **Publish warns about quotes in generated text.** If a TK block's output holds an own-line `![[id]]` that its instruction didn't name, the publish sheet says so before you publish: publishing turns it into a quote and notifies that blyg. Preview now shows it as the quote publish will make (decision #60).
- **Generated text is marked as the publisher's own claim.** In the Reader, text a blyg marks as generated gets a tooltip, and the post ends with a short note that the disclosure is the publisher's own and isn't verified.

### Fixed

- **Reading sync against studio 0.40 and later.** Burrow asked for 500 rows a page in the old shape, which a stock studio refuses, so reading never synced there.
- **A refused sign-in stops syncing cleanly.** When the blyg rejects Burrow's token (for example after a server change), Burrow stops sending and pulling, keeps every queued change, and opens the sign-in sheet with an explanation, instead of retrying.
- **Authors and citations come through whole.** The full author object is kept, and `cited` survives on replies (`stub_of`) and remote references.

## [0.11.0] - 2026-10-09

### Added

- **Turn an extension off.** Manage extensions (⇧⌘P › Manage extensions…) has **Turn off** for any extension that's on, whatever state it's in. It stops the extension and keeps what you allowed, so Turn on brings it back as it was. **Forget permissions** turns it off and clears what you allowed, so the next Turn on asks again. The consent sheet gains **⌘⌫ turn off**, so you can back out the moment you see what an extension asks for.
- **Several notes folders.** markdown-notes can open any number of folders (Obsidian vaults, say). The Notes tab in the notes drawer has a chip for each folder, plus **Add folder…** and **Remove from Burrow** (which only removes the folder from Burrow and never touches your files), and remembers the folder you were in. Settings › Notes folders lists them, and you can add several at once. ⌘K's notes chip searches every folder. In the config they are `vault=` for the first and `vault-<label>=` for each one after.
- **Reading time and Inspect**, two bundled extensions ported from Blygger Studio 0.39, both off until you turn them on. **reading-time** puts an estimated reading time at the end of each post's byline in the Stream and the Reader ("· 4 min"; hover for the word count), counted the way the studio counts. **inspect** adds a ⋯ chip to each post you read, with an Inspect sheet showing the record Burrow holds (ids, versions, references, hashes) and its JSON with the bodies left out, with Copy JSON.
- **Extensions can add to what you read.** Two new slots in the extension protocol, behind the `reading.read` permission: a short marker at the end of each post's byline, and rows in a post's ⋯ sheet. See [Extensions](https://aneeshsathe.github.io/blygger-desktop/extensions.html).
- **Import and export subscriptions as OPML.** Blyg › Import Subscriptions from OPML… (or Import OPML… on the Subscriptions screen) reads an export from another feed reader, lists its feeds with the ones you already follow marked, and subscribes your blyg to the ones you tick, at a steady pace, filing them in an **Imported feeds** folder in the Reader, with a summary and Retry for any that fail. Imported feeds stay out of your public blogroll. Blyg › Export Subscriptions as OPML… saves all of them. `blygger +import-opml` and `+export-opml` do the same from a terminal.
- **Community extensions.** The docs now list extensions other people have made, from `extensions/community.toml`; submit yours with a pull request or the issue form. Burrow's maintainers don't review or vouch for them: an extension runs with your user's rights, so read its source and use it at your own risk.

### Changed

- **The lineage glyph shows counts.** Beside the kinds, the glyph shows how many posts a post draws on and how many known here draw on it ("2 · 3"). The ⌘J view and the action ring show the same numbers, by kind. On a blyg that runs the studio's lineage-glyph extension, Burrow uses the blyg's own counts; elsewhere it works them out from what it holds, using the same rules. Opening a post from ⌘J marks it read, as opening it from the list does.
- **Read state needs the `reading:state` permission** (Blygger Studio 0.39 moved marking posts read and unread there). Burrow now asks for it. **After updating, sign in again once** (Burrow › Disconnect…, then Sign in with browser, and allow every permission) so read marks sync between your Macs. Until then they're kept on this Mac and wait to be sent, and everything else syncs as usual. Studios before 0.39 are unaffected.
- **Cross-posting stays beside your work.** A cross-post run opens the browser in the usual foldable side pane, not over the whole window, and its Preview and Post sheets sit beside the page so you can see it. Fold the pane mid-run and the run carries on ("macro running · show pane" in the status bar). The pane unfolds itself before Burrow types into the page.
- **The tour teaches what's new.** After an update, "Show me what's new" starts at the first step for that release (NEW IN 0.11.0), and the tour now walks through extensions, Turn off, notes folders, reading time and inspect, OPML import, ⌘N, ✂ Clip and cross-post, on sample data, without changing your config. It also covers what 0.10.0 added, which its tour skipped.
- **markdown-notes no longer assumes `~/Notes`.** With no folder chosen it asks only to show messages, and the Notes tab offers **Choose a folder…**, so the consent sheet only ever names folders you picked. A config with `vault=` works as before.

## [0.10.0] - 2026-10-09

### Added

- **Burrow runs on Windows.** A 64-bit Windows build, from the same code, ships with every release as `Burrow-<version>-windows-x64.zip`: unzip it and run `blygger.exe`. Shortcuts use Ctrl where the Mac uses ⌘ (Versions is Ctrl+Shift+Y), a Menu button stands in for the menu bar, posts and the editor show in WebView2, and sign-ins are kept in Windows Credential Manager. It doesn't update itself yet, the browser pane is macOS only, and the build isn't code-signed. See [Windows](https://aneeshsathe.github.io/blygger-desktop/install.html#windows). The port is by Patrick Atwater ([@patwater](https://github.com/patwater)); thank you!
- CI checks every change on Windows too (fmt, clippy, tests and a release build).
- **Extensions.** Burrow can run extensions: separate programs that speak a small JSON-RPC protocol over stdio (BXP, documented in [Extensions](https://aneeshsathe.github.io/blygger-desktop/extensions.html)). Nothing runs until you turn an extension on with `extension = <name>`, and the first time it starts a sheet asks for each capability in plain words; what you allow is written to your config as `extension-allow` lines. An extension never sees your token and has no way to publish, withdraw or delete; reading files or going online is its own promise, which the sheet says. ⇧⌘P opens the Extensions palette (its commands, plus Manage extensions…), and `blygger +list-extensions` shows what's installed, on and allowed.
- **markdown-notes**, the first bundled extension, opens a folder of Markdown notes (an Obsidian vault, say) in a Notes tab of the notes drawer: browse, search, open, edit and save a note (its frontmatter is kept as it is, and a note changed on disk is never overwritten), and make new ones. Quote into post or Copy verbatim puts the selection or the whole note in your draft, Save selection to notes goes the other way, and ⌘K's quote picker gains a notes chip. It adds nothing to your notes and works with no blyg connected. Choose the folder in Settings › Markdown notes folder….
- **Clip page** (✂ Clip in the browser pane, ⇧⌘C): the selection, or the page's main article, becomes a quote in your draft with its title and link.
- **cross-post**, a second bundled extension, puts a published post on Substack Notes: its opening paragraph and the link, at most 280 characters (`max-chars`, `template`). It runs in the browser pane where you signed in by hand, shows the text to edit and then what the notes box holds, and posts only when you click Post. It's off until `extension = cross-post`, needs `extension-allow = cross-post browser.automate:https://substack.com`, and its recipe was checked against the live site on 2026-10-09. `blygger +list-extensions` now lists each extension's sites and macros, with when the macro was last checked. See [Extensions](https://aneeshsathe.github.io/blygger-desktop/extensions.html#cross-post).

### Changed

- **⌘N opens a new post** (Post › New Post, was New Draft). Instead of putting you in the search, it opens an empty editor with the caret in it, and leaves your search and the list as they were. What you type is a scratch note, saved on this Mac as you go ("New note · saved locally · ⌘D draft · ⌘⏎ publish"); ⌘D makes it a draft and ⌘⏎ publishes it. Leave without typing and nothing is kept. `new-note = draft` makes ⌘N start a draft instead; the omnibar's ⏎-to-create is unchanged.
- **The preview matches studio 0.36.1** byte for byte. An `[[id]]` link to a post that opens with a heading is labelled with that heading, without quotes; other links still show a quoted excerpt. A TK scope at the very start or end of a post shows as a block even with a stray newline or spaces between it and the edge. A link to, or quote of, a post whose blyg gives it a full permalink (a templated blyg) goes to that permalink. The Reader labels links in a post the same way.

## [0.9.0] - 2026-10-06

### Changed

- **Burrow follows blygger-studio 0.32's owner API.** The tests check against 0.32.1's `openapi.json`, and the end-to-end tests run against a real local studio 0.32.1.
- **Sign in with browser.** On studio 0.28 or later, connecting opens your studio's sign-in in the browser and asks you to allow Burrow (OAuth). Burrow keeps the grant in your Keychain and renews it; after 30 days, or if you revoke it under Client access, it asks you to sign in again. An **API token** from the studio's Client access page works too, as does a server's own owner token; the password stays for older studios. Studio 0.28 signed every session out, so a password sign-in has to happen once more.
- **Reply is the one response action.** A stub starts quoting the whole post; in the stub, **quote a passage instead** shows the post and the passage you select becomes the quote, and further passages go in as their own quotes. "Reply with this" is gone from the selection pill; "Quote in draft" (⇧⌘D) stays, and into a stub of the same post it sets or adds a passage.
- **Cheaper, quicker sync.** On studio 0.32, Burrow asks the blyg what changed before reading anything, so a pull with nothing new is one small request, and it checks every 15 seconds.
- **AI disclosure works on any studio 0.28 or later.** Text generated in Burrow is recorded with the post through the studio's own API; the Worker extension for it is only a fallback now.
- **Generated text from your blyg's own AI** goes straight into the editor.
- **The preview matches studio 0.32.2** byte for byte again, including its sanitizer for threads. A TK scope's sources are the posts its instruction names, not ones its output adds, as studio 0.32.2 records them.
- **The stock-server notice is shorter.** On a current studio, only read state across Macs needs an extension; AI disclosure (0.28), removing deleted images (0.26) and replies and forks (0.18) are upstream now.

### Added

- **Mark read and unread, several at once.** In the Reader, ⌘-click, ⇧-click and ⌘A pick posts; **r** and **u** (or the right-click menu) mark them read or unread. Marks sync in batches; unread syncs on a server that supports clearing read state, and otherwise stays on this Mac.
- **Subscription names follow their source** (studio 0.30). **Rename…** gives one your own name, and **Use the Blyg's Own Name** hands it back. **Check Now** checks one; **⇧⌘R** (Blyg › Check All Feeds Now) has your blyg check them all.
- **Highlight generated text** (studio 0.27): set your blyg's default in its site settings and override it per post from the ⌘G palette (**H** cycles default, on, off). The preview shows it as the page will.
- **A full-text picker for `[[` and `![[`.** Every word of your published posts and the blyg posts you read, searched on your Mac, filtered by source and blyg, newest or oldest first. Typing `[[` now opens it for links too. The blyg's *picker typing* setting chooses whether you type in the editor or in the picker.

### Fixed

- **A change the server rate-limits is no longer dropped.** Studio 0.28's work budgets answer 429; Burrow waits as asked and sends it then. Typing saves at most every three seconds per post.
- **A change your token lacks the access for waits** instead of being dropped, and Burrow says which permission it needs.
- **Images in drafts show again** on studio 0.28 or later, which keeps unpublished uploads private: Burrow reads them as you, from your blyg only.

## [0.8.2] - 2026-10-04

### Fixed

- A long title no longer runs past the hexagon in the lineage view: it fits two lines, broken between words.

## [0.8.1] - 2026-10-04

### Fixed

- The "What's new" card and the lineage view's side panel wrap their text instead of running past the edge.
- The lineage glyph shows in Reader mode too: on each list row and in the open post's header line.

## [0.8.0] - 2026-10-04

### Changed

- **Burrow follows blygger-studio 0.26's owner API.** Nothing it used changed; the tests now check against 0.26's `openapi.json`.
- **Who a post replies to, or forks, comes with the post** from studio 0.18 or later (and from the reading rows of a server with Burrow's extensions that say `lineage: true`), so Burrow no longer fetches each post's own document for it. Older servers work as before.
- **One response per post.** A reply that also quotes the post it replies to is listed once, as a reply; a fork outranks both. A reply or quote of a passage says so ("stubbed a passage of this").
- **Your own posts count as responses** to the posts they quote, reply to or fork.

### Added

- **Lineage.** A glyph beside each post's name in the stream shows which kinds of post it draws on and which draw on it (fork, reply, quote), never how many; it replaces the "↩" marker. **⌘J** (Post › Lineage…) opens the post's lineage: what it draws on above, its responses below, walkable one step at a time with ⏎ and ⌫.
- **Actions on a ring.** Space on the post in the middle of the lineage view opens fork, reply, quote, link post, versions and open in fixed places (the web Studio's layout). A letter previews what the action would make and what it means for the author; ⏎ does it.
- **What's new.** The first launch after an update opens the tutorial on what changed, with the choice to start at the new parts, take the whole tour, or skip it. The tour teaches lineage and the ring.

## [0.7.0] - 2026-10-02

### Changed

- **Burrow follows blygger-studio's documented owner API (studio 0.9 to 0.11).** Upstream redesigned `/api` as an OpenAPI contract and dropped the old routes, so saves, forks, pins, response settings, subscription pause and resume, mention hiding and site settings now use the new routes (`PATCH`, `POST /api/items {mode}`, `PUT …/versions/:v/pin`), and lists are read page by page. Burrow now needs studio 0.9 or later; 0.11 is current.
- The reading list loads from `/api/reading/imported`; upstream's `/api/reading` is now a different resource. Permalinks follow your blyg's site URL when it has one.
- **Sign in with your studio password, so any blygger-studio works.** The Connect sheet takes the password you use in your blyg's studio (or, as before, the owner token). The password is kept in your Keychain; Burrow signs in again by itself when the 30-day session ends.
- **A stock server is fully usable.** Without Burrow's server extensions, the reading list is built from upstream's own routes. The first time Burrow meets such a server it explains what's limited (AI disclosure for text generated in Burrow, read state across Macs, removing deleted images), and the About window lists it too.
- **Who a post replies to, or forks, shows in the reader** for posts from other blygs: Burrow fetches it from the post's own blyg, a few posts per sync.
- **An outdated server gets a clear message, not damage.** If your blyg's server is older than studio 0.9, Burrow says so when it starts, keeps a status-bar notice with a **How to update** link, and pushes nothing until the server is updated. Your edits wait and go up afterwards. The connect sheet names the problem too.
- Changing a draft between fragment and thread keeps the same draft on the server instead of making a new one.
- The tests check every request Burrow sends, and every reply they fake, against upstream's `openapi.json`, and the routes upstream lacks against a contract of their own.

### Fixed

- A blyg that lives under a path (`https://example.com/blyg`) now connects: its API is at the host root, which Burrow used to miss.
- A quoted post from another blyg shows its images in your draft's preview. Posts published before studio 0.11 use relative image paths, which used to resolve against your own blyg.
- `docs/SERVER.md` now lists only what upstream still lacks: bearer-token sign-in, the reader's reading rows, client-recorded AI provenance, read-state sync and attachment removal.

## [0.6.2] - 2026-09-30

### Fixed

- **Themes now carry through the whole app, and text reads everywhere.**
  - Konkan's subscriptions column showed dark text on dark. So did its selected rows in the Reader and the stream, Kumiko's title bar, and several menus, popovers and status-bar notices on the darker themes.
  - Every surface now measures its text against its own background. A new test checks each built-in theme.
- The Reader's subscriptions column draws the theme's sidebar ornaments. The theme's selected-row style, quote frames, markers and chip and sheet shapes now apply in the Reader, the stream, Mentions, Subscriptions and profiles, as they do in the posts list.
- The reading pane shows posts in the theme's writing font (e.g. ET Book in Portolan), with quote boxes, highlights and diff marks in the theme's colours.
- Sheets, cards, popovers, text fields, tooltips and chips take the theme's corners, edges and fonts. Portolan's sheets have a true double rule.
- Aizome's selection in the Reader's list and the stream was invisible, because the selected colour was the same as the page's.
- Cutaway's title bar is a deeper green, so its labels read.

## [0.6.1] - 2026-09-29

### Added

- **Themes.** Eight new themes join Paper and Ink, and they go beyond colour with ornament. The woody ones are **Cutaway** (a lit burrow room in a soil cross-section), **Kumiko** (Kyoto lattice and kintsugi), **Shola** (a mossy Western Ghats thicket) and **Fortress** (Dwarf Fortress stone and glyphs). The oceanic ones are **Portolan** (a chart with rhumb lines and soundings), **Aizome** (indigo, seigaiha waves, sashiko), **Saltspace** (weathered greys and tide lines) and **Konkan harbour** (a lit harbour in a night sea, with a tide sparkline of your writing). Pick one in Settings or with `theme = <name>`, and use `theme-dark` for another when macOS is dark. Themes are plain files: `blygger +copy-theme <name>` copies one into `~/.config/blygger/themes/` to edit, and it reloads when you save. Ornament slots can use your own SVG. `blygger +list-themes` lists them. The studio preview still shows your blyg's own style.
- The config file now reloads when it's edited outside the app (it used to reload only on ⌘⇧,).
- A documentation site at https://aneeshsathe.github.io/blygger-desktop/, and a shorter README.

### Changed

- **Blygger is now Burrow.** Burrow is a blygger client. The app, its menus (Burrow › Settings…, Burrow › Check for Updates…, Help › Burrow Tutorial), the About window, the window title and the app's messages say Burrow, and new installs are `Burrow.app`. Release assets are named `Burrow-<version>-macos-universal.{zip,dmg}`.
- Only the name changed. The bundle ID (`org.blygger.desktop`), your data folder and database, the Keychain items, the config file (`~/.config/blygger/config`), the `BLYGGER_*` environment variables, the `blygger` command and the key-binding contexts are all the same, so nothing needs migrating.
- **Updating from 0.6.0 or earlier:** the in-app update works as usual. The app replaces itself where it is, so it stays `Blygger.app` on disk (Finder and Spotlight show that name) while being Burrow inside. That's expected. To get `Burrow.app`, run the one-line installer, which replaces a `Blygger.app` in the same folder (posts, settings and sign-ins carry over), or rename the app while it isn't running. A Dock shortcut to the old name may need re-adding.
- The updater accepts a release zip named `Burrow-…` or `Blygger-…`, holding `Burrow.app` or `Blygger.app`, and prefers Burrow's. For a transition period, each release also publishes `Blygger-<version>-macos-universal.zip` and `Blygger-macos-universal.zip` (the same signed app in a folder called `Blygger.app`) so 0.6.0 and earlier can still update. The signed `SHA256SUMS` covers them too.

### Fixed

- Selecting text with the mouse in the reading pane and the preview works again: the selection stays until you quote it (⇧⌘D, or the new **Quote in draft** pill beside it), and dragging inside a quote no longer opens the original. ⌘C copies a selection in the reading pane. In the browser, **→ Draft** and **→ Notes** keep the page's selection, and the button reads **❝ Quote → Draft** while text is selected. In the stream, dragging over or double-clicking a post opens it where its text can be selected. The notes drawer's footer says when ⇧⌘D will quote your selection.

## [0.6.0] - 2026-09-29

### Added

- **Universal quoting.** Highlight text in the built-in browser, in notes or in the reading pane, then press ⇧⌘D (or **→ Draft** in the browser, or Post › Quote Selection in Draft). The passage goes into the open draft at the caret, or into a new draft, with its source. A post from a blyg you follow, quoted into a thread, becomes a partial quote of that post. Anything else becomes a blockquote followed by a link to the page.
- **Partial quotes (blygger-studio 0.8).** `![[id]]` followed directly by `>` lines quotes just that passage. A blank line in between makes it a whole quote plus your own blockquote. The preview flags a passage that isn't in the quoted post, and publishing refuses it. In the stream, a partial quote shows only its passage.
- Replying with a passage selected in the reading pane starts the reply as a partial quote of it. Replying to a long post with nothing selected leaves an empty quote line to fill in.
- **Link post:** a new action next to Fork that starts a fragment linking to the post (`[[id]]`) without responding to it. Reply is still the one way to respond.
- **Responses:** each post on the Mentions screen can follow the blyg's site setting, or show or hide its responses itself.
- **Site settings:** a time zone for dates on your pages, and **Show responses by default**, on blygs that report them.

### Changed

- The preview matches blygger-studio 0.8.3.
- Titles never come from quoted text. A reply with nothing of its own yet shows as "In response to `<host>`".

## [0.5.1] - 2026-09-28

### Fixed

- The one-line installer (`scripts/install.sh`) failed on stock macOS with
  `ASSET: unbound variable`. `/bin/bash` 3.2 in a UTF-8 locale reads the first
  byte of the `…` after `$ASSET` as part of the variable name. Braces fix it.

## [0.5.0] - 2026-09-28

### Added

- **`[[id]]` links (protocol 0.3).** An inline `[[id]]` links to one of your posts or one you read, without quoting it. The preview shows it as the published page will: the target's first words in quotes, linked. Links inside code stay as text. A link that can't be resolved is flagged in the preview, the status bar and the publish sheet, as quotes are; publishing refuses it. In the stream, a link reads as the post it points to and opens it.
- Quote boxes in the stream show the citation the quoting blyg recorded (`cited`) when the quoted post isn't held on this Mac.
- Site settings: an **Accept mentions** option, on blygs that report it.

### Changed

- The preview matches the reference client at blygger-studio v0.7.0 (protocol 0.3). The publish error for unresolvable quotes or links is now "one or more references do not resolve".

## [0.4.1] - 2026-09-27

### Changed

- When an update has downloaded and passed its checks, a sheet asks **Restart Now** or **Later**; in `auto-update = notify` mode it offers **Download and Install**. Check for Updates… asks again, and the status bar notice stays after Later.
- Tour: steps that open a pane, popup or mode (the full editor, versions, @ mentions, the stream pane, the original, Reader, notes) show ✓ and wait for Next instead of moving on by themselves. You can now pick someone from the @ popup.

### Fixed

- Opening the profile of some blygs crashed the app (a feed with a multi-byte character just after an `&…;` entity). Profile and original-post fetches now show an error instead of crashing if a page can't be read.
- Right-clicking a misspelled word crashed the app.

## [0.4.0] - 2026-09-27

### Added

- **The stream is the new default reading view.** Reading now opens as one
  scrolling timeline, newest first, drawn natively without a web view per
  post. Fragments show in full; threads show their title, a few lines and
  "Read more". Quotes appear as grey boxes with the quoted text; images and
  videos are small placeholders. Use j/k to move, ⏎ or Space to open the
  whole post in a side pane, and esc to close it; the stream keeps your
  place. A post counts as read once it has been on screen for a second, and
  unread posts get a dot. The Stream | Reader toggle (⌥⌘1 / ⌥⌘2) brings back
  the list-and-post layout and is remembered. Search (⌘F or /) filters the
  stream too.
- **Quotes open the post they quote.** Clicking a quote's text, in the stream
  or the reader, opens the original post beside it, at the quoted version
  when that version is pinned. The footer reads "quoted from `<name>` · v2 ·
  open original", and the name still opens the profile. "↳ stub of …" and
  "⑂ forked from …" work the same way. A post you don't follow is fetched
  from its author's public files, without your token, with a Subscribe
  button.
- **See who responded to a post.** The bottom of the reading pane lists who
  quoted, stubbed or forked the post you're reading, and when, from the posts
  already in your reading list. Your own posts list their verified mentions
  the same way. It's a list, never a count; the stream marks posts that have
  responses with a small ↩.
- **Reader: three panes, smart feeds and folders.** Reader mode (⌥⌘2) is
  laid out like NetNewsWire: sources on the left (smart feeds All unread,
  Today, Thumbed and All, then your folders, then subscriptions in no
  folder), the post list for the source you pick in the middle (⌘F or /
  searches within it), and the post on the right. Folders live on this Mac
  only and are never sent to your blyg: make one with Blyg › New Folder…,
  file a subscription by dragging it onto a folder, with "Move to folder ›",
  or on the Subscriptions screen; rename, reorder and delete them. ←/→ move
  between panes, j/k between posts, Space scrolls the post and then opens
  the next unread one, and ⌥⌘S hides the sources pane (drag its edge to
  resize it). Version stepping in the Reader moved to [ / ].
- **Notes drawer** (⇧⌘N, View › Notes): a scratchpad that slides in over the
  right edge while you read the Stream, the Reader, the browser pane or your
  Posts, and slides away with esc, ⇧⌘N or a click outside. Your notes are a
  local scratch note, "Reading notes", saved as you type and listed in
  Posts; ⌘D makes them a draft and ⋯ › New notes page starts a fresh page.
  **→ Notes** on a post adds it (`![[…]]` for a blyg post, a link for a feed
  post), the browser pane's → Notes adds the page's link, and text selected
  in a post or web page goes in as a quote with its source.
- **In-app browser.** Links in posts open in a browser pane that slides in
  from the right over the reading view: ⌘-click opens it over the whole
  reading area, ⌥-click opens your default browser, esc closes it, and ⇧⌘B
  brings back the last page. It has back, forward and reload, an address
  field that shows the page title, a progress bar, "Open in default
  browser", and "→ Notes", which adds the page's link to your notes. The
  pane has its own cookies (kept across launches on macOS 14 and later) and no bridge
  into the app, so pages never see your token. `open-links = browser`
  restores the old behaviour.
- **Ad and tracker blocking** in the browser pane, with uBlock Origin's
  default filter lists (uBlock filters, EasyList, EasyPrivacy and Peter
  Lowe's list) run as WebKit content blockers. The lists are downloaded about
  once a week and compiled in the background; a small built-in list covers
  you until the first download. 🛡 turns blocking off for one site, and
  `content-blocking = false` turns it off everywhere. Scriptlet filters
  can't run in WebKit content blockers and are skipped.
- **Spellcheck.** Misspelled words get a red wavy underline, using the macOS
  spell checker with your system languages and the words you've taught it.
  Right-click (or ctrl-click) one for suggestions, Learn Spelling and Ignore.
  Code, links, addresses, quotes (`![[…]]`) and TK markers are never checked.
  Checking happens in the background after you pause, only on the lines you
  changed, so typing stays instant. Turn it off with Edit › Spelling › Check
  Spelling While Typing, or `spellcheck = false`.
- **@-mentions.** Type `@` at the start of a word, in the editor or quick
  capture, to pick from the blygs you know: subscriptions, blogroll, authors
  in your reading, and profiles you've opened. ↑/↓ choose, ⏎ or ⇥ insert,
  esc keeps what you typed. Blyg has no handles, so a mention is a plain link
  to the blyg, `[Name](https://…/)`, and it notifies no one.
- **About Blygger** (Blygger menu and Help): version, commit, build date,
  architecture and macOS version; the auto-update setting, last check and
  whether an update is ready, with Check for Updates…; the blyg you're
  connected to (host only) and what its server supports; the data folder and
  config file with Reveal in Finder; links to the repository, this version's
  release notes and the license. **Copy build info** copies a summary for bug
  reports, without your token or file paths.
- **The tutorial covers the new reading features:** the Stream, quotes that
  open the original, who responded, Reader with sources and folders, the
  Notes drawer, links in the browser pane (a blank sample; nothing loads),
  and @-mentions and spellcheck while writing. Its highlight steps aside for
  panes and popups, and the tour puts your reading mode, notes and browser
  page back when it ends.

### Fixed

- **Reading shows each post's own date** (not when your blyg first imported
  it), so a new subscription no longer makes every post look like it arrived
  today. The list is sorted by when the author published or last edited a
  post; edited posts say "edited 3d ago" and still move to the top.

## [0.3.0] - 2026-09-25

### Added

- **Automatic, signed updates.** Blygger checks GitHub for a new release at
  launch and about once a day, downloads it in the background, and shows
  "Blygger X is ready · Restart to update" in the status bar (quitting
  installs it too). **Blygger › Check for Updates…** checks right away. An
  update is installed only if its `SHA256SUMS` has a valid Ed25519 signature
  from the project's release key, the zip matches it, and the new app is
  `org.blygger.desktop`, newer, and passes `codesign --verify`; otherwise
  nothing changes. `auto-update = install | notify | off` (default install)
  in the config. Releases now include `SHA256SUMS.sig`, and the one-line
  installer checks it when OpenSSL 3 is installed. People on 0.2.0 or
  earlier need to run the installer once more.
- **Read state syncs between your Macs.** A post you read on one Mac now reads
  as read on your others, and a fresh install no longer shows everything
  unread. It syncs through your own blyg when the server supports it (the
  optional owner-API extension 5, see `docs/SERVER.md`). Marking a post read
  is still instant and works offline; the change is sent when you're back
  online, and read state never goes backwards. The first sync uploads what
  you've already read on this Mac. On a server without the extension,
  nothing changes.

## [0.2.0] - 2026-09-25

### Added

- **Typing `![[` opens the quote picker** (#5). At the start of a line in a
  thread, `![[` opens the same picker as ⌘K, and what you type next filters
  it. ⏎ inserts the `![[id]]` line; esc puts the `![[` back. Pasting, fenced
  code and fragments don't trigger it (a fragment shows the threads hint).
- **Delete a draft** (#2). ⇧⌘⌫, Post › Delete Draft…, or the toolbar's
  Delete button deletes the current draft or scratch note after a short
  confirmation (⏎ deletes, esc cancels). The list moves on to the next post.
- **Withdraw a published post.** Post › Withdraw…, or the same toolbar slot
  on a published post, asks first, takes an optional note, and withdraws it.
  Withdrawn posts stay listed as withdrawn, and it can't be undone. Published
  work is never deleted, and ⇧⌘⌫ on a published post says so.
- **Search the reading list** (#6). ⌘F or `/` puts the caret in a search field
  above the reading list; typing filters it by title, author or blyg name, and
  text, case-insensitively, over posts already held on this Mac (nothing is
  fetched to search). Matches are highlighted, ↑/↓ and ⏎ work from the field,
  esc clears the search, and "No posts match “…”" says when nothing does.
- **Paste a link over selected text**, as in WordPress. Select some words
  and paste a web or mail address: they become `[words](address)`. Pasting
  anything else, or over a selected address or link, pastes as usual.

### Changed

- **Reading actions say what they create** (#3). The actions under a post now
  read "Quote into a thread" (adds `![[id]]` to a thread of yours), "Reply ·
  new stub" (a stub thread, `stub_of`) and "AI reply · new stub", each with a
  one-sentence tooltip. Fork shows on the current version too, greyed out,
  explaining that forks descend from pins only and pointing to the 📌 in
  ‹ vN ▾ › when the post has one.

### Fixed

- **Typing stopped working after the window sat in the background** (#4).
  A preview could keep the keyboard, or drop it to nowhere, so only menu
  shortcuts like paste worked. The app now takes the keyboard back when the
  window becomes active again and before hiding a preview.
- **The tour's Quotes step ringed the editor over the quote picker** (#1).
  A step's ring now hides while a sheet or picker covers the panes.

## [0.1.0] - 2026-09-25

The first release: a local-first writing studio for a Blygger blog.

### Added

- **One window, Notational Velocity style.** An always-there omnibar filters
  your posts as you type, with matches highlighted. ↑/↓ preview each post, ⏎
  opens it, and ⏎ with no match starts a draft seeded with the query.
- **Side-by-side list and editor.** Plain Markdown with no toolbar. Every
  keystroke saves locally, and changes sync to your blyg about 800 ms after you
  stop typing. There is no save button.
- **Fragments and threads.** ⌘T toggles the kind. The status bar shows a live
  1000-character counter for fragments (amber past 900, red past 1000) and
  says how to fix a fragment that's too long.
- **Publish with an optional version note** (⌘⏎), from a sheet under the
  title bar, with a toast that links to the published post (⌘O opens it).
- **Offline first.** Nothing waits on the network. Edits queue while you're
  offline and flush when you're back, and the status bar shows how many are
  waiting.
- **Conflict resolution.** When the server changed under you, a side-by-side
  sheet shows both versions: keep mine, take the server's, or keep both.
- **Images.** Paste or drop an image to upload it and insert its Markdown
  link.
- **Quick capture into scratch notes.** A global hotkey (⌃⌥B by default,
  configurable) opens a floating panel over any app. esc keeps a *scratch
  note* that lives only on your Mac (images included); ⌘D makes it a draft on
  your blyg and ⌘⏎ publishes it. Scratch notes are searchable and editable in
  the main list.
- **Full editor with a faithful preview.** ⌘1 write, ⌘2 list + editor +
  preview, ⌘3 editor + preview (⌘E toggles). The preview is a Rust port of the
  reference Worker's renderer (tested byte-for-byte against it): quotes of
  other posts, the AI-text tint, YouTube and remote images, in your blyg's own
  stylesheet.
- **Reading.** Your reading list with one entry per post however often it's
  edited; edited posts move to the top with the author's notes. Posts show as
  their blyg published them (sanitized). Subscriptions, mentions (a list,
  never a count), thumbs, and your blyg's site settings.
- **Versions and pins.** For other people's posts the `‹ vN ▾ ›` pill steps
  through only the current and pinned versions. ⌘Y shows your own full
  history with restore, and pinning asks you to confirm in words.
- **Quote, reply and fork.** ⌘K quotes a post you hold into a thread; Reply
  makes a stub; forks descend from pins only.
- **Profiles.** ⌘I (or click an author, a quote, or the stub/fork line) shows
  who someone is: bio, links, their blogroll, recent posts and the blygs they
  quote, stub or fork. Follow in one click; add to your blogroll separately.
  Fetched from public files only when you open one, never with your token.
- **Optional toolbar buttons** (`show-buttons`), generated from the same table
  as the shortcuts and menus, so every tooltip teaches the key.
- **First-run onboarding and a replayable tutorial** that runs on sample data.
- **Tufte-inspired theme** that follows the system's light or dark mode.
- **Switchable fonts** for writing and for the UI. Literata, Inter, Source
  Serif 4, iA Writer Quattro and ET Book are bundled, and system fonts are
  also offered. ⌘+ and ⌘− change the size.
- **AI helpers (TK)** that work with your own provider accounts: Anthropic or
  OpenAI API keys, Cloudflare Workers AI, a local Claude Code or Codex
  install, your blyg server, or Sign in with ChatGPT (unofficial). ⌘G fills a
  `[TK]` gap, ⇧⌘G shortens to fit, and a palette offers continue, outline,
  proofread and an AI reply. Generated text is always disclosed as generated.
- Keychain storage for the owner token and API keys. Secrets never go in a
  file.
- A universal macOS app (Apple silicon and Intel), shipped as a dmg and a
  zip with SHA-256 checksums.
