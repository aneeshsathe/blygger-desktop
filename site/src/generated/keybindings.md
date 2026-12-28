<!-- Generated from crates/blyg-app/src/keymap.rs by scripts/gen-docs.sh.
     Don't edit it by hand: cargo test fails when it's out of date. -->

### Anywhere

| Key | What it does | Menu |
|---|---|---|
| ⌘, | Settings | Burrow › Settings… |
| ⇧⌘, | Reload the config file | Burrow › Reload Config |
| ⌘< | Reload the config file |  |
| ⌘Q | Quit | Burrow › Quit Burrow |
| ⌘H | Hide Burrow (macOS only) | Burrow › Hide Burrow |
| ⌥⌘H | Hide the other apps (macOS only) | Burrow › Hide Others |
| ⌘W | Close the main window (the Dock icon opens it again); in quick capture, keep the note (macOS only) | File › Close Window |
| ⌃⌘F | Full screen on/off (macOS only) | View › Enter Full Screen |
| ⌘M | Minimize the window into the Dock (macOS only) | Window › Minimize |
| ⌘D | Make draft (a scratch note → a draft on the blyg) | Post › Make Draft |
| ⌘S | Quick capture: keep it (scratch, or a draft per capture-default) |  |
| ⌘? | Burrow Help: the documentation site | Help › Burrow Help |

### In the main window

