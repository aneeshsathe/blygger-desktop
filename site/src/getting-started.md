# Getting started

## First launch

The first launch opens a short setup: a welcome (which says what a blyg is,
with a link to [blygger.org](https://blygger.org)), **Connect your blyg** (or
*Skip, just try it with sample data*), **AI** (off until you switch a provider
on; installed `claude` / `codex` CLIs are detected), and **Buttons or
keyboard?** (`show-buttons`). esc skips it at any step. If you skip
connecting, **Blyg › Connect…** (or "Connect" in the command palette) opens
the Connect sheet whenever you're ready.

Skipped it without connecting? The empty list says **⏎ Connect your blyg… ·
try sample data**: ⏎ (or a click) opens Connect, and the other half runs the
session on sample data. **not connected** in the status bar opens Connect
too.

Then comes an optional **interactive tour** of the real window: each step
highlights a part of it and waits for you to press the key (⌘N, ⌃⌘T, ⌘⏎, ⌘3,
⌃⌘G, ⌘Y, ⌘R, ⌃⌘J, ⌘K, ⌃⌘K, ⌃⌘P, ⇧⌘F…). The first tour screen offers:

- **Quick tour** (⏎): the essentials in a couple of minutes: search, a new
  post, autosave, fragments and threads, publishing, versions, reading, and
  notes beside your draft. Its last card lists the feature tours.
- **Feature tours** (1–9, or a click): Writing; AI and TK; Publishing and
  versions; Reading; Hoppers, lineage and quotes; Notes, browser and capture;
  Extensions and cross-post; Your blyg; Workspace. Each says how many steps it
  has, and a tour you've walked to the end is ticked. When one ends, **Back to
  the tours** picks another, or **Done** ends.
- **Skip** (esc).

The bundled markdown-notes, reading-time and inspect run on sample notes
during the tour, even if yours are off. The tour runs on sample data, so your
own blyg isn't touched, nothing it does changes your config file, and your
posts come back when it ends. The same choice opens from **Help › Burrow
Tutorial** or **Settings (⌘,) › Help › Take a tour…**, and
`tutorial-on-launch = true` shows it every time.

**After an update**, the first launch opens the tour on a **What's new**
card: ⏎ runs just the steps that teach the new things (each says **NEW IN**
its version), **Choose a tour…** opens the tours, and esc skips it. If your read marks stop syncing between Macs after an update, see
[the FAQ](faq.md#do-i-need-to-sign-in-again-after-updating).

**Coming from another feed reader?** File › Import Subscriptions from OPML…
brings its feeds along (see the [FAQ](faq.md#can-i-bring-my-feeds-from-another-reader)).

![What's new after an update](screenshots/whats-new.png)

| | |
|---|---|
| ![Onboarding](screenshots/onboarding.png) | ![The tour](screenshots/tutorial.png) |

## Connecting your blyg

Burrow works with any blyg running blygger-studio 0.49.12 or later, stock and
unmodified: no server patches. On an older blyg nothing syncs until it's
updated, and Burrow tells you so (see [Server requirements](server.md)).
No blyg yet? Try the app on the sample data.

The Connect step asks for your blyg's address (such as
`https://blyg.example.com`, including any path it lives under) and how to sign
in:

- **Sign in with browser** (the default): your browser
  opens your studio's sign-in and asks you to allow Burrow. Burrow keeps the
  grant in your Keychain and renews it in the background, which keeps it
  going for as long as you use Burrow. If it goes unused for 90 days (30
  days after your studio sign-in on a studio before 0.84), or
  if you revoke it (**Blyg › Client Access…** in Burrow, or **More › Client
  access** in the studio), it asks you to sign in again.
- **API token**: make one in your studio under **More › Client access**
  (REST API, with every permission; allow **reading:state** so read marks
  sync) and paste it. It lasts 30 days. Once Burrow is connected,
  **Blyg › Client Access…** makes one too (**Create a Manual Token…**).
- **Studio password**, as a fallback.

It checks them with the server before saving anything, and says plainly what's
wrong:

- the address can't be reached;
- the password or the token is wrong, or the token lacks a permission (it
  names which);
- there's no studio sign-in at that address;
- the server is older than blygger-studio 0.49.12 (update the studio first).

The sign-in, token or password then goes in your Keychain and the address into the
config file as `blyg-url`, and the app loads your posts. If a connected blyg
later runs a studio older than 0.49.12, Burrow says "Your blyg needs updating"
(and when it starts), keeps a notice in the status bar with an **Update your
blyg** link, and syncs nothing until it's updated. **Blyg › Log Out…** forgets
both, and can also delete the local copy.

If your blyg later refuses Burrow's sign-in (a token expired or was revoked,
or the server changed), Burrow stops syncing instead of retrying, keeps every
change waiting on your Mac, and opens the sign-in sheet to say why. Signing in
again sends what waited.

**Blyg › Client Access…** lists every sign-in and token that can act as you
on your blyg, under **Authorizations**, in the studio's words: a manual
token says when it **expires**, and a browser sign-in when it was **last
renewed** and when it **ends if unused**. Revoke any one there, or all of
them with **Revoke All Client Access…**.

### The private-posts permission

A blyg on blygger-studio 0.73 or later keeps its private posts behind a
permission of their own, and a sign-in made before that studio hasn't got it.
Such a sign-in isn't refused: a private post is simply absent from the lists
the blyg serves, which is indistinguishable from a post that was deleted. So
while that permission is missing, Burrow keeps syncing but never deletes a
post of yours for being absent from a list, and says so once a session.

To grant it, sign in again from **Blyg › Connect…** allowing every
permission, or make a token with the private permission in
**Blyg › Client Access…**. The next check starts pruning again; Burrow
doesn't need restarting. Burrow only asks for this when your blyg actually
offers the permission, which it reads from the blyg's sign-in metadata rather
than from the studio's version number, so an older blyg is unaffected and
never nags.

| | |
|---|---|
| ![Connected to a blyg](screenshots/live-list.png) | ![Checking the token](screenshots/connect-check.png) |

### Setting up your blyg

Your blyg's studio has a walk through its settings for a new owner, and
Burrow offers the same one: **Blyg › Set Up Your Blyg…**. It's about your
blyg, not about Burrow (that's the tour, under Help). Its steps are the
studio's (**You**, **Mode**, **Look**, **Home page**, **Reading**,
**Writing and AI**, **Others**), one at a time, then **Review**. Each
setting shows what it is now; change one and it says what it was, with
**Keep it** to put it back. Nothing is saved until Review, where **Save and
finish** writes your changes at once and marks setup done on your blyg, as
the studio does; **Skip setup and keep everything as it is** marks it done
and changes nothing. After a save, **Discover Blygs** helps you find a few
blygs to read.

Burrow sets the settings it carries (title, name, bio, links, canonical
address, time zone, Mode, picker typing, highlighting generated text,
accepting mentions, showing responses); each step names the rest, which
you set in your studio's Settings.

After a sync, Burrow offers the walk once a launch if your blyg was never
set up. When your studio is updated with new settings, it offers **What's
new**: a walk of only the steps with settings added since you last finished
or skipped one (in Burrow or in the studio), each marked new, with **Walk
through everything** beside it.

## Several blygs

You can write to more than one blyg from one Burrow. The blyg's name in the
title bar is the blyg you're writing to: click it, or press ⌃⌘0 (Blyg ›
Switch Blyg…), to see every blyg you're signed in to. Press a number, or
⌃⌘1–⌃⌘9 from anywhere, to switch. On Windows those are Ctrl+Shift+L and
Ctrl+Shift+1–9. **Add a blyg…** signs in to another without leaving the
first. Burrow keeps one blyg per host: a second blyg on the same host (at
another port or path) needs you to log out of the first.

Each blyg keeps its own posts, drafts and reading on your Mac, and its own
sign-in in the Keychain. Switching saves what you're typing first. Changes
waiting to sync on one blyg sync when you switch back to it. **Blyg ›
Manage Blygs…** logs you out of a blyg, keeping or deleting its local copy,
and **Blyg › Log Out…** logs out of the one you're writing to.

In the [config file](config.md), `blyg-url` is the blyg you're writing to
and `blyg` lines list them all (written once you have two). From the command
line, `blygger +list-blygs` lists them.

## The window

There's one window. At the top is the **omnibar**: type to filter your posts,
↑/↓ to preview each one, ⏎ to open it, and ⏎ with no match to start a new
draft with what you typed. ⌘N opens an empty editor for a new post (a
scratch note until you make it a draft). esc goes back to the omnibar. The **status bar**
at the bottom shows the post's kind (`◦ fragment` or `≡ thread`, click to
switch), the character count, the sync state (`synced`, `saved on this Mac`,
`syncing…`, `offline · N changes waiting`) and the version (`draft`,
`public v3`, `public v3 · unpublished edits`).

A quiet **toolbar** in the title bar has three groups: the three views
(Write, Preview, Full editor); what you do to a post (New, Make draft,
Generate, Discard (changes, or a draft) or Withdraw, Quick capture); and Search (the
omnibar, ⌘L; on Reading it searches Reading, as ⌘F does), Versions and
Publish, the one prominent button, in your accent colour. Every tooltip shows
the shortcut, so the buttons teach the keys, and a greyed-out button says why
("Too long for a fragment. ⌃⌘T makes it a thread"). The row drops its labels
before it hides the window's title; narrow windows get icons only, and where
even those don't fit, the last buttons go into a **»** menu at the end of the
row.
`show-buttons = false` (or Settings, ⌘,) gives the keyboard-only window.

The **menus** are a Mac app's, in the usual order: Burrow, File, Edit,
Format, View, Blyg, Post, Window, Help. Blyg holds your blyg and what you
read (with Feeds, Subscribe, Agentic Feed and Upkeep submenus); Post holds
what you do to the post in front of you (with a Tangle submenu for quoting
and linking). A menu item that turns something on shows a check mark while
it's on. On Windows the **Menu** button has the same menus,
with Settings, Check for Updates and Exit under File and About Burrow at the
end of Help. Every command is in the command palette too (⌃⌘P; Ctrl+Shift+P on
Windows), which also finds a renamed command by its old name.

**The posts list's width.** Drag the line between the posts list and the
editor to make the list wider or narrower; a double-click puts the usual
width back, and Burrow keeps the one you chose. **View › Wider List** and
**Narrower List** do it a step at a time from the keyboard.

| | |
|---|---|
| ![The toolbar](screenshots/toolbar.png) | ![The toolbar in a narrow window](screenshots/toolbar-narrow.png) |

⌘R switches to [reading](reading.md), and ⌘R again comes back to your posts.
Every shortcut is listed in [Keyboard shortcuts](keys.md).

The window reopens where you left it, at the same size and on the same display
(the main one, if that display is gone), and on what you had open: the screen
you were on, the post in the editor, the reading source and the post open in
it, and how far each list was scrolled. A source you've since removed reopens
as the Feed, and a reading post you'd marked unread is chosen in the list, not
opened (opening it would mark it read). Launched on another blyg, only the
screen comes back, and with nothing to come back to it starts on Reading. On
a Mac, ⌘W closes it and leaves Burrow running: a click on the Dock
icon opens it again, and the icon's menu (right-click) has New Post, Quick
Capture, Reading and Resync All Feeds.

## Settings

Settings (⌘,) is a window of its own, **Burrow Settings** (esc or ⌘W closes
it, and a second ⌘, brings it to the front). It opens where you left it, after
a relaunch too, and covers the common options: the writing and interface fonts and
sizes, theme, layout, quiet writing, buttons, Nearby, the quick-capture
hotkey, [notifications](links-and-sharing.md#notifications), AI accounts,
extensions, and the tutorial (Help). On a blyg that offers them, it also
has your blyg's reading rules, quote refresh (HOUSEKEEPING) and video clips.
⇥ and ⇧⇥ go through every control, and ⏎ or Space presses one. Everything
is also in the plain-text [config file](config.md), which Settings writes back to without touching your
comments.

Burrow comes with a Tufte-style light and dark look, and other themes, among
them a pair that looks like the Mac's own apps. Every light theme has a dark
pair it turns into when your system goes dark (Cutaway turns into Fortress,
Shola into Shola at night), unless you choose a dark theme of your own (see
[Themes](themes.md)). There are switchable writing and interface fonts:
Literata, Inter, Source Serif 4, iA Writer Quattro and ET Book are bundled, and system
fonts such as New York, Charter, SF Pro and Menlo work too
(`blygger +list-fonts` lists them).

There are two sizes. **Writing size** is the posts you write and read, and
⌘+, ⌘− and ⌘0 change it from anywhere. **Interface size** is everything
around them (the toolbar, lists, sheets and Settings), from 100% to 200%.

You can try a font, size or theme before keeping it: rest the pointer on it,
or move with ⇥ and the arrow keys, and the whole window and the Preview at
the top of Settings take it on. A click or ⏎ keeps it; esc puts yours back
(see [Themes](themes.md#choosing-a-theme)).

![The Settings window](screenshots/settings.png)

## Undo

**Edit › Undo** (⌘Z) takes back the last command, and its name says which:
*Undo Mark All Read*, *Undo Save to Saved*, *Undo Add to Hopper*, *Undo Add
to Tray*. Read marks (one post's, or Mark All Read's), Saved, hoppers and the
tray undo, and **Edit › Redo** (⇧⌘Z; Ctrl+Y on Windows) does it again. Undo
brings you back to what it restored and marks it for a moment. In a text
field, ⌘Z undoes your typing instead. Because these undo, Mark All Read no
longer asks first. Discarding a draft still does: the blyg deletes it for good.

## Accessibility

**Larger text.** Settings › INTERFACE SIZE goes to 200%, and Writing size to
38 px (see [Settings](#settings)). At the largest interface sizes, the words in
the lineage and neighbourhood drawings may not fit their shapes.

**The keyboard.** ⇥ and ⇧⇥ go round the window's panes and fields, and a ring
shows the pane that has the keys. The editor keeps ⇥ for a tab character; ⌃⇥
and ⌃⇧⇥ leave it. A sheet keeps ⇥ inside itself until it closes. See
[Moving between the panes](keys.md#moving-between-the-panes).

**Screen readers.** Buttons, lists, tabs, sheets and fields have names and
roles for VoiceOver on a Mac and Narrator on Windows. In Reading, a post's
headings, text, quotes, links and pictures (by their description) are read in
order. Publishing, failures, notices and going offline or coming back are
announced, and so is the row ↑/↓ reach while the keyboard is in a search field.
Some things don't work yet:

- Writing with a screen reader hasn't been tried. The editor gives VoiceOver its
  text and caret, but how well writing that way works isn't known.
- On a Mac, VoiceOver can't read web pages inside Burrow: the browser pane, a
  post on its author's site, the editor's preview.
- In the quote picker (⌘K), ↑ and ↓ don't say which post they reach.
- Keys aren't announced with the buttons that have them.

Most of this has been checked by automated tests. VoiceOver has been tried on
posts in Reading only, and Narrator not at all. [Reports](faq.md#how-do-i-report-a-bug) of what doesn't work are
welcome.

**Display settings.** Burrow follows these settings of your system, and
notices a change without a restart:

| macOS (System Settings › Accessibility) | Windows | In Burrow |
|---|---|---|
| Increase Contrast | A contrast theme | Stronger text, lines and edges, and no ornaments, in every theme |
| Reduce Transparency | Transparency effects, off | Sheets, menus and notices are solid |
| Differentiate Without Colour | (none) | Unread and edited marks have different shapes |
| Reduce Motion | (not read yet) | Things fade or hold still instead of sliding |

The accent colour follows your system too, in the plain themes (see
[The accent colour](themes.md#the-accent-colour)).

## Help, the error log and backups

The **Help** menu has **Burrow Help** (⌘?; F1 on Windows), which opens this
guide, **Keyboard Shortcuts**, **Release Notes**, **Burrow Tutorial** and
**Report an Issue…**. **Help › Error Log…** lists the errors Burrow showed
lately, kept across relaunches, with **Copy diagnostics** for a bug report
(see [How do I report a bug?](faq.md#how-do-i-report-a-bug)).

**File › Download Backup…** opens your blyg's backup (every post, version,
setting and file) in your browser, where you're signed in to your studio
(see [Is my data safe?](faq.md#is-my-data-safe-where-is-it)).

## Offline, and conflicts

Nothing waits on the network. Every keystroke is saved on your Mac first;
edits sync shortly after you stop typing, and queue up while you're offline.
The status bar shows how many changes are waiting.

When the server changed under you (say, you edited the same post in the web
studio), a side-by-side sheet shows **On this Mac** and **On the server**:
press 1 to keep yours, 2 to take the server's, or 3 to keep both.
If you close the sheet without choosing, the post stays in conflict and
waits: the status bar says **sync conflict · resolve…** while it's open,
and clicking that (or trying to publish or withdraw it) shows the sheet
again.

| | |
|---|---|
| ![Offline](screenshots/offline.png) | ![A conflict](screenshots/conflict.png) |
