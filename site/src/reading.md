# Reading, quoting and responses

⌘R opens reading: the posts from the blygs and feeds your blyg follows. ⌘R
again goes back to your own posts. Subscriptions (⌃⇧⌘S, or Blyg ›
Subscribe…) are kept on your blyg, so every studio sees the same list.
Pasting the address of one of a blyg's public hoppers (its page or its feed)
follows the whole blyg.

## The stream

Reading opens as **the stream** (⌥⌘1): one timeline of everything you follow,
in the [Feed's order](#the-reader) (Pace-layered or Chronological), drawn
natively so it stays fast with hundreds of posts.
Fragments show in full; threads show a few lines and **Read more** (⏎ or
Space) opens the whole post in a side pane. j/k (or ↑/↓) move; esc closes
the pane and the stream keeps its place.

A post counts as read after a second on screen (see [Count an entry as
read](#count-an-entry-as-read) for the choice blygger-studio 0.70 adds). A
card's date opens the post in the side pane, as Read more does; it underlines
when you point at it. A post you haven't read, or
that changed since you read it, gets a dot; the reading header and the status
bar say how many posts are to read, and All unread lists them, all by that
one rule. That count is private to you, about your own reading list: Burrow
still shows no social counts (followers, responses, mentions). Posts are
dated by when their author published or last edited
them, and an edit updates the post in place rather than adding a new one.
Quotes show as grey boxes with the quoted text (a quote inside a quote
nests, three layers deep), and `[[id]]` links read as the post they point
to. Rest the pointer on a quote box or a link to see the same card the
editor shows: title, author, version, first lines. A post that has been
revised leads with its latest changelog note,
"V3: …", read from the author's changelog once the post is on screen, or
"V3: No changelog entry available" when they left none.

![The stream](screenshots/stream.png)

### Count an entry as read

On a blyg with blygger-studio 0.70 or later, **Settings › READ MARKS** has
**Count an entry as read**, kept on your blyg and shared with Studio. ⇥
reaches it from the top of Settings; ←/→ choose and space or ⏎ saves.

| Choice | What marks a post read |
|---|---|
| when I see it (the default) | In the stream, a card that has been on screen for about a second, short posts included. Opening a post marks it too. |
| when I open it | Opening the post: Read more, ⏎, a click on its date, or a row in the Reader. A short post shown whole in the stream stays unread until you open it or mark it. |
| only when I mark it | Nothing by itself: only r, the post menu, ⇧R or Mark All Read. |

How "on screen" is measured, as Studio does it: about four times a second
while the window is in front, Burrow checks each card it has drawn. A card
counts when all of it is visible, or when the part that's visible is at least
60% of the card or of the window's height, whichever is smaller (so a long
post counts once it fills most of the window). After a second of that, it is
seen. Seen posts are sent to your blyg together, three seconds after the first
of them, or at once when you leave the stream or the window goes to the
background. In the Reader, rows are titles, so only opening a post counts
there.

On an older blyg the setting isn't offered, and Burrow keeps its own rule: a
card half on screen for a second is read, and so is a post you open.

## The Reader

**The Reader** (⌥⌘2) has three panes, like NetNewsWire: sources on the left
(All unread, Today, More like this, Less like this, Threads, Fragments, then
blygger-studio 0.68's tabs: **Feed**, **Agentic feed**, **Saved**,
**Background** and **Raw**; then **Your blyg**, your **hoppers**, your folders
and the rest), the posts from that source in the middle, and the post on the
right.

- **More like this** and **Less like this** list the posts you marked so,
  with 👍 and 👎 on a post (the same signal your blyg's studio calls *more
  like this* and *less like this*).
- **Threads** and **Fragments** list only that kind of post.
- **Feed** is everything you read but Background. It is **pace-layered** by
  default, the order your blyg's home page uses, run over everything you
  read: a new post arrives on top and sinks as others come, more slowly the
  more its blyg pinned it, and a new version climbs one place (none when it
  only republished, refreshed its quotes or fixed a few characters). Only a
  blyg's own pins count. The newest 500 posts are ordered this way; older
  ones follow newest first. **Chronological** lists newest first instead.
  The choice is in the reading header (Pace-layered · Chronological), and
  in Settings › READER ORDER; your blyg keeps it (`readerOrder`,
  blygger-studio 0.68), or this computer does on an older studio. The
  Stream follows it too, and so do Mentions, Background and every other
  source except hoppers, trails, Saved and Raw, which keep their own order. In the Reader the
  header also has the Feed's kinds: **All · Threads · Fragments**.
  Burrow counts the pins of posts whose changelog it has read (the ones you
  opened); a post it knows nothing more of counts as its first and latest
  versions. So the pace-layered order is worked out on this Mac from the
  versions Burrow has seen, and can differ slightly from your blyg's home
  page.
- **Agentic feed** is where an assistant organizes your reading. On
  blygger-studio 0.69 an assistant writes an **edition** on your blyg: a
  title and lede, then sections (a lead, sections, briefs), each post with
  its headline, a short summary and why it's there. The tab shows it under
  the name your blyg gives it (set in Blyg › AI on Your Blyg…); j/k step
  through its posts, ⏎ opens one, and a post not on this Mac yet says so and
  arrives with the next sync. When your blyg hands the feed to an external
  agent (below), **Burrow's own AI can be that agent** with the provider you set up in
  Settings › AI: press ⌥⌘E in the tab (or Blyg › Agentic Feed › Write an
  Edition Now, or click "Write an edition now" above it), or turn on
  Settings › Agentic feed › "Write the edition after a sync" to have one
  written in the background after a sync that brings new posts, at most
  every 3 hours (`agentic-writer`, `agentic-writer-gap`). While it writes the
  tab says "Writing an edition with …"; if it can't, it says why, with Try
  again, and sends nothing. The masthead then says "by Burrow · *provider*".
  It writes only where your sign-in may (studio's `putAgentic`). What it
  sends where: [AI helpers](ai.md#agentic-feed-what-is-sent-where). Before
  the first edition, the tab says "No edition yet." and how one gets made.

  On blygger-studio 0.75 your blyg says **who writes the feed** (Blyg › AI on
  Your Blyg… › Agentic feed › Who writes it): **the built-in digest**
  (highlights and happening conversations from what you follow, by rule,
  every hour, every day at 7:00 or every Monday at 7:00 in your timezone),
  **an external agent** (a program with a token, Burrow's own AI among
  them), or **off**. While the digest writes it, **Regenerate now** (⇧⌘E;
  Ctrl+Shift+X on Windows; Blyg › Agentic Feed › Regenerate Now) sits
  under the masthead and asks your blyg for a fresh edition; it says
  "Regenerating…" while your blyg looks around first, which takes a moment.
  When your blyg also wrote the edition as a draft thread of yours, **Open
  as a Thread** under the masthead opens that draft in Posts: a private
  draft until you publish it.
  While the feed is off the tab says so, and **Hide the tab in Reading**
  takes it out of the sources pane. The digest also brings things from
  outside what you hold: **a verified mention** of one of your posts from a
  blyg you may not follow ("Ada quoted your post", its blyg and the day it
  was verified; the headline opens their page, "your post" opens yours), and
  **the latest from a blyg it met** (in the blygger.com directory or in your
  reading): the headline opens the post, read live from its blyg, and
  **Subscribe…** (⇧⌘U; Alt+U on Windows) opens the Subscribe sheet with its
  address. j/k stop on these cards too, between the posts you hold, and ⏎
  opens the one selected; ⇧⌘U follows the selected card's blyg (or, with no
  card selected, the blyg of a post you peek at). Burrow's own AI writes the
  edition only while an external agent is the choice: with the built-in
  digest or off, ⌥⌘E says who writes the feed instead.
- **Raw** is what came in from the blygs you read, newest first, as it
  arrived: nothing moved to Background, nothing folded under a thread,
  withdrawn posts included. Your own posts aren't in it.

- **Mentions**, under All unread, lists the posts you hold that mention you:
  on studio 0.56 and later, the ones your blyg's own mentions lens finds
  (the post names you), together with the ones Burrow finds itself: posts
  that quote, reply to or fork your posts, or link to your blyg. Each row
  says why with a small tag: **named you**, **quoted you**, **replied**,
  **forked you** or **linked you** (at most two, "named you" first).
  Burrow keeps the lens's last answer, so the list is whole from the start
  and doesn't shrink when the blyg answers. Your own posts and Background
  aren't listed. A dot says there's something to read; there's never a
  count.
- **Saved** (it was the Shelf) lists everything you saved, yours and
  others', in your order, as the studio's Saved tab does: **+ Save** among a
  post's chips puts it there, and **✓ Saved** takes it out (see
  [Saved](writing.md#the-shelf)). A saved post stays in Saved even when it's
  in Background; a withdrawn one leaves.
- **Background** holds what you've set aside, in the Feed's order, and nothing
  else lists it: not the other feeds, Mentions, the counts or the stream.
  Withdrawn posts are always there, the blygs' and your own; opened, one
  reads as withdrawn (with its retained pin, when the author kept one). On
  blygger-studio 0.61 and later it is your blyg's own Background, the same
  list the studio shows: posts you moved there, blygs you moved there, and
  your own minor changes (a version the change classifier calls a typo,
  minor or refresh). A Background post is never unread, and nothing is
  marked read or published by moving one.

### Background and Foreground

On blygger-studio 0.61 and later, an open post has these actions, as the
studio's ⋯ menu does:

- **↓ Background** (or **b** with the post open or selected), a chip under
  the post, moves it to Background, and keeps it there across later
  versions. In Background the chip is **↑ Foreground**, which brings it back
  whatever the rules say.
- **↺ Clear my choice**, in **⋯ More** once you've made one, lets the rules
  decide again.
- **⇊ Blyg to Background**, in **⋯ More**, moves every post of that blyg
  there, except any you moved to Foreground yourself; **⇈ Blyg to
  Foreground** brings them back.

Your choice beats the blyg's, which beats the rules. The rules are in
**Settings** (⌘,), on the **BACKGROUND** row under CHANGELOG, and are saved
on your blyg. Withdrawn posts are always in Background. On blygger-studio
0.64 and later, each of these can be turned off:

- **Parts published with a thread:** items a thread names that were
  published with it, within 15 minutes. The thread lists them as “+N parts”.
- **Posts with no words of their own:** only quotes of other posts, nothing
  the author wrote.
- **Republished unchanged:** a new version with the same text and the same
  quotes.
- **Quotes refreshed:** a new version with the same text whose quotes now
  show newer versions of what they quote (blygger-studio 0.68).
  - **Including rewritten quotes:** a refresh that brought in a quote whose
    text was rewritten. It acts only while Quotes refreshed is on (greyed
    out otherwise); turn it off to keep those refreshes in the Feed.
- **Small edits:** a new version that changes at most 40 characters and 2%
  of the text (blygger-studio 0.68).
- **Your own minor changes:** a version of yours the change classifier calls
  a typo, minor or refresh.
- **Followed within 3 minutes:** a post its blyg followed with a newer one
  within 3 minutes; a later version of it brings it back. It applies to
  your own posts in your reader too (blygger-studio 0.68).

Settings shows only the rules your blyg offers (blygger-studio 0.61 has just
your own minor changes, 0.64 four rules, 0.68 all eight). On an older studio
there are no chips or rules, and Background lists withdrawn posts. Your blyg
measures each new version as it arrives; Burrow shows its answer.

**By keys:** in Settings, ⇥ past THEME reaches the rules, ←/→ pick one, and
space or ⏎ turns it off or on. A rule that's on reads “✓ Republished
unchanged”, one that's off “○ Republished unchanged off”, and a toast says what changed:
“Parts published with a thread are back in your lists”.

**Why is it here?** A post a rule put in Background says why, on a small
badge: “published with ‘A morning on the harbour wall’” (the thread it came
with), “no words of its own”, “republished unchanged”, “quotes refreshed”,
“quotes refreshed (rewritten)”, “small edit” or “followed within 3 min”.

**+N parts.** When someone publishes a thread together with the items it
quotes (with tangling, say), the parts go to Background and the thread says
“+2 parts”: on its row, and under its card in the Stream, where a click
unfolds them. Under the open thread, “−2 parts” folds them again. Click a part
to open it. By keys, **p** folds or unfolds the parts (of the open thread,
else of the selected card), and **1**–**9** open a listed part. Turn **Parts published with a thread** off to see the parts in
your lists again.

The web app has the same, under an open post and in ⚙ Reading (no key).

- **Hoppers** are your blyg's collections of posts (see
  [Hoppers](#hoppers) below). Picking one lists its posts.
- **Folders** stay on your Mac. Drag a subscription onto one to file it, or
  use its context menu; Blyg › Feeds › New Folder… makes one.
- ←/→ move between the panes, j/k go to the next or previous post from
  anywhere, and Space scrolls the post, then moves to the next unread one.
- ⌥⌘S hides the sources pane, and its edge drags to resize.

![The three-pane Reader](screenshots/reader-three-pane.png)

### Your blyg

Your own published posts are in Reading too. They sit among everyone else's
by date in All, Today and the stream, and alone under **Your blyg** in the
sources pane (once you've published something). They read as "You", with the
same reading pane, lineage and actions: Quote into a thread, Reply, Link
post, Open Public Permalink and → Notes. There's no AI reply to yourself,
and no Fork here: your own post forks from a pin in ⌘Y (see
[Replying to, quoting and linking your own posts](writing.md#replying-to-quoting-and-linking-your-own-posts)).

Your posts are **never unread**: they get no dot, never count in All unread
or any folder's count, and have no More like this or Less like this (👍 /
👎). Nothing about them is sent as
read state. Opening one shows your current version and your pins, and, when
you have unpublished edits, the text as it's published.

The [web app](web-self-host.md#using-it) shows your posts in Reading the
same way.

### Private

On a blyg with private posts, the sources pane lists **Private**, with how many
it holds: your notebook, the posts you published privately. They read like
Your blyg's posts, marked private, with no public link, reply or quote. **Make
public** on one asks first, names the hoppers it will join, then publishes it
publicly as v1 (see [Notebook mode](writing.md#notebook-mode-private-posts)).
If this sign-in can't see private posts, Burrow says so once, with how to
grant it.

### Hoppers

A hopper is a collection of posts on your blyg: other people's posts and your
own, kept together under a name. Your hoppers are listed under **Hoppers** in
the sources pane, below Your blyg, each with how many posts it holds and a
globe when it's public. Pick one to list its posts in the middle pane in the
hopper's own order: the post put in it most recently comes first, as on your
blyg. Withdrawn posts aren't listed there; they stay under Background.

**Put a post in a hopper.** With a post open or selected, press **h** (or
⌥⌘P, Post › Add to Hopper…), or choose **Add to Hopper…** from **⋯ More** under
the post or from its right-click menu. Each hopper is listed with a check by the ones the post
is in. Choosing a hopper (click, ⏎, Space, or its number) puts the post in or
takes it out, and **New Hopper…** (n) makes one and puts the post in it. Your
own posts go in hoppers too. A change shows at once and is sent to your blyg
in the background, so one made offline is sent when you're back online.

**Several posts at once.** Pick posts in the list first (⌘-click, ⇧-click,
or ⌘A, as for marking posts read below), then press **h**, or
choose **Add to Hopper…** from a picked post's right-click menu. The picker names how
many posts it acts on. A hopper holding all of them has a check, one holding
some of them a dash. Choosing a hopper puts in the ones not there yet, or,
when it already holds them all, takes them all out. **New Hopper…** makes one
with all of them in it.

**Manage a hopper** from its right-click menu:

- **Rename…** gives it a new name. Once it's public, its address stays the same.
- **Description…** sets the line shown on its page (280 characters at most).
- **Make Public…** gives it its own page on your blyg (`/h/<name>/`), listed
  under Collections on your homepage and archive. It never appears in your
  feed. Burrow asks first, and then shows the address. **Make Private** takes
  the page down.
- **Delete Hopper…** deletes the hopper after asking. Its posts aren't
  touched.

New hoppers are made with **New Hopper…** in the sources pane's right-click
menu, or Blyg › Feeds › New Hopper…. A new hopper is private. Making, renaming and
deleting a hopper happen on your blyg, so they need it to be reachable. If the
hopper changes on your blyg at the same moment (say, renamed in the web
studio), Burrow reads it again and sends a rename or description once more.
Making it public is sent again only if its page would keep the address
Burrow showed you; otherwise Burrow says so and shows the hopper as your blyg
now has it, and you can choose again.

| | |
|---|---|
| ![A hopper picked in the Reader](screenshots/reader-hoppers.png) | ![The Hopper picker on a post](screenshots/reader-hopper-picker.png) |

**Search** (⌘F, or `/` with the list focused) filters whatever you're reading
as you type, over the title, the author, the blyg and the text of the posts
already on your Mac. Nothing is fetched to search.

**Mark read or unread.** ⌘-click and ⇧-click pick several posts, ⌘A picks
every post in the list, and esc lets go. **r** marks the picks (or the open
post) read, **u** unread; the right-click menu says how many (*Mark 3
Unread*). **⌘Z** (Edit › Undo) takes back the last mark, as it takes back
a Save, a hopper change or a quote-tray change; the Edit menu names what it
will undo, and ⇧⌘Z does it again.

**Mark all read.** ⇧R on the reading screen, in the Stream or the Reader,
marks everything to read in what you're looking at: the source the list
shows, or the whole stream. A search narrows it to the matches. It marks
them at once and says so (*Everything to read in Rue · ⌘Z undoes it*):
**Edit › Undo Mark All Read** (⌘Z) brings them back, scrolled to and marked
for a moment. It's also **Mark All Read** in a subscription's, folder's or
hopper's right-click menu, **Mark All Read in …** in the sources pane's own
menu, **Blyg › Feeds › Mark All Read**, and in the command palette (⌃⌘P). **u**
marks a post unread again.

![Picking posts in the Reader](screenshots/reader-picks.png)

**Read state syncs** between your Macs through your blyg when your sign-in
allows **reading:state** (see [Server requirements](server.md)), and marking
unread syncs too. Otherwise it stays on this Mac.

**Subscriptions** take their name from the blyg or feed, and follow it when
it changes. Right-click one for **Rename…** (your own name, kept as you
set it) and **Use the Blyg's Own Name** to hand it back. A blyg's menu
also has **Resync**, which asks your blyg to read that blyg again and says
how many posts changed (*Resynced Rue · 3 changed*); a plain feed has none.
**⇧⌘R** (Blyg › Feeds › Resync All Feeds) asks your blyg to poll every
subscription at once.
Each subscription on the Subscriptions screen says when your blyg last
polled it and, in the alert colour, how many polls in a row failed and any
flag the blyg raised on it (a feed answering for another site, say). The
screen reads them again each time you open it.

| | |
|---|---|
| ![A subscription's menu](screenshots/reader-sub-menu.png) | ![Renaming a subscription](screenshots/reader-sub-rename.png) |

## Write while you read

A post box runs along the foot of the reading screen, under the Stream and
under the Reader's panes alike, so you can write without losing your place.
It never covers the post you're reading. Press `c` (with the list focused)
or ⇧⌘K from anywhere in the window (Blyg › Feeds › Compose While Reading), and type.
It grows as you write, up to eight lines.

- **⌘⏎** (or **Post**) publishes it as a fragment, the way quick capture
  does. A post that quotes another, or runs past 1,000 characters, goes as a
  thread; the footer says which.
- **A moment to change your mind:** Post waits three seconds first, and the
  footer counts down (*Posting in 3 s · esc cancels · ⌘⏎ posts now*). esc,
  **Cancel** or any edit stops it, and nothing has left your Mac; ⌘⏎ again
  posts at once. (⌘⏎ in the editor opens the publish sheet instead; here
  the wait is the safety net.)
- **⌘D** (or **Draft**) keeps it as a draft on your blyg.
- **⤢** moves the text into the full editor as a draft, for longer writing.
- **❝ Quote**, with a blyg post open, puts that post's `![[id]]` in the box.
- `[[`, `![[` and @-mentions work as they do in the editor.
- **esc** gives the keys back to the list and keeps your text. While the
  box has the keys, the list's single-key shortcuts don't fire.

Text you haven't posted is kept across screens and restarts. A post that
fails keeps the text and says why; trying again won't make a second post.
The Posts screen is unchanged.

When you relaunch Burrow, it reopens where you were: the same screen, the
reading source and the post open in it, and the list scrolled to the same
place. A source you've since removed reopens as the Feed, and a post you
marked unread is selected in the list rather than opened (opening it would
mark it read). With nothing to come back to, Burrow opens on Reading. It
stays on Posts during the first-run setup and the tour, and when there's no
blyg to read from.

## Which one do I use?

Burrow has several ways to keep a post. In plain words:

- **Saved** (it was the Shelf): posts you mean to come back to soon. A short
  list, in your order, synced with your blyg. (**+ Save** in ⋯ More, or ⌥⌘B;
  Ctrl+Shift+A on Windows.)
- **Hopper**: a named collection on your blyg, yours and others' posts
  together; make it public and it gets its own page. (**h**.)
- **Trail**: a path through posts in an order you choose, each with a note
  on why, which you can publish as one thread. On this Mac only. (**t**.)
- **Quote tray**: posts you'll quote in what you write next; quoting one
  takes it off. (**q**.)
- **Background**: posts you want out of the way without marking them read.
  (**b**.)

## Trails

A trail is a path through posts you chose to keep, with a word on why each
one is there: yours and other people's, in your order.

- **t** (or **⤳ Add to trail** in ⋯ More under the post) adds the post
  you're reading to the current trail and asks why
  (⏎ keeps it, esc skips). With no trail yet, it asks for a name first.
- **⇧T** starts another trail, with this post as its first stop.
- The **trail bar** above the post box shows the trail's name (click it for
  the next trail), its stops (click one to open it, drag to reorder, × to
  take it off) and "stop 2 of 4" for the post in front of you.
- The Reader's sources pane lists your trails under **Trails**. Pick one and
  the list shows its stops in order, so j/k walk it.
- **⇧⌘T** (Blyg › Feeds › Publish Trail…) writes the trail as a thread of quotes,
  `# name` then `![[id | why]]` for each stop, into a new draft. Nothing is
  published until you publish it. **h** on that sheet makes a private
  hopper of the stops instead.

Trails stay on this Mac and tell no one. Posts from feeds can't be stops
(a trail publishes as quotes). A post its author withdraws stays on the trail
as "withdrawn", without its text, and is left out when you publish.

On Windows the keys are Shift+T and Ctrl+Alt+T.

## The quote tray

Found something you'll want to quote later? Press **q** on the reading
screen, or **⌥⌘K** anywhere (Post › Tangle › Put on Quote Tray), and it goes on the
**quote tray**, a strip above the status bar. The tray is kept for each blyg.
When you quote, the `[[` / ⌘K picker lists the tray first, marked ❝; placing
a post takes it off. On the strip, ←/→ pick a post, ⏎ places it, ⌫ takes it
off.

You can also **drag** a post into what you're writing: a stream post, a
Reader row, a lineage row or a tray chip. In a thread it lands as a quote on
its own line, after the line you dropped it on; in a fragment as a link where
you dropped it. Dropped on the omnibar, it starts a new thread quoting it;
dropped on the post box under Reading, it's quoted there.

On Windows the key is Ctrl+Shift+T.

## Unsubscribing and the trash

On a blyg running studio 0.78 or later, **Unsubscribe** on the Subscriptions
screen (⌃⇧⌘S) doesn't delete anything at once. It asks once more
("Unsubscribe? To the trash for 30 days"), then moves the source to the
**trash** at the end of the Subscriptions screen:

- Its posts leave Reading, and it leaves your Sources.
- Its hopper picks, thumbs and read marks wait in the trash with it, for 30
  days. Each source there says what it keeps and how many days are left.
- **Restore** brings it back, with its marks; its posts come back as your
  blyg reads the source again. Subscribing to the same address again does
  the same.
- **Delete now** asks first, then forgets the source and its marks for good.
  After 30 days your blyg does this on its own.

The trash lives on your blyg, so another studio or Mac sees the same one.
On an older studio, Unsubscribe deletes the subscription at once, as it
always did, and there's no trash.

**The same blyg under two addresses.** A blyg can answer at more than one
address (its own domain and its workers.dev one, say). If you subscribe to
a blyg you already follow under another address, your blyg refuses, and the
Subscribe sheet names the subscription that already follows it. If two
subscriptions turn out to be the same blyg later, each says so on the
Subscriptions screen; which address to keep is yours.

## Import and export subscriptions (OPML)

Moving from another feed reader? Export an OPML file there (Feedly,
NetNewsWire, Inoreader, Miniflux, Reeder and most others can), then choose
**File › Import Subscriptions from OPML…**, or **Import OPML…** on the
Subscriptions screen (⌃⇧⌘S).

- Burrow lists the file's feeds, grouped under the folders they had in the
  other reader. Feeds you already follow say **already following** and start
  unticked, and a feed listed twice appears once.
- 1–9 or Space tick and untick, ⌘A ticks all or none, ⏎ imports the ticked
  ones, and esc cancels.
- Every feed is subscribed on your blyg, as if you'd added it by hand. The
  import goes slowly, about 30 feeds a minute, because each new subscription
  makes your blyg fetch that feed's archive. Esc stops it after the feed in
  progress, and what's done stays done.
- Imported feeds go into a folder named **Imported feeds** in the Reader,
  made the first time you import (file them elsewhere whenever you like).
  Feeds you already followed stay where you filed them. The other reader's
  folders are only shown in the list; they don't become folders here.
- Imported feeds aren't added to your public blogroll.
- At the end Burrow says how many were added, already followed, or failed,
  with each failure's reason: *not a feed* (nothing at that address your blyg
  could read as a blyg or a feed), *unreachable* (Burrow couldn't reach your
  blyg), or *refused*. **r** retries the failed ones.

**File › Export Subscriptions as OPML…** (or **Export OPML…** on the
Subscriptions screen) saves every subscription to an OPML file
(`burrow-subscriptions.opml`) that other readers can import. Your blyg's
public `blogroll.opml` lists only the subscriptions you put in your blogroll;
the export lists them all.

Both need a connected blyg, since your subscriptions live there. From a
terminal: `blygger +import-opml <file>` (add `--dry-run` to see what would be
added) and `blygger +export-opml <file>`.

## Discover blygs

**Blyg › Subscribe › Discover Blygs…**, or **Discover…** on the Subscriptions screen,
lists the blygs on [blygger.com](https://blygger.com)'s public directory that
you don't follow yet, newest listing first, five at a time.

- Each row gives the blyg's name, its address, and how active it is (high,
  medium or low activity, and when it last posted, or "activity not measured
  yet").
- Under the address, a row says who writes the blyg and which client
  publishes it ("by Ada · client blygger-studio/0.75.0"), when the directory
  says. A name with a page is a link; it opens in your browser.
- Blygs listed since you last opened Discover say **new**. The first time,
  nothing does, since everything would be. Your blyg remembers the newest
  listing you've seen, so the studio and Burrow agree on what's new.
- j/k (or ↓/↑) move, ⏎ subscribes (the same as **Subscribe…**), **o** opens
  the blyg in your browser, **a** and **c** open the selected row's author's
  and client's pages (shown when the row has them), **m** shows five more,
  and esc closes.
- Your own blyg and the blygs you already follow are left out. One you
  subscribe to stays in the list, marked **added**, until you close it.
- Subscribing doesn't add a blyg to your public blogroll.

Burrow reads the directory only when you open Discover, without signing in
to anything. It needs a connected blyg, since subscriptions live there.
Discover is in the desktop app only: Burrow on the web talks to nothing but
your own blyg.

## Acting on a post

The selected post shows its actions. The common ones are chips under the
post: **Quote into a thread**, **Reply**, **Catch up** (when the
post draws on others) and **↓ Background**. The rest are in **⋯ More**, at
the end of the row: AI reply, Fork, Link post, Open Public Permalink, → Notes,
Add to Hopper…, + Save, the other Background choices, Copy [[id]], Copy URL,
Add Author to Address Book… and ⤳ Add to trail.
The menu shows each one's key where it has one (**h**, **t**, ⌥⌘B, ⌥⌘L), and
those keys (and **b** and **q**) work as before. Each says what it
makes:

- **Quote into a thread**: `![[id | label]]` in a thread of yours, labelled
  with the post's heading or title (see
  [labelled links](writing.md#labelled-links)).
- **Reply**: a new thread that responds to the post (Blygger's protocol
  calls a reply a *stub*). It starts quoting the whole post, with the caret
  below the quote, and a line above the editor says "Write your reply below
  the quote". To quote only part of the post, select
  the text inside its quote in the editor's preview (**select a passage in
  the preview** shows it) and press **❝ quote only this**, or ⇧⌘D: the
  passage goes under that quote's `![[id]]` as `>` lines, whichever of
  several quotes it is. **Quote another passage** adds a whole-post quote
  after the caret to select from, for a running commentary; **quote whole
  post** goes back. A quote inside the quote, or a preview that hasn't
  caught up with your typing, offers nothing.

  ![Choosing a passage in the reply's preview](screenshots/stub-passage.png)

- **AI reply**: the same, with a first draft from AI.
- **Link post · new fragment**: a fragment that links to the post (`[[id]]`)
  without responding to it.
- **Fork**: a new thread from a *pinned* version of the post. Forking only
  descends from pins, so on an unpinned current version Fork is greyed out
  and its tooltip says where to find a pin. When the current version is
  itself pinned (the pill reads `📌 vN · current`), ⋯ More lists it as
  **Fork this pin**, which forks it.
- **→ Notes**: adds the post to your [notes](notes-and-browser.md).
- **Open Public Permalink**, and More like this / Less like this (👍 / 👎). Post ›
  Copy URL copies its address.
- **Share…**, in a post's right-click menu, hands the post's page to the
  Mac's share sheet. Windows has no share sheet yet: use Copy URL. See
  [Links, sharing, printing and notifications](links-and-sharing.md).

**Video clips** in a post play in place, in the reader, in quoted posts and
in the preview: the clip's poster with the player's controls, and nothing
loads beyond its first frame and length until you press play. A clip never
starts, loops or mutes by itself, and only one served over https plays.

### Read it on the author's site

Some blygs are worth seeing as their author styled them. Settings (⌘,) ›
Reading › **Open posts on the author's site** (`open-posts-on-site = true`)
shows an opened post's own page, the one its author published, in place of
Burrow's reader: the page takes the whole reading pane, with the browser
pane's toolbar along its top. The list or stream stays beside it, the pane
keeps its size and moves with the layout, and the post counts as read when
you open it.

- The toolbar has **Burrow reader | Author's site** (switches this one
  view), ← and → (the page's own history), ↻, the page's title and address,
  🛡 (the browser's shield for that site) and ↗ (opens it in your default
  browser). The action row stays under the page.
- **j / k** and ↑ / ↓ still move through posts. Space pages down the page,
  and at its end opens the next post to read. A click in the page hands the
  keys back to the list unless you clicked into a text field.
- The next post you open follows the setting again. A subscription's menu
  (right-click it in the sources pane) can **Open Posts on the Author's
  Site** always, **in Burrow's Reader** always, or **as Settings Says**:
  some blygs look great, some don't.
- A post without a page of its own opens in Burrow's reader, and a quiet line
  says so. A pinned version, a diff and a withdrawn post are always Burrow's.
- The page has the [browser pane](notes-and-browser.md#the-browser-pane)'s
  cookies, content blocking and per-site shields, and no access to the app.
  Links you click in it stay in it. Links you click in Burrow's reader still
  open in the browser pane, which slides over as before.
- On Windows it's the same (without content blocking, as in the browser
  pane). Where there's no browser pane, opening a post opens its page in
  your default browser (not while you move with the keys), and Burrow's
  reader shows it here.

In the web app, ⚙ Reading has the same choice for that browser: opening a
post also opens its page in a new tab, and the post stays in Burrow with a
link back to the page and **Read … here instead** for its blyg.

The web app can also **mark all read**: ✓ Mark all read… in the sources
pane (⌃⌥A), or ✓ All read on a phone, marks every unread post of the source
and lens you're looking at, after asking. It needs a blyg that takes read
marks in bulk (blygger-studio's `markReadBatch`).

### The changelog

Every version of a blyg post can carry its author's note. By default Burrow
shows the latest one: on a stream card (`V3: …`) and, when a post you've read
was edited, the notes since you read it. Settings › Reading › Changelog (a
blyg on blygger-studio 0.58 or later) chooses, on your blyg, what an opened
post shows:

- **The latest note**, as before.
- **The full history**: every version's note, newest first, with its date and
  📌 for a pinned version.
- **An AI summary**: your blyg's change-notes model summarizes the notes
  (never the versions' text) once per version, and keeps it. It is asked for
  only when you open a post, never for a card in a list, and it is always
  labelled with the model's name and **not the author's words**. While it's
  being written, or if it can't be (no model key, say), the history shows.

The same setting applies to your own posts read in the Reader. The second row
chooses what **your post pages** show of their changelog (the studio draws
those). Burrow never sorts, hides or files a post by what its note says.

When you publish a new version, the publish sheet's **Summarize the full
history so far** (off each time) makes **Draft a note** write a note that
covers every version so far, ending with this one.

### Signals

**Blyg › Upkeep › Signals…** is your private record: the posts you marked
**More like this** (👍) and **Less like this** (👎), and an activity log of
what you did (thumbs, hoppers, replies, forks and quotes), newest first. Nothing in it is published, and it shows no
counts. 1–3 switch lists, and ⏎ opens a post in Reading when you still hold
it.

![Reading a post](screenshots/reading.png)

### Copies elsewhere

When an author lists where else they posted something, Reading shows it under
the post's source line, on every stream card and in the full view: **the
author says it is also at** and each copy's host, as a plain link (Studio's
wording).
It's the author's claim: Burrow doesn't fetch or check the copies, shows no
counts from them, and never hides or merges a post from another network
because of one. Only `https:` addresses are shown as links.

### Versions of other people's posts

The version pill in a post's header, `‹ vN ▾ ›`, steps through the current
version and the **pinned** ones (unpinned past versions of other people's
posts are never shown). On a pin you can **Quote this version**, **Fork this
pin**, or **Diff vs now**. When an author edits a post you've read, it shows
"edited", with the author's edit notes since you read it.

![Versions of someone else's post](screenshots/versions.png)

## Follow the thicket

Blyg posts quote, reply to and link each other, and the reader lets you walk
that web without leaving it.

- **Every quoted layer** opens in the reader, quotes inside quotes too. Each
  says whose it is ("quoted from … · v2 · open original"). Clicking the name
  opens the profile, anywhere else in the box the post.
- **A reply's "↳ reply to" line** opens what it answers.
- **An ordinary link to a blyg post** opens it in the reader too. When a post
  opens, Burrow asks your blyg which of its links name blyg posts (the studio
  answers from its own cache), or checks the linked pages itself when it
  can't. Other links open in the browser, so you keep your place.
- **A post from a blyg you don't follow** opens as a peek, read from its own
  blyg with nothing saved, under "You're not subscribed to this blyg —
  subscribe?". That link opens the Subscribe sheet with the address filled
  in.

A breadcrumb above the post shows the path you took; click an earlier entry
to go straight back. **⌘[** (Blyg › Feeds › Back) or **‹ back** steps back one post
at a time. Opening a post from the stream, the list or a source starts a new
walk.

### Browsing history

**⇧⌘H** (Blyg › Feeds › Browsing History, or **history** above the post) opens a
pane beside the reader listing this walk and earlier ones, newest first,
indented as the tree they were. Each step opens its post. **clear history**
(click twice) empties it. Esc closes the pane.

The history is private. It's kept in your blyg's own browsing log, so the
web Studio's history pane shows the same walks; with a sign-in that lacks
`reading:state`, it stays on this Mac. It's never published or sent to anyone else.

## Universal quoting

Highlight text anywhere you read, then press **⇧⌘D** (Post › Tangle › Quote Selection
in Draft):

- in the reading pane or the preview;
- in the built-in [browser](notes-and-browser.md#the-browser-pane);
- in your [notes](notes-and-browser.md#the-notes-pane).

The passage goes into the draft open in the editor, at the caret, or into a
new draft if none is open, with where it came from:

- a passage from a post on a blyg you follow, quoted into a thread, becomes a
  **partial quote** of that post, `![[id]]` with the passage under it as `>`
  lines (see [Partial quotes](writing.md#partial-quotes));
- anything else becomes a blockquote followed by a link to the page.

Nothing selected? You get a short message, and nothing is made.

**The "Quote in draft" pill.** While you have text selected in the reading
pane or the preview, a small **Quote in draft** pill appears beside the
selection; clicking it does what ⇧⌘D does. The selection stays until you
quote it, and dragging inside a quote no longer opens the original. ⌘C
copies a selection in the reading pane. In the browser, the **→ Draft**
button reads **❝ Quote → Draft** while text is selected. In the stream,
dragging over or double-clicking a post opens it where its text can be
selected.

## Quotes, replies and forks you can follow

Click a quote's text to open the post it quotes, at the quoted version, or
its author's name for their profile. The "↳ reply to" and "⑂ forked from"
lines under a post work the same way.

Each post lists who quoted, replied to or forked it, from the blygs you follow
and your own published posts: a list, never a count. A post that both replies to
and quotes another is one response, listed as the reply, and a reply to a
passage says so. A post whose generated text used this one as a source is
listed as **drew on this**.

## Generated text

A blyg can mark text in its posts as AI-generated. In the stream's side pane
and the Reader, marked text is tinted, hovering it says it's marked as
generated, and the post ends with a short note: the mark is the publisher's
own disclosure, and Burrow can't verify it. Text without a mark may have been
generated too; a mark only says what the publisher chose to disclose.

When the publisher also disclosed what the generation read (blygger-studio
0.70 and later), the post then lists it: each post it drew on (with "its
author was told" when that post is on another blyg) and each web page it
read, by site and address. Like the mark, this is the publisher's word.

## Formulas

Posts from blygger-studio 0.62 and later can hold mathematics. The Reader and
the stream's side pane draw each formula from the TeX its author wrote, and
nothing else from inside it is kept, so a formula can't carry anything
hidden. The Stream's cards show a formula as its TeX. To write your own, see
[Writing syntax](syntax.md#mathematics).

## Lineage

Beside each post's name, in the stream and in Reader, a small **glyph** shows
its lineage: lines coming in on the left are the kinds of post it draws on,
lines going out on the right the kinds that draw on it. Each kind has its own
place (fork at the top, reply in the middle, quote at the bottom) and colour,
and a dotted line means only a passage. Beside it, **2 · 3** says how many:
the posts it draws on, then the posts known here that draw on it. Hover for
the counts by kind in words. These are the same numbers the web Studio's
lineage glyph shows: when your blyg runs blygger-studio with the
`lineage-glyph` extension turned on, Burrow asks it for them; otherwise it
counts what this Mac holds, by the same rules. The lineage glyph is the one
place Burrow shows counts: responses and mentions stay lists.

**⌃⌘J** (Post › Lineage…), or a click on the glyph, opens the lineage view. The
post sits in a hexagon, what it draws on above it and what draws on it below.
The arrow keys move between them, ⏎ makes a neighbour the centre so you can
walk a conversation one step at a time, ⌫ walks back, **o** opens the selected
post in the reader (marking it read, as opening it from the list does), and
esc closes. Beside the hexagon it says how many each way. Responses are what
your blyg knows when it serves the lineage, else what this Mac holds: posts
in your reading list, your own posts, and verified mentions of your posts.

![The lineage view](screenshots/lineage.png)

Press **−** in the lineage view to zoom out to the **neighbourhood**: two
steps each way, what the neighbours draw on and what draws on them. Colours
are the glyph's (fork, reply, quote); a dashed hexagon is two steps away and
a shaded one is yours. The arrow keys move, ⏎ makes a post the centre, ⌫
walks back, **o** opens the selected post, and **+** goes back to the list.
The second step comes from what this Mac holds.

**Space** (or ⏎) on the post in the middle opens the **ring** of the reader's
actions, always in the same places: **F** fork, **R** reply, **Q** quote,
**L** link post, **V** versions, **O** open on the web. A letter previews the
action: a dashed node shows what it would make, and the panel answers the same
four questions for each (is it a response, is the author told, are their
words in yours, does it show under their post). Fork, reply and quote also
say how many of that kind are already known (**R · 2**). ⏎, or the same letter again,
does it; esc backs out. An action that can't be done (a fork of a post with
no pinned version, say) says why.

![The action ring, previewing Reply](screenshots/lineage-ring.png)

## Catch up

A post that quotes a post that quotes another is a conversation, and reading
it means starting at the bottom. **Catch up** lays it out for you: press
**⇧C** on the reading screen (or click the **Catch up** chip under a post, or
Post › Catch Up…, or **⇧C** in the lineage view) and a sheet lists every post
the conversation leads through, oldest first, the one you were reading last.
Each post shows its author, its date, how the next one uses it ("quoted by
Ada"), and its own words: where it quoted the post before, it says
"↪ quotes Rue" instead, since that post is the card above. The chip shows only
when the post draws on something.

**j**/**k** move, **⏎** (or **o**) opens a post in the reader, and **esc**
closes. **w** turns on **Whole conversation**, which adds the posts you hold
that reply to or quote any of them (side branches). A post this Mac doesn't
hold shows what the quoting post cited of it, and opening it fetches it then,
never before. It goes back at most eight steps and 60 posts.

**s** asks for a short summary, in order and by author, shown at the top of
the sheet as **AI summary**. On blygger-studio 0.69 with a text helpers model
(Blyg › AI on Your Blyg…), your blyg writes it, once per set of versions, and
the label ends "on your blyg"; otherwise, or with Whole conversation on, your
own AI provider writes it. It's for you to read: it never goes into a post.
esc stops it. With neither set up, the panel says so and links to
Settings › AI.

## Reading time and inspect

Two bundled [extensions](extensions.md#reading-time-and-inspect), off until
you turn them on, add to each post: **reading-time** ends its byline with
**· 4 min** (the word count on hover), and **inspect** adds **⋯** to its
actions, with the record Burrow holds for it (ids, versions, references,
hashes, and its JSON).

## Responses

**Responses** (⇧⌘M, the tab at the top; it was called Mentions) lists the
verified responses to your own posts, grouped by post: who quoted, replied to
or forked which post, and when. (Reading's **Mentions** source is different:
the posts you hold that mention you, to read.) You can hide one, and your own
posts list their mentions under them in ⌘Y and in the reading pane. Click a
response's name to read the post that responded in the reader, as a blyg
link in a post opens; ↗ opens its web page where links go (the browser pane,
or your default browser). Click **On “…”** above a group to open your own
post, the one those responses point at.

**When a read fails.** If Responses, or a post's history, can't be read
(offline, or your blyg didn't answer), it says so with **Retry reads** beside
it (also **Blyg › Feeds › Retry Reads**). That asks your blyg again, reads again
what failed, and re-reads the lists on screen (your posts, the reading rows
and their counts), so nothing stays stale until the next sync.

**Linked from.** When someone's post links to yours with `[[id]]` (on
blygger-studio 0.64 and later), your blyg gets a **link notice**. A link isn't
a response, so it never shows on your post's page or among its responses.
Responses lists a post's notices after its responses, under **Linked from ·
only you see these**: “Ada linked to this”, with ↗, Reply and Hide, as
responses have.

**Responses by keys:** j/k (or ↓/↑) move through the responses and notices,
**h** hides or unhides one, **r** replies, and **o** or ⏎ opens it ↗.

**Outbound** beside **Inbound** lists the Webmentions your blyg sent for your
posts: which version of which post, the page it pointed at, and where the
delivery stands (sent, pending with its next try, failed with the reason, or
no endpoint on the other side). **Reply** on a response opens a reply to it
when your blyg holds that post, and otherwise offers to subscribe to its
blyg first. Inbound mentions are grouped by your post, as your blyg orders
them.

Your blyg decides whether a post's public page shows its responses. In
**Site settings** (Blyg › Site Settings…), **Show responses by default** sets
it for the whole blyg, on blygs that report it. On the Responses screen, each
post has one control, **On the post's page: Show · Hide · Site default**:
Site default (the default) follows the site setting and says what it does,
and Show or Hide is the post's own choice. Site settings also hold the site's title, author, bio and
links, the time zone for dates on your pages, **Accept mentions**, where you
type to search in the `[[` picker (**Writing**), and the blyg's **Mode**
(Publish mode or [Notebook mode](writing.md#notebook-mode-private-posts)), on
blygs that report them.
**Blyg › Set Up Your Blyg…** walks through the same settings one step at a
time, as the studio's setup does (see
[Setting up your blyg](getting-started.md#setting-up-your-blyg)).

![Responses](screenshots/mentions.png)

## Your blyg's public site

**Blyg › Site…** sets up the rest of your blyg's public site, as Studio's
settings page does (each section shows when your blyg's studio offers it):

- **Appearance:** the **public theme** your pages use (Auto, Paper, Cream,
  Slate, Solarized Light and Dark, Nord, or your own), with a preview.
  **Custom** is Studio's theme editor: eight colours, a name, and an
  optional dark companion for readers in dark mode, with a warning when
  text would be hard to read. The **studio theme** is the web studio's own
  palette, its reader included (in a browser): **Same as public** (the
  default) wears the public theme, or pick Auto, a preset or your custom
  one. For colours of your own, make a custom palette under the public
  theme (**Custom**) and choose it here. It changes neither your public
  pages nor Burrow. The **typeface** is one of eight
  that are already on your readers' devices. (Burrow's own look is in
  Settings, not here.)
- **Home page:** newest first or pace-layered, a **front page** (one of your
  published threads in place of the latest items) and the **posts path**
  where the latest items live (`/posts/` unless you change it).
- **Links:** the main menu on every page: where it sits, the threads it
  lists first, your own links, and the standard ones.
- **Profile:** your **avatar** (Upload…), the address your name links to,
  and the blyg's canonical address.
- **Network:** an RSS feed for each public collection (hopper).
- **Updates:** whether your blyg checks for new studio releases. When there
  is one, the status bar says so quietly, with a link to the release notes.
- **Extensions:** your studio's own extensions, on or off.

Nothing reaches your blyg until **Save** (⌘⏎), and Save sends only what
you changed. If your blyg refuses something, the sheet says why in its
words.

## Address book

On studio 0.56 or later, your blyg keeps an address book, and **Blyg ›
Address Book…** manages it: search, add, edit and remove people by handle, name
and https address. **Check page** asks your blyg to read the address's
`rel=me` links and keep them as the contact's other addresses; if it can't
read the page, it says why and the contact still works.

**Post › Add Author to Address Book…** on a reading post fills in its author's
name and address (or says they're already there as `@handle`), and
subscribing to a blyg offers to add it. A handle in your writing becomes a
link to that person when your blyg publishes it.

## Profiles

⌃⌘I on a post (or a click on its author's address, its "↳ reply to" /
"⑂ forked from" line, a mention, or a blogroll entry) shows who wrote it:
name, bio, links, their blogroll, recent posts, and the blygs they quote,
reply to and fork. **Follow** in one click (private; nobody is told), or **add
them to your own public blogroll**. ⌘O (File › Open…) opens any address, and Blyg › My
Profile shows yours as visitors see it.

Profiles are fetched from the blyg's public files without your token, only
when you open one, and kept for offline use. There are no follower counts
anywhere.

| | |
|---|---|
| ![A profile](screenshots/profile.png) | ![Your own profile, with blogroll toggles](screenshots/profile-own.png) |
