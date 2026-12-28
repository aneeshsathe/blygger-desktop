# Writing and publishing

## Search is the interface

The omnibar filters your posts as you type. ↑/↓ previews each post, ⏎ opens
it, and ⏎ with no match starts a new draft seeded with what you typed. ⌘L
comes back to the omnibar from anywhere, and so does esc from the editor.

**Loose ends.** The search also reads a few operators, alone or with words:

| Operator | Lists |
|---|---|
| `is:orphan` | published posts, a week old or more, that nothing points at yet: no post you read quotes or replies to it, no verified mention, and none of your own posts links to it |
| `is:draft` / `is:stale` | drafts / drafts untouched for a month |
| `is:public` / `is:withdrawn` | published posts / withdrawn posts (Studio's "public" and "withdrawn" filters) |
| `is:changed` | published posts with unpublished changes (Studio's "unpublished changes") |
| `is:stale-quote` | threads that quote an older version of a post (see [Stale Refs](#stale-refs)) |
| `is:leaf` | posts that quote nothing (no `![[id]]`, reply or fork) |
| `has:tk` | posts with a `[TK]` not generated yet |
| `links:<id or host>` | posts that link to that post (the first characters of its id do) or to that site |
| `quotes:<id or host>` | posts that quote, reply to or fork it |
| `kind:thread`, `kind:fragment`, `v:2` | by kind, by published version (`v:0`: never published) |

`is:draft tide` lists drafts that mention tides. ⏎ never starts a post from
operators alone. With the search empty, a quiet line over the list says
what's loose, in plain words ("2 posts not linked yet · 1 ungenerated TK ·
1 thread with outdated quotes"). Hover a part for what it counts; click it to
list those posts (it puts the operator in the search). A post made in the last
seven days isn't counted as not linked yet, by the line or by `is:orphan`:
nobody has had the time to link to it.

**A web address.** Paste one into the search and, when no post has it, ⏎
starts a fragment with that link, titled from the page (fetched once, without
your token). An address of a blyg post you hold starts a thread quoting it,
`![[id]]`, instead.

**⌘N** (File › New Post) opens an empty editor with the caret in it. Your
search and the list stay as they were. What you type is a **scratch note**,
kept on this Mac and saved as you go; the status bar says "New note · saved
locally · ⌘D draft · ⌘⏎ publish". ⌘D makes it a draft on your blyg, and ⌘⏎
publishes it. If you leave without typing anything, nothing is kept. With
`new-note = draft`, ⌘N starts a draft instead.

Posts are **plain Markdown**, and there's no save button. Every keystroke is
saved on your Mac and synced shortly after you stop typing. A post's title is
its first line of text (a leading heading is the title), never a quote it
starts with.

### The shelf

The shelf is called **Saved** since 0.28.0, as blygger-studio 0.68 calls it;
it works as before.

Some posts you keep coming back to: a /now page, a reading log, a running
list of links. **Save** them so you never have to search for them. **⌥⌘B**
(Post › Save to Saved / Remove from Saved) saves the open post, or removes it. Saved
posts are marked 📚 and stay at the top of the list, in your order, above a
thin rule. When you search, the saved posts that match come first.

**⌃⌘B** (Post › Saved…) opens Saved: **1–9** or ⏎ opens a post in it,
**⌥↑/⌥↓** reorder it, **⌫** takes the highlighted post out, and esc closes
it. Any post of yours can be saved: a thread, a fragment, a draft or a
scratch note, up to 50 of them. A withdrawn post leaves it.

Other people's posts can be saved too: **+ Save** under a post in Reading
(or on its card; **✓ Saved** takes it out), and **Saved** in Reading's
sources lists everything in it, in your order.

With a blyg on studio 0.61 or later, the shelf syncs with your blyg, so the
studio, the web app and your other computers share it. Changes made in two
places at once are merged rather than lost. With an older blyg, the shelf is
kept on this Mac (on Windows, this computer); the ⌃⌘B sheet says which. The
keys on Windows are Alt+B and Ctrl+Shift+A. It's not the same as pinning a
version in ⌘Y, which is public and permanent.

### Lineage while you write

Under the editor, one quiet line shows what the open post is part of: its
lineage glyph, how many posts it **draws on** (quotes, the post it replies
to or forks) and how many known here **draw on it**, and how many posts it
links to. A draft's line follows its text as you add or remove a quote. Click
the line to see the posts by name; click one to open it, yours in the editor
and anyone else's in Reading. **⌃⌘J** (Ctrl+J on Windows) opens the full
lineage view for a published post, as in Reading; on a draft it opens the
lists.

### Nearby thoughts

A drawer at the window's right edge, beside the editor, shows up to five of
your own published posts,
and posts you hold from blygs you follow, that say what the paragraph you're
writing says, with the phrase you share (or the closest passage) under each.
It looks again a moment after you stop typing, or when you move to another
paragraph.

- **⌥↑ / ⌥↓** choose a row without leaving the text.
- **⌥⏎** links it: the phrase you share becomes `[[id | phrase]]` in place.
  When the match is by meaning rather than a phrase, `[[id | title]]` goes
  after the word at the caret.
- **⌥⇧⏎** quotes it as `![[id | title]]` on a new line after the paragraph
  (threads only).
- **⌥⌘U**, or the **Nearby** tab at the window's right edge, opens or
  closes the drawer. It's closed until you open it (nothing is matched
  meanwhile) and stays open until you close it (its ×, its tab or ⌥⌘U);
  the tab leaves the keyboard in your draft. Drag its left edge to resize
  it (a double-click resets it). Burrow remembers whether it was open and
  how wide.

On Windows the keys are Alt+Up/Alt+Down, Alt+Enter, Alt+Shift+Enter and
Ctrl+Shift+U. Posts you already link or quote aren't offered again, and
withdrawn posts never are. Nothing is fetched to make a suggestion: only
what this computer already holds.

Out of the box the rail matches **shared phrases**. **Settings › Nearby** can
add a small model that runs on your computer and matches **meaning**, so a
post about "the shore" turns up while you write about "tide pools":
potion-base-8M (MIT), about 31 MB, downloaded once and checked, then used
offline. Nothing you write leaves your computer with it. You can instead
point `nearby-endpoint` at an embeddings server you run (Ollama, or anything
OpenAI-compatible), and `nearby-rerank = on` lets your AI provider put the
best ten in order. Both of those send text out; see
[AI helpers](ai.md#nearby-thoughts-what-is-sent-where). `nearby = titles`
matches titles only, and `nearby = off` turns the rail off. See
[Configuration](config.md).

### Hover cards

Rest the pointer on a `[[…]]` or `![[…]]` in your text and a card says what
it points at: the title, who wrote it, the version and its first lines. A
link without a label offers **label it**, which writes the post's title in as
the label. **⌘-click** (Ctrl-click on Windows) opens the post. A withdrawn
post says so. The card only shows what this Mac already holds.

### Quiet writing

Three things sit around the editor on their own: the lineage line under it,
the loose-ends line over the list, and Nearby thoughts. **Quiet writing**
hides all three at once, for a plainer page: turn it on in **Settings ›
Quiet writing**, with **View › Quiet Writing** (also in the command
palette), or with `quiet-writing = true` in the config file. It's off by
default.

While it's on, each is still a key away:

- **⌃⌘J** opens the lineage lists on a draft (and the line with them; a click
  folds them away again), and the full lineage view on a published post.
- The omnibar still reads `is:orphan`, `has:tk`, `is:stale` and the other
  operators; only the summary line over the list is gone.
- **⌥⌘U** (View › Nearby Thoughts) opens Nearby **for this sitting**: its tab
  comes back while it's open, and it's gone again after you close it, quit,
  or change the setting. Whether Nearby was open is still remembered for
  when quiet writing is off.

Nothing hidden does any work: the lineage line isn't built, loose ends aren't
counted and Nearby matches nothing. Hover cards, the quote tray and focus
mode don't change, since they only appear when you ask. On Windows the keys
are Ctrl+J and Ctrl+Shift+U.

### Serendipity

Off unless you turn it on: Settings › Serendipity, or `serendipity = own` in
the config file. Then ⌘N's empty editor shows one of your own published
posts, more often one nothing links to yet, or one from this week in an
earlier year, and never the same one twice in a month. While the editor is
still empty, **q** quotes it into the new post, **l** links to it, **o** opens
it and **r** shows another; the first thing you type sends it away.
`serendipity = on` also offers posts from the blygs you read.

### Two posts side by side

**⌥⌘⏎** (Post › Tangle › Open Beside) opens the selected post beside the one you're
writing: a reply and its source, two drafts that should be one, a fork and
its original. Your own post opens in a second editor that saves on its own
and has its own status line. Anyone else's opens read-only; drag its header
into your post to quote it. **⌥⌘[** and **⌥⌘]** (View › Left Post / Right
Post) move between them, the divider drags (Burrow remembers where; a
double-click centres it), and ×
or ⌥⌘⏎ again closes the right side. From Reading, ⌥⌘⏎ goes to Posts with
the post you were reading beside the one you were writing.

On Windows the keys are Ctrl+Alt+Enter and Ctrl+Alt+[ / ].

## Fragments and threads

A blyg holds two kinds of post:

- a **fragment** is short: up to 1000 characters. A live counter in the
  status bar turns amber past 900 and red past 1000;
- a **thread** is long, with no limit, and can quote other posts.

⌃⌘T switches a post between them (or click `◦ fragment` / `≡ thread` in the
status bar). An over-long fragment can't be published: the status bar says
"Too long for a fragment · ⌃⌘T makes it a thread". The AI helper **Shorten to
fit 1000** (⌃⇧⌘G) is the other way out; see [AI helpers](ai.md).

![A fragment over the limit](screenshots/over-limit.png)

## Publishing and versions

⌘⏎ publishes. A sheet drops from the title bar, "Publish … as v2", with an
optional **edit note**; ⏎ publishes and esc cancels. A post's first
publish (v1) adds one quiet line: "This goes public at blyg.example.com.
Published posts can be withdrawn, not deleted." That's how blygs work: a
published post stays on the record, and withdrawing it says so visibly. A toast shows the
result and its address, and ⌃⌘O (Post › Open Public Permalink) opens the
post's public page. In the toolbar, Publish is the one button in your accent
colour, at the end of the row; in a narrow window it's the last to fold
into **»**.

| | |
|---|---|
| ![The publish sheet](screenshots/publish-sheet.png) | ![Published](screenshots/published-toast.png) |

Every publish makes a new public version (v1, v2, …); editing a published
post leaves it `public v3 · unpublished edits` until you publish again, and
its row in Posts gets the edit mark. Hover either to see both ways out: ⌘⏎
publishes the edits as v4, ⌥⌘Z discards them. The published and pinned marks
say what they mean on hover too.
### Notebook mode: private posts

A blyg can publish **privately by default**: that's its **Mode**, set in
**Blyg › Site Settings…** (or the blyg's studio). **Publish mode** is public
by default, a blog; **Notebook mode** is private by default, a notebook:
versions are yours until you choose to make one public. Burrow follows it. Burrow reads the setting before you
press anything, so the Publish button says what will happen:

- **Add version** on a blyg in Notebook mode. The sheet reads "Add a private
  version of “…” (p2)": private versions count p1, p2, … and no public page
  serves them, so nothing is announced.
- **Publish publicly** on a post that's private now.
- **Publish** otherwise. On an ordinary blyg, the sheet for a post you've
  never published also offers **Publish privately**: ⇧⏎ in the note field,
  or click it.

A private post is yours everywhere in Burrow: it shows in the Feed
and under Your blyg, and nothing sends it to Background. Reading lists them
all under **Private** (see [Private](reading.md#private)). Its card is marked
private and offers no public link, reply or quote, and you can't quote it into
a post either: a published post that names a private one is refused, so
Burrow never offers it in the `[[` picker, the quote tray or a drag.

**Make public** on a private card asks first and names the public hoppers the
post will join. It publishes the post publicly as v1, a fresh publish rather
than a change of status, and it can't be undone: a published post can be
withdrawn, never made private. If your blyg refuses a private publish (this
sign-in can't write private posts, or the text came from a private post),
Burrow says what happened and what to do, and never publishes publicly
instead.

### Your blyg's AI in the publish sheet

When your blyg has its own AI set up (**Blyg › AI on Your Blyg…**), the
publish sheet for a second version on offers two helpers. Neither publishes
anything, and neither holds publishing up:

- **Draft a note** (⌥⌘N, or Post › Draft a Change Note): your blyg's
  change-notes model writes the edit note from what changed and puts it in
  the field, to edit or keep. With "Draft automatically" on, an empty note is
  drafted as the sheet opens. A note published exactly as drafted is marked
  as generated in the changelog; edit it and it's yours.
- **The change classifier**: your blyg labels the change *typo*, *minor* or
  *major*, quietly under the field. Click another label to change it, or the
  chosen one to clear it. With "Start the change note with the label" on,
  the label leads the note (`minor: …`) in the field, where you see the note
  as it will publish. The label is kept with the version on your blyg,
  privately: readers see it only as words in your note. On studio 0.78 the
  switch shows in **Blyg › AI on Your Blyg…** with no decision model too:
  then a drafted note judges the change itself and starts with the label
  (`minor: what changed`), and notes you write are left alone.

On Windows the key is Ctrl+Shift+E.

**Versions** (⌘Y) lists every version of your post with its note. Open any of
them and **Restore** it into the editor; publishing it makes a new version,
since versions never go backwards. **Changes from v2** on a version shows what
it changed, word by word: added text shaded, removed text struck through.
Click it again (**Hide changes**) to go back.

**Copy URL** (Post › Copy URL) puts the open post's address on the
clipboard; in Reading, the open post's. **Post › Share…** hands a published
post to the system's share sheet, and **File › Print…** (⌘P) prints the
preview; see [Share…](links-and-sharing.md#share) and
[Print…](links-and-sharing.md#print).

### Stale Refs

A thread keeps each quote at the version it had when you published. When a
quoted post gets a newer version, your thread's quote is *stale*: its row in
Posts gets a quiet ↻, and `is:stale-quote` lists such threads (the loose-ends
line says how many). **Blyg › Upkeep › Stale Refs…** (called Stale Quotes before
studio 0.79) lists them, stalest first,
with what changed in each quote ("v1 → v3 at its blyg"). On a studio from
0.77 it opens with a line of counts, every quote in your published threads
by status ("12 threads, 9 quotes: 7 current · 1 refreshable · 1 passage
removed"), then **Needs you**, the threads a republish would fail on, each
saying why ("quoted passage removed"), then **Stale now**, the rest.

**On a studio from 0.79, your blyg refreshes quotes for you.** Its *quote
refresh* republishes stale threads on a schedule, each as an ordinary version
with a generated note ("Quotes refreshed: 2"). **Settings › HOUSEKEEPING**
sets how often (Run now only, every hour, every 6 hours, daily at 07:00, or
Mondays at 07:00, in your blyg's timezone) and how many threads a run may
re-bake (10 to 250). In Stale Refs:

- **Every row has its own refresh.** It republishes that thread and says so,
  or says the thread needs your judgment: a quote whose source is gone moves
  it to your queue, and unpublished edits leave it alone. ⏎ is the
  highlighted row's refresh.
- **Refresh All** (⇧⏎) first says what it will do (the threads ready and the
  stale quotes they re-bake, the threads that need you, the ones with
  unpublished edits left alone) and asks; ⏎ runs it, esc doesn't.
- The latest outcome stays at the top of the sheet.
- **Quote refresh** shows the schedule, **Run now** (one run as the schedule
  would) and the last run; click it for the last 30, each with its largest
  gap between two publishes.
- **Flagged, for a second look**: each quote a run re-baked, its words before
  and after as a word diff. **Fine** dismisses it; **Open the thread** opens
  it.
- Under **Needs you**, each blocked thread names why in the warn colour
  (source withdrawn, source gone, quoted passage removed, ambiguous source):
  editorial work, not a failure. **Notice** replaces each blocked quote with
  a one-line notice and republishes, **Mark** puts the thread on your
  editing backlog, and **Withdraw…** withdraws it (one at a time, and it
  asks). Pick several to send notices or marks in one go; each thread says
  what happened to it.

On an older studio, **Refresh** (⏎) republishes the thread with its quotes
brought up to date: a new version with the same words, and the note you type
(or "refreshed quoted snapshots"). **Refresh all** (⇧⏎) does every thread that
can be. A thread with unpublished edits waits until you publish or discard
them, and one whose quoted passage is gone from the new version needs editing
first; the sheet says which. You don't need to refresh each time: let small
drift wait and refresh in batches.

### Discard changes

Changed your mind about the edits to a published post? **Discard changes**
puts the editor back to the version your blyg has published. Use ⌥⌘Z,
**Post › Discard Changes…**, the toolbar's **Discard** button, or **Discard
changes…** on the current version in ⌘Y. The toolbar shows Discard as studio
0.78 shows “discard changes” beside “save draft”: only while a published
post has edits to discard. A draft has **Discard** in that place too, for
**Post › Discard Draft…** (the studio's “discard draft”). A sheet asks first ("Discard
unpublished changes? … The editor goes back to v3 as published. You can't
undo this."): ⏎ discards, esc keeps the edits. Then a toast says "Back to v3
as published".

The public post doesn't change: only your unpublished edits go. Discard is
unavailable, with the reason on hover, for a draft or scratch note (use
Discard Draft… for those), a withdrawn post, a post with no edits, and while you're
offline, since it needs the blyg. If v3 disclosed generated text, the blyg
keeps the post marked unpublished after a discard, and the toast says so: ⌘⏎
publishes it again as v4.

On Windows Discard changes has no key (Ctrl+Alt+Z is AltGr+Z on some
layouts): use **Menu › Post › Discard Changes…** or the toolbar.

A version can be **pinned**: a pin is served unchanged forever, and it's what
other blygs can fork. Pinning can't be undone, so it asks you to type to
confirm.

![Versions of your own post](screenshots/versions-own.png)

### Copies elsewhere

When you've posted something on another network too (a note, a thread, a
cross-post), you can say so on the post. **Post › Copies Elsewhere…** (or the
**Copies elsewhere…** chip in ⌘Y) lists each copy with its host, its address
and the version it was made from:

- paste the copy's address and press ⏎ to add it. Only `https:` addresses
  can be listed. The version defaults to the current one; type another if
  the copy was made from an earlier version;
- **Edit** puts an entry back in the fields to change it; **Remove** takes it
  off the post (the copy itself stays where it is).

The list is your claim, shown to readers as plain links. Changing it never
publishes a new version: your blyg rewrites the post in place, so no feed
entry goes out and nobody's reader sees the post as edited. The change is
saved here at once and sent like your other edits, offline too. A blyg on an
older studio doesn't keep the list yet; Burrow says so, and the list stays on
this Mac.

After a cross-post (Post › Extensions…, or a macro in the palette), Burrow
lists the copy for you when the site shows a link to the new post as the
composer closes (Bluesky's and Farcaster's "posted" notices). When it
doesn't (Substack Notes shows none), the browser pane's bar shows **＋ Record
copy**: open the copy in the pane (for a Substack note, its own page,
`…/note/…`) and click it. Either way the copy is listed at the version you
cross-posted. In the web app, the
post's **⋯ › Copies elsewhere…** does the same, and asks before removing one.

### Discard a draft, withdraw a post

Drafts and scratch notes can be discarded: ⇧⌘⌫ (Post › Discard Draft…, or
the toolbar's **Discard** on a draft) asks first ("Discard this draft?"),
since the blyg deletes a draft for good (with its images), and ⌘Z can't
bring it back. **Published work is never deleted.** Post › Withdraw… withdraws a
published post instead, with an optional note. Withdrawn posts stay listed as
withdrawn, and you can't undo it, so Withdraw has no key on purpose.

### Copy + Link and Copy [[id]]

Two ways to take a published post somewhere else, both in the Post menu
with the web studio's names:

- **Copy + Link** copies the post as plain text, a blank line, then its
  permalink, ready to paste into another app. Markdown comes out as its
  words, a quote as “…” (its passage, or the post it quotes when that's one
  of yours), generated text as it reads, and a `[[id]]` as its label or the
  linked post's title. A post with unpublished changes copies the words its
  page shows, not your draft of the next version.
- **Copy [[id]]** copies a link to the post in front, `[[id | label]]`, to
  paste into a post of yours. The label is what such a link shows anyway:
  the post's heading, else its first words in quotes. It works for your
  published posts and for a post you're reading in Reading (not an RSS
  feed's entry, which has no id, and not a withdrawn post unless you hold
  its pin).

### Edited in two places

Every change Burrow sends names the revision of the post it last saw, so
nothing on your blyg is ever overwritten by mistake. If a post changed on your
blyg as well (in the studio, or from another computer):

- and you haven't edited it here, Burrow stops the change and shows the blyg's
  text, so you see what changed before you act;
- and you have edited it here, the post goes into conflict. A sheet shows both
  copies with the differences marked: **1** keeps yours, **2** takes the
  server's (your blyg's), **3** keeps both (yours becomes a new draft). Esc
  puts it off; the mark in the status bar, or publishing the post, brings the
  sheet back.

A change only to something else on the post, such as an attachment added
elsewhere, is simply sent again.

## Quick capture and scratch notes

A global hotkey (⌃⌥B by default, `capture-hotkey`) opens a small panel over
any app. esc, ⌘S or clicking away keeps what you wrote as a **scratch note**:
it stays on this Mac, is never synced and never published, until you decide.
⌘D makes it a draft on your blyg, and ⌘⏎ publishes it (as a fragment if it
fits, otherwise as a thread).

Scratch notes show in the main list with a `scratch` pill, are searchable and
editable, and ⌘D or ⌘⏎ there promotes them too. Images pasted into a scratch
note stay on your Mac until it's promoted, when they're uploaded.

**Capture from anywhere.** On a Mac, select text in any app and choose
Services › **Capture in Burrow** (in the app's menu, or the right-click menu):
the panel opens with it quoted, and the page's address under it when the app
sends one (some browsers do). To give it a key, use System Settings ›
Keyboard › Keyboard Shortcuts › Services. On Windows, text you copied in the
last ten seconds shows in the panel as a **quote clipboard** chip; click it to
quote it. It's never put in for you. A bookmarklet or a Shortcut can open
the panel with a passage too, through a `blygger://capture` link; see
[`blygger://` links](links-and-sharing.md#blygger-links).

- `capture-default = draft` makes esc save a draft instead.
- `new-note = scratch` makes the omnibar create scratch notes too, and
  `new-note = draft` makes ⌘N start drafts. Unset, ⌘N starts a scratch note
  and the omnibar creates a draft.

| | |
|---|---|
| ![Quick capture](screenshots/quick-capture.png) | ![Quick capture's button row](screenshots/quick-capture-buttons.png) |

## Links, mentions, images and spelling

- **Paste a link over text.** Select some text and paste a web address to link
  it, as in WordPress: the text becomes `[text](address)`. **Edit › Paste
  and Match Style** (⌥⇧⌘V; Ctrl+Shift+V on Windows) pastes the clipboard's
  text alone, without its formatting.
- **Link from Clipboard** (Edit menu, or the command palette) does the same
  with the address you copied, and strips its trackers first, as the web
  studio's "link from clipboard" does: `utm_…` parameters, `fbclid`,
  `gclid`, `dclid`, `msclkid`, `mc_cid`, `mc_eid`, `igshid`, `si`,
  `ref_src`, `ref`, `_hsenc`, `_hsmi` and `mkt_tok` go, and the rest of the
  address stays as it was. The selected words become the link's text; with
  nothing selected, the address goes in at the caret as `<address>`. The
  notice says how many trackers went. When the clipboard holds no web
  address, it says so and changes nothing.
- **Mentions.** Type `@` to pick from the blygs you know: the people in your
  blyg's address book first (studio 0.56's contacts), then subscriptions,
  blogroll and authors you read. Where your blyg turns `@handle` into a link
  when it publishes (studio 0.56), picking a contact writes `@handle`, and
  the popup shows the link it becomes. On studio 0.66 or later the pick ends
  in a space, and an apostrophe, hyphen or closing punctuation typed straight
  after it takes the space's place, so `@lin's notes` and an `@lin-driven
  agenda` both link Lin. A character typed with a dead key or an input
  method (`'` on a US-International keyboard, say) doesn't close up: `@lin '`
  keeps its space, so delete it by hand.
  Publish tells you about any handle it couldn't find. Otherwise it inserts a
  plain link to that blyg. Either way it notifies no one.
  The preview shows a contact's handle as the link it will become (the
  same h-card your blyg publishes). Manage the address book in Blyg ›
  Address Book… (see [Reading](reading.md#address-book)).
- **Images.** Paste or drop an image to upload it, or choose **Edit › Attach
  Image or Video…** to pick one (or an MP4 or WebM clip); it goes into the text
  where you pasted it, or at the caret, and the preview shows it. Burrow sends
  PNG, JPEG, GIF and WebP images (a HEIC or AVIF photo is refused: export it
  as a JPEG). A file your blyg can't take is named with the reason, as the
  web studio names it (a dropped or pasted file too), in one notice after the
  rest have gone up, which stays until you dismiss it; several files go up in
  the order you dropped them. Burrow then asks what the
  image shows: type it and press ⏎ to add it as alt text
  (`![two crabs at dusk](…)`), or esc to skip. Until a published post shows
  it, an upload is private: only you (and Burrow,
  signed in as you) can see it.
  A big photo is made smaller first, as studio 0.78 does: a JPEG, PNG or
  WebP over 2400 pixels on its longest side, or over 5 MB, is scaled to fit
  and saved again (photos as JPEG at quality 85, PNGs without loss). It's
  turned upright first, and the new file carries no camera data, so no GPS
  position goes up with it. GIFs and SVGs go up as they are, and so does
  anything the resize can't make smaller. Your avatar (Blyg › Site… ›
  Profile) is shrunk the same way.
- **Video clips.** An MP4 or WebM clip goes up as an image does, on a blyg
  that takes them (studio 0.81 or later): drop or paste it, or in the web
  app use 🖼 Attach (the studio's "attach image or video"; ⋯ Post ›
  Attach image or video… on a phone). It's checked before anything is
  sent, in the studio's order: clips turned on, its size under the blyg's
  limit (Settings › VIDEO CLIPS › Largest clip; 7 MB unless you changed it),
  then its type by its bytes. Nothing changes in the text until it passes.
  One that doesn't fit says why, in the studio's words, such as "walk.mp4 is
  9.2 MB; clips may be at most 7 MB. Trim it, or put it on a video service
  like YouTube and link to it." An upload that fails leaves your text, and
  Undo, as they were. It goes into the text as `![](…)`, as the
  studio writes it. A clip goes with a poster, the still a player shows
  before it plays: on the desktop, a JPEG of the same name beside the file
  (`walk.jpg` for `walk.mp4`); in the web app, a frame the browser picks
  from inside the clip, as the studio does (the one with the most going on
  of three, a tenth, a quarter and half way in). An iPhone video (a
  QuickTime `.mov`) is read as the studio reads one: H.264 goes up as an
  MP4, and HEVC is refused with how to record one that works ("…Record
  with Camera → Formats → Most Compatible, or convert it to MP4 first.");
  so is an iPhone's HDR (Dolby Vision) or ProRes video, with the Camera
  settings that record one Burrow can send (Formats › Most Compatible, HDR
  Video off, ProRes off).
- **Scan Text** (Mac only). **Post › Scan Text…** (or the command palette,
  ⌃⌘P) asks for an image, a photo of a page, a screenshot, a sign, and
  reads the words in it with macOS's own text recognition, in the languages
  you've set for your Mac where it can read them. It all happens on your
  Mac: the image isn't uploaded and nothing is fetched. A notice says it's
  reading; then the text goes in at the caret (over the selection, if
  there is one) as one edit, which Undo takes back. It's tidied as the web
  studio's scan tidies it: a word broken with a hyphen at a line's end is
  joined, the lines of a paragraph become one line, and a blank line between
  paragraphs stays. An image with no text, a file that isn't an image (PNG,
  JPEG, HEIC, TIFF, GIF and WebP are), or one that can't be opened, says so
  and changes nothing. If you open another post while it reads, that post
  is left alone and the text goes on the clipboard instead. Windows has no
  such reader in Burrow yet, so the command isn't there.
- **Spellcheck** with the macOS spell checker, your languages and learned
  words: a red wavy underline, and right-click for suggestions, Learn Spelling
  and Ignore. Code, links, quotes and TK markers are skipped, and checking
  runs in the background after you pause, so typing stays instant.
  **⌘;** (Edit › Spelling and Grammar › Check Document Now) goes to the
  next misspelled word with its suggestions, and **Check Spelling While
  Typing**, in the same menu, turns the underlines on and off.
  `spellcheck = false` turns it off. On blygger-studio 0.69 it also accepts
  your blyg's dictionary, shared with Studio: Learn Spelling adds the word
  there too, and **Blyg › Dictionary…** lists your words, adds and takes
  them out.

| | |
|---|---|
| ![Picking a blyg after @](screenshots/mention-picker.png) | ![Spelling suggestions](screenshots/spellcheck.png) |

## Finding in a post

**⌘F** (Edit › Find › Find…) opens a find bar over the post, with the
selection in it, or what you last looked for. Every match is marked as you
type. **⏎** or **⌘G** goes to the next, **⇧⏎** or **⇧⌘G** to the one before,
each selected, and the bar says which of how many. **esc** closes it, the
keyboard back in the post with the match selected. **⌘E** takes the selection
to find without opening the bar, and **⌘J** scrolls back to the caret.
With the bar closed, ⌘G says when there's no match further on, or that it went
round to the first. **⌘F** keeps what you typed in the bar, unless you've
selected something since.

**Edit › Find › Find and Replace…** opens the bar with a second field for the
replacement. **Replace** puts it over the selected match and goes to the next;
**Replace All** changes every match at once, and one ⌘Z puts them all back.
**⇥** goes round the two fields and the bar's buttons. On the Mac it has no
key (every free one means something else there); on Windows it's **Ctrl+H**.

Searching all your posts is the omnibar, ⌘L or ⌥⌘F. On Windows, Ctrl+F opens
the bar, and F3 and Shift+F3 find the next and previous match (Ctrl+G is
Generate there); Use Selection for Find and Jump to Selection have no key, and
are in Menu › Edit › Find.

## Bold, italic and formulas

Select some text and press:

- **⌘B** for bold (`**…**`);
- **⌘I** for italic (`*…*`);
- **⌃⌘M** for a formula (`$…$`; a selection over whole lines goes between
  `$$` lines of its own). With nothing selected, ⌃⌘M writes a pair of dollars with the caret
  between them.

Press bold or italic again on marked text to take the markers off. They're in
the **Format** menu too. On Windows the keys are **Ctrl+B**, **Ctrl+I** and
**Alt+M**. In the command palette (⌃⌘P), “maths”, “latex” or “equation” finds
Formula.

The markers are typed into your text as Markdown, so ⌘Z takes them back. How
to write formulas, and what else your blyg understands, is on
[Writing syntax](syntax.md).

### The formatting row (Aa)

With the toolbar on (`show-buttons`), **Aa ▾** at the top right of the
editor opens a second row of buttons, as in studio 0.78's editor. **Format ›
Formatting Buttons** (or “formatting” in the command palette)
opens and closes it without the toolbar. Burrow remembers it open or closed
on this Mac, not on your blyg. Each button is one edit, so one ⌘Z takes it
back, and each is in **Format** and the command palette too:

| Button | What it writes |
|---|---|
| **B**, *I* | bold and italic, as ⌘B and ⌘I |
| link | `[words]()` with the caret in the parentheses; over an address, `[](address)` with the caret in the brackets |
| strike | `~~words~~` (again: plain) |
| x², x₂ | superscript `x^2^` and subscript `H~2~O`, again: plain. Neither holds a space: select a word or number |
| highlight | `==words==` (again: plain) |
| ❝ blockquote | `> ` before the lines, an ordinary quote (again: one level off) |
| { } code block | the selected lines between code fences, or an empty block |
| ☐ task list | the lines become `- [ ] …`; press again to tick them (`- [x]`), again to clear the boxes |
| ▦ table | a two-column table to fill in; or select lines copied from a spreadsheet (tab-separated) and they become a table, the first line its header |
| ⤢ ⅓, ⅔, full | the size of the image the caret is on: `{width=33%}`, `{width=66%}`, or no size for full width. Only the size after the image changes |

## The preview and the full editor

A live preview beside the editor shows the post exactly as your blyg will
publish it, in your blyg's own theme: quotes, links, AI-written spans, images
and video. Click a paragraph in the preview to jump to it.

- ⌘1 **Write**: the list and the editor.
- ⌘2 **Preview**: the list, the editor and the preview.
- ⌘3 **Full editor**: the editor and the preview, with the list hidden.
- ⌃⌘E toggles the preview in place.
- Drag the divider between the editor and the preview to give either more
  room (each keeps a usable minimum); a double-click centres it. Burrow
  remembers where you left it.
- Drag the line between the posts list and the editor to make the list
  wider or narrower, or use **View › Wider List** and **Narrower List**. It keeps a minimum that grows with Settings' text
  size, and never squeezes the editor below its own; a double-click puts
  the usual width back, and Burrow remembers the one you chose. With
  VoiceOver or Narrator it is the "Resize the posts list" splitter: focus
  it, then ← and → (or the screen reader's adjust keys) move it.

### Focus mode

⇧⌘F (View › Focus; Ctrl+Shift+F on Windows) leaves just the editor. The line
you're typing on stays put, a little above the middle of the window
(`focus-line`, 0.1–0.9, default 0.45), and the paragraphs you aren't in are
dimmed (`focus-fade = off` keeps them plain). The only chrome is a hairline at
the bottom with the sync dot and how many words you've written this sitting;
hover it for the status bar. That count is never stored. esc brings everything
back, and ⌘L still reaches the omnibar.

![An image in the preview](screenshots/image-preview.png)

![Describing a pasted image](screenshots/image-alt.png)

## Quoting other posts

In a thread, `![[id]]` alone on a line **quotes** a post: yours, or one from a
blyg you follow. The quote is a snapshot taken when you publish; later edits
to the original never rewrite it. ⌘K (or typing `![[` at the start of a line)
opens a picker of the posts you hold, and ⏎ inserts the line with a note,
`![[id | note]]` (see [labelled links](#labelled-links) below). The picker
searches every word of your published posts and the blyg posts you read, on
your Mac, and filters by source (all, mine, imported) and blyg, newest or
oldest first. Where you type the search is the blyg's **picker typing**
setting, in **Blyg › Site Settings…**: **Automatic** or **The editor**
types after the brackets in the editor (on a Mac, Automatic is the editor),
and **The picker** types in the picker's own box. A reference you've already written is edited, not
picked: retyping a bracket of a finished `![[id]]` or `[[id | label]]`
opens nothing, and the picker closes once you type a label's `|`. Quotes
only go in threads: in a fragment, Burrow says so and leaves the text alone.

### Partial quotes

`![[id]]` followed directly by `>` lines quotes **just that passage** of the
post:

```markdown
![[01J9ZK3Q7T5V8X2B4N6M0PQRST]]
> The passage you want, exactly as it is in the post.

What you have to say about it.
```

A blank line between `![[id]]` and the `>` lines makes it a whole quote
followed by your own blockquote instead. The preview flags a passage that
isn't in the quoted post, and publishing refuses it. In the stream, a partial
quote shows only its passage.

The easy way to write one is to select the passage while reading and press
⇧⌘D, or to reply and select it inside the reply's quote in the preview; see
[Reading, quoting and responses](reading.md#universal-quoting).

### `[[id]]` links

An inline `[[id]]` **links** to one of your posts or one you read, without
quoting it:

```markdown
As I said in [[01J9ZK3Q7T5V8X2B4N6M0PQRST]], the lighthouse is the point.
```

The preview shows it as the published page will: the target's first words in
quotes, linked. Links inside code stay as text. A link that can't be resolved
is flagged in the preview, the status bar and the publish sheet, as quotes
are; publishing refuses it ("one or more references do not resolve").

### Labelled links

A link can carry its own text after a `|`:

```markdown
As I said in [[01J9ZK3Q7T5V8X2B4N6M0PQRST | Gardens, not streams]], the
lighthouse is the point.
```

The **label** is what the link says on the published page, in place of the
target's first words. To **rename a link**, edit the words after `|`; the id
before it is what the link points at, so leave that alone. A quote takes a
label too, `![[id | note]]`, but there it's a **note** for you: the published
quote shows the quoted post, not the note. The preview renders labels as
blygger-studio does.

For a link, press ⌘K. Typing `[[` is plain text by default, so brackets in
prose and in `[TK]` scopes never pop anything up. To have a typed `[[`
anywhere outside code open the same picker as `![[`, set
`bracket-picker = on` in the [config file](config.md). Then what you type
after the brackets keeps going into the editor as the search, and a `]`
closes the picker, so `[[id]]` typed in full is left as you typed it.
`bracket-picker = off` stops typing from opening the picker at all, even for
`![[`; ⌘K always opens it.
Each row leads with the post's title. ⏎ writes the labelled form, and the
footer says so: "⏎ inserts [[… | label]]" for a link, "⏎ inserts ![[… |
note]] on its own line" for a quote. The label the picker writes is:

- the post's **heading**, when it opens with one;
- else its **title** (its first line), `[[id | Gardens, not streams]]`;
- else, when the title is longer than 80 characters or the post has no text,
  a **quoted excerpt** of its first words.

When that label isn't the title, the row shows it on a muted line, *links as
“…”*, so you know what the page will say. (For a post with no heading the web
studio writes a quoted excerpt of its first 60 characters; Burrow writes the
title, which is what you searched for and what a reader should see. Either
way the label is just your text, and you can change it.) **Quote into a
thread** from Reading writes the labelled form too.

Every studio Burrow syncs with (0.49.12 or later) understands labelled links.
On a blyg that needs updating nothing syncs, and the pickers write bare links
(`[[id]]`, `![[id]]`); publishing a post that has labels offers ⏎ to write
them bare. See [Server requirements](server.md).

| | |
|---|---|
| ![The [[ link picker](screenshots/picker-link.png) | ![The ![[ quote picker](screenshots/picker-quote.png) |

**Link post** (next to Fork on a post you're reading) starts a new fragment
holding `[[id]]`: a plain link, not a response. Reply is the one way to
respond.

### Replying to, quoting and linking your own posts

A published post of yours has a row of chips above its text in Posts: "Your
post · v3 ·" then **Reply** (⌥⌘R), **Quote into a thread** (⌥⌘Q)
and **Link post · new fragment** (⌥⌘L). They're in the Post menu too, and do
what the same actions do on a post you're reading: Reply starts a thread replying
to your own post, Quote puts `![[id | label]]` in a thread, and Link post
makes a fragment holding `[[id]]`. Drafts and scratch notes have no row.

There's no Fork there: your own post forks only from a pin. Open ⌘Y, pick a
pinned version, and choose **Fork this pin** for a new draft that descends
from it. On an unpinned version it's greyed out ("Pin one in ⌘Y to fork it").
Your posts are also a source in Reading; see
[Your blyg](reading.md#your-blyg).

**Clear Reply** (Post menu) makes a reply stop replying: the post no longer
answers the post it was made from (the web studio's "clear stub"). Its text,
the quote included, stays as it is, so delete the quote too if you don't
want it. On a published post the change is in your working copy, and the
next publish makes it so on its page.

### New items from a thread: tangling

While you write a thread, you can turn part of it into a post of its own
without leaving it. Step by step, with pictures: [How to tangle](tangling.md). On blygger-studio 0.63 and later:

```markdown
Notes from the harbour walk.

![[+ The tide tables were wrong by an hour. Nobody on the quay seemed
to mind; the boats left when the water said so.]]

Next time I'll write up [[+ the ferry timetable]] properly.
```

- **`![[+ passage]]`** makes the passage a **new item**, which the thread then
  quotes in its place. The `![[+` starts a line and the `]]` ends one; the
  passage can run over several paragraphs.
- **`[[+ idea]]`**, inside a sentence, makes a new item holding the idea as
  its heading, and the thread links to it.

The preview shows each passage as a dashed quote marked **New item**, and each
idea as a dashed link with the same tag. Publish as usual (⌘⏎, then ⏎). Before anything is
published, Burrow asks: "This will publish 2 new items and this thread", with
the new items listed (an idea's ends "(linked)"). **⏎** publishes all of them,
the new items first; **esc** goes back to your text. Afterwards the editor
shows what your blyg made of them, `![[id | first words…]]` and
`[[id | text]]`, and the toast adds "· and 2 new items". ⌘Z stops at that
point, so undo can't bring the `![[+ …]]` back to be published twice (if the
same text reaches the confirm step again, Burrow warns you). Each new item is
a thread of its own: to change one later, open it.

Tangling only works in threads: in a fragment the publish sheet says so and
waits ("Press ⌃⌘T to switch this draft to a thread"). One publish makes at
most 10 new items. `![[+` and `[[+` are plain text in code, in TK gaps and in
comments to self, and typing them doesn't open the picker. See
[Writing syntax](syntax.md) for the exact rules.

## TK: gaps for later

Write `[TK]instruction[/TK]` where something is still to come:

```markdown
The harbour was quiet. [TK]one sentence on why, in my voice[/TK]
```

With the caret inside it, ⌃⌘G fills it with AI (if you've switched a provider
on), written in place as `[TK]instruction[=]output[/TK]`. ⌃⌘G inside it again
regenerates. The preview tints generated text, and it's always disclosed as
generated when you publish; an unfilled gap shows as `⚠ ungenerated` in the
preview. See [AI helpers](ai.md).

**A quote the AI added.** In a thread, a `![[id]]` on its own line inside a
gap's generated text is a real quote once you publish: it's baked into the
post and notifies that post's author. If the gap's instruction didn't name
that post (a model sometimes echoes a quote it saw), the preview shows it as
the quote publishing will make, and the publish sheet warns before you
publish. Delete the line, or name the post in the instruction if you meant
it.

**A gap in front of a generated one.** Your blyg keeps each generated gap's
AI label by its place among the post's gaps: the first gap's label, the
second's, and so on, and an edit doesn't move them. So a new
`[TK]…[/TK]` typed in front of a generated one, or one deleted or moved
before it, would publish your own words labelled as generated, and the
model's words without their label. The editor says so above the text as
soon as an edit would do it, naming the gaps (“TK 1 would publish labelled
as generated, and TK 2 without its label”): add new gaps after the
generated ones instead. It's a warning only; nothing stops you saving.

**Text you pasted from another AI tool.** Select it and choose **Post › Mark
Selection as Generated**: it becomes `[TK]impyrt=…[/TK]`, the studio's form
for generated text from elsewhere, so it's disclosed as generated when you
publish. No model is filled in; you can name one, `[TK]impyrt <model>=…`.
With nothing selected it asks you to select the text first. Gaps don't nest,
so when the selection holds one, Burrow asks before marking the text around
it instead, and leaves the gap as it is.

**Highlighting generated text**: the blyg's public
pages can tint generated passages and mark them with a small robot that says
what you disclosed. **Highlight generated text by default**, in **Blyg › Site
Settings…** (or the Look step of **Blyg › Set Up Your Blyg…**), sets
the default; the ⌃⌘G palette sets it per post (default, on or off; **H** cycles
it), and the preview shows the post as its page will.

## Filters in the web app

In the web app, the Posts list has the studio's filters over it: **All**,
**Drafts** (never published, notes included), **Unpublished changes**
(published, with changes since), **Public** and **Withdrawn**, each with how many it
holds. ⌃⌥F steps to the next on a desk. A search always looks through
every post.

## Stale Refs in the web app

⚙ Blyg › **Stale Refs** in the web app is the studio's stale refs tab: your
threads whose quotes have newer versions, stalest first. **Quotes** shows
what changed in each, and **Refresh** publishes the same words with the
quotes brought up to date (a new version, with the note above it);
**Refresh all** does every thread that can be. A thread with unpublished
edits, or a quote that no longer matches its post, says why it can't.

