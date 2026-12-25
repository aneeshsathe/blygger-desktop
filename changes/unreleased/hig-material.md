section: Changed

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
- **Toolbar: Publish is the last tool to fold.** In a narrow window the
  tools the row has no room for go into » from the end, but Publish, the
  one prominent action, stays in the row as long as any tool does.
- **Windows: a lower toolbar row.** Under the system's caption the row is
  44 pt, its groups with 4 pt above and below, instead of the Mac's 52 pt
  unified-toolbar height.
