#!/usr/bin/env bash
# Retake the user guide's screenshots, one demo scene per image, through
# scripts/verify/burrow-verify.sh (fake mode, sample data, only the app's own
# windows, refused while the screen is locked). macOS only.
#
#   scripts/docs-screenshots.sh <screenshots dir> [name ...]
#
# The screenshots dir is the guide's (docs/screenshots; site/src/screenshots
# links to it); it's an argument so nothing CI runs names it. With names,
# only those images (the table's first column, e.g. light or themes/kumiko)
# are retaken. Build first: `cargo build -p blyg-app` with CARGO_TARGET_DIR
# set as burrow-verify.sh expects.
#
# Each shot is taken at the table's window size and scaled back to it (a
# Retina capture is twice the size), so an image keeps its size in points.
# A scene that leaves a second window up (Settings) is
# captured with it; `pick` says which window is the image: `main` (the
# window the size was asked of), `other` (the other one).
#
# Not here: quick capture's panel (a pop-up window, which burrow-verify.sh's
# window list leaves out), the Connect sheet's token check (`connect-check`
# needs a real blyg), toolbar tooltips (`BLYGGER_DEMO_HOVER`: an app that
# never takes focus shows none) and `image-preview` (the `image` scene now
# stops at the alt-text prompt; that is `image-alt`), and `picker-link`
# (`cm-link` types `[[gar`, but no picker is up when it's ready, even with
# HOLD=4).
#
# A row without BLYGGER_THEME is shot in Paper (light), whatever the Mac's
# appearance: the guide's pictures shouldn't change with the time of day.
# HOLD=<seconds> in a row waits longer after the scene's last step (an
# animation or a popup that takes a moment).
#
# Look at every image before committing it: check it shows only sample data
# (blyg.example.com, invented people) and the thing its page describes.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERIFY="$ROOT/scripts/verify/burrow-verify.sh"

