# Keyboard shortcuts

Burrow is keyboard-first. Every toolbar button's tooltip shows its key, and
`blygger +list-keybinds` prints this list from the app itself.

**On Windows**, read every ⌘ as **Ctrl** (⌘⏎ is Ctrl+Enter, ⇧⌘, is
Ctrl+Shift+,), and every ⌃⌘ as Ctrl alone (⌃⌘T is Ctrl+T), with some
exceptions. Versions is Ctrl+Shift+Y, because Ctrl+Y is Redo there (⇧⌘Z on
a Mac). Ctrl+Alt is AltGr on Windows, which types a character on many
layouts, so the ⌥⌘ keys that would type one move: shelving Ctrl+Shift+A, a change note Ctrl+Shift+E, Quote into a thread
Ctrl+Shift+Q, Link post Ctrl+Shift+I, the quote tray Ctrl+Shift+T, Nearby
Ctrl+Shift+U, Stream and Reader Alt+1 and Alt+2, the sources pane Alt+S, the
Agentic feed's edition Ctrl+Shift+J; Regenerate (⇧⌘E) is Ctrl+Shift+X and
Subscribe to This Blyg (⇧⌘U) Alt+U; the blyg switcher is Ctrl+Shift+L and the blygs Ctrl+Shift+1…9. Three keys a Mac
gives other jobs stay as they were on Windows: the command palette (⌃⌘P) is
Ctrl+Shift+P, Publish Trail (⇧⌘T) Ctrl+Alt+T, and Clip Page (⌃⌘K)
Ctrl+Shift+C. The ⌃⌘ keys whose Ctrl key is taken (by bold, italic or Open, say)
move too: Saved
(⌃⌘B) is Alt+B, the profile (⌃⌘I) Alt+I, a formula (⌃⌘M) Alt+M and Open
Public Permalink (⌃⌘O) Ctrl+Shift+O. Help (⌘?) is F1, and Paste and Match Style
(⌥⇧⌘V) Ctrl+Shift+V. Find Next (⌘G) and Find Previous (⇧⌘G) are F3 and
Shift+F3, so Ctrl+G stays Generate (⌃⌘G on a Mac) and Ctrl+Shift+G Shorten.
Find and Replace, which has no key on a Mac, is Ctrl+H. Discard changes has no key, nor have Use Selection for
Find (⌘E) and Jump to Selection (⌘J): use Menu › Post › Discard Changes…,
Menu › Edit › Find, or the toolbar.
The app's tooltips, menu and `+list-keybinds` show the Windows
keys. Hide Burrow (⌘H), Hide Others (⌥⌘H), Close Window (⌘W), Minimize (⌘M)
and full screen (⌃⌘F) are the Mac's own menu items, and Windows has no key for
them: its title bar's buttons do the window's.

**⌃⌘P** opens the command palette: every action below, plus themes, fonts,
blygs, hoppers, extension commands and your posts, found by typing part of a
name. Each row shows its key, so it's also a way to learn them. ⏎ runs a row,
⌘⏎ runs it and keeps the palette open. Highlighting a theme or font row
shows it on the whole window at once; ⏎ keeps it, esc puts yours back.

**In Settings** (⌘,), ⇥ and ⇧⇥ go through every control in the order it's
drawn, each scrolled into view with a ring, and ⏎ or Space presses it. The
font, size and theme rows (and READ MARKS and BACKGROUND) are one stop each:
there the arrow keys try each option on the whole window, ⏎ or Space keeps
it, and esc puts yours back. Otherwise esc (or ⌘W) closes the Settings
window.

**The standard keys** are the ones every Mac app has: ⌘B and ⌘I are bold and
italic, ⌘F finds in the post you're writing (⌘G and ⇧⌘G the next and previous
match, ⌘E the selection, esc closes the find bar), ⌘O opens an address, ⌘.
cancels a sheet as esc does, ⌘? is Burrow Help, and ⌥⌘F goes to the search
(⌘L does too). What they did before moved to ⌃⌘: Saved ⌃⌘B, the profile
⌃⌘I, the preview ⌃⌘E, fragment or thread ⌃⌘T, lineage ⌃⌘J, Open Public
Permalink ⌃⌘O and Subscriptions ⌃⇧⌘S; focus mode is ⇧⌘F; AI's Generate is ⌃⌘G and
Shorten ⌃⇧⌘G.

⌥⌘R, ⌥⌘Q and ⌥⌘L (Reply, Quote into a thread, Link post) act on
the post in front of you: in Reading the open post, else the selected one; in
Posts your own published post.

## The main table

This part is generated from the app's key table
(`crates/blyg-app/src/keymap.rs`), the one that binds the keys and builds the
menus and toolbar buttons.

{{#include generated/keybindings.md}}

## Moving between the panes

⇥ goes to the next pane or field and ⇧⇥ to the previous one, round and round.
A ring in the accent colour shows the pane that has the keys; a click doesn't
show one.

| Screen | ⇥ goes round |
|---|---|
| Posts | the search, the posts list, the editor |
| The Reader | the sources, the reading list, the open post, the compose box |

In the posts list, ↑ / ↓ move the selection, ⏎ opens the post and esc goes back
to the search. The editor keeps ⇥ for a tab character: ⌃⇥ and ⌃⇧⇥ (Ctrl+Tab and
Ctrl+Shift+Tab on Windows) leave it. A sheet keeps ⇥ inside itself, and ⇥ does
nothing while a menu is open over the pane.

## Keys in context

These belong to one screen or sheet, so they aren't in the table above.

**The omnibar and the editor**

| Key | What it does |
|---|---|
| ↑ / ↓ | Move through the posts, previewing each one |
| ⏎ | Open the selected post, or start a draft when nothing matches |
| esc | Clear the search; from the editor, back to the omnibar |
| ⌃⌥B | Quick capture, from any app (`capture-hotkey`) |
| ⌘K, or `![[` at the start of a line | Quote a post (threads only); ⏎ inserts `![[… \| note]]` on its own line |
| `[[` | Link a post; ⏎ inserts `[[… \| label]]` |
| @ | Mention a blyg |

**Quick capture and the notes pane**

| Key | What it does |
|---|---|
| esc, ⌘S | Keep it (a scratch note, or a draft with `capture-default = draft`) |
| ⌘D | Make it a draft on your blyg |
| ⌘⏎ | Publish it (from the notes drawer: open it in the editor to publish) |

**Reading**

| Key | What it does |
|---|---|
| j / k, ↑ / ↓ | Next / previous post |
| ⏎, Space | Open the post (stream); Space pages through it, then the next unread one (Reader) |
| ⌘-click, ⇧-click, ⌘A | Pick posts in the Reader's list (esc lets go) |
| r / u | Mark the picked posts, or the open one, read / unread |
| ⇧R | Mark all read in this source, at once (⌘Z undoes it; also Blyg › Feeds › Mark All Read) |
| ← / → | Move between the Reader's panes |
| [ / ] | Step through a post's versions (current and pinned) |
| ⌘F, / | Search what you're reading |
| ⇧C | Catch up: the conversation leading to the post, oldest first (also in the lineage view) |
| esc | Close the post or the search |

**Sheets**

| Key | What it does |
|---|---|
| ⏎ | Confirm (publish, discard, accept) |
| esc, ⌘. | Cancel or close |
| 1 / 2 / 3 | In a conflict: keep mine, take the server's, keep both |
| ⇥, F, ← | In a profile: switch tabs, follow the selected entry, go back |
| j / k, ⏎ or o, w, s | In Catch up: move, open the post, Whole conversation, AI summary (esc stops it) |
