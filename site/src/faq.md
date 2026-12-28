# FAQ

### Why is it called Burrow, when everything says "blygger"?

Burrow is a blygger client: a client for the Blygger protocol. It was called
Blygger Desktop up to 0.6.0. Only the name you see changed. The bundle ID, the
`blygger` command, the config path (`~/.config/blygger/config`), the
`BLYGGER_*` environment variables, the data folder and the Keychain items kept
the old name, so existing installs carry on without migrating. See
[The rename](install.md#the-rename).

### My app is still called Blygger.app in Finder.

That's expected if it updated itself from 0.6.0 or earlier: the updater
replaces the app where it is, so the file keeps its name while being Burrow
inside. Run the [one-line installer](install.md) to get `Burrow.app`, or
rename it while it isn't running. See
[Blygger.app → Burrow.app](install.md#blyggerapp--burrowapp).

### Can I use Burrow with a stock Blygger blog?

Yes. Burrow needs blygger-studio 0.49.12 or later, stock and unpatched.
Sign in with your browser, an API token from the studio's Client access page
(or, once connected, Burrow's **Blyg › Client Access…**), or your studio
password. On an older blyg nothing syncs: your posts stay on
your Mac, and Burrow says the blyg needs updating, then sends everything once
it is. See [Server requirements](server.md).

### Is my data safe? Where is it?

Your posts live on your blyg; Burrow keeps a local copy in
`~/Library/Application Support/org.blygger.desktop/`, so everything works
offline. Scratch notes and the notes pane stay on your Mac until you make
them drafts. Your sign-in (browser grant, token or password) and AI keys are in the macOS Keychain, never in
a file, and never logged.

Burrow is vibecoded and provided as is, with no warranty. Keep backups of
your blyg.

**File › Download Backup…** opens your blyg's backup in your browser: every
post, version, setting and file as one .tar, from your studio. The studio
gives the backup only to your browser's studio sign-in, never to an app's
token, so Burrow can't download it itself. If you aren't signed in there,
your blyg says "Sign in to download a backup.": sign in to your studio in
that browser, then choose the item again. In the web app it's **Download
backup** in the Blyg hub.

### Does Burrow send anything anywhere else?

Only what a feature needs, when you use it:

- your blyg, with your sign-in;
- other blygs' **public** files, without your token, when you open a profile
  or a quoted post you don't hold;
- GitHub, about once a day, to check for updates (`auto-update = off` stops
  it);
- the AI provider you switched on, only when you ask it to generate;
- the filter lists for the browser pane's content blocking, about once a
  week (`content-blocking = false` stops it);
- blygger.com's public directory, when you open **Discover Blygs…**;
- Hugging Face, once, if you choose the on-device model for Nearby
  thoughts (`nearby-embedder = local`), or the embeddings server you name
  in `nearby-endpoint`;
- the sites behind links you open, images in posts, and YouTube (through
  `youtube-nocookie.com`) when you click a video.

Notifications, if you turn them on, are shown by your Mac; nothing about
them leaves it.

Burrow has no analytics or telemetry.

### Why can't I delete a published post?

Blygger doesn't delete published work. **Post › Withdraw…** withdraws it: the
post stays listed as withdrawn, visibly, and that can't be undone. Drafts and
scratch notes can be deleted (⇧⌘⌫).

### Why can't I fork this post?

Forking descends only from **pinned** versions. Pick a pin in the post's
version pill (`‹ vN ▾ ›`, or press [), then **Fork this pin**. When the
current version is the pin (the pill reads `📌 vN · current`), ⋯ More offers
**Fork this pin** right there. If the post has no pins, it can't be forked.
Your own posts fork the same way, from ⌘Y: pick a pinned version, then **Fork
this pin**.

### How do I undo my edits to a published post?

**Discard changes** (⌥⌘Z, Post › Discard Changes…, or the toolbar's eraser)
puts the editor back to the version your blyg has published, after asking.
The public post doesn't change. On Windows it has no key: use the Post menu
or the toolbar. See [Discard changes](writing.md#discard-changes).

### What's the text after `|` in a link?

The link's **label**: `[[id | Gardens, not streams]]` reads "Gardens, not
streams" on the published page. Edit it to rename the link. The `[[` picker
writes it for you, from the post's heading or title. In a quote,
`![[id | note]]`, it's a note only you see. See
[Labelled links](writing.md#labelled-links).

### Why does Burrow say "Your blyg needs updating"?

Your blyg runs a studio older than 0.49.12 (or a patched Worker), whose API
Burrow no longer speaks, so nothing syncs until the blyg is updated. Your posts
and changes stay on your Mac and are sent once it is. Burrow's status bar has
an **Update your blyg** link. See [Server requirements](server.md).

### Why does Burrow say "Your blyg runs a newer studio"?

Your blyg was updated to a studio whose API is newer than this Burrow knows.
Burrow keeps syncing what it can, and your posts and changes still go to the
blyg, but it won't remove anything on your Mac because of what that studio
lists (a post, a subscription or a hopper it doesn't list stays here) until
Burrow is updated. One side effect: when an RSS feed gives a post a new id
meanwhile, the post shows twice in Reading (under its old id and its new one)
until Burrow is updated and the old one goes. Check for updates in the Burrow menu (Burrow › Check for
Updates…).

### Why won't my quote go in?

Quotes (`![[id]]`, or `![[id | note]]`) only go in threads; ⌃⌘T makes a
fragment a thread. A
partial quote's passage must be in the quoted post exactly as written; the
preview flags one that isn't, and publishing refuses it.

### Why doesn't Burrow show follower counts or likes?

Blygger shows responses as a list, never a count, and following is private.
Burrow follows the protocol's rules: no counts anywhere social. The one
exception is the [lineage glyph](reading.md#lineage), which says how many
posts a post draws on and how many draw on it, the same numbers the web
Studio shows.

### Do I need to sign in again after updating?

Usually not. Only if your sign-in was made before your blyg ran
blygger-studio 0.39, and you read on more than one Mac: the studio keeps read
state behind its own permission (`reading:state`), which an older sign-in
doesn't have. Until you sign in again, posts you read are marked read on
this Mac and wait to be sent; everything else syncs as usual, and Burrow says
once that read state is waiting. To sign in again: **Blyg › Log Out…**
(keep the local copy), then connect with **Sign in with browser** and allow
every permission. With an API token, make a new one that includes
reading:state in **Blyg › Client Access…** (or the studio's **More › Client
access**).

### Do I have to sign in again every 30 days?

Not with **Sign in with browser** on blygger-studio 0.84 or later. That
sign-in lasts as long as Burrow uses it: each renewal moves its end to 90
days later, so it ends only after 90 days in which Burrow hasn't used it,
or when you revoke it. **Blyg › Client Access…** shows when each sign-in
was **last renewed** and when it **ends if unused**. On an older studio a
browser sign-in still ends 30 days after you signed in to your studio.

A **manual token** (an API token you made and pasted) still expires 30 days
after it was made, whatever the studio. Its row in Client Access says when.

### Why did Burrow open the sign-in sheet by itself?

Your blyg refused Burrow's sign-in: a manual token expired (they last 30
days) or was revoked, a browser sign-in ended (90 days unused, or revoked),
or the server changed (a blyg that
moved from the old patched Worker to a stock studio no longer takes the
old owner token). Burrow stops syncing rather than retrying, keeps every
change on your Mac, and says why. Sign in with your browser, or paste a new
token (made in the studio's **More › Client access**, or in another Burrow
connected to the blyg, under **Blyg › Client Access…**), and what waited is
sent.

If your blyg lives under a path (`https://blyg.example.com/blyg/`) and you
signed in long ago, blygger-studio 0.65 may refuse that sign-in because it
was made for the blyg's old API address. Burrow then says "Your blyg now
serves its API only at …": sign in again, and your changes are kept.

### Who can act as me on my blyg? How do I revoke a token?

**Blyg › Client Access…** lists every app and token that can act as you:
browser sign-ins (Burrow's own is marked "this Burrow"), MCP apps and manual
API tokens, with what each may do and when it ends, in your studio's words:
a manual token "expires" on a date; a sign-in that renews itself shows when
it was "last renewed" and that it "ends if unused" 90 days after that
(studio 0.84 and later). ⌫ revokes the highlighted
one and ⇧⌫ revokes them all, each after a confirmation that warns when this
Burrow would be signed out too. `n` (**Create a Manual Token…**) makes a token: a name, REST API or
MCP, and its permissions (read only, to start). The token appears once, with
Copy; Burrow never keeps it. Your blyg shows client access to its own sign-in
only, so if Burrow signs in with the browser or a token it asks for the
studio password once, and keeps that sign-in in memory until it quits.

### How do I make the interface's text larger?

**Settings (⌘,) › Interface size** takes the toolbar, lists, sheets and
Settings from 100% up to 200%. Writing size, just above it, is the text of
the posts themselves. The Mac's own **System Settings › Accessibility ›
Display › Text size** reaches only the Apple apps it lists: macOS doesn't
tell other apps what it's set to, so Burrow has its own setting.

### Can I bring my feeds from another reader?

Yes. **File › Import Subscriptions from OPML…** (or **Import OPML…** on the
Subscriptions screen, ⌃⇧⌘S) reads the OPML file most feed readers export:
tick the feeds you want, and Burrow subscribes them a few at a time, files
them in an **Imported feeds** folder in the Reader, and keeps them out of
your public blogroll. **File › Export Subscriptions as OPML…** goes the
other way. See
[Import and export subscriptions](reading.md#import-and-export-subscriptions-opml).

### Can I sign in with my Claude Pro/Max subscription?

Not directly: Anthropic's terms don't allow third-party apps to use claude.ai
logins. Install Claude Code and switch on the local Claude Code provider
instead. See [AI helpers](ai.md).

### macOS says Burrow "can't be opened" or "Not Opened".

Releases aren't notarized yet. The one-line installer avoids this; for a
browser download, see
[Downloading from the Releases page](install.md#downloading-from-the-releases-page-in-a-browser).

### How do I report a bug?

**Burrow › About Burrow › Copy build info** copies the version, commit, update
status and what your server supports (no paths, no token). Paste it into a
[GitHub issue](https://github.com/aneeshsathe/blygger-desktop/issues).

**Help › Report an Issue…** opens a new issue on GitHub.

**Help › Error Log…** lists the errors Burrow showed lately: what
the sync met (a failing blyg, a refused sign-in) and every message that said
something couldn't be done, newest first, the same one again within a minute
counted once, the latest 100 kept, with your config file's problems under
them. It stays on your computer, in Burrow's data folder (`error-log.json`),
so it's still there after a relaunch, and **Clear error log** empties it
there too; **Export Error Log…** saves it to a file; **Copy diagnostics**
copies it, with Burrow's version and your system, to paste into the issue; each error says
which version of Burrow met it. It carries none of your text, no token or
password (nor one in a web address), and no home folder in a path; a file it
couldn't attach or read is named, without its folder. A run on the sample data
(`BLYGGER_FAKE=1`) keeps no log in the data folder, and the file is readable by
you alone.