[[ $# -ge 1 ]] || { echo "usage: $0 <screenshots dir> [name ...]" >&2; exit 64; }
DEST="$1"
shift
[[ -d "$DEST" ]] || { echo "no such dir: $DEST" >&2; exit 66; }

# name | scene | width | height | pick | extra VAR=value ...
TABLE='
light|search|1100|720|main
dark|preview|1100|720|main|THEME=dark
conflict|conflict|1100|720|main
connect|connect|1100|720|main
image-alt|image|1100|720|main
lineage|rd-stream-lineage|1100|720|main
lineage-ring|rd-stream-lineage-ring|1100|720|main
live-list|live-publish|1100|720|main
mention-picker|cm-mention|1100|720|main
mentions|rd-mentions|1100|720|main
notes-drawer|notes-posts|1100|720|main
offline|offline|1100|720|main
onboarding|ob-welcome|1100|720|main
over-limit|long|1100|720|main
picker-quote|cm-quote|1100|720|main
profile|pf-reading|1100|720|main
profile-own|pf-own|1100|720|main
publish-sheet|publish|1100|720|main
published-toast|published|1100|720|main
reader-hopper-picker|rd-hopper-picker|1100|720|main
reader-hoppers|rd-hoppers|1100|720|main
reader-picks|rd-picks|1100|720|main
reader-sub-menu|rd-sub-menu|1100|720|main
reader-sub-rename|rd-sub-rename|1100|720|main
reader-three-pane|rd-three-pane|1100|720|main
reading|rd-reading|1100|720|main
settings|settings-full|1100|720|other
spellcheck|cm-spell-menu|1100|720|main
stream|rd-stream|1100|720|main
stub-passage|rd-stub-passage|1100|720|main
tangle-confirm|rd-tangle|1100|720|main
tangle-parts|rd-stream-burst|1100|720|main
tangle-preview|rd-tangle-preview|1100|720|main
toolbar|tb-long|1100|720|main
toolbar-dark|tb-main|1100|720|main|THEME=dark
toolbar-narrow|tb-main|640|720|main
tutorial|tut-kinds|1100|720|main
versions|rd-pill|1100|720|main
versions-own|rd-pin|1100|720|main|THEME=dark
whats-new|ob-news|1100|720|main
themes/light|tb-main|1100|720|main|THEME=light
themes/dark|tb-main|1100|720|main|THEME=dark
themes/mac-light|tb-main|1180|780|main|THEME=mac-light
themes/mac-dark|tb-main|1180|780|main|THEME=mac-dark
themes/cutaway|tb-main|1100|720|main|THEME=cutaway
themes/kumiko|tb-main|1100|720|main|THEME=kumiko
themes/shola|tb-main|1100|720|main|THEME=shola
themes/shola-night|tb-main|1100|720|main|THEME=shola-night
themes/fortress|tb-main|1100|720|main|THEME=fortress
themes/portolan|tb-main|1100|720|main|THEME=portolan
themes/aizome|tb-main|1100|720|main|THEME=aizome
themes/saltspace|tb-main|1100|720|main|THEME=saltspace
themes/konkan|tb-main|1100|720|main|THEME=konkan
themes/konkan-night|tb-main|1100|720|main|THEME=konkan-night
'

wanted() {
  local w
  [[ ${#NAMES[@]} -eq 0 ]] && return 0
  for w in "${NAMES[@]}"; do [[ "$w" == "$1" ]] && return 0; done
  return 1
}

px_width() { sips -g pixelWidth "$1" | awk '/pixelWidth/ {print $2}'; }
px_height() { sips -g pixelHeight "$1" | awk '/pixelHeight/ {print $2}'; }

CONFIG="$(mktemp -t burrow-docs-shots)"
trap 'rm -f "$CONFIG"' EXIT
NAMES=()
for a in "$@"; do NAMES+=("$a"); done
failed=0
while IFS='|' read -r name scene width height pick extra; do
  [[ -n "$name" ]] || continue
  wanted "$name" || continue
  echo "== $name ($scene, ${width}x${height})" >&2
  hold="${BURROW_VERIFY_HOLD:-1.5}"
  theme=light
  vars=(BLYGGER_SNAPSHOT_WIDTH="$width" BLYGGER_SNAPSHOT_HEIGHT="$height")
  for v in $extra; do
    case "$v" in
      HOLD=*) hold="${v#HOLD=}" ;;
      THEME=*) theme="${v#THEME=}" ;;
      *) vars+=("$v") ;;
    esac
  done
  printf 'theme = %s\ntheme-dark = %s\n' "$theme" "$theme" >"$CONFIG"
  if ! out="$(BURROW_VERIFY_CONFIG="$CONFIG" BURROW_VERIFY_HOLD="$hold" "$VERIFY" run "$scene" "${vars[@]}")"; then
    echo "!! $name: burrow-verify.sh refused or failed; stopping (see above)" >&2
    exit 2
  fi
  shots=()
  while IFS= read -r line; do
    [[ "$line" == *.png && -f "$line" ]] && shots+=("$line")
  done <<<"$out"
  [[ ${#shots[@]} -gt 0 ]] || { echo "!! $name: no shot" >&2; failed=$((failed + 1)); continue; }
  # The main window is the widest (it was asked for the table's size);
  # the Retina factor is its pixel width over that size.
  main="" mainw=0
  for s in "${shots[@]}"; do
    w="$(px_width "$s")"
    if ((w > mainw)); then main="$s" mainw="$w"; fi
  done
  scale=$((mainw / width))
  ((scale >= 1)) || scale=1
  chosen="$main"
  if [[ "$pick" == other ]]; then
    chosen=""
    for s in "${shots[@]}"; do [[ "$s" != "$main" ]] && chosen="$s"; done
    [[ -n "$chosen" ]] || { echo "!! $name: no second window" >&2; failed=$((failed + 1)); continue; }
  fi
  target="$DEST/$name.png"
  mkdir -p "$(dirname "$target")"
  cp "$chosen" "$target"
  if ((scale > 1)); then
    w="$(px_width "$target")"
    h="$(px_height "$target")"
    sips -z $((h / scale)) $((w / scale)) "$target" >/dev/null
  fi
  echo "$target $(px_width "$target")x$(px_height "$target") from $chosen"
done <<<"$TABLE"

((failed == 0)) || { echo "$failed image(s) not taken" >&2; exit 1; }
