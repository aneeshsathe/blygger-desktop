# Themes

The app ships fourteen themes: four plain looks (Paper and Ink, and Mac
Light and Mac Dark, which look like one of the Mac's own apps), five
**woody** ones (place: warm, enclosed, textured; Shola at night among them)
and five **oceanic** ones (space: horizon, charts, salt; Konkan at night
among them). A theme is a plain-text file in the config file's `key = value`
syntax, so you can copy one, edit it and share it.

Themes change the app around your writing: the window, the lists, the editor
and the reader's fallback style. The studio preview is never themed. It shows
your blyg's own `style.css`, which is what readers see.

The Reading screens take the theme too. In the reader, a post's text is set
in the theme's writing font (yours, if you set `font-family-writing`), and
its quote boxes, selected text, highlights and diff marks take the theme's
colours (`color-quote-bg`, `color-quote-rule`, `color-text-selection`,
`color-ins`, `color-del`, `color-accent`). Small labels (bylines, dates,
chips) use the theme's `font-chrome`, as the posts list does.

## Choosing a theme

In the Settings window (⌘,), under Theme, the themes are grouped into Plain, Woody and
Oceanic, each with a small swatch. Clicking one writes `theme = <name>` to the
config file.

**Try before you keep.** Rest the pointer on a theme or a font for a
moment, or move through them and the two sizes with the keyboard (⇥ goes from
row to row: Writing font, Interface font, Writing size, Interface size, Theme;
the arrow keys move along a row),
and the whole window takes it on at once, nothing written yet. The Preview at
the top of Settings is a small sample of the window drawn with the real
pieces: the title bar, a posts list with the selected row and an unread mark,
a post's title, a paragraph with a link and a code span, a quote box, chips
and the status bar. A click or ⏎ keeps the option and writes it to the config
file; esc, moving away, or closing Settings puts yours back. The option you
keep is marked in the accent colour, the one under the keyboard with a ring.

**Light and dark.** Every built-in light theme has a dark **pair**, and
follows macOS into it: with `theme = cutaway` and nothing more, Burrow is
Cutaway while macOS is light and Fortress while it's dark. Theme has a
**For: ☀ Light | ☾ Dark** switch, and the one in use now says so. Light
writes `theme`; Dark writes `theme-dark`, which wins over the pair. Dark's
first choice writes no `theme-dark`: it reads **Cutaway's pair: Fortress**
(the light theme's pair), **System: Ink** for `theme = system`, or, for a
theme with none, **Same as light**. To keep a light theme in dark mode too,
choose that same theme under ☾ Dark, as ☀ Light's note says. A dark
theme chosen under ☀ Light stays dark: it's what you chose. Trying a dark-mode theme while macOS is
light (or a light one while it's dark and `theme-dark` is set) shows it
anyway, so you always see what you're choosing.

The command palette (⌃⌘P) works the same way: highlighting a `Theme:` or
font row, with ↑/↓ or by typing, shows it at once; ⏎ keeps it and esc puts
yours back. Its theme rows choose for the slot in use (`theme-dark` while
macOS is dark and it's set, or the light theme has a pair).

In the config file (`~/.config/blygger/config`):

```
theme = cutaway
theme-dark = portolan
```

The pairs:

| Light | Dark, by default | Why |
| --- | --- | --- |
| `light` (Paper) | `dark` (Ink) | the original look, both ways (`theme = system` is the same pair) |
| `mac-light` | `mac-dark` | the Mac's own look, both ways |
| `cutaway` | `fortress` | both underground and lamplit, from a lit burrow room to a stone hall |
| `kumiko` | `fortress` | both square-cornered and joined with care, in warm wood and stone |
| `shola` | `shola-night` (Shola at night) | the same thicket after dark: the forest-green posts list, moss and laterite stay; the page goes dark and warm |
| `konkan` | `konkan-night` (Konkan at night) | the same harbour with the lamps lit: the night sea, lantern rows and tide sparkline stay; the page is lamplight on dark wood |
| `portolan`, `aizome`, `saltspace` | `fortress` | square-cornered by day and by night: a theme's pair is no rounder than it is, and Konkan at night has Konkan's round corners |

**Mac Light and Mac Dark, following macOS.** They are each other's pair, so
`theme = mac-light` alone follows macOS. `theme = system` goes on meaning
Paper and Ink.

| Key | Values |
| --- | --- |
| `theme` | `system` (the default: follows macOS light and dark), `light` (Paper), `dark` (Ink), a built-in theme, or the name of a file in `~/.config/blygger/themes/` |
| `theme-dark` | Optional. The theme to use while macOS is dark, whatever `theme` says. With it unset, a light theme follows macOS into its pair, `theme = system` switches to `dark`, and a theme with no pair (a dark one, or one of yours without a `pair` line) stays as it is. |

`blygger +list-themes` lists every theme, built in and yours. An unknown name
shows in the config problems banner (with its line number), and the app falls
back to `system`.

For screenshots and development, `BLYGGER_THEME=<name>` overrides the theme
for one run without saving it.

## The accent colour

The plain themes (Paper, Ink, Mac Light and Mac Dark) take the accent colour
you chose for the system (macOS: System Settings › Appearance; Windows:
Settings › Personalisation › Colours), and change with it while Burrow runs.
While macOS's is set to Multicolour, which leaves the choice to each app, they
use one of their own: Paper's red, Ink's coral, and the Mac's blue in Mac Light
and Mac Dark. Windows has no such setting, so there they always take its
accent. The woody and oceanic themes keep the accent that belongs to them.

`color-accent` in the config file changes that for every theme:

| Value | What happens |
| --- | --- |
| unset | the theme decides, as above |
| `system` | every theme follows the system's accent (its own while the system's is Multicolour) |
| a colour, e.g. `#2a6f97` | every theme uses that colour, whatever the system says |

The accent colours links, the caret, marks, quote rules and selected text. A
`color-side-accent`, `color-quote-rule` or `color-text-selection` that a
theme sets to a colour of its own stays, and so do its ornaments' colours.
Where the colour wouldn't read, Burrow darkens or lightens it just enough: a
yellow accent is a deep gold on Paper. Its hue stays. Where that is close to
the blue of the edited mark (`color-edited`), or the accent is a grey, the
unread and edited dots take shapes as well, the ones they have under macOS's
Differentiate Without Colour: a filled dot for unread, a ring with a dot in it
for edited.

`BLYGGER_SYSTEM_ACCENT=#953d96` (or `multicolor`) stands in for the system's
accent for one run.

## The built-in themes

| Name | Family | Ornaments |
| --- | --- | --- |
| `light` (Paper) | plain | none: the original cream-paper look |
| `dark` (Ink) | plain | none: the original dark look |
| `mac-light` (Mac Light) | plain | none but the selected row, an inset rounded rectangle as in a Mac sidebar; white page, system greys, the system's accent; SF Pro for the interface, New York for writing (Segoe UI and Georgia on Windows) |
| `mac-dark` (Mac Dark) | plain | the same on the Mac's dark greys |
| `cutaway` | woody | meadow-green toolbar groups; a soil cross-section behind the posts list (a grass band, then earth strata with pebbles) with root hairlines along its top; the selected post is a lit burrow room with a warm glow; arched quote boxes; a root line under the editor |
| `kumiko` | woody | hinoki woodgrain on the posts list; a shoji grid in the editor's margins; hairline-boxed rows and quotes; a gold kintsugi crack under the editor; Source Serif 4 for writing |
| `shola` | woody | soft moss cushions on a forest-green posts list, with mist at its foot; moss-cushion rows and quotes; laterite pitting in the editor's margins; a laterite status bar |
| `fortress` | woody | a dark stone floor; `☼` on published posts, `Δ` on unpublished edits and `*` on unread posts; a `≈≈≈` water line under the editor; box-drawing corners `╔ ╝` on quotes; your last two weeks of posts as a block-character strip `▁▃·█` in the status bar; Menlo for the interface, Literata for writing |
| `portolan` | oceanic | a chart's paper; compass roses with rhumb lines and depth soundings in the editor's margins; double-ruled quotes and sheets; ET Book throughout |
| `aizome` | oceanic | indigo toolbar groups and an indigo-dyed status bar; seigaiha waves on the posts list and under the editor; sashiko-stitched quotes |
| `saltspace` | oceanic | corrosive greys, never pure black or white; salt grain on the posts list and the editor's margins; tide lines under the editor; squared quotes with a buoy-orange top edge |
| `shola-night` (Shola at night) | woody | Shola's pair, with its ornaments and fonts: the posts list and its moss as by day, a page of deep forest green with pale-leaf text, a glowing laterite accent, and a darker laterite status bar |
| `konkan` (Konkan harbour) | oceanic | a night sea with contour lines and soundings behind the posts list; the editor as a lit harbour, warm paper glowing in the sea; lantern rows; a tide sparkline of your last two weeks' writing in the status bar |
| `konkan-night` (Konkan at night) | oceanic | Konkan's pair, with its ornaments and fonts: the night sea, lantern rows and tide sparkline as by day; a page of dark lamplit wood with warm cream text and a lantern-orange accent |

Screenshots of each are in `docs/screenshots/themes/`, the two night
themes as `shola-night.png` and `konkan-night.png`.

## Fonts

A theme can suggest fonts (`font-writing`, `font-ui`, `font-chrome`). They are
used only when your config doesn't set `font-family-writing` or
`font-family-ui`: your settings always win. Picking a font in Settings sets it
in the config, and from then on it wins over every theme.

Themes can use the fonts the app bundles (Literata, Source Serif 4, Inter,
iA Writer Quattro, ET Book) or the ones macOS has (New York, Charter, Menlo,
SF Pro). `blygger +list-fonts` lists them. On a Mac, New York is the system's
own, so there's nothing to install.

## Make your own theme

1. Copy a built-in theme into your themes folder:

   ```
   blygger +copy-theme saltspace sea-glass
   ```

   This writes `~/.config/blygger/themes/sea-glass`. Without a new name
   (`blygger +copy-theme saltspace`), the copy keeps the built-in's name and
   replaces it. `+copy-theme` never overwrites an existing file.

2. Point the config at it: `theme = sea-glass`.

3. Edit the file and save it. The app watches the config files and the themes
   folder, and reloads within a second. ⌘⇧, reloads by hand. Problems show in
   the banner at the top of the window, with the file and line.

A theme doesn't have to be a full copy. This file is a complete theme:

```
# ~/.config/blygger/themes/sea-glass
name = Sea glass
inherit = saltspace
color-accent = #2a9d8f
quote.frame = buoy(#2a9d8f)
divider = tide-line(#9fc4bd #cfe3df)
```

Everything it doesn't set comes from `saltspace`.

## The file format

One `key = value` per line, and `#` starts a comment at the beginning of a
line (so `#fbf3e2` in a value is fine). A theme's name is its file name:
lowercase letters, digits and `-`. An empty value (`texture =`) resets a key
to what the layers below say.

A theme is resolved in layers, each overriding the one before:

1. the plain theme for its `base` (`light` or `dark`),
2. the built-in named by `inherit`, if any,
3. the file itself.

Colours a theme leaves unset are derived from others. For example, the
sidebar takes the background, and selected text takes the accent at 20%
opacity.

### Identity, shape and fonts

| Key | Meaning |
| --- | --- |
| `name` | The name Settings shows. Defaults to the file name. |
| `family` | `plain`, `woody` or `oceanic`: where Settings lists it. |
| `base` | `light` or `dark`: what unset keys fall back to, and whether the app is dark (for the reader and the browser pane). |
| `inherit` | A built-in theme to start from. |
| `pair` | A light theme's dark partner: while macOS is dark, `theme = <this theme>` shows that one, unless `theme-dark` is set. Not inherited, so a theme built on Cutaway has no pair until it names one. A pair that isn't a dark theme (or a `pair` on a dark theme) is reported and ignored. |
| `font-writing` | The editor's font. |
| `font-ui` | The lists' and sheets' font. |
| `font-chrome` | The status bar's and small labels' font (default Inter). |
| `radius` | Corner radius in points, 0 to 32 (rows, quote boxes). Default 8. Every small corner is derived from it (below): square on a chart, soft on moss. |
| `sheet.radius`, `toast.radius`, `chip.radius` | Those corners. Defaults: radius + 4, radius, and a pill. Chips include the reading screens' action chips ("Quote into a thread", "Reply · new stub", …); sheets include the reading sheets (Subscribe, New Folder, the quote picker, Open profile). |
| `sheet.border`, `chip.border`, `toast.border` | `solid`, `dashed`, `double` or `none`. |

### Corners

A theme sets four corners: `radius`, `sheet.radius`, `toast.radius` and
`chip.radius`. Every other corner Burrow draws is derived from them
(`Radii` in `crates/blyg-app/src/theme.rs`), so nothing in the app writes a
radius of its own. The plain look's figures (`radius` 8) are in brackets.

| Corner | From | Plain look |
| --- | --- | --- |
| rows, cards on the page, framed quote boxes | `radius` | 8 |
| text fields | `radius`, at most 8 | 8 |
| menus and popups | `radius`, at most 10 | 8 |
| plain quote boxes | `radius`, at most 6 | 6 |
| boxes, banners, larger buttons | `radius` × 6/8 | 6 |
| buttons, hints | `radius` × 5/8 | 5 |
| badges, tags, swatches, thumbnails | `radius` × 4/8 | 4 |
| bars and ticks | `radius` × 2/8 | 2 |
| toolbar groups, and a title-bar button alone | a capsule when `radius` is 6 or more, else `radius`, no rounder than the window's corner less 8 | capsule |
| toolbar items on a group | the group's corner less 4 | capsule |
| pill buttons (the tour's, a version's arrows) | a capsule when `radius` is 6 or more, else `radius` | capsule |
| sheets, the palette, cards | `sheet.radius` | 12 |
| the capture panel | `sheet.radius`; on macOS at least 18 | 18 (macOS), 12 |
| toasts / tooltips | `toast.radius` / the same, at most 6 | 8 / 6 |
| chips, badges and toggle chips / key caps | `chip.radius` / the same, at most 5 | pill / 5 |

Only dots and avatars are round whatever the theme; a control, badge or chip
takes its corner from the table above, so a square theme's are square
(`crates/blyg-app/src/capsule_tests.rs` keeps the list of dots and avatars).

A corner nested close inside another is concentric with it: the parent's
radius less the inset, never below 0 (HIG plan 03, L-A). A title-bar
menu's rows are its popover's corner less 4, a toolbar's items their
group's less 4, the palette's field and rows
its sheet's less 10, and the capture panel's footer chips and buttons the
panel's less 8. So a square theme stays square all the way in: portolan
(`radius = 0`) draws no rounded corner but its own chips, and fortress
(`radius = 2`) none rounder than 2. Corners don't grow with the interface's
text size. The window's own corner is the system's (16 pt on macOS 27) and
isn't themeable; it is the parent the toolbar's groups are held against.

### Colours

Colours are `#rgb`, `#rrggbb` or `#rrggbbaa`. A theme that doesn't set
`color-accent`, on a `light` or `dark` base and with no `inherit`, follows the
system's accent as Paper and Ink do ("The accent colour", above).

| Key | What it colours | Unset: same as |
| --- | --- | --- |
| `color-bg` | the window, sheets, the reader | (base) |
| `color-ink` | body text | (base) |
| `color-muted` | dates, hints, labels | (base) |
| `color-line` | hairlines and borders | (base) |
| `color-accent` | links, the caret, highlights. `system` follows the system's accent, and `system #a4271b` says which colour to use while the system's is Multicolour (without one, the layers' below) | (base), which is `system` |
| `color-sel` | the selected row | (base) |

`color-sel` is picked for the sidebar. Lists on the page (the Reader's posts, the stream, Subscriptions, versions, profiles) use it too when page text reads on it and it stands apart from the page; otherwise (Konkan's dark lantern row, Aizome's row the colour of the page) they use a tint of the page toward it, or toward the sidebar.
| `color-bar` | the toolbar's groups (the title row itself has no ground: it lies on `color-bg`) | (base) |
| `color-warn`, `color-over`, `color-green`, `color-amber`, `color-grey` | the length counter and the sync dot | (base) |
| `color-shadow` | sheet and toast shadows | (base) |
| `color-edited`, `color-edited-bg` | the "edited" badge in the reading list (and `color-edited` the unpublished-edits mark in the posts list) | (base) |
| `color-notice`, `color-notice-bg` | notices in the reader (a withdrawn post) | (base) |
| `color-edited-rule` | the rule beside an author's edit notes | `edited` |
| `color-editor` | the editor's paper | `bg` |
| `color-text-selection` | selected text | `accent` at 20% |
| `color-ins`, `color-del` | inserted and deleted text in a diff | `green`, `over`, translucent |
| `color-divider` | dividers between panes | `line` |
| `color-side`, `color-side-ink`, `color-side-muted`, `color-side-accent`, `color-side-line` | the posts list, its text, marks and edge | `bg`, `ink`, `muted`, `accent`, `divider` |
| `color-sel-ink`, `color-sel-muted` | text in the selected row | `side-ink`, `side-muted` |
| `color-bar-ink`, `color-bar-line` | text on the toolbar's groups, and their edge under Increase Contrast | `muted`, `divider` |
| `color-status`, `color-status-ink`, `color-status-line` | the status bar | `bar`, `muted`, `divider` |
| `color-quote-bg`, `color-quote-rule` | a quote box | `sel`, `accent` |
| `color-toast`, `color-toast-ink` | a toast | `ink`, `bg` |

When body text doesn't read on `color-bar` or the status bar (a dark bar,
or a mid-tone one like Cutaway's meadow), the toolbar's buttons and the
status bar's text take their colour from `color-bar-ink` and
`color-status-ink`.

The toolbar's one prominent action, Publish, lies on the accent, made solid
and moved toward black or white just far enough for its label to read there
(4.5:1, 7:1 under Increase Contrast); its label and symbol are white or
black, never the accent.

Sheets, menus, popups, fields and chips are drawn from the same colours, and
Burrow adjusts them where a theme's choice wouldn't read there. Where any of
these is drawn as text, Burrow darkens it (or lightens it) just enough to
reach 4.5:1 on its ground:

- the accent;
- `color-over`, `color-warn`, `color-amber` and `color-green`, on every
  ground of the page they can sit on (the page, a panel, a selected row, a
  menu's hovered and chosen rows), and on `color-status` in the status bar;
- the labels on the toolbar's groups or the status bar where body text
  doesn't read on them
  (Konkan's near-black bar, Cutaway's mid-green one, Shola's laterite status
  bar);
- the "new" badge's accent, on its own wash.

The status colours themselves stay as the theme sets them for the marks
they colour, such as the sync dot. An active or hovered button on a toolbar
group is shaded only as deeply as its label still reads, and the focused list's
selected row (a wash of the accent) only as deeply as its date does. A menu's chosen row uses `color-sel` only when body text
reads on it (a dark selected row, meant for a dark sidebar, becomes a tint of
the page there); borders of fields and popups are kept visible on dark
grounds; and the veil behind a setup card always darkens. Tooltips take
`color-toast` and `color-toast-ink`.

Secondary text (`color-muted`, `color-side-muted`, `color-sel-muted`, and
`color-bar-ink` and `color-status-ink` on their bars) is text too. Dates,
hints, counts and labels are small, so they need 4.5:1 like body text. In a
theme of your own, Burrow darkens (or lightens) them just enough to read on
the grounds they're drawn on. If one ground pulls the other way (a dark
quote box on a light page), the page wins. The built-in themes are tuned to
read without any adjustment.

`color-sel` is also the ground of an active button on a toolbar group and,
unless you set `color-quote-bg`, of quote boxes. In a theme of your own, where
the text there wouldn't read on it (a dark selected row in a light theme), the
button gets a faint wash of ink and the quote box a tint of the page instead.
The view tabs lie on the window's ground, so their active tab takes the
page's selected ground, as lists on the page do. A
`color-quote-bg` you set is kept as you wrote it.

Text you set no colour for is another colour by default: the sidebar's text
and accent are the page's, the selected row's text is the sidebar's, and a
toast's is the page's ground. In a theme of your own, Burrow darkens or
lightens that default until it reads where it's drawn, so a dark `color-side`
or `color-sel` in a light theme needs no text colours of its own. A
`color-side-ink`, `color-sel-ink` or `color-toast-ink` you set is kept. The
"unpublished edits" mark and the accent in the selected row are adjusted the
same way, whoever set them.

### Inactive windows

A window that isn't in front (the main window, About and the capture panel)
draws in a quieter version of its theme, as the HIG asks of inactive
windows. Burrow derives it; there are no keys for it.

- The selected row is greyed and drawn toward the sidebar it sits on. Its
  lightness is kept, so its text reads as before. It never ends further from
  the sidebar or the page than the theme's own row, and it still stands
  apart from them. The editor's selected text is greyed the same way. A
  translucent `color-sel` keeps its alpha.
- The sidebar's accent marks (`color-side-accent`, and the focused row's
  wash) are greyed, their lightness kept.
- The ink on the toolbar's groups is muted toward their ground, as far as
  it still reads there and on an active button. Paper's title is already its muted grey, so it
  doesn't change.
- Links and the page's accent keep their colour, so they're still easy to
  find in a window you're reading beside the active one.

Under Increase Contrast the quiet version is increased in turn. It's never
louder than the window in front, and text that meets the higher contrast there
meets it here too; where increasing the quiet colours would break either,
Burrow draws them nearer to the front window's.

In a theme of your own, text that reads in the theme's own colours still
reads in its quiet version. Two things keep their active colours: a
`row.selected` ornament's own colours (an inset bar's stripe, a lantern's
edge and glow), which are part of the theme's look and are drawn on the
quiet row, and the reader and browser panes, which are web pages.

The main window also goes quiet while another of Burrow's own windows has
the keyboard: About, a file panel or the update prompt. AppKit would keep the
main window's title active then, since it tells the main window from the key
one. GPUI reports only which window is key, so Burrow can't.

### Ornament slots

A slot takes one ornament from the vocabulary below, optionally with colours
and arguments: `name`, or `name(#colour #colour, opacity=0.5)`. Commas and
spaces both separate arguments, and double quotes keep a glyph together.

| Slot | Where |
| --- | --- |
| `sidebar.ground` | behind the posts list and the Reader's subscriptions column |
| `sidebar.top` | along the top of the posts list and the Reader's subscriptions column |
| `row.selected` | the selected row's shape: the posts list, and on the reading side the subscriptions column and the posts list (in the pane with the keys), the stream's selected post, Subscriptions and a profile's lists |
| `editor.frame` | around the editor's text column, in its margins only |
| `quote.frame` | a quote box in the stream |
| `divider` | the band under the editor and between posts in the stream |
| `status.ornament` | a mark at the right of the status bar |
| `marker.pinned` | the mark after a published post's version, and beside a pinned version in ⌘Y |
| `marker.new` | the mark on an unread post in the stream, an unread subscription and a new mention |
| `marker.edited` | the mark on a post with unpublished edits in the posts list (unset: a dot in `color-edited`); its tooltip says how to publish or discard them |
| `texture` | a faint texture on the posts list, the Reader's subscriptions column and the editor's margins |
| `scroll.edge` | a fade at the bottom of the posts list and the Reader's subscriptions column while more rows lie below; it goes as the last of them comes up |
| `empty.art` | a small picture above an empty posts list, and above the reading side's empty states (nothing to read, all read, no subscriptions, no mentions) |

Ornaments never sit behind the text you're writing: the editor's ornaments
are clipped to its margins, and the divider takes its own row under the text.

There is no `titlebar.band` any more (HIG plan 03, L-B: the title row has no
ground for one; the toolbar's groups have their own, and the panes under the
row end it with a scroll edge, a fade of each pane's own ground, which no
theme sets). A theme file that still sets it loads without a word, the line
ignored, as a removed config key's is.

The sidebars' ornaments (`sidebar.ground`, `sidebar.top`, `texture`) do lie
behind titles and dates. There each is drawn only as strongly as
`color-side-ink` and `color-side-muted` read on it where it piles up most: at
4.5:1 on a filled shape (moss, an `svg` of yours), which lies behind whole
words as any ground does, and at 3:1 on a line or a speck up to 2.5 pt wide,
which is never behind a whole letter. Thin marks that meet and are wider than
that together count as filled. One ornament isn't made fainter for another's
sake. Below the last row, with nothing to read, they have the opacity the
theme gives them, with a short fade between. A `gradient`'s colours, and the earth of
`strata`, are the ground itself and stay as they are. `strata`'s grass is a
strip of its own: the rows start below it.

`scroll.edge`'s `mist` is drawn over the rows, so it thins out as the last row
comes up at the end of a list, and is gone while that row rests in it. Under a
list that ends above it, it is as strong as the theme says. The outline of a
`draft` chip, `color-side-line` by default, is made to stand 1.5:1 from the
ornaments it crosses as well as from the sidebar.

### The vocabulary

| Ornament | Slots | Colours | Notes |
| --- | --- | --- | --- |
| `none` | any | none | the plain look |
| `gradient` | sidebar.ground | 2 to 3 | top to bottom; three colours run across |
| `strata` | sidebar.ground | 2 to 6 | grass, then earth strata |
| `roots` | sidebar.top, divider | 1 | root hairlines |
| `lit-cell` | row.selected, empty.art | 1 to 2 | a lit burrow room |
| `lattice` | sidebar.ground, empty.art | 1 to 2 | `variant=asanoha` (default) or `variant=kumiko` |
| `woodgrain` | sidebar.ground, texture | 1 | fine vertical grain |
| `shoji-grid` | editor.frame | 1 | a shoji paper grid |
| `kintsugi` | divider | 1 | a gold repaired crack |
| `moss` | sidebar.ground, empty.art | 1 to 3 | soft moss cushions |
| `mist` | scroll.edge | 1 | a thickening mist |
| `laterite-speckle` | texture | 1 | rusty pitting |
| `stone-speckle` | texture | 1 | a rough stone floor |
| `salt-grain` | texture | 1 | weathered grain |
| `glyph-divider` | divider | 1 | a row of one glyph, default `"≈"` |
| `box-corners` | quote.frame | 1 | `╔ ╝` corners |
| `rhumb-lines` | editor.frame | 1 to 2 | compass roses with rhumb lines |
| `compass-rose` | editor.frame, empty.art | 1 to 2 | a compass rose |
| `soundings` | texture | 1 | depth numbers in the editor's margins |
| `seigaiha` | sidebar.ground, divider, empty.art | 1 to 3 | waves; on the sidebar, colours 2 and 3 are the ground |
| `sashiko` | quote.frame, divider | 1 | a running stitch |
| `indigo-dye` | sidebar.ground | 2 | a dye gradient |
| `horizon` | divider | 1 | a line fading at both ends |
| `tide-line` | divider | 1 to 2 | two wavering lines |
| `contours` | sidebar.ground, empty.art | 1 to 3 | sea contours with soundings; colours 2 and 3 are the ground |
| `harbour-glow` | editor.frame | 2 | the editor as lit paper in a sea (sea, glow) |
| `tide-sparkline` | status.ornament | 1 to 2 | your writing over the last two weeks (line, buoy) |
| `block-sparkline` | status.ornament | 1 | your writing over the last two weeks as block characters `▁▂▃▅▇█` (`·` for a day with none); `z-level`, its predecessor, still loads as this, with a warning |
| `glyph` | marker.pinned, marker.new, marker.edited, empty.art | 0 to 1 | one glyph: `glyph(#e0a33a, "☼")` |
| `dot` | marker.pinned, marker.new, marker.edited | 0 to 1 | a small dot |
| `arch` | quote.frame | 1 | an arched room |
| `cushion` | row.selected, quote.frame | 1 | a moss-cushion shape |
| `outline` | row.selected, quote.frame | 1 | a hairline box |
| `inset` | row.selected | 0 | a flat rounded rectangle (`radius`) in `color-sel`, in from the posts list's sides. It shapes that list only: the sources list's rows are inset in every theme, lists on the page keep their full-width rows, and the list with the keys keeps the plain look's wash of the accent |
| `double-rule` | quote.frame | 1 | a chart's double rule |
| `buoy` | quote.frame | 1 | squared, with a coloured top edge |
| `inset-bar` | row.selected, quote.frame | 1 | a bar down the left edge |
| `lantern` | row.selected | 1 to 2 | an outline with a warm glow |
| `rule` | quote.frame | 0 to 1 | a left rule on the quote colours |
| `line` | divider | 0 to 1 | a plain hairline |
| `svg` | sidebar.ground, sidebar.top, editor.frame, divider, texture, empty.art | 0 to 1 | your own art (below) |

Every ornament takes `opacity=` (0 to 1).

### Your own SVG

Any picture slot can take your own art:

```
empty.art = svg(~/.config/blygger/themes/art/my-burrow.svg, #b0562a)
```

The path may start with `~/`, or be relative to the theme file. The SVG is
drawn in one colour (the one given, or a quiet default), like an icon: its
shapes are the mask. To keep a bad file from hanging the app, an ornament SVG
must be under 256 KB with at most 2,000 elements, and may not contain
entities, a DOCTYPE, scripts, embedded or linked images, `foreignObject`,
filters or more than 64 `<use>` elements. A file that breaks a rule is
reported in the banner, and the slot stays empty.

## Checking a theme

`blygger +validate-config` reports problems in the config and in every theme
file, with file and line: unknown keys (with a suggestion), bad colours,
ornaments in the wrong slot, a wrong number of colours, unknown fonts and SVGs
that break the rules. Unknown keys are warnings; bad values are errors that
leave that key as the layers below set it. Nothing in a theme file can stop
the app from starting.

The built-in themes are tested: each parses cleanly, copies out with
`+copy-theme` and reads back the same, and keeps text at a contrast of at
least 4.5:1 against its background, secondary text included (and the
sidebar's and selected row's text against theirs, as well as the reading
side's: selected rows on the page, badges, notices, quote boxes, links in
them, menus' chosen and hovered rows, status text, and the reader's paper).
The rule is the HIG's contrast table: text drawn at 18 pt or larger, or bold
at any size, may be 3:1. WCAG counts bold as large only from 14 pt.

## The material of floating chrome

What floats over the window (the toolbar's groups, sheets and floating
cards, menus and popups, toasts and the capture panel) lies on one material,
Burrow's glass in spirit (HIG plan 03, L-C): a tint a little see-through, a
1 pt highlight along its top edge and a soft shadow close under it. There
is one variant, the HIG's "regular" one for text-heavy chrome; Burrow has
no media chrome, so no clear glass. GPUI can't blur what lies behind an
element, so it is translucency without blur.

It takes its colours from the theme, and has no keys of its own:

| Surface | Tint | Text that must read on it |
|---|---|---|
| a toolbar group | `color-bar` | the bar's ink and labels (`color-bar-ink`, or the page's when they read on the bar) |
| a sheet, a floating card, the capture panel | `color-bg` | `color-ink`, `color-muted`, placeholders, links and status text |
| a menu, popup or hover card | `color-bg`, lifted 5% toward white in a dark theme | `color-ink`, `color-muted`, links |
| a toast | `color-toast` | `color-toast-ink` |

A translucent colour is first laid on `color-bg`. Its highlight is white,
at 60% in a light theme and 12% in a dark one; its shadow is black. How
see-through it is depends on the text it carries: what's under it may be an
image or, under the capture panel, the desktop, so its text must read on the
tint laid over black and over white, not on the tint alone. Each surface
takes the least alpha from 85% up at which all of its text does, at the
theme's text contrast (4.5:1). So it is subtle, and nearest solid where
the theme's secondary text is near that floor: in the built-ins, toasts are
85–87%, sheets 87–99%, popups 86–100% (Fortress's solid) and toolbar
groups 91–100% (Paper's groups 95%, Ink's 99%; Cutaway's, Kumiko's and
Portolan's solid). The tests measure every built-in theme, in front and
behind, plain and under Increase Contrast
(`crates/blyg-app/src/theme_ext/material_tests.rs`).

It's never used for content: the posts list's rows, the editor, the reader,
the stream, quote boxes and ornaments stay solid. The material can be made
only inside `crates/blyg-app/src/theme_ext.rs`, and the same tests keep its
helpers out of those modules.

- **Reduce Transparency**: the tint, solid. The highlight and shadow stay.
- **Increase Contrast**: the tint, solid, with a 1 pt edge inside it at 3:1
  from the tint (`color-bar-line` on a toolbar group, the theme's edge
  elsewhere, moved just far enough), and from the page too where a colour
  can be both. Where none can (Cutaway's meadow-green groups on its light
  page), the tint itself stands 3:1 from the page.
- **A window behind another**: the tint, solid and flat, with no highlight or
  shadow (the HIG's inactive windows don't use materials).

## Increase Contrast and Reduce Transparency

With the system's Increase Contrast on (macOS; Windows' high contrast counts
too), every theme, built-in or your own, is drawn through
`Palette::increased()` (`crates/blyg-app/src/theme.rs`): its ink, secondary
text, links and status text move toward black or white just far enough to
read at 7:1 on every ground they are drawn on (4.5:1 for large or bold text),
its lines, dividers and control edges show at 3:1, the text selection is
solid, and its ornaments are off, so it draws in the plain look with its own
colours. What is selected, chosen or active (a row, a view tab, a toolbar
button) is never fainter than without it, and where its ground is less than
3:1 from what's around it, it gets a 1 pt edge at 3:1
(`Palette::selected_edge`). It's an edge, not a deeper ground, because a ground
at 3:1 from a light page is a mid grey, and no text reads on that at 7:1. The tests hold every built-in to it, with no exceptions.

In a theme of your own the colours can pull against each other, and the page
wins: its text reads on the page first, and a quote box, editor, notice, diff
mark or text selection at the other end (a dark quote box on a light page) is
drawn toward the page until that text can read on it. On a mid-tone page a
wash can leave even black or white short of 7:1; text there still reads at
4.5:1.

Windows' high-contrast colour scheme itself isn't mapped in yet: high contrast
takes the chosen theme's increased palette.

With Reduce Transparency on (macOS), or Transparency effects off (Windows),
floating chrome (sheets, popovers, toasts, tooltips, chips, the capture panel
and the toolbar's hover) is opaque (`a11y_display::surface`, and the material
above). The veil behind
a modal card stays a translucent dim, as it carries no text, and so do the
washes drawn over the app's own opaque grounds (a hovered or picked row, a
badge), which a reviewed list holds (`crates/blyg-app/src/hig_visual_tests/translucency_tests.rs`).
A window behind another under Increase Contrast draws its quiet palette (see
"Inactive windows") increased: quieted first, so 7:1 has the last word. In
the built-in themes, links keep the colour they have in front.
`BLYGGER_INCREASE_CONTRAST=1` and `BLYGGER_REDUCE_TRANSPARENCY=1` turn either
on for one run.
