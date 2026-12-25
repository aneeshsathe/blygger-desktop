section: Changed

- **App icon: a layered Icon Composer icon.** `packaging/Burrow.icon` holds
  the mark as full-bleed, unmasked layers (the paper, the "b", the accent dot)
  with dark and tinted looks, so macOS 26 and later draw it with their own
  shape, highlights and appearances instead of in a grey squircle.
  `scripts/bundle.sh` compiles it with `actool` (Xcode 26 or later) into
  `Assets.car` plus an `.icns`, through `scripts/app-icon.sh`; without that
  Xcode it ships the flat `packaging/Burrow.icns` as before and says so. The
  artwork is still the placeholder mark, re-layered; `scripts/make-icon.sh`
  now draws the flat tile (`packaging/icon.svg`) from the layers. HIG plan
  03:L-D.