| Key | What it does | Menu |
|---|---|---|
| esc | Dismiss the notice that's waiting for you |  |
| ⇥ | The next pane or field |  |
| ⇧⇥ | The previous pane or field |  |
| ⌃⇥ | The next pane or field, out of the editor too |  |
| ⌃⇧⇥ | The previous pane or field, out of the editor too |  |
| ⌘L | Search posts: the omnibar | Edit › Find › Search Posts… |
| ⌥⌘F | Jump to the search field (the omnibar) |  |
| ⌘F | Find in the post: the find bar over the editor (in Reading, its search) | Edit › Find › Find… |
| ⌘G | The next match of the find text (⏎ in the find bar) | Edit › Find › Find Next |
| ⇧⌘G | The previous match of the find text (⇧⏎ in the find bar) | Edit › Find › Find Previous |
| ⌘E | Use the selection for Find: the find bar's text, without opening it (no key on Windows, where Ctrl+E is the preview) | Edit › Find › Use Selection for Find |
| ⌘J | Jump to the selection: scroll the editor back to the caret (no key on Windows, where Ctrl+J is the lineage) | Edit › Find › Jump to Selection |
| ⌘. | Cancel: what esc does |  |
| ⌘N | New post | File › New Post |
| ⌘⏎ | Publish… (focus outside a text field) |  |
| ⌃⌘T | Fragment ⇄ thread | Post › Thread |
| ⌃⌘E | Preview on/off, in place | View › Preview |
| ⌘Z | Undo: the last command (in a text field, the typing) | Edit › Undo |
| ⇧⌘Z | Redo: the last command undone | Edit › Redo |
| ⌃⌘O | Open the post's public permalink | Post › Open Public Permalink |
| ⌘= | Bigger writing text | View › Bigger |
| ⌘+ | Bigger writing text |  |
| ⌘- | Smaller writing text | View › Smaller |
| ⌘0 | Actual size | View › Actual Size |
| ⌘1 | Write: list + editor | View › Write |
| ⌘2 | List + editor + preview | View › List + Editor + Preview |
| ⌘3 | Full editor: editor + preview | View › Full Editor |
| ⌃⌘0 | Blyg switcher: every blyg you're signed in to (or click the title) | Blyg › Switch Blyg… |
| ⌃⌘1 | Switch to the first blyg in the switcher (Blyg › Switch To) |  |
| ⌃⌘2 | Switch to the second blyg |  |
| ⌃⌘3 | Switch to the third blyg |  |
| ⌃⌘4 | Switch to the fourth blyg |  |
| ⌃⌘5 | Switch to the fifth blyg |  |
| ⌃⌘6 | Switch to the sixth blyg |  |
| ⌃⌘7 | Switch to the seventh blyg |  |
| ⌃⌘8 | Switch to the eighth blyg |  |
| ⌃⌘9 | Switch to the ninth blyg |  |
| ⌃⌘G | Generate: fill the [TK] under the caret, or open the AI helpers | Post › Generate (TK) |
| ⌃⇧⌘G | Shorten to fit 1000 (AI; you accept or reject) | Post › Shorten to Fit 1000 |
| ⌘R | Reading list (again: back to posts) | Blyg › Reading |
| ⇧⌘M | Responses: who quoted, replied to or forked your posts | Blyg › Responses |
| ⌃⇧⌘S | Subscriptions | Blyg › Subscriptions |
| ⌘Y | Versions of this post | Post › Versions… |
| ⌃⌘J | Lineage: what this post draws on and what draws on it | Post › Lineage… |
| ⌥⌘E | Write an edition now: Burrow's AI lays out your Agentic feed from what's new | Blyg › Agentic Feed › Write an Edition Now |
| ⇧⌘E | Regenerate now: your blyg's built-in digest writes a fresh Agentic feed edition | Blyg › Agentic Feed › Regenerate Now |
| ⇧⌘U | Subscribe to this blyg: the Agentic feed's selected card, or the post you peek at | Blyg › Subscribe › Subscribe to This Blyg… |
| ⌘K | Quote a post in this thread | Post › Tangle › Quote… |
| ⌥⌘R | Reply: a new thread of yours that replies to this post (yours too) | Post › Reply |
| ⌥⌘Q | Quote this post into a thread (![[…]]; the draft open, or a new one) | Post › Tangle › Quote into a Thread |
| ⌥⌘L | Link post · new fragment: [[…]] to this post, not a reply | Post › Tangle › Link Post · New Fragment |
| ⌥⌘P | Add to hopper: put this post in one of your hoppers, or take it out (h on the reading screen) | Post › Add to Hopper… |
| ⌃⌘B | Saved: the posts you keep to hand (1–9 opens one) | Post › Saved… |
| ⌥⌘B | Save the open post, or remove it from Saved | Post › Save to Saved |
| ⇧⌘T | Publish trail…: the current trail as a thread draft (t / ⇧T in Reading add stops) | Blyg › Feeds › Publish Trail… |
| ⌥⌘K | Quote tray: put this post on it, to quote later (⌘K lists it first; q in Reading) | Post › Tangle › Put on Quote Tray |
| ⌥⌘⏎ | Split view: the selected post beside the one you're writing (again: close it) | Post › Tangle › Open Beside |
| ⌥⌘[ | Split view: the keyboard to the left post | View › Left Post |
| ⌥⌘] | Split view: the keyboard to the right post | View › Right Post |
| ⌥⌘U | Nearby thoughts: open or close the drawer of your posts that say what this paragraph says | View › Nearby Thoughts |
| ⌘P | Print the preview | File › Print… |
| ⌥⌘1 | Reading as a stream (the default) | Blyg › Feeds › Stream |
| ⌥⌘2 | Reading as a list with the post beside it | Blyg › Feeds › Reader |
| ⇧⌘K | Compose while reading: the post box at the foot of the reading screen (c there) | Blyg › Feeds › Compose While Reading |
| ⌥⌘S | Show or hide the Reader's sources pane (smart feeds, folders) | Blyg › Feeds › Sources Pane |
| ⇧⌘R | Resync all feeds (your blyg polls every subscription now) | Blyg › Feeds › Resync All Feeds |
| ⇧⌘H | Browsing history beside the reading pane: where following links took you (private) | Blyg › Feeds › Browsing History |
| ⇧⌘⌫ | Discard this draft or scratch note (asks first) | Post › Discard Draft… |
| ⌥⌘Z | Discard unpublished changes: back to the published version (asks first) (no key on Windows, where it would be AltGr+Z) | Post › Discard Changes… |
| ⌃⌘I | Profile of this post's author (yours on your own post); again closes it | Blyg › Profile |
| ⌘O | Open: paste a blyg, a post or a feed, and see its profile | File › Open… |
| ⌥⌘→ | Tutorial: next step |  |
| ⌥⌘← | Tutorial: previous step |  |
| ⇧⌘B | Browser pane: close it, or bring back the last page (none yet: open it to type an address) | View › Show Browser Pane |
| ⇧⌘N | Notes pane: open it and move into it, or close it from inside (quotes a selected passage) | View › Notes |
| ⇧⌘D | Quote the highlighted passage (a page, a post, your notes, or a reply's preview quote) in the draft | Post › Tangle › Quote Selection in Draft |
| ⌃⌘P | Command palette: every action, theme, font, blyg, hopper and post, by name | View › Command Palette… |
| ⇧⌘F | Focus mode: the line you're on stays put, the rest steps back (esc leaves) | View › Focus |

### While typing in the editor or a text field

| Key | What it does | Menu |
|---|---|---|
| esc | Dismiss the notice (while typing) |  |
| ⌘F | Find in the post (typing in it) | Edit › Find › Find… |
| ⌘. | Cancel (typing in a field) |  |
| ⌘⏎ | Publish… | Post › Publish… |
| ⌘; | Check the document now: the next misspelled word, with its suggestions | Edit › Spelling and Grammar › Check Document Now |
| ⌥⇧⌘V | Paste and match style: the clipboard's text as plain text | Edit › Paste and Match Style |
| ⌘B | Bold: **the selection** (again: plain) | Format › Bold |
| ⌘I | Italic: *the selection* (again: plain) | Format › Italic |
| ⌃⌘M | Formula: LaTeX between dollars, $x^2$ inline, $$…$$ on its own lines | Format › Formula |
| ⌥↑ | Nearby thoughts: the row above (typing in the editor) |  |
| ⌥↓ | Nearby thoughts: the row below (typing in the editor) |  |
| ⌥⏎ | Nearby thoughts: link the chosen post over the phrase it shares ([[id \| phrase]]) |  |
| ⌥⇧⏎ | Nearby thoughts: quote the chosen post on a new line (![[id \| title]], threads only) |  |
| ⌥⌘N | Publish sheet: draft the edit note with your blyg's AI | Post › Draft a Change Note |
| ⇧⌘F | Focus mode (typing in the editor) |  |

### In the browser pane

| Key | What it does | Menu |
|---|---|---|
| ⌘[ | Browser pane: back |  |
| ⌘] | Browser pane: forward |  |
| ⌘R | Browser pane: reload (or stop) |  |
| ⌘L | Browser pane: edit the address |  |
| ⌃⌘K | Browser pane: clip the page (or the passage selected on it) into the draft | Post › Tangle › Clip Page to Draft |

### On a browser macro's Preview and Post sheets

| Key | What it does | Menu |
|---|---|---|
| ⌘⏎ | Macro Preview sheet: continue |  |
| ⏎ | Macro Post sheet: post |  |
| esc | Macro Preview or Post sheet: cancel |  |

### On the Site sheet

| Key | What it does | Menu |
|---|---|---|
| ⌘⏎ | Site sheet: save |  |

### In the Reader's list

| Key | What it does | Menu |
|---|---|---|
| ⌘A | Reader: pick every post the list shows (r marks them read, u unread) |  |

### In the About window

| Key | What it does | Menu |
|---|---|---|
| ⌘W | About window: close it |  |

### In the menus, without a key

| What it does | Menu |
|---|---|
| Find and replace in the post: the find bar with its replace field | Edit › Find › Find and Replace… |
| Check spelling while typing (on/off; the spellcheck config key) | Edit › Spelling and Grammar › Check Spelling While Typing |
| Link the selection: its words become the link text, or an address the link | Format › Link |
| Strikethrough: ~~the selection~~ (again: plain) | Format › Strikethrough |
| Superscript: x^2^ (no spaces inside; again: plain) | Format › Superscript |
| Subscript: H~2~O (no spaces inside; again: plain) | Format › Subscript |
| Highlight: ==the selection== (again: plain) | Format › Highlight |
| Task list: make the lines tasks, then tick them, then clear the boxes | Format › Task List |
| Table: a skeleton, or selected tab-separated lines made a table | Format › Table |
| Blockquote: > before the lines, an ordinary quote (again: one level off; not in code) | Format › Blockquote |
| Code block: the selected lines between fences, or an empty block | Format › Code Block |
| Image size: small, a third of the width ({width=33%}) | Format › Image Small |
| Image size: medium, two thirds ({width=66%}) | Format › Image Medium |
| Image size: full width (no size) | Format › Image Full Width |
| Formatting buttons: show or hide the Aa row above the text | Format › Formatting Buttons |
| Widen the posts list a step | View › Wider List |
| Narrow the posts list a step | View › Narrower List |
| Show every hidden app (macOS only) | Burrow › Show All |
| Zoom the window (as large as it goes, and back) (macOS only) | Window › Zoom |
| Bring all of Burrow's windows to the front (macOS only) | Window › Bring All to Front |
| Log out of this blyg (forgets its token on this computer) | Blyg › Log Out… |
| Open the config file | Burrow › Open Config File |
| Connect your blyg: the Connect sheet (address, then sign in or a token) | Blyg › Connect… |
| Sign in to another blyg (the others stay signed in) | Blyg › Add a Blyg… |
| Manage blygs: log out of one, keeping or deleting its posts on this Mac | Blyg › Manage Blygs… |
| Check for a new release now (whatever auto-update says) | Burrow › Check for Updates… |
| Quick capture (the global hotkey, capture-hotkey) | File › Quick Capture |
| Catch up: the conversation leading to this post, oldest first (⇧C in Reading) | Post › Catch Up… |
| Subscribe to a blyg or feed | Blyg › Subscribe › Subscribe… |
| Import subscriptions from another reader's OPML file | File › Import Subscriptions from OPML… |
| Save every subscription as an OPML file | File › Export Subscriptions as OPML… |
| Download your blyg's backup (every post, version, setting and file) in your browser, where you're signed in | File › Download Backup… |
| Share the published post in front of you: Messages, Mail, Notes… (macOS only) | Post › Share… |
| Scan the text in an image into the post at the caret, read on this Mac (macOS only) | Post › Scan Text… |
| Retry reads: ask your blyg again, and read again what failed and the lists on screen | Blyg › Feeds › Retry Reads |
| Discover blygs listed on blygger.com that you don't follow yet | Blyg › Subscribe › Discover Blygs… |
| The blyg's site settings (title, bio, links) | Blyg › Site Settings… |
| Walk through your blyg's settings one step at a time, or only the new ones | Blyg › Set Up Your Blyg… |
| Client access: the authorizations (apps and tokens) that can act as you on your blyg; create a manual token, revoke any | Blyg › Client Access… |
| AI on your blyg: a model per function, house style, change notes, the change classifier | Blyg › AI on Your Blyg… |
| Your blyg's dictionary: the words its spellcheck accepts, shared with Studio; add and take out your own | Blyg › Dictionary… |
| The blyg's public site: theme, typeface, front page, menus, avatar, collection feeds, studio updates and extensions | Blyg › Site… |
| Stale Refs: your threads whose quoted posts have newer versions, quote refresh and its queue | Blyg › Upkeep › Stale Refs… |
| Signals: your likes, dislikes and private activity log (never published) | Blyg › Upkeep › Signals… |
| Copy the URL of the post in front of you | Post › Copy URL |
| Copies elsewhere: where this published post is also posted (no new version) | Post › Copies Elsewhere… |
| A new folder for your subscriptions (on this Mac only) | Blyg › Feeds › New Folder… |
| A new hopper on your blyg: a collection of posts, private until you make it public | Blyg › Feeds › New Hopper… |
| Mark all read in this source, at once (⇧R on the reading screen; ⌘Z undoes it) | Blyg › Feeds › Mark All Read |
| Reading pane: back along the quotes, replies and links you followed (⌘[ on the reading screen) | Blyg › Feeds › Back |
| Withdraw this published post (asks first; permanent and visible) | Post › Withdraw… |
| Your own profile, as visitors see it | Blyg › My Profile |
| The interactive tutorial (on sample data) | Help › Burrow Tutorial |
| Every key Burrow binds, on the documentation site | Help › Keyboard Shortcuts |
| What changed in each release, on the documentation site | Help › Release Notes |
| Report a problem or ask for something, on GitHub | Help › Report an Issue… |
| The errors Burrow showed lately, kept across relaunches, to copy into a bug report | Help › Error Log… |
| Version, build, updates and connection info | Burrow › About Burrow |
| Browser pane: open it with the address field ready (macOS and Windows) | View › Open Browser… |
| Extensions: run an extension's command, browse its notes, manage them | Post › Extensions… |
| Address book: your @handles (add, edit, check, remove) | Blyg › Address Book… |
| Add the author of the post you're reading to your address book | Post › Add Author to Address Book… |
| Quiet writing: hide the lineage line, loose ends and Nearby thoughts (or show them) | View › Quiet Writing |
| Copy your published post's text, a blank line, then its permalink, for pasting into another app | Post › Copy + Link |
| Copy a link to the post in front, [[id \| label]], for pasting into a post | Post › Copy [[id]] |
| Clear Reply: the post stops replying to what it answered (its text stays) | Post › Clear Reply |
| Mark the selected text as generated by another tool: [TK]impyrt=…[/TK] | Post › Mark Selection as Generated |
| Link from the clipboard's URL, trackers stripped, over the selection or at the caret | Edit › Link from Clipboard |
| Attach an image or a short video clip at the caret | Edit › Attach Image or Video… |
