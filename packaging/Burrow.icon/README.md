# Burrow's app icon

An Icon Composer document (`icon.json` plus the layer SVGs in `Assets/`).
The artwork is still the placeholder mark from the old `packaging/icon.svg`
(a "b" in ink on Tufte paper, with the accent dot), re-layered: no designer
has drawn it yet.

- `Assets/background.svg`: the paper, a full-bleed 1024 square. No rounded
  corners, no edge: the system masks the shape and draws highlights and shadows.
- `Assets/letter.svg` and `Assets/dot.svg`: the mark, one layer each, on the
  same 1024 canvas.
- `icon.json`: the groups (Mark on top, Background below) and the dark and
  tinted appearances, as `fill-specializations` (a dark ground with a light
  "b" for dark; a light monochrome mark on a dark ground for tinted). Clear is
  left to the system.

## Dropping in new artwork

1. Open this folder in Icon Composer (Xcode 26 or later), replace the layers,
   and set the dark and tinted looks there; or edit the SVGs by hand, keeping
   every layer a square 1024 canvas and the background unmasked.
2. Run `scripts/make-icon.sh`. It redraws the pre-masked tile
   `packaging/icon.svg` from these layers, then `packaging/Burrow.icns` and
   `packaging/icon-512.png` from that (the fallback icon, the bare binary's
   Dock icon, About and the web app).
3. Redraw `packaging/Blygger.ico` (Windows) from `packaging/icon.svg`: no
   script makes it yet.
4. `cargo test -p blyg-core --test it app_icon` checks the layers and that
   the tile matches them, and compiles the document with actool when Xcode 26+
   is here.

`scripts/bundle.sh` compiles this document through `scripts/app-icon.sh`
(actool), or falls back to `packaging/Burrow.icns` where actool can't.
