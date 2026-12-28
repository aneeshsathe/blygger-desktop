# Release notes

What each release of Burrow brings, newest first. After an update, Burrow's
status bar and its "What's new" card link here. Keys are the Mac's; on
Windows, Ctrl stands in for ⌘ (see [Keyboard shortcuts](keys.md) for the
exceptions). The [Changelog](changelog.md) lists every change in detail.

## Burrow 0.41.0

Read the text in a picture, and watch the clips in what you read.

**Scan Text, on a Mac.** **Post › Scan Text…** reads the words in an image
(a photo of a page, a screenshot, a sign) and puts them in your post as a
paragraph of their own, as the web studio's scan sheet does. macOS's own
text recognition reads it on your Mac: the image isn't uploaded and nothing
is fetched. A word broken with a hyphen at a line's end is joined, a
paragraph's lines become one, and the blank lines between paragraphs stay;
the whole insert is one edit Undo takes back. The first scan can take a
while as macOS loads its text recognition; later ones are quick. Windows has
no such reader yet, so the command isn't there. See
[Writing](writing.md#links-mentions-images-and-spelling).

**Video clips play.** A clip in a post now plays where it is: in the Reader,
in a post quoted from another blyg, and in your own preview, where before
there was a "▶ Video" link. It has its controls, loads only its first frame
and length until you press play, and never starts, loops or mutes by itself.

**The AI disclosure notice tells the truth.** On blygs from studio 0.73,
Burrow warned that text generated here would publish with no model and no
sources. Since 0.36 it's disclosed in the form those blygs read, so the
warning now comes only on a blyg older than 0.83, and says what's really
lost there: the sources of text generated from other posts or pages.

## Burrow 0.40.1

A small fix to match the studio. **Background's "Followed within 3
minutes"**: when a blyg you read posts again soon after, the earlier post
goes to Background only if the newer one came within 3 minutes. That's
the studio's window; Burrow still said, and showed in its sample data, 15
minutes. The rule's name in Settings, its hint and the badge on such a post
now say 3 minutes. (The studio's own Settings page still says 15, though its
rule is 3.)

## Burrow 0.40.0

Parity with Blygger Studio 0.86. Signing in to your blyg now lasts as long
as you keep using it, and Client Access says so in the studio's words. Your
posts' preview renders as studio 0.86 does. Burrow now targets studio 0.86.0;
nothing changes in what your blyg needs. None of it was checked on a screen
before release; see the notes at the end.

**Sign-ins that last while used.** From studio 0.84, a browser sign-in no
longer ends on a fixed date. Each time Burrow renews its access, the end
moves to 90 days later, so a sign-in you use never runs out. Burrow no longer
gives up a sign-in at its old end date either: only your blyg refusing a
renewal ends it, and a sign-in an older studio approved keeps working past
its old 30 days.

**Client Access says when.** **Blyg › Client Access…**, and Client access in
the web app, show each sign-in's **last renewed** and **ends if unused**
dates, as the studio's own page does. A manual token keeps its fixed
**expires** date.

**The preview matches the studio.** The preview follows the studio's newer
markdown: a web address inside `^…^` stops at the closing `^`, a `>` indented
four spaces or more stays part of the paragraph above it, a `.` before `)`
ends a linked address, and a few rarer cases around link definitions read as
the studio reads them.

The tour has a step for sign-ins that last: **Help › Burrow Tutorial** (the
Your blyg tour), or the What's new card after updating.

**Not checked on a screen.** Everything above passed the automated tests.
Nothing in this release was looked at running: not Client Access's new dates
on the desktop or in the web app, not the tour step, and no renewal past an
old 30-day end was watched in the app. It wasn't looked at on Windows or with
a screen reader either.

## Burrow 0.39.2

Fixes found by looking at the app on screen, which the last few releases
went without.

### Fixes

- **Set Up Your Blyg… says what each row sets.** Three checkboxes showed a
  bare "on" or "off" with no name; each now names its setting and explains
  it. The links field on the first step shows again, and each setting's
  "current" sits under it.
- **Theme names aren't cut.** In Blyg › Site… › Appearance, "Same as
  public" and "Solarized Light" wrap onto a second line instead of ending
  in "…".
- **The tour's toolbar step** rings all three groups of the toolbar, and
  the "studio's words" step reads cleanly.

## Burrow 0.39.1

A fix for the web app: 0.39.0's web app stopped at "Loading Burrow…" in every
browser and never opened. 0.39.1 opens again. The desktop app is unchanged.

### Fixes

- **The web app loads.** One of its page files declared the same name twice,
  so the browser refused to run any of it. The checks now parse every page
  file the way a browser does, so this can't ship again.

## Burrow 0.39.0

Studio parity, finished: this release closes the last gaps between Burrow and
Blygger Studio 0.83. On the desktop, an iPhone's video attaches, a batch of
files is checked before anything goes into your text, your blyg's web studio
gets a theme of its own from Site…, and the error log survives a relaunch.
The web app gains the studio's setup walk, its custom theme editor and
Background judging. Nothing changes in what your blyg needs. None of it was
checked on a screen before release; see the notes at the end.

**iPhone videos.** A QuickTime `.mov`, picked with **Edit › Attach Image or
Video…**, dropped or pasted, is read as the studio reads one: an H.264 clip
goes up as an MP4, and an HEVC clip, or one the studio can't read, is refused
in the studio's words, with how to record one that works (an iPhone's Dolby
Vision or ProRes video names the Camera settings to change).

**Attaching, planned first.** Every file you drop, paste or attach is judged
before anything goes into the text, in the studio's order: clips turned on,
then the size, then what's inside. A file that can't go changes nothing: no
placeholder is left behind, and Undo brings none back. An image that lands is
one undo step. Whatever was refused is said once, after the batch's uploads,
in one notice that stays until you dismiss it, so "Image uploaded" no longer
hides it. A clip that's too big is refused in the studio's words (trim it, or put
it on a video service and link to it), with where Burrow's Largest clip
setting is, and a big `.mov` no longer stalls the window while it's read. Burrow takes PNG, JPEG, GIF and
WebP images; HEIC and AVIF, which a blyg refuses, are refused before the
upload.

**Your studio's own colours.** **Blyg › Site… › Appearance** has the studio's
**Studio theme**: the colours your blyg's web studio and its reader wear in a
browser. **Same as public** wears your public theme; you can also choose
Auto, any preset, or your custom palette. It changes neither your public
pages nor Burrow's own look (that's in Settings). The public pages' theme is
now headed **Public theme**, as in the studio, and Save sends the studio
theme only when you changed it.

**The error log, kept.** **Help › Error Log…** keeps its newest 100 entries
across relaunches, as the studio's device log does, and **Clear error log**
empties the file too. Each entry says which Burrow version met it. It hides
more: a password in a URL, a quoted value after "token", the
`x-blyg-owner` header, and your home folder wherever it is; a file Burrow
couldn't read is named without its folders. Only the hidden text is written,
and a damaged entry no longer empties the log.

**The web app.**

- **The studio's setup walk and what's new.** A new blyg, or one whose studio
  has settings newer than you last looked at, gets a banner in ⚙ Blyg. It
  walks the studio's steps one at a time, then Review; finishing sends only
  what you changed. ⚙ Settings has **Walk through setup again**.
- **The custom theme editor.** Settings › Appearance › Theme › Custom makes a
  look as the studio does: start from a preset, set each colour, add a dark
  version, name it, see a preview and its contrast warnings, and share or
  import it as JSON.
- **Background judging.** ⚙ Reading's Background card has the studio's
  **Judge other blygs' changes too**, your instruction, and whether a note
  that understates a change keeps the entry in view.
- **Safer palettes.** A custom palette stored on your blyg is drawn only once
  it passes the studio's own check, and every colour a preview is built from
  is checked first.

**Fixed before release.** A user test of this release found these, and
they're fixed.

- The studio theme's hint says it's your blyg's web studio (in a browser),
  not Burrow, and how to make a palette of your own. A blyg whose studio
  theme is Custom with no palette can save an unrelated change again.
