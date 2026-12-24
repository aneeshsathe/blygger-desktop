# Links, sharing, printing and notifications

Burrow takes things from the rest of your computer, and hands your posts
back to it. Most of this page is macOS's for now; each section says what
Windows does.

## `blygger://` links

Another app, a bookmark or a Shortcut can open Burrow at a place with a
`blygger://` link. A link only opens something: it never saves, publishes or
sends anything. What happens next is up to you, in the panel it opened.

| Link | Opens |
|---|---|
| `blygger://capture?text=…&url=…&title=…` | Quick capture, holding the text as a quote, with a link to where it's from |
| `blygger://new` | A new post |
| `blygger://open/<id>` | Your post with that id, in the editor |
| `blygger://reading` | Reading |

Each value in a capture link is URL-encoded (`%20` or `+` for a space). All
three are optional: with only `url` and `title`, quick capture opens holding
a link to the page. An address that isn't a plain `http://` or `https://` one
is left out.

Quick capture keeps what a link put in it the same way it keeps what you
type: close it and the text stays as a scratch note on this Mac (or a draft,
with `capture-default = draft`); ⌘D saves a draft on your blyg; ⌘⏎
publishes. Your browser asks before it hands a `blygger:` link to Burrow.

On Windows, Burrow doesn't register the scheme yet, so links from other
apps don't reach it there.

### A Safari bookmarklet

Make a bookmark (Bookmarks › Add Bookmark…), then edit its address to this,
all on one line:

```text
javascript:location.href='blygger://capture?text='+encodeURIComponent(String(getSelection()))+'&url='+encodeURIComponent(location.href)+'&title='+encodeURIComponent(document.title)
```

Select a passage on a page and choose the bookmark: quick capture opens with
the passage quoted and a link back to the page. With nothing selected it
holds just the link.

### A Shortcuts recipe

In the Shortcuts app, make a shortcut that captures whatever you share to it:

1. **Receive** *Text* and *URLs* from the **Share Sheet**.
2. **URL Encode** the *Shortcut Input*.
3. **Text**: `blygger://capture?text=` followed by the *URL Encoded Text*
   variable.
4. **Open URLs** with that *Text*.

Turn on **Show in Share Sheet** in the shortcut's details. A shortcut that
opens `blygger://new` or `blygger://reading` is a one-step version of the
same idea, for a key or the menu bar.

For example, `blygger://capture?text=Low%20tide%20at%20noon&url=https%3A%2F%2Fblyg.example.com%2Ft%2Ftides%2F&title=On%20tides`
opens quick capture holding:

```markdown
> Low tide at noon
>
> — [blyg.example.com](https://blyg.example.com/t/tides/)
```

## Share…

**Post › Share…** offers your published post to the system's share sheet
(Messages, Mail, Notes, Reminders and the apps you've added), with its public
address and title. A draft, a scratch note or a private post has no public
address: Share… says so (*Nothing to share*), and the command palette shows
it dimmed with that reason. In Reading, a post's right-click menu has Share…
for its page.

Windows has no share sheet in Burrow yet, so it has no Share…: **Post › Copy
Link** copies the address to paste where you like.

## Print…

**File › Print…** (⌘P; Ctrl+P on Windows) prints the preview, as your blyg
would show the post. Show the preview first (View › Preview, ⌃⌘E): with no
preview on screen, Print… says so, and the palette shows it dimmed. The command palette's key on a Mac is
⌃⌘P, so ⌘P is free for Print.

## Notifications

Burrow can tell you when someone responds to one of your published posts,
and when an edition of your agentic feed you asked for is ready. It is off
until you turn it on in **Settings › Notifications**, which is when macOS asks
whether Burrow may notify you. If you say no there, the setting goes back off,
and Settings says to allow Burrow in System Settings › Notifications first.

The setting is `notifications = true` in the [config file](config.md), so you
can also write it there and reload the config.

- Notifications come only while Burrow is in the background. While you're
  using it, nothing pops up.
- One notification per post: a second response replaces the first.
- Clicking a notification opens the post (or Reading, for an edition).
- The Dock icon counts the posts with responses you haven't read. Opening
  Blyg › Responses reads them, and the count goes.
- A draft's or a private post's title never appears in a notification.

Burrow checks for responses every few minutes while notifications are on.
Responses to your posts reach your blyg when its studio next polls, so a
notification can come a while after the response was written.

Windows doesn't show Burrow's notifications yet: the setting is kept there,
and Settings says nothing will appear.