- The web setup walk lists your blyg's AI models, follows the studio's
  version (not Burrow's) for what's new, closes without asking when you
  changed nothing, and says **Finish**; Esc and Walk through everything
  keep your edits.
- Web Settings: links your blyg already has never block a save, and a link's
  label may hold a `|`.
- Web theme card: a palette started under Custom and left for a preset isn't
  sent, and Custom with no palette yet starts from Paper.
- Web Background judging: your instruction stays when a save fails, is held
  to the studio's 500 characters, and isn't sent unchanged; a judging switch
  that is on can be turned off.

The tour has a step for the studio theme: **Help › Burrow Tutorial** (the
Your blyg tour), or the What's new card after updating.

**Not checked on a screen.** Everything above passed the automated tests.
Nothing in this release was looked at running: not the `.mov` attach, the
refusal notice, the studio theme in Site… or the error log after a relaunch
on the desktop, and no browser was run for the web app's setup walk, theme
editor or Background judging. It wasn't looked at on Windows or with a
screen reader either.

## Burrow 0.38.0

Studio parity: Burrow does what Blygger Studio 0.83 does, in its words. The
menus and buttons now use the studio's names for the things both apps do,
the studio's writing commands are in the Post and Edit menus, Burrow can walk
you through your blyg's own settings as the studio does, and the web app
gains the studio's settings page, reading screens and video upload. Nothing
changes in what your blyg needs. None of it was checked on a screen before
release; see the notes at the end.

**The studio's words.** Where Burrow and the studio name the same thing,
Burrow now uses the studio's word. Only the names changed: every command
does what it did and keeps its key, and the command palette (⌃⌘P) finds the
renamed commands by their old names too. (A subscription's Resync is on its
menu in the sources pane, not in the palette.)

| Was | Now |
|---|---|
| Blyg › Feeds › Check All Feeds Now | **Blyg › Feeds › Resync All Feeds** (a blyg subscription's Check Now is **Resync**) |
| Post › Put in Hopper… | **Post › Add to Hopper…** |
| Post › Delete Draft…, the toolbar's Delete | **Post › Discard Draft…**, the toolbar's **Discard** |
| Post › Open on the Web | **Post › Open Public Permalink** |
| Post › Copy Link | **Post › Copy URL** |
| Blyg › Contacts… | **Blyg › Address Book…** |
| Post › Add Author to Contacts… | **Post › Add Author to Address Book…** |
| Blyg › Disconnect…, the switcher's Sign out… | **Blyg › Log Out…** |
| Responses: Received / Sent | **Inbound / Outbound** |
| The publish sheet's version note | **Edit note** |
| Client Access: the token list, New token… | **Authorizations**, **Create a Manual Token…** |
| Web: @ Mentions, Access tokens, Read again, Check all now | **Responses**, **Client access**, **Resync**, **Resync all feeds** |
| Web: Make (a hopper), ⊕ Hopper, [[ Copy link, Delete draft…, Changes | **Create hopper**, **Add to hopper…**, **Copy [[id]]**, **Discard draft…**, **Unpublished changes** |

Some of Burrow's own words stay: **Reply** (the studio says "stub"),
**Saved**, **Agentic**, **post** (the studio says "item" when you write),
**⌘K** for Quote… (the studio's ⌘K links), and **Save to Saved**. These are
still under review, so they may change in a later release: **Tangle**,
**Focus**, **AI on Your Blyg…**, and **Site…** / **Site Settings…**.

**The studio's writing commands.** None has a key, as in the studio; all are
in the command palette.

- **Post › Copy + Link** copies your published post's text, a blank line,
  then its permalink, for pasting into another app.
- **Post › Copy [[id]]** copies a `[[id | label]]` link to your post or the
  post you're reading.
- **Post › Clear Reply** makes a reply stop replying; its text stays.
- **Post › Mark Selection as Generated** marks text another tool wrote as
  generated (`[TK]impyrt=…[/TK]`).
- **Edit › Link from Clipboard** links the selection to the copied address,
  with its trackers stripped.
- **Edit › Attach Image or Video…** picks a file to upload, as dropping or
  pasting one does.

**Your blyg's settings, walked through.** **Blyg › Set Up Your Blyg…** is the
studio's setup walk-through: you, Mode, look, home page, reading, writing and
AI, and others, one step at a time, then a review that writes everything at once. When
your blyg's studio has settings newer than you last saw, Burrow offers a walk
of just those. **Blyg › Site Settings…** now also sets **Mode** (Publish or
Notebook) and **Writing** (where you type to search after `[[`).

**And more from the studio.**

- **File › Download Backup…** opens your studio's backup of every post,
  version, setting and file in your browser, where you're signed in.
- **Help › Error Log…** lists the errors Burrow showed since it started, with
  **Copy diagnostics** for a bug report. Tokens and your home folder are
  hidden.
- On the Agentic feed, **Open as a Thread** opens an edition your blyg also
  wrote as a draft thread.
- Search has the studio's Writing filters: `is:public`, `is:withdrawn` and
  `is:changed`.

**The web app.**

- **⚙ Settings** follows the studio's Settings page, section by section, and
  sets what it sets: Mode, the dictionary, update alerts, video clips, the
  home page, the public theme and typeface, the main menu, AI models and
  more.
- ⚙ Blyg has the studio's reading screens: **Catch up**, **Signals**, the
  **Address book**, **Dictionary** and **Count as read**. Responses chooses
  Show, Hide or Site default per post, and lists **Linked from**.
- The composer can **attach image or video**: clips are checked before
  they're sent and get a poster, as in the studio.
- ⚙ Blyg has **Download backup**.

**Fixed before release.** A user test of this release found these, and
they're fixed.

*The setup walk and Site Settings*

- Skip, Save and finish, and Site Settings' Save write only what you changed,
  so a setting changed elsewhere while they were open is no longer put back.
- A `mailto:` link about you can be saved, as in the studio.
- The setup walk works from the keyboard: Tab reaches every control, the
  arrows choose within a group, space presses, and Return is Next. Tab also
  reaches Site Settings' Mode and Writing choices, and leaves the links field
  in both instead of typing spaces.
- Esc asks before the walk throws away your changes, and Walk through
  everything keeps them.
- A failed save is read out at once, and a link that doesn't read takes you
  back to its field.
- The walk's offer comes back at the next sync if another message hid it,
  until you open the walk or dismiss the offer.
- Screen readers hear which step is current, each choice's hint, and the same
  Mode question as Site Settings.

*Elsewhere on the desktop*

- **Help › Error Log…**: Tab reaches its buttons, **Export Error Log…**
  saves it to a file as the studio's does, and it hides more: tokens in
  JSON, an `Authorization` header, `name: value` and `name = value`, a
  session cookie, a home folder with a space in its name, and the name of a
  file Burrow couldn't attach.
- **Blyg › Address Book…**: Tab reaches **+ Add contact** and each
  contact's **Edit**, **Check page** and **Remove**; its search field says
  "Search the address book".
- **Copy + Link** on someone else's post says it's for your own posts, and
  **Copy [[id]]** labels a post with unpublished changes by its published
  words.
- **Mark Selection as Generated** says "Marked as generated", and refuses a
  selection of only spaces (the studio marks it).
- A post's **⋯ More** on the Reading screen has **Copy [[id]]**, **Copy
  URL** and **Add Author to Address Book…**, and says **Open Public
  Permalink** and **Add to Hopper…**.
- **Resync** is on a blyg subscription's menu only, as in the studio (a
  feed has no index to resync), and says how many posts changed.
- **Client Access…** shows the studio's **Authorizations** heading and a
  **Revoke All Client Access…** button (⇧⌫ still works).
- **File › Download Backup…** says, as the studio does, that it's in beta
  and may not work on a large blyg, and how to make the backup with
  `npm run backup` instead.
- Search takes the studio's filter names too: `is:drafts`, `is:changes`
  and `is:unpublished`.
- The command palette finds Responses by "mentions", "received" or
  "inbound", Client access by "new token", Release Notes by "what's new",
  and Site Settings by "mode", "notebook" or "picker typing".
- Discarding a draft that fails says "Couldn't discard the draft", and the
  guide, the tour and Connect use the new names.

*The web app*

- A failed Settings save, and every other error, is said by a screen reader.
- An iPhone video (`.mov`) uploads as the studio takes it: H.264 goes up as
  MP4, and HEVC is refused with how to record one that works. `.mkv` and
  `.3gp` are refused, as in the studio.
- ⚙ Settings asks before a tap outside it or Esc loses your changes, keeps
  Tab inside it, and keeps the focus after a dictionary change.
- **Dictionary** shows only when your blyg has one.
- Buttons are read by their words, not their symbols; Signals points to 👍
  and 👎; the hold-a-sentence menu says **Copy [[id]]**, a card's hopper
  button **Add to hopper…**, and the avatar buttons **Upload avatar** and
  **Clear avatar**.

The tour has a step for the studio's words: **Help › Burrow Tutorial**, or
the What's new card after updating.

**Not checked on a screen.** Everything above passed the automated tests and
the end-to-end tests against a local Blygger Studio 0.83. Nothing in this
release was looked at running: not the renamed menus, the new commands, the
setup walk, the error log or the backup on the desktop, and not the web app's
settings, reading screens or video upload in a browser. It wasn't looked at
on Windows or with a screen reader either.

## Burrow 0.37.0

This release changes how Burrow looks, to match the Mac's newer apps: rounder
corners that nest, a toolbar in groups with Publish standing out, glass-like
menus and sheets, and a new app icon. Light themes now follow your system into
a dark theme, and there are two new night themes. Nothing changes in what
Burrow does or what your blyg needs. None of it was checked on a screen before
release; see the notes at the end.

**A toolbar in three groups.** The toolbar's buttons sit in three groups: the
views (Write, Preview, Full editor); what you do to a post (New, Make draft,
Generate, Discard, Quick capture); and Search, Versions and Publish. Search is
a new button for the omnibar (⌘L); on Reading it searches Reading, as ⌘F does
there. **Publish** is the one prominent button, in your accent colour, and in
a narrow window it is the last to fold into the **»** menu. The toolbar gives
up its labels before it hides the window's title and the blyg switcher. The bar behind the toolbar is gone: the title row lies on the
window's own colour, the themes' title-bar bands went with it, and the posts
list and the editor fade softly under the toolbar instead of ending at a line.
The title row is taller, 52 pt on a Mac and 44 pt on Windows. See
[The window](getting-started.md#the-window).

**Corners.** Every corner now comes from your theme, and a corner inside
another follows its curve. Round themes have capsule-shaped toolbar buttons;
square themes, such as Portolan and Fortress, stay square throughout, badges
and chips included, and keep square corners at night too.

**Glass-like menus and sheets.** The toolbar's groups, sheets, menus, popups,
cards, notices and the quick capture panel are slightly see-through, with a
light top edge and a soft shadow. Your posts, the editor and the reader stay
solid, and the text on the glass always reads, whatever is behind it.

**A new app icon,** drawn in layers, so recent versions of macOS give it their
own shape, light and dark looks and tints.

**Themes that follow the system.** With only `theme` set, a light theme turns
into its dark pair when your Mac or PC goes dark: Paper into Ink, Mac Light
into Mac Dark, Cutaway and Kumiko into Fortress, Shola into the new **Shola at
night**, Konkan into the new **Konkan at night**, and the square themes,
Portolan, Aizome and Saltspace, into Fortress, so their corners stay square. Settings says which pair you'll get under ☾ Dark; to keep a light
theme in dark mode, choose it there. See [Themes](themes.md).

**A posts list you can widen.** Drag the line between the posts list and the
editor, or use **View › Wider List** and **Narrower List**; a double-click
puts it back, and Burrow remembers the width.

**Chevrons and Compose.** Folders, the blyg switcher and other disclosures
draw a chevron instead of a ▸ triangle, and the New button draws a pencil on
a square, the Mac's Compose symbol.

**Accessibility.** With Reduce Transparency on (Transparency effects off on
Windows), the glass is solid. With Increase Contrast it is solid with a clear
edge, and Publish keeps its contrast. In a window behind another, menus and
sheets go solid and flat. See [Accessibility](getting-started.md#accessibility).

The tour has a step for the new toolbar: **Help › Burrow Tutorial**, or the
What's new card after updating.

**Not checked on a screen.** Everything above passed the automated tests,
including the contrast checks of every theme, Shola at night and Konkan at
night among them. Nothing in this release was looked at running: not the
toolbar, the glass, the corners, the edge fade, the night themes, the
resizable list or the new icon in the Dock, and not on Windows or with a
screen reader.

## Burrow 0.36.1

A maintenance release: nothing changes in how Burrow looks or works. The fixes
are to the tools that check Burrow before each release.

### Fixes

- Burrow's own screenshot scenes for Settings now picture the Settings window,
  which 0.36.0 gave a window of its own, instead of the main window behind it.
- A test build that only the release checks make had warnings no check failed
  on. It is clean now, and a new check fails on any warning there.
- Burrow no longer keeps a note of the Windows bold-key hint, which 0.36.0
  removed. An older Burrow's note is dropped the next time Burrow saves its
  state.

## Burrow 0.36.0

This release finds and replaces text in a post, undoes commands like Mark All
Read, opens Settings in a window of its own and reopens where you left off. Its
menus and keys now match other Mac apps', so several keys moved. It adds
`blygger://` links, sharing, printing and notifications, and it catches up with
your blyg's studio up to 0.83: Burrow's AI names its sources, and posts can
carry video clips. None of it was checked on a screen before release; see the
notes at the end.

**Find and replace in a post.** ⌘F opens a find bar over the post you're
writing, with every match marked. ⏎ or ⌘G goes to the next match, ⇧⏎ or ⇧⌘G
to the one before, and esc closes the bar with the match selected. **Edit ›
Find › Find and Replace…** adds a replace field: Replace changes this match and
moves on, and Replace All changes every match as one step that ⌘Z takes back.
See [Finding in a post](writing.md#finding-in-a-post).

**Keys that moved on the Mac,** so each standard key does what it does in other
apps. **Help › Keyboard Shortcuts** lists them all.

| Command | Now | Was |
|---|---|---|
| Bold, Italic | ⌘B, ⌘I | ⌃⌘B, ⌃⌘I |
| Saved… | ⌃⌘B | ⌘B |
| Profile | ⌃⌘I | ⌘I |
| Generate (TK), Shorten | ⌃⌘G, ⌃⇧⌘G | ⌘G, ⇧⌘G |
| Find Next, Find Previous | ⌘G, ⇧⌘G | — |
| Preview | ⌃⌘E | ⌘E |
| Fragment ⇄ Thread | ⌃⌘T | ⌘T |
| Lineage… | ⌃⌘J | ⌘J |
| Open on the Web | ⌃⌘O | ⌘O |
| Open… | ⌘O | ⇧⌘O |
| Subscriptions | ⌃⇧⌘S | ⇧⌘S |
| Focus | ⇧⌘F | ⌥⌘F |

On Windows most keys stay as they were. Bold and italic are Ctrl+B and Ctrl+I
(Saved is Alt+B and the profile Alt+I), Find Next is F3, Find and Replace is
Ctrl+H, and Open on the Web is Ctrl+Shift+O. See [Keyboard shortcuts](keys.md).

**Menus in the usual order:** Burrow, File, Edit, Format, View, Blyg, Post,
Window, Help. Blyg and Post group their items in submenus, and switches such as
Preview, Focus and Notes show a check mark when on. Edit has Paste and Match
Style and Check Document Now (⌘;), and ⌘. cancels a sheet. The Help menu opens
these pages, the keyboard shortcuts, the release notes, the tutorial, and a way
to report a problem.

**Undo for commands.** Mark All Read (⇧R) no longer asks first, because ⌘Z
takes it back. ⌘Z also takes back a read mark, Saved, hoppers and the quote
tray. The Edit menu names what it will undo, and the restored rows are marked
for a moment.

**Settings in a window of its own.** ⌘, opens **Burrow Settings** beside the
main window, and ⇥ now reaches every control in it. **Relaunching reopens where
you were:** the screen, the post, the reading source and the post open in it.

**Links, sharing, printing and notifications.**

- `blygger://` links from a bookmarklet or a Shortcut open quick capture, a new
  post, one of your posts or Reading. A link only opens something; nothing is
  saved or sent until you do it.
- Post › Share… hands a published post to the Mac's share sheet.
- File › Print… (⌘P) prints the preview.
- Settings › Notifications, off unless you turn it on, tells you when someone
  responds to your post while Burrow is in the background.

See [Links, sharing, printing and notifications](links-and-sharing.md).

**Studio 0.83.** For blygs on studio 0.81 to 0.83:

- **Generated text names its sources.** Text that Burrow's AI writes is saved
  in the `impyrt` form, which names the model and the posts and pages the text
  came from. Proofread's fixes are disclosed too, and you choose them one by
  one. In the editor the disclosure markers are faded so the prose reads
  first.
- **Video clips.** You can upload MP4 and WebM clips, with a poster, and
  Settings › VIDEO CLIPS shows the blyg's limits. The reader shows a poster
  that opens the clip; the web app plays it.
- **Labels and dates.** The Reader's Thumbed feeds are now **More like this**
  and **Less like this**, and posts are dated from their first publish.

The tour has steps for the find bar, the moved keys, undo and the Settings
window: **Help › Burrow Tutorial**.

**Not checked on a screen.** Everything above passed the automated tests,
including the end-to-end tests against studio 0.83. None of it was looked at
running before release: the find bar, the Settings window, the share sheet,
the print panel, a notification, a `blygger://` link from Safari, the video
poster. On Windows, Share…, notifications and `blygger://` links aren't there
yet.

## Burrow 0.35.0

This release lets you make all of Burrow's text larger, opens the app to
screen readers, moves the keyboard between its panes with ⇥, and follows your
system's display settings and accent colour. On a Mac, its menus, keys and
window are closer to other apps', and three keys moved. VoiceOver can't read
embedded web pages yet, and writing with a screen reader hasn't been tried. There is nothing new for your
blyg to support.

**Interface size.** **Settings (⌘,) › INTERFACE SIZE** makes everything around
your posts larger, from 100% to 200%: the toolbar, lists, sheets and Settings
itself, in every window at once. **WRITING SIZE**, above it, is the text of the
posts you write and read. ⌘+, ⌘− and ⌘0 still change that one, which now goes
up to 38 px. In a window with no room for the whole toolbar, the last buttons
go into a **»** menu. See [Settings](getting-started.md#settings).

**VoiceOver.** Burrow's buttons, lists, tabs and sheets now have names and
roles that a screen reader can read, and VoiceOver finds the control under the
pointer. In Reading, a post is read in order: headings, text, lists, quotes,
links, and pictures by their description. A list row says first whether it is
unread or edited. Publishing, failures, notices and going offline are
announced. A control scrolled out of view can be reached and pressed: Burrow
scrolls to it first. See [Accessibility](getting-started.md#accessibility), and the
limits below.

**Tab moves through the window.** ⇥ and ⇧⇥ go round the panes and fields:
on Posts, the search, the list and the editor; in the Reader, the sources, the
list and the post. A ring shows which pane has the keyboard. In the editor ⇥
still types a tab; ⌃⇥ leaves it.

**Three keys moved on the Mac,** because Mac apps use the old ones for
something else. On Windows they stay as they were.

| Command | Now | Was |
|---|---|---|
| Command palette | ⌃⌘P | ⇧⌘P |
| Publish Trail… | ⇧⌘T | ⌥⌘T |
| Clip Page to Draft | ⌃⌘K | ⇧⌘C |

**Mac Light and Mac Dark.** Two new [themes](themes.md) that look like the
Mac's own apps: system greys, SF Pro for the interface and New York for
writing. Choose Mac Light under **For: ☀ Light** and Mac Dark under **☾ Dark**
to have them follow macOS. Paper and Ink are still the defaults, and Settings
now calls them that (it said Light and Dark).

**Your accent colour.** Paper, Ink and the two Mac themes take the accent
colour you chose for your system. On a Mac set to Multicolour, Paper and Ink
keep Burrow's red and coral. **On Windows, Paper and Ink now take the Windows
accent,** which is blue unless you changed it; `color-accent = #a4271b` in the
config file brings the red back. See
[The accent colour](themes.md#the-accent-colour).

**Text you can read in every theme.** Dates, hints, counts, warnings and
placeholders are darker or lighter where they were too faint, also on selected
and hovered rows and over a sidebar's drawings. The mark of unpublished edits
shows in every theme. No interface text is smaller
than 10 pt. In a theme of your own, Burrow adjusts text that wouldn't read on
the colours you chose.

**Your display settings.** Burrow follows Increase Contrast (stronger text,
lines and edges, no ornaments), Reduce Transparency (solid sheets and menus)
and, on a Mac, Differentiate Without Colour (unread and edited marks get
shapes) and Reduce Motion (things fade or hold still instead of sliding). On
Windows, high contrast counts as Increase Contrast, and turning Transparency
effects off as Reduce Transparency.

**The Mac's standard menus.** The Burrow menu has Services, Hide Burrow (⌘H)
and Hide Others (⌥⌘H). There is a File menu with Close Window (⌘W), a Window
menu, and View › Enter Full Screen (⌃⌘F). The Dock icon's menu has New Post,
Quick Capture, Reading and Check All Feeds Now.

**The window reopens where you left it,** at the same size and on the same
display. It still opens on Reading, not on the post you had open. Its title now
names the post or blyg you're in, and a window behind another one is drawn more
quietly.

**Also:**

- In the Publish sheet, ⏎ is the choice that stands out, and Publish privately is
  a plain one. The keys do what they did.
- The tour's cards fit the window at every interface size, and count their steps
  as the list of tours does. A new step, "Larger text, all over", is about the
  interface's size.
- On Windows, the conflict sheet and other places say "this PC".
- Small buttons and links take clicks over at least 20×20 points.
- An open post in the Reader has room to be read in a low window.
- A click on a link inside a quote in the Stream follows only that link; it
  opened the quoted post as well.
- New York is drawn as New York in the editor and the lists. It was Helvetica.
- An address or a title from another blyg, a page or another app stays inside
  its one link when you quote, capture or mention it, and can't add Markdown of
  its own to your note.
- A cross-post no longer carries the backslashes of escaped characters.

**What doesn't work yet:**

- Writing with a screen reader hasn't been tried. The editor gives VoiceOver its
  text and caret, but we don't know yet how well writing that way works.
- VoiceOver can't read the web pages Burrow shows on a Mac: the browser pane,
  a post opened on its author's site, and the editor's preview.
- In the quote picker (⌘K), ↑ and ↓ don't say which post they reach.
- At the largest interface sizes, the words in the lineage and neighbourhood
  drawings may not fit their shapes.
- Most of the screen reader work has been checked by automated tests, not by
  listening. VoiceOver has read posts in Reading; the other screens haven't
  been tried with it.
- Nothing in this release has been tried by hand on a Windows computer, Narrator
  and the Windows accent colour included.

## Burrow 0.34.0

**Stale Refs, and quote refresh.** On a blyg running studio 0.79 or later,
your blyg re-bakes stale quotes for you on a schedule, set in **Settings ›
HOUSEKEEPING**. **Blyg › Stale Refs…** (once Stale Quotes) shows its runs and
**Run now**; every row has its own refresh, which republishes the thread or
says it needs your judgment; **Refresh All** says what it will do and asks
first; and the latest outcome stays at the top. The quotes a run re-baked wait
as flags with a word diff, and threads whose quoted source is gone take a
notice, a mark for editing, or a withdrawal, one at a time or several at once.
See [Stale Refs](writing.md#stale-refs).

**Replies say what they answer.** In Reading, a reply leads with
"↩ in response to …": the post it answers, by its heading or opening, and
where it is. When the reply quotes nothing, about two lines of what it
answers show under it. Click to open it.

**Openings as they were written.** The [[ picker's rows and the hover cards
on links show a post's opening with its formatting: struck text struck,
superscripts raised, formulas as their text, images as a placeholder. Blocks
quoted from other posts are left out, unless the post is only a quote.
Titles keep their formatting too, in the posts list, Reading's rows and
headings, hover cards and the picker: `~~struck~~` words struck, `x^2^`
raised, `H~2~O` lowered and `==noon==` highlighted, with no marks showing.

### Web

The web app catches up with studio 0.79 and 0.80:

- **Stale Refs** (⚙ Blyg › Stale Refs, was Updates). Each row has its own
  **Refresh**, which says what it did: refreshed, or that the thread needs
  your judgment. The latest outcome stays at the top. **Refresh All** first
  says what it will do and asks; **Run now** runs quote refresh as its
  schedule would, and the last 30 runs are listed under it. A row's title
  opens its thread.
- **The editorial queue.** Quotes a run re-baked are flagged with their
  words before and after, marked word by word; **Fine** takes one off.
  Threads that need you show why, in the warning colour (source withdrawn,
  source gone, quoted passage removed, ambiguous source), with **Notice**,
  **Mark** and **Withdraw…** on each and in bulk for the first two. Notice
  and Withdraw ask first.
- **Settings › Housekeeping**: how often quote refresh runs, and how many
  threads a run re-bakes. Only what you change is sent.
- **"↩ in response to …"** leads a reply's card and its full view: the post
  it answers, and, when the reply quotes nothing, that post's opening as
  written, and "your post" when it is yours. It opens the copy you hold, or
  the post on its own blyg.
- **Excerpts as written.** A card's excerpt leaves out what the post quotes
  from others, unless the post is only a quote, and keeps struck text,
  superscripts and images visible.
- **Reply to a passage.** Select text in a post, then **Reply**: your blyg
  makes a stub quoting just that passage. If it can't match it, the stub
  quotes the whole post and says so.

Each part shows only where your blyg offers it.

## Burrow 0.33.0

**Unsubscribed, not gone.** On a blyg running studio 0.78 or later,
Unsubscribe moves a source to the trash at the end of the Subscriptions
screen (⇧⌘S) for 30 days. Its posts leave Reading, and its hopper picks,
thumbs and read marks wait with it. **Restore**, or subscribing to it again,
brings it all back; **Delete now** asks first, then forgets it. See
[Unsubscribing and the trash](reading.md#unsubscribing-and-the-trash).

**The same blyg under two addresses.** Subscribing to a blyg you already
follow under another address shows your blyg's reason, naming the
subscription that follows it, and a subscription the blyg flags as a
second address says so on the Subscriptions screen.

**The formatting row.** Edit › Format › Formatting Buttons (or *Aa* at the
editor's top right, with the toolbar on) opens studio 0.78's row of
formatting buttons: strike, superscript, subscript, highlight, a task list,
a table, and small, medium or full width for the image the caret is on.
Each is one edit, so one Undo takes it back. The row stays open or shut on
this computer only.

**Images shrink before they upload.** An image over 2400 pixels on a side or
over 5 MB is scaled down first (JPEG at quality 85, PNG losslessly), turned
the right way up, with its location data left behind. GIFs and SVGs go up as
they are. The same goes for your avatar.

**A warning before a TK label moves.** Typing a new TK scope in front of a
generated one now says, below the text, which scope would publish labelled
as generated and which without its label, and suggests adding new scopes
after the generated ones.

**Discard shows only where there's something to discard,** as in studio: on
a published post with unpublished changes.

**Reading in studio's order.** Chronological lists now order exactly as your
blyg's studio does, ties included, and your own posts take their place when
you publish them, not when the draft was made. A post edited since you read
it keeps its place and says it changed, instead of floating to the top.

**The web app.** It now opens on Reading. The Feed takes your blyg's own
pace-layered ranking, and the list header switches Pace-layered ·
Chronological (⌃⇧O). A sync no longer moves the card you're reading: new
posts wait under "N new ↑", and each source keeps its scroll place. Everything
above is on the web too: the trash, the formatting row, image shrinking, the
TK warning and Discard, plus two Site settings, an avatar in link previews
and each blogroll blog as its own link, which the desktop's Blyg › Site…
also has.

## Burrow 0.32.1

**A maintenance release.** Nothing changes in the app on a real blyg.
Burrow's tests against a real studio pass against studio 0.77 again, and so
does the web app's live parity check, so the next release starts from a
clean bill.

**A known issue on studio 0.77: AI disclosure can land on the wrong
scope.** If your blyg generates the text of a TK scope and you then type a
new TK scope *in front of* it, the published post marks your hand-written
scope as generated and the generated one as not. The studio keeps that
record by position and doesn't move it when the words change, and since
contract 7 only the blyg writes it, so Burrow can't correct it. Until the
studio fixes it (blygger-studio#226), add new TK scopes after the generated ones.

## Burrow 0.32.0

**Stale Quotes says what needs you first.** On a blyg running studio 0.77
or later, **Blyg › Stale Quotes…** opens with a count of every quote in
your published threads, by status. Then come two lists:

- **Needs you:** threads a republish would fail on until you edit them,
  each saying why (a quoted passage was removed, or its source is gone).
- **Stale now:** threads a refresh can bring up to date on its own,
  stalest first.

The web app's Updates screen does the same. On an older studio the sheet
is the one list it was.

**Reading keeps up after your blyg upgrades.** Studio 0.75.1 changed the
page markers ("cursors") it hands out, and refuses the ones it gave out
before. Burrow kept one for Reading between syncs and sent it again each
time, so Reading stopped updating until Burrow restarted. Now a refused
marker starts the list again from the top, in the app and the web app.

Also fixed:

- A private post's version history loads however long it is (more than
  four pages used to fail).
- Following a link to a blyg page finds the page's own item link more
  reliably, including WordPress pages that write `&#038;` for `&`.

## Burrow 0.31.2

A security release with nothing new to learn. Burrow now uses a newer
version of its JSON library (`serde_json` 1.0.157), which clears two
advisories (RUSTSEC-2026-0649 and RUSTSEC-2026-0650). The more serious one
let a specially crafted reply from a server crash the app. Nothing
changes on screen.

## Burrow 0.31.1

**The web app catches up with studio 0.75.** What the desktop app gained in
0.30.0 and 0.31.0, Burrow in a browser now does too:

- **Notebook mode.** Reading lists **Private** with its count; private cards
  are marked `private` and offer no public link, reply or quote; **Make
  public** asks first and names the public hoppers. The Publish button and
  sheet say what your blyg will do (**Add version**, **Publish publicly**,
  **Publish**), and **Publish privately** (⇧⏎ in the note field) is there
  for a never-published post on an ordinary blyg. Drafts no longer lists
  private posts.
- **The Agentic feed.** The tab shows your blyg's edition, with mentions of
  your posts and the latest from blygs the digest met (j/k, ⏎, ⌃⇧U to
  subscribe). **Blyg › Agentic feed** chooses who writes it (the built-in
  digest, an external agent, or off) and how often, and **Regenerate now**
  (⌃⇧E) asks for a fresh edition. In Firefox on Windows and Linux, where
  Ctrl+Shift+E is the browser's, use the button.
- Smaller things: one stylesheet instead of five, "N new to read" after a
  refresh, a card's title read once, and studio messages that read as
  sentences.

Discover stays in the desktop app: the directory lives on blygger.com, and
the web app talks only to your blyg.

On the desktop, publishing privately now says "Kept privately as p1"
instead of "Published v0".

## Burrow 0.31.0

**Parity with blygger-studio 0.75: who writes the Agentic feed.** In Blyg ›
AI on Your Blyg… › Agentic feed, your blyg chooses its writer: the
**built-in digest** (highlights and busy conversations from what you follow,
every hour, every day at 7:00 or every Monday at 7:00), **an external
agent** with a token (Burrow's own AI, ⌥⌘E, is one), or **off**, with the
tab hidden if you like.

- **Regenerate now** (⇧⌘E; Blyg › Regenerate the Agentic Feed Now) asks the
  built-in digest for a fresh edition and says "Regenerating…" while it works.
- The digest brings **mentions of your posts** ("Ada quoted your post") and
  **the latest from blygs it met** outside your reading. j/k stop on these
  cards, ⏎ opens one, and ⇧⌘U subscribes to the selected card's blyg.
- Burrow's writer (⌥⌘E) writes only while the feed is an external agent's;
  otherwise it says who writes it.
- **Discover** says who writes each blyg and which client publishes it;
  **a** and **c** open their pages.
- Extensions' Manage says why a capability isn't granted yet, and the tour's
  card keeps clear of what each step points at.

The Reading tour has a step for it, and What's new starts there.

## Burrow 0.30.0

**Notebook mode.** A blyg can publish privately by default, and a post goes
public only when you say so. Burrow follows your blyg's setting everywhere:

- Reading's sources pane lists **Private**, your notebook, with its count.
  A private post is otherwise an ordinary post of yours, and nothing sends it
  to Background.
- Private cards are marked private and offer no public link, reply or quote,
  and Burrow never lets you quote one into a post your blyg would refuse.
- The Publish button says what will happen: **Add version** on a notebook,
  **Publish publicly** on a private post, **Publish** otherwise. On an
  ordinary blyg, a post you've never published can be **published
  privately** (⇧⏎ on the publish sheet).
- **Make public** asks first, names the hoppers the post will join, and
  publishes it as v1. It can't be undone.
- When your blyg refuses a private publish, Burrow says why and what to do,
  and never publishes publicly instead.

The tour's Publishing and versions has a step for it. More in
[Notebook mode](writing.md#notebook-mode-private-posts).

## Burrow 0.29.4

A security release with nothing new to learn. The updater now checks each
release's signature with a newer version of the signature library
(`ed25519-dalek` 3), which clears an advisory (RUSTSEC-2026-0620) in the
arithmetic library underneath it. Burrow wasn't exposed to it: the affected
code runs only in builds made with a nightly compiler, and Burrow is built
with a stable one and never asks for that code. Releases are signed exactly
as before, so updating from any earlier version works as it always has.

## Burrow 0.29.3

A fix release, and a privacy fix first. When Burrow's AI filled a `[TK]`
gap, a `[[id]]` (or a link to its address) naming your own draft, private
post or withdrawn post was read and sent to your AI provider. Your blyg
never reads those as sources, and now Burrow doesn't either: the checkpoint
says why the post wasn't read, and you can generate without it
([AI helpers](ai.md#reading-the-links-in-a-gap)). A `[TK]` written inside
code is now an example rather than a gap, so it no longer shifts which gap
⌘G fills.

- **Deleting a draft or a scratch note is instant.** The post leaves the
  Posts list as soon as you confirm. If your blyg refuses, it comes back
  where it was, still selected, and the toast says why.
- **The Posts list keeps up without starting over.** A new note or stub,
  a fork, a delete or a withdrawal updates that one row instead of reading
  every post again, so it costs the same with 25 posts as with 400 (with a
  search typed, the list is still read again).
- **The preview speaks studio 0.75.** A `[TK]` inside another says to
  mark the text around the inner one instead, marking a selection as
  generated works when it already holds a gap, and a quote of a post
  published privately is refused with the blyg's own reason.
- **A publish leaves the choice to your blyg.** Unless you choose a
  visibility, your blyg's default decides, and a refusal about a private
  post says what was refused and why.
- **Settings keep your blyg's own.** Changing a setting from Burrow no
  longer resets the blyg's default visibility or its record of the setup
  you've seen.

## Burrow 0.29.2

Burrow speaks blygger-studio's API contract 7, which studio 0.73 to 0.75
serve. There's nothing new to learn here: it's the release that makes those
studios safe to use.

### Your posts aren't deleted for being private

Contract 7 moved a blyg's private posts behind a permission of their own, and
a sign-in made before studio 0.73 hasn't got it. The catch is that such a
sign-in isn't refused — a private post is just *absent* from the lists the
blyg serves, which is exactly how a deleted post looks. Burrow now reads which
permissions its sign-in actually holds, and while that one is missing it keeps
syncing but deletes nothing of yours on a list's word.

It also says so, once a session, and names the fix: sign in again from
**Burrow › Connect…** allowing every permission, or make a token with the
private permission in **Blyg › Client Access…**. The next check prunes again
without a restart. You'll only see this if your blyg actually offers the
permission — Burrow asks the blyg, not the version number
([Getting started](getting-started.md#the-private-posts-permission)).

### Saved syncs again, and says only true things

On those blygs Saved had stopped sending your blyg anything and claimed it was
"kept on this computer until Burrow is updated" — an update wouldn't have
helped, because the sign-in's permissions were the problem. Worse, a queued
change that drained without being sent could still report "Synced with your
blyg." Saved is sent again on any contract Burrow knows, and never says it
synced something it kept here. Saved also holds 1,000 posts now, not 50.

### A quiet blyg costs almost nothing to watch

Burrow reads the Background lens when the blyg has actually moved, instead of
on a timer. That lens is the one read a studio can't answer cheaply — it's
built and hashed in full before the `ETag` check, so even "nothing changed"
costs the blyg every row it walked. Burrow now watches a read the studio *does*
answer cheaply and opens the lens only once that says the list moved: roughly
30x fewer of those reads while Burrow sits open and idle, and about 5x fewer
while you're reading, since your own read marks move the list and that is a
change worth following. Your own edits still appear at once, **Sync now**
still re-reads everything, and new posts still arrive within a minute of the
blyg having them. On `sync-cadence = low` the floor is fifteen minutes instead
of five ([Configuration](config.md)).

### Generated text tells you whether your blyg will mark it

Studio 0.73 records AI disclosure itself and no longer accepts a client's.
Burrow used to meet that refusal with a retry ladder on every save of a post
holding generated text; it now asks once a session and remembers the answer.
And because the blyg will publish that text with no model or sources attached,
Burrow says so while you're writing rather than letting you find out at
publish time ([AI helpers](ai.md)).

### Smaller things

- **Reading › Saved** says whether Saved reached your blyg, the way Saved's
  own sheet (⌘B) always did.
- **A notice that waits for you** can be cleared with esc, and its last line
  says so.
- **Browsing a minified blyg:** a page whose minifier drops the quotes a
  value doesn't need now has its item recognised behind the link.
- **Browsing a WordPress page:** a page offering oEmbed autodiscovery lists
  that link first, and Burrow used to follow it and remember the page as
  naming no blyg item for a week. It reads the item link now.
- **Sample data:** the tour's four-post conversation shows its quotes as
  quotes.

## Burrow 0.29.1

### The web app comes with the release again

Each release attaches `Burrow-web-<version>.zip` again: the web app as one
`burrow/` folder, covered by the release's signed checksums. Serving Burrow
in a browser from your blyg no longer needs a build: download the zip,
check it, and unzip it into your blyg's static files, as
[Burrow in a browser](web-self-host.md) shows. The desktop app is unchanged.

## Burrow 0.29.0

### Burrow writes the Agentic feed's edition

Your blyg's own assistant isn't built yet, so the Agentic feed stayed "No
edition yet". Now Burrow's own AI writes it: press ⌥⌘E in the Agentic feed
tab (or Blyg › Write an Agentic Feed Edition Now) and the provider you set up
in Settings › AI lays out what's new, each post with a headline, a summary
and why it's there, signed "Burrow · *provider*". Turn on Settings ›
Agentic feed › "Write the edition after a sync" to have one written after a
sync that brings new posts, at most every 3 hours. Off by default; what is
sent where is in [AI helpers](ai.md#agentic-feed-what-is-sent-where).

### Burrow in a browser is back, and smoother

The web app is served again by your blyg at `{mount}/burrow/`, for studio
0.69 and later, including a blyg under a path. It has the studio's reading
tabs, and it was timed journey by journey against the studio's own pages
until it matched or beat them: typing during a sync is saved once, not once
per pause; a reload keeps your place; the phone's sources are one tap each;
the list shows placeholders instead of flashing "Nothing to read yet"; and
Safari downloads the app once. Setting it up is on
[Burrow in a browser](web-self-host.md).

### Generating reads your links first

⌘G with Burrow's own providers (codex, Claude Code, a CLI or an API key) now
does what your blyg does since studio 0.70: it reads the posts and pages you
linked in the gap before writing, and says which link it couldn't read
before going on ([AI helpers](ai.md)).

### Smaller things

- **Retry reads:** a read that failed says so with **Retry reads** beside
  it, also **Blyg › Retry Reads**, which re-reads the lists on screen too.
- **Extension tabs in the picker:** an extension can add its own tabs to the
  `[[` / `![[` popup and ⌘K ([Extensions](extensions.md)).
- **Narrow windows:** at 800 px the lineage ring, history, notes drawer,
  header keys, toasts and sheets all keep their text readable.
- **Readable everywhere:** accent text and toolbar icons meet 4.5:1 in every
  theme; Windows hints name Enter, Tab and Backspace in words.
- **Reading:** ⌥⌘B saves the reading post in front of you, a reply's quote
  shows as a quote, and formulas read as formulas in lists.
- **The tour** shows what each caption says, and its card moves off what the
  step points at.
- **Release notes** open with the one-line installer.

## Burrow 0.28.0

Burrow catches up with blygger-studio 0.71: 0.68's reading, 0.69's Agentic
feed, dictionary and text helpers, and 0.70–0.71's links read while
generating and choice of what counts as read.

### Reading in the studio's tabs

The Reader's sources have the studio's tabs: **Feed**, **Mentions**,
**Agentic feed**, **Saved**, **Background** and **Raw**, beside Burrow's own.
The Feed is **pace-layered** by default: new posts arrive on top and sink as
others come, more slowly the more their blyg pinned them, and a new version
climbs one place. **Chronological** lists newest first; the choice is in the
reading header and Settings › READER ORDER, and your blyg keeps it. **Raw**
lists what came in, newest first, with nothing moved to Background or folded.

### The Agentic feed's edition

On blygger-studio 0.69, an assistant can write you an **edition**: your
reading as a digest, in sections, each post with a headline, a short summary
and why it's there. The **Agentic feed** tab shows it, under the name your
blyg gives it; j/k step through its posts and ⏎ opens one. Burrow reads
editions; your assistant writes them.

### Your blyg's dictionary

The spellcheck accepts every word in your blyg's dictionary, shared with
Studio. **Learn Spelling** adds the word there too, and **Blyg ›
Dictionary…** lists your words and adds or takes them out.

### Catch up, summarized by your blyg

**s** in Catch up now asks your blyg's text helpers model first, when it has
one, and keeps Burrow's own AI as the fallback. **Blyg › AI on Your Blyg…**
sets that model, the Agentic feed's name, and whether the change classifier
also judges other blygs' changes.

### Saved

The shelf is now called **Saved**, as in the studio: **+ Save** under a post,
⌘B opens Saved and ⌥⌘B saves the open post. Nothing you saved moves.

### Four more Background rules

Quotes refreshed, Including rewritten quotes, Small edits and Followed within
15 minutes each put a post in Background, with a badge saying why and a switch
on Settings' BACKGROUND row.

### Cross-post a post each time you publish it

With the bundled cross-post on, the Publish sheet has **Then cross-post to**,
with a chip for each site you allowed (Substack Notes, Bluesky, Farcaster).
Tick one, and every time you publish that post Burrow starts its cross-post
by itself, one site after another. ⇧⌘P with the post open has the same
**Cross-post automatically to …: on/off** rows. The choice is kept per
post on this computer. It only starts the run: each one still shows you the
text and posts only when you click Post. See [Cross-posting automatically,
per post](extensions.md#cross-posting-automatically-per-post).

### Generating on your blyg: links it can't read, and what it read

With your blyg as the AI provider (blygger-studio 0.70 and later), ⌘G reads
every link in the gap first. When some can't be read, Burrow asks whether
to **generate anyway**, naming the links that failed under **Details** (open
when there are a few; **d** opens and closes it): ⏎ generates anyway, esc
leaves the draft alone. Afterwards the preview and the Publish sheet list
what each gap read: the posts it drew on, by title, and the web pages, marking
the ones publishing tells. Posts you read list the same, when their publisher
disclosed it. Keep typing while your blyg generates: what you type elsewhere
in the post is kept with the generated text. See
[When your blyg can't read a link](ai.md#when-a-link-cant-be-read). The AI and TK tour has a step for it.

### Count an entry as read

On blygger-studio 0.70 and later, Settings › READ MARKS has **Count an
entry as read**: when I see it (a card on screen for about a second,
sent to your blyg in batches), when I open it, or only when I mark it. Your
blyg keeps the choice, shared with Studio: change it there and Burrow follows
when you come back to it. A card's **date** now opens the post, in the stream
and the Reader. See [Count an entry as read](reading.md#count-an-entry-as-read).

### Windows

**Esc** closes the open sheet, palette, Menu or browser pane even after a
click in a web page (the browser pane, the preview, the reader's post), and
a click anywhere else in the window takes the keyboard back from the page.
The extensions guide walks through [cross-posting on Windows, step by
step](extensions.md#on-windows-step-by-step).

### Smaller fixes

- **Responses** (⇧⌘M): clicking who responded opens their post in Burrow's
  reader, ↗ opens its page in the browser pane, and **On “…”** opens your
  own post.
- A post whose **current version is pinned** can be forked: ⋯ More lists
  **Fork this pin**, and the version pill reads `📌 vN · current`.
- The full editor's **live preview** no longer jumps down and back when you
  start a new line.

## Burrow 0.27.3

A fix for blygs on blygger-studio 0.67 or later. Those studios speak a newer
version of the studio's API, and Burrow 0.27.2 refused to sync with them,
saying it "doesn't speak" it yet. The only change Burrow needs to meet is one
it already handles, so it syncs with them again. It also updates the library
Burrow uses to read web addresses, which had a flaw that a crafted link could
use to crash the app. Nothing else changes in how Burrow looks or works.

## Burrow 0.27.2

A speed update. Searching from the omnibar reads only which posts match
instead of reading each match in full again, so results come back several
times sooner on a large reading list. Opening an unread post updates just
that post's read mark, instead of rebuilding the whole reading list. Nothing
else changes in how Burrow looks or works.

## Burrow 0.27.1

A security update. Burrow cleans the HTML of posts from blygs you follow
before it shows them, so a post can't run script in the app. The library
that does the cleaning had a flaw that could let script through; this
release updates it, along with the libraries Burrow uses for HTTPS. Nothing
else changes in how Burrow looks or works.

## Burrow 0.27.0

Burrow catches up with blygger-studio 0.64 and 0.65: new posts made from a
thread as you write it, formulas, clearer Background, and links from other
blygs kept apart from responses.

### New items from a thread

In a thread, put `![[+ ` before a passage and `]]` after it, and publishing
makes the passage a post of its own, which the thread then quotes. Write
`[[+ an idea]]` in a sentence, and it becomes a new post the thread links to.
The preview marks each one as a **new item**. Before anything goes out,
Burrow lists the new items and asks: ⏎ publishes them all, the new items
first, and esc goes back to your text. Afterwards your text shows the links
your blyg made, and ⌘Z stops there, so nothing is published twice. In a
fragment, the publish sheet says to press ⌘T for a thread first. See [New items from a thread](writing.md#new-items-from-a-thread-tangling).

### Formulas

Write LaTeX between dollars: `$x^2$` in a sentence, `$$…$$` on lines of
their own. The preview draws them, and shows one that doesn't parse in red;
the publish sheet names it and waits until it's fixed. `$5 and $10` stays money. Select some text
and press **⌃⌘M** to make it a formula, and **⌃⌘B** or **⌃⌘I** for bold or
italic (Edit › Format, or “maths” in the palette; Alt+M, Alt+B and Alt+I on
Windows, where Ctrl+B is still the Shelf and Burrow says so the first time).
In lists, a title with a formula shows its TeX, and in Reading a post of
only quotes is titled “Quotes: …” after what it quotes. Formulas in posts
you read are drawn too. Everything your blyg understands beyond plain
Markdown is now on one page: [Writing syntax](syntax.md).

### Background says why

- Three new rules, in **Settings** (⌘,) on the **BACKGROUND** row: **Parts
  published with a thread**, **Posts with no words of their own** and
  **Republished unchanged**. Turn any of them off to see those posts in your
  lists again. By keys: ⇥ to the rules, ←/→ to pick, space to turn one off
  or on. Each says ✓ when on and ○ … off when off, and a toast confirms.
- A post a rule moved there says why on a small badge, such as
  “published with ‘A morning on the harbour wall’”.
- A thread published with its parts says **+2 parts**: click it, or press
  **p**, to unfold them under its card, and click one or press **1**–**9**
  to open it.

### Links from other blygs

When someone's post links to yours, your blyg now gets a link notice. It
isn't a response, so it never shows on your page or among your responses:
Responses (⇧⌘M) lists it after them, under **Linked from · only you see
these**.

Responses works from the keyboard now: j/k move, **h** hides or unhides,
**r** replies and **o** or ⏎ opens.

### Previews match your blyg

- A quote with a label leads its attribution line with the label.
- A quote inside a quote gets its own smaller line.
- `/* notes to self */` don't appear in the preview, as they never appear on
  the page, and a comment mistake shows as a ⚠ line at the end.

### Ready for studio 0.65 and later

- Burrow asks your blyg "has this changed?" instead of reading lists again,
  so syncs are lighter, and it keeps working when studio 0.67 retires the
  old change counters.
- If your blyg lives under a path (`example.com/blyg/`) and studio 0.65
  refuses an old sign-in, Burrow says why. Sign in again; nothing you wrote is
  lost.

## Burrow 0.26.0

A lighter Burrow: two experiments and the web app are gone, the writing
screen can go quiet, and reading keeps fewer buttons in view.

### Faster sync with long reading lists

With more than 2,000 posts to read, Burrow used to read the newest 2,000
again every 40 seconds and show new posts only after all of them arrived.
Now a sync reads from the newest post down and stops once it reaches posts
it already has, usually one page, and each page shows as it arrives. A full
read still runs now and then, finishes even on long lists, and only then
clears out posts your blyg no longer holds. Feed polls on your blyg no longer
make Burrow read the list again.

Responses from your blyg now arrive compressed (about a fifth of the size),
and the search index is compacted in the background while you're idle.

### Try a theme or font before you keep it

In **Settings** (⌘,), rest the pointer on a theme, font or size, or move
along a row with the arrow keys, and the whole window shows it at once. A
**Preview** at the top of the page shows a post list, a paragraph with a
link and code, a quote and the status bar in what you're trying. ⏎ or a
click keeps it; esc, or leaving the row, puts back what you had. Nothing is
saved until you keep it. The command palette (⇧⌘P) does the same as you
move through its themes and fonts.

The theme row has **For: ☀ Light | ☾ Dark**, so you can choose a dark-mode
theme (`theme-dark`) as easily as the main one; the slot in use is marked.

### Quiet writing

**Settings › Quiet writing** (or View › Quiet Writing, or the palette) hides
the lineage line under the editor, the loose-ends line over the list and
Nearby thoughts, all at once. ⌘J still opens a post's lineage, the search's
`is:` and `has:` filters still work, and ⌥⌘U opens Nearby for this sitting.
It's off unless you turn it on. See [Quiet writing](writing.md#quiet-writing).

### Fewer buttons under a post

The chips under an open post fit on one line again. Quote, Reply, Catch up
and Background stay in view; Hopper, Add to shelf, Add to trail, Fork, Link
post, AI reply, Open on web and → Notes are under **⋯ More**. Every key
works as before (h, t, b, q, ⇧C, ⌥⌘B). The Stream groups them the same
way. Not sure which of shelf, hopper, trail, tray or
Background to use? See [Which one do I use?](reading.md#which-one-do-i-use).

### The author's site fills the reading pane

With **Open posts on the author's site** on, the page now takes the whole
reading pane, under the browser's own bar (back, forward, reload, address,
🛡 and open in your browser), instead of sitting in a box between Burrow's
header and the chips. j/k still move through posts and Space still pages
down. It works on Windows now too, instead of opening your default browser.

### Mark all read, and one unread number

- **Mark All Read…** for the source you're looking at: ⇧R on the reading
  screen, Blyg › Mark All Read…, a source's menu, or the palette. It asks
  first ("Mark 37 posts in Rue read?"), never touches your own posts, and
  syncs like any read mark. With a search, it covers what the search shows.
- The list's header, **All unread** and the status bar now count the same
  thing: posts you haven't read, or that changed since you read them, outside
  Background.
- **Posting from the box in Reading waits 3 seconds**: "Posting in 3 s · esc
  cancels · ⌘⏎ posts now". Esc, Cancel or an edit stops it before anything
  is sent.
- Searching the Stream marks the matches and says how many it found.

### Plainer words

- **Reply** is just Reply: no more "new stub". Responses say "replied to
  this", and a reply's line says "↳ reply to".
- The **Mentions** tab is now **Responses**: who quoted, replied to or forked
  your posts. Mentions is still a source in Reading, for posts that name you.
- One control per post for its responses: **On the post's page: Show · Hide
  · Site default**.
- The loose-ends line says "posts not linked yet" and "threads with outdated
  quotes", explains each on hover, and leaves posts younger than a week alone
  (so does `is:orphan`).
- **⋯ More** shows each item's key. The shelf is "Add to Shelf / Remove from
  Shelf" everywhere. Discover says "high activity"; Stale Quotes names the
  quoted post instead of an id.

### Getting started

- The Welcome card says what a blyg is and where to get one, and that you
  can try Burrow on sample data first.
- If you skip setup, the empty list offers **⏎ Connect your blyg… · try
  sample data**, "not connected" in the status bar opens Connect, and
  **Burrow › Connect…** is always in the menu.
- Connect states the blygger-studio version Burrow really needs (0.49.12 or
  later).
- Your first publish says the post goes public at your blyg's address, and
  that published posts can be withdrawn, not deleted.
- The Reading tour has a step for **⋯ More**.

### On Windows

Nine shortcuts typed characters on German, Polish, French or Hungarian
keyboards (Ctrl+Alt is AltGr there), so they move: Quote into a thread is
**Ctrl+Shift+Q**, Link post **Ctrl+Shift+I**, the quote tray
**Ctrl+Shift+T**, Nearby **Ctrl+Shift+U**, Stream **Alt+1**, Reader
**Alt+2** and the sources pane **Alt+S**. Hints and messages that showed Mac
key symbols now spell Windows keys.

### Removed

- **#thicket chat** is gone: not enough people used it.
- **The terminal pane** is gone until it's ready.
- **The web app** ("Burrow in a browser") is gone: it wasn't working well.
  The desktop app on Mac and Windows is Burrow. Releases no longer include
  `Burrow-web.zip`, and the page on serving it from your blyg is gone.
- If your [config file](config.md) still sets `chat-tab`, `terminal` or
  their other keys, Burrow ignores those lines quietly.

## Burrow 0.25.1

A quieter, quicker release: Burrow does less on the UI thread while you read,
and a few display bugs are fixed.

### Snappier reading

When your blyg syncs many things at once, the reading list refreshes once for
the whole burst instead of once per change. The ⌘Y history pane no longer
reads the database while it draws; it refreshes in the background when the
post or its responses change.

### Fixes

- In the ET Book theme, › and ‹ showed as "ffl" and "ffi" (in "Hopper ›",
  menus and elsewhere). The bundled ET Book fonts had the ligatures in those
  characters' places; they now draw the right marks.
- The Writing tour's shelf step could ring nothing if you moved on from
  "Back to writing" with Next. The step now brings the list back itself.

## Burrow 0.25.0

Mentions that say why they're there, Settings with room to breathe, and a web
app that feels like an app: it fills the page and steps from post to post.

### Mentions, and why

**Reading › Mentions** lists the posts that point at you: the ones your blyg
says name you (an @-mention), and the ones Burrow finds itself that quote,
reply to, fork or link to your blyg. A tag on each row says which: *named
you*, *quoted you*, *replied*, *forked you* or *linked you*. The list no
longer shows everything for a moment and then shrinks to a few: your blyg's
last answer is kept, so it's whole from the start. The web app lists and tags
them the same way.

### Settings is a full page

⌘, opens Settings over the whole window instead of a pop-up, and every row of
options and every explanation wraps to fit, at any window width and font.
Esc or ⌘, closes it.

### The web app

- **Post to post.** An open post has **‹ ›** for the previous and next post,
  in the list as you saw it. On a phone or an iPad, swipe sideways across the
  post: left for the next, right for the previous. ↑ ↓ on a keyboard do the
  same.
- **It fills the page** on a laptop or iPad, rather than sitting in a window
  drawn inside the page. Theme and layout are in the title bar, and **Keys**
  lists the shortcuts.
- **On a phone, swiping back from a post** no longer plays the slide twice.

## Burrow 0.24.0

Set a post aside without unfollowing anyone, keep anyone's posts on a shelf
that follows you from the desktop to the studio and the web app, and find
new blygs to read. All three match blygger-studio 0.61.

### Background and Foreground

- **↓ Background** under an open post (or **b**) moves it out of every other
  list: the stream, the feeds, Mentions and the counts. Nothing is marked
  read. **↑ Foreground** brings it back, **↺ Clear my choice** lets the rules
  decide again, and **⇊ Blyg to Background** moves a whole blyg.
- The **Background** list is now your blyg's own, the same one the studio
  shows: what you moved there, blygs you moved there, withdrawn posts and
  your own minor changes. **Settings › Reading › Background** turns the
  minor-change rule off or on.
- The web app has the same chips under an open post, and the rules in
  ⚙ Reading. See [Background and Foreground](reading.md#background-and-foreground).

### The shelf syncs, and holds anyone's posts

- With a blyg on studio 0.61, the shelf syncs: the studio, the web app and
  your other computers share it, and a change made in two places at once is
  merged rather than lost.
- **+ Add to shelf** among a post's chips in Reading puts someone else's
  post on it too, and the new **Shelf** lens in Reading's sources lists the
  shelf in your order. A shelved post stays in Shelf even in Background. See
  [The shelf](writing.md#the-shelf).

### Discover blygs

- **Blyg › Discover Blygs…** (or **Discover…** on the Subscriptions screen)
  lists the blygs on blygger.com's public directory that you don't follow
  yet, newest first, with how active each is. Ones listed since you last
  looked say **new**, and the studio agrees. ⏎ subscribes. Desktop only.
  See [Discover blygs](reading.md#discover-blygs).

### Also

- The Reading tour has steps for Background, adding to the shelf, the Shelf
  lens and Discover, and What's new runs them after the update.
- **Fixed:** the tour card no longer covers the Catch up sheet, and Burrow
  reads the Background list again only when it can have changed.

## Burrow 0.23.0

Catch up on a conversation without reading it backwards. The web app gains
the studio's Mark all read, Posts filters, Updates and Access tokens, shows
your own posts in Reading, keeps Reading in order and up to date while it's
open, and starts faster than the studio.

### Catch up

- **The conversation, oldest first.** A post that quotes a post that quotes
  another is a conversation. Press **⇧C** on the reading screen (or click the
  **Catch up** chip under the post, or Post › Catch Up…, or ⇧C in the lineage
  view) and a sheet lays it out from the start: each post's author, date and
  own words, and how the next one uses it.
- **j/k** move, **⏎** opens a post in the reader, and **w** adds the side
  replies you hold (Whole conversation). Posts this Mac doesn't hold show
  what was quoted of them, and nothing is fetched until you open one.
- **s** asks your AI provider for a short summary, in order and by author,
  shown at the top of the sheet as **AI summary**. It's for you: it never
  goes into a post.
- The Reading tour has a step for it, on the sample conversation. See
  [Catch up](reading.md#catch-up).

### The web app

- **Mark all read**: ✓ Mark all read… in the sources pane (⌃⌥A), or ✓ All
  read on a phone, marks every unread post of the source you're looking at,
  after asking.
- **Filters in Posts**: All · Drafts · Changes · Public · Withdrawn, with
  counts, as the studio's compose page has them (⌃⌥F steps through them).
- **Updates** (⚙ Blyg › Updates): your threads whose quotes have newer
  versions, stalest first, and Refresh, one or all.
- **Access tokens** (⚙ Blyg › Access tokens): what can act as you on your
  blyg, a manual token for a tool (shown once), and revoke one or all.
- **Your own posts in Reading**, as on the desktop: never unread, and nothing
  sent about them.
- **Fixed:** Reading came out shuffled after a big first load; it's now in
  the same order as the desktop and the studio. Posts changed elsewhere show
  within about 15 seconds while the tab is open. And Reading's first page
  shows as soon as it arrives, in about a third of a second with 3,000
  posts to read.
- Some of these need a recent studio; until yours offers them they stay
  hidden or say why. See Using it.

### For contributors

- **Development skills** in `skills/`: plain-Markdown checklists for the
  release, the tour, Windows and macOS, the pre-PR gate and more, for any
  coding agent or person. Thanks to @patwater for the idea.

## Burrow 0.22.0

The browser pane and cross-post now run on Windows. Links in posts open
beside your reading there too, sign-ins stay in the pane's own profile, and
the bundled cross-post posts to Substack Notes, Bluesky and Farcaster from
it, after the same two checks as on the Mac.

### Browser pane and cross-post on Windows

- **Links open beside your reading.** A link in a post opens in the pane, a
  WebView2 with its own profile, so you stay signed in to the sites you use
  across relaunches, apart from the preview. Ctrl+click opens it over the
  whole reading area, Alt+click goes to your default browser, and
  Ctrl+Shift+B hides it and brings it back. The pane's other keys are the
  Mac's with Ctrl.
- **cross-post works there too.** Turn it on as on the Mac: each site is its
  own permission, the palette's **Open …** rows let you sign in by hand, and
  nothing posts until you click Post on the second sheet. If a site's
  composer won't take the text, it's left on your clipboard for you to paste.
- **Not on Windows yet:** ad and tracker blocking (🛡 is greyed out) and
  "Open posts on the author's site".

## Burrow 0.21.0

Read a blyg as its author styled it, list where else your posts appear,
cross-post to Bluesky and Farcaster, and sync with far less load on your blyg.
Protocol 0.4's latest revisions are in too. The tour is now a quick tour of
the essentials plus nine feature tours, picked from its first screen, and
What's new runs just the new steps.

### Reading

- **Open posts on the author's site.** Turn it on in Settings › Reading, and an
  opened post shows its own page, styled by its author, where Burrow's reader
  was. j/k still move, Space pages down, and the post still counts as read.
  **Burrow reader | Author's site** above the post switches that one view, and
  a subscription's menu can always or never open its posts this way. Posts
  without a page of their own stay in Burrow's reader. The web app has the
  same choice under ⚙ Reading.
- **Changelogs.** An opened post can show its latest note, its full history,
  or an AI summary of its notes (Settings › Reading › Changelog). A summary is
  written only when you open the post and is labelled as the model's, not the
  author's words. Needs blygger-studio 0.58 or later.
- **Also posted at.** When another blyg lists where else a post appears, the
  reader shows plain "Also posted at …" links. Burrow never fetches them.

### Writing and cross-posting

- **Copies elsewhere.** Post › Copies Elsewhere… lists where else a published
  post appears, saved on your blyg without a new version. It appears once your
  blyg's studio supports it.
- **Bluesky and Farcaster.** The bundled cross-post can now post to Bluesky
  and Farcaster as well as Substack Notes, each with its own permission. The
  copy's link goes on the post's Copies Elsewhere list, or one click on
  **Record copy** adds it. Thanks to @patwater ([#69](https://github.com/aneeshsathe/blygger-desktop/pull/69)).
- **Typed `[[` stays text.** `bracket-picker` now defaults to `quotes`: only
  `![[` at the start of a line opens the picker, and ⌘K always does. Set
  `bracket-picker = on` for the old behaviour.
- **A fragment can't quote.** A `![[…]]` line in a fragment is refused at
  publish, with a note to quote from a thread or put the line in code.
- Burrow remembers the extension permissions you decline, and asks again only
  when an extension asks for something new.

### Sync and the protocol

- **Less load on your blyg.** A thumb or hopper change on another device no
  longer re-reads your whole reading list, and the background full sync backs
  off to every 2 hours while nothing changes. On Cloudflare's free D1 plan, add
  `sync-cadence = low` to your [config file](config.md). When the blyg returns
  a server error, Burrow backs off and says "blyg unavailable" quietly.
- **Unicode.** Text you write is saved clean and composed (NFC), shortened
  text never cuts a character in half, international blyg addresses show
  their `xn--` form, and quotes from right-to-left text can't reorder the
  words around them. A new `lang` setting marks the preview's language.

## Burrow 0.20.0

Your notes stay open while you write, the panes beside the editor resize, and
the web app shows its features instead of hiding them. The tour's new step
starts at the side tabs.

### Writing beside your notes

- **Notes stay open.** The notes are a pane at the window's right edge, beside
  the editor, not an overlay: clicking or typing in your draft no longer
  closes them. ⇧⌘N moves into the notes, esc goes back to your draft and
  leaves them open, and × or ⇧⌘N from inside closes them. Quote into post and
  Copy verbatim still land at the caret.
- **Side tabs.** A slim bar at the right edge has a Notes tab and a Nearby
  tab. Nearby thoughts is now a drawer too: closed until you open it (its tab,
  or ⌥⌘U), and open until you close it. Focus mode hides the bar.
- **Resize.** Drag the line between the editor and the ⌘E preview, or a
  pane's edge. A double-click resets it. Burrow remembers the sizes, and
  whether the notes and Nearby were open.

### Burrow in a browser

- **Nothing hides in a corner.** On a phone, a fourth tab, **Blyg**, lists
  Settings, Mentions, Hoppers, Subscribe, Subscriptions, Peek, History, your
  shelf and the theme. The Read tab has named buttons under its search, and a
  post you're reading has Quote, Reply, Hopper, Copy link, Unread and Fork in
  a row. On a desk, a **Blyg** view (⌃3) holds the same list, and an action
  row over the editor names what you can do with the post.
- **Serve it from your own blyg.** Each release now includes the web app as
  `Burrow-web-<version>.zip`, covered by the signed checksums.
  Burrow on your own blyg walks you, or your AI agent,
  through putting it at `/burrow/` on your blyg.

## Burrow 0.19.0

Burrow now does what Studio does, so you can run your blyg from Burrow alone,
on your Mac or PC and in a browser. The tour's new steps start at Blyg › Site….

### Running your blyg (Blyg menu)

- **Site…**: your blyg's public pages. Pick the theme (one of Studio's, or
  design your own with a live preview and contrast warnings), the typeface,
  a front page, the home page's order, the posts path, the menus on every
  page, your avatar and addresses, collection feeds, and which of Studio's
  extensions are on. When your blyg's studio has an update, the status bar
  says so. Nothing changes on your blyg until you press Save.
- **Contacts…**: your blyg's address book. Search, add, edit, check and
  remove people. Post › Add Author to Contacts… adds whoever wrote the post
  in front of you, and subscribing to a blyg offers to add it. An `@handle`
  in the preview shows as the link your blyg publishes.
- **Client Access…**: every app and token that can act as you on your blyg,
  Burrow included. Make a token (shown once) or revoke any of them.
- **AI on Your Blyg…**: your blyg's own AI (a model per job, house style,
  automatic change notes), apart from Burrow's own AI in Settings › AI.
  When it's set up, the publish sheet drafts the version note (⌥⌘N) and
  says whether the change looks like a typo, minor or major. You edit and
  confirm both.
- **Stale Quotes…**: threads whose quoted posts have newer versions are
  marked ↻ in Posts; this sheet refreshes their quotes. `is:stale-quote`
  finds them in the search.
- **Signals…**: your likes, dislikes and private activity log, with no counts.

### Reading and writing

- Mentions has **Received** and **Sent**: the Webmentions your blyg sent and
  where each one stands.
- Subscriptions show when each was last polled and why one is failing.
- New smart feeds: **Thumbed down**, **Threads** and **Fragments**.
- ⌘Y shows **Changes from vN**: a word diff between versions of your post.
- A pasted or dropped image asks for its **alt text**. **Post › Copy Link**
  copies a post's address.

### Burrow in a browser

The web app does most of what Studio does, and stays fast on a phone. It runs
from your own blyg at `/burrow/`; Studio doesn't serve it yet, so
Burrow on your own blyg shows how to add it:

- **Reading**: sources (smart feeds, Mentions, hoppers, subscriptions) with a
  Threads / Fragments lens; subscriptions (subscribe with a preview, pause,
  rename, check now, unsubscribe, OPML import and export); mentions received
  and sent; hoppers (make, rename, describe, public or private, delete);
  👍 / 👎; Peek at a post from a blyg you don't follow; your browsing history.
- **Writing**: images with alt text (photo picker, paste, drop); versions (as
  published, a word diff, restore, pin); withdraw; fork a pinned version; TK
  generation; the publish sheet's drafted note and kind of change; your
  blyg's settings; your contacts in the `@` list.

## Burrow 0.18.1

A patch release: fixes, nothing new to learn.

- What's new after an update is now this page. The card that used to list everything had grown too long to fit (and didn't scroll); it now links here, and so does the status bar's "What's new".
- Nearby thoughts: ⌥↑/⌥↓, ⌥⏎ (link) and ⌥⇧⏎ (quote) keep working after you click a row in the rail. Rest the pointer on a row to see the post. The rail says when it's matching shared phrases only and why, and tries the model again while you write.
- Burrow in a browser is fast with thousands of posts to read and no longer heats a phone: only the screen you're on is drawn, lists load a page at a time as you scroll, and a refresh reads only what changed. Opening a post on a phone no longer goes blank after a second.
- Burrow in a browser works on a blyg served under a path (`{mount}/burrow/`), not only at the host root.

## Burrow 0.18.0

- The shelf: ⌥⌘B keeps a post you keep updating (a /now page, a reading log) at the top of the list, marked 📚. ⌘B opens the shelf; 1–9 opens a post on it, ⌥↑/⌥↓ reorder it. It's kept on this Mac for now.
- Lineage while you write: a quiet line under the editor shows the open post's lineage glyph, what it draws on and what draws on it. A click opens the lists; ⌘J opens the lineage sheet for your own post.
- The lineage sheet zooms out: − shows the neighbourhood two hops each way, coloured by relation. ⏎ re-centres on a post, ⌫ walks back, + returns to the list.
- Hover cards: rest the pointer on a [[…]] or ![[…]] in the editor (or a quote or link in the Stream) to see what it is; “label it” names an unlabelled link. ⌘-click opens the post.
- #thicket (⇧⌘I), an experimental chat tab: talk with other Burrow users on Libera.Chat (IRC), with unread and mention marks and a notification when you're mentioned. Nothing connects until you set it up, Settings hides it, and it may be removed.
- A terminal pane (⌃`, experimental): your own shell under your posts, for a CLI agent, git or wrangler. It gets nothing of Burrow's (no token, no BLYGGER_* variable); ⇧⌘T sends the editor's selection to it, quoted.
- The command palette (⇧⌘P): every action, theme, font, blyg, hopper and post by name, each with its key; ⏎ runs it, ⌘⏎ keeps the palette open. Extensions are its Extensions group, and Post › Extensions… still lists them.
- Focus mode (⌥⌘F, View › Focus): just the editor, the line you're on held steady, other paragraphs dimmed, a hairline with the sync dot and this sitting's words. esc leaves; focus-line and focus-fade tune it.
- Serendipity, off unless you turn it on (Settings › Serendipity): ⌘N's empty editor shows one of your older posts; q quotes, l links, o opens, r another, and typing sends it away.
- Small motion: a published post's row settles, the sync dot and the counter ease between colours, the list crossfades when you switch blygs (none of it with Reduce Motion on). sounds = quiet adds a quiet system sound on publish and capture.
- Trails: t in Reading adds the post to a trail, with a word on why; ⇧T starts another. Trails are listed with your sources, and ⌥⌘T writes one as a thread of quotes in a new draft. Nothing is published.
- Drag a post into what you're writing to quote it (a link in a fragment), or onto the omnibar to start a thread. q or ⌥⌘K keeps it on the quote tray above the status bar, and ⌘K lists the tray first.
- Split view: ⌥⌘⏎ opens the selected post beside the one you're writing (yours editable, anyone else's read-only); ⌥⌘[ and ⌥⌘] move between them.
- Nearby thoughts: a rail beside the editor shows your posts, and posts you hold, that say what your paragraph says. ⌥⏎ links the shared phrase, ⌥⇧⏎ quotes it; ⌥⌘U hides the rail. Settings › Nearby adds a 31 MB model that runs on this Mac and matches meaning, not just words.
- Loose ends: the search reads is:orphan, is:draft, is:stale, is:leaf, has:tk, links:, quotes:, kind: and v:. With the search empty, a quiet line over the list says what's loose, in words (2 orphans · 1 ungenerated TK); a click filters.
- Capture from anywhere: select text in any app and choose Services › Capture in Burrow to open quick capture with it quoted. A web address pasted into the search starts a fragment with that link, titled from the page.
- Your contacts come first in the @ list; where your blyg turns @handle into a link (studio 0.56), picking one writes @handle, and publish says which handles it couldn't resolve. Reading has a Mentions feed under All unread.

## Burrow 0.17.0

- Burrow stays quick with thousands of posts in Reading: a sync that finds nothing new no longer holds up the window, and lists, search and marking posts read are many times faster.
- Pick several posts and press h to put them all in a hopper at once. A hopper lists its posts in its own order, the most recently added first.
- The reader follows Burrow's theme, not the Mac's. bracket-picker = quotes (or off) in the config stops typing [[ from opening the post picker.
- Switching blygs is safer: nothing from the blyg you left reaches the one you're on, and the switcher keys work on Windows.

## Burrow 0.16.0

- Burrow now needs blygger-studio 0.49.12 or later. On an older blyg, nothing syncs until it's updated; your posts stay on this computer and are sent afterwards.
- A post edited in two places is never overwritten: when it changed on your blyg too, Burrow shows both copies and you choose which to keep, or keep both.
- Long reading lists come in pages, and nothing is removed from this computer until the whole list has been read.

## Burrow 0.15.0

- Hoppers: your blyg's collections of posts, yours and others', are listed under Hoppers in the Reader's sources. Pick one to list its posts.
- h on the reading screen, ⌥⌘P, or Hopper › on a post puts it in a hopper or takes it out; New Hopper… makes one and adds the post. Adds made offline are sent later.
- Right-click a hopper to rename it, describe it, make it public (it gets a page on your blyg) or private, or delete it. Deleting a hopper never touches its posts.

## Burrow 0.14.0

- Several blygs: click the blyg's name in the title bar, or press ⌃⌘0, to switch, add one or sign out of one; ⌃⌘1–⌃⌘9 jump straight to one. Each keeps its own posts and reading.
- Burrow opens on Reading now. ⌘R goes to your posts and back.
- Write while you read: the box at the foot of Reading posts a fragment (⌘⏎) or keeps a draft (⌘D). c or ⇧⌘K puts the caret in it; esc keeps your text.
- A revised post leads with what changed in the stream: “V3: …”, from its author's changelog.
- Follow the thicket: in the reader, a quote, a stub's “responds to” line or a link to a blyg post opens that post. The breadcrumb shows the path; ⌘[ steps back.
- ⇧⌘H lists where following links has taken you. It's private, and never published.
- Withdrawn posts are listed under Background in the Reader, and nowhere else.
- A stub's passage is chosen in the preview: select it inside the quote, then ❝ quote only this or ⇧⌘D. The separate chooser is gone.

## Burrow 0.13.0

- Links have labels: [[ and ![[ write [[id | label]], the post's title (or its heading). The label is the link's text on the page, so edit the words after | to rename it; a quote's note is yours only. Rows lead with the title.
- Discard changes: a published post with unpublished edits goes back to the version it published with ⌥⌘Z, Post › Discard Changes…, the toolbar's eraser or ⌘Y. It asks first; the public post never changes.
- Your own posts: Your blyg is a Reading source, never unread or counted. A published post in Posts offers Reply · new stub, Quote into a thread and Link post above its text; Fork this pin in ⌘Y forks one.
- Labelled links need blygger-studio 0.47. On an older blyg only posts with them wait: Burrow says “Your blyg needs updating”, links to how, and publishing offers to write the links bare.

## Burrow 0.12.0

- Burrow works with a stock blyg: an unmodified blygger-studio 0.40 or later, no server patches. Reading, read marks, lineage and citations all sync.
- Sign in with browser, or with a token from Studio › More › Client access (allow reading:state so read marks sync). The old server owner token is gone from sign-in.
- If your blyg refuses Burrow's sign-in, Burrow stops syncing, keeps every change waiting, and opens the sign-in sheet to say why.
- Publishing warns when generated text left a ![[…]] on its own line that its instruction didn't ask for: it would quote that post and notify its author. The preview shows the quote.
- In the Reader, text a blyg marks as generated says, on hover and at the end of the post, that the mark is the publisher's own disclosure, not verified.
- A post that drew on yours for generated text is listed as “drew on this”.

## Burrow 0.11.0

- reading-time and inspect, two bundled extensions (off until you turn them on): “· 3 min” on each post you read, and ⋯ › inspect for the record behind it.
- The lineage glyph, ⌘J and the ring now count: how many posts a post draws on, and how many draw on it.
- Bring your feeds from another reader: Blyg › Import Subscriptions from OPML… (and Export). They land in an Imported feeds folder in the Reader.
- markdown-notes takes several folders, and none until you choose one: Add folder… in the drawer's Notes tab, or Settings › Notes folders.
- cross-post runs in the side pane, and you can fold the pane mid-run: the status bar says “macro running · show pane”.
- ⇧⌘P › Manage extensions can Turn off an extension or Forget its permissions; ⌘⌫ turns one off from the permission sheet.
- Sign in again once after this update so read state keeps syncing between your Macs (studio 0.39 or later): Burrow › Disconnect…, keep the local copy, then Sign in with browser. An API token needs a new one with reading:state.

## Burrow 0.10.0

- Extensions: ⇧⌘P lists what they offer; Burrow asks before one may do anything, and none can publish or see your sign-in.
- markdown-notes opens a folder of Markdown notes in the Notes drawer: search, edit, and quote a note into your post.
- cross-post puts a published post on Substack Notes from the browser pane, after you check the text twice.
- ⌘N opens an empty editor; it's kept on this Mac until ⌘D makes it a draft.
- ✂ Clip (⇧⌘C) in the browser pane quotes the page into a draft.

## Burrow 0.9.0

- Sign in with your browser: Burrow asks your studio for access and renews it.
- In the Reader, ⌘-click, ⇧-click and ⌘A pick posts; r and u mark them read or unread.
- Reply starts a stub quoting the whole post; choose a passage in the stub with quote a passage instead.
- [[ and ![[ open a full-text picker over your posts and the ones you read.
- Rename a subscription, or hand it back to its own name; ⇧⌘R checks every feed.

## Burrow 0.8.0

- Lineage: a glyph beside each post's name shows which kinds of post it draws on and which draw on it (fork, reply, quote).
- ⌘J opens a post's lineage: what it draws on above, its responses below. Walk it one step at a time with ⏎ and ⌫.
- Space on the post in the middle opens its actions on a ring: fork, reply, quote, link post, versions, open.
- One response per post: a reply that also quotes is listed once, as a reply, and a reply to a passage says so.

