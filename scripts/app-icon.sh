#!/usr/bin/env bash
# Put the app icon into a built Burrow.app (scripts/bundle.sh calls it after
# writing Info.plist and before signing).
#
#   scripts/app-icon.sh dist/Burrow.app
#
# Two paths:
# - actool (Xcode 26 or later): compile the layered Icon Composer document
#   packaging/Burrow.icon into Contents/Resources/Assets.car (the light, dark,
#   tinted and clear icons macOS 26+ draws) plus Burrow.icns (actool's own
#   flat fallback), and name the icon in Info.plist (CFBundleIconName, which
#   macOS 26+ reads; CFBundleIconFile stays for older systems). The approach is
#   tauri-bundler's (bundle/macos/icon.rs): one actool call, its partial
#   Info.plist merged into the bundle's.
# - fallback (no Xcode, an older one, or ACTOOL=none): copy the checked-in
#   packaging/Burrow.icns (scripts/make-icon.sh draws it from the same layers)
#   and leave CFBundleIconName out, so nothing names an asset catalog that
#   isn't there. macOS 26+ then shows the flat icon in its grey squircle.
#
# ACTOOL overrides the actool command (default `xcrun actool`); ACTOOL=none
# forces the fallback. An actool from Xcode 26+ that fails is an error, not a
# fallback: a release would otherwise ship the flat icon without anyone seeing.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="${1:?usage: scripts/app-icon.sh <path/to/Burrow.app>}"
RES="$APP/Contents/Resources"
PLIST="$APP/Contents/Info.plist"
ICON="$ROOT/packaging/Burrow.icon"
NAME="$(basename "$ICON" .icon)"
ACTOOL="${ACTOOL:-xcrun actool}"
mkdir -p "$RES"

# actool's major version, or nothing when it can't run.
actool_major() {
  [ "$ACTOOL" = none ] && return 0
  $ACTOOL --version 2>/dev/null |
    awk '/short-bundle-version/ { getline; gsub(/.*<string>|\..*|<\/string>.*/, ""); print; exit }'
}

fallback() {
  echo "==> app icon: fallback ($1): packaging/Burrow.icns, no Assets.car"
  if [ -n "${GITHUB_ACTIONS:-}" ]; then
    echo "::warning::app icon: $1; shipping the flat packaging/Burrow.icns (no layered icon)"
  fi
  cp "$ROOT/packaging/Burrow.icns" "$RES/$NAME.icns"
}

major="$(actool_major || true)"
if [ "$ACTOOL" = none ]; then
  fallback "ACTOOL=none"
  exit 0
elif [ -z "$major" ]; then
  fallback "no actool (Xcode isn't installed or selected)"
  exit 0
elif [ "$major" -lt 26 ]; then
  fallback "actool $major is older than Xcode 26, which .icon documents need"
  exit 0
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
echo "==> app icon: actool $major compiles packaging/Burrow.icon"
$ACTOOL "$ICON" \
  --compile "$WORK" \
  --output-format human-readable-text --notices --warnings --errors \
  --output-partial-info-plist "$WORK/partial.plist" \
  --app-icon "$NAME" --include-all-app-icons \
  --enable-on-demand-resources NO \
  --development-region en \
  --target-device mac --platform macosx \
  --minimum-deployment-target "${MACOS_MIN:-11.0}" >"$WORK/actool.log" 2>&1 || {
  cat "$WORK/actool.log" >&2
  echo "app icon: actool failed on packaging/Burrow.icon" >&2
  exit 1
}
for f in Assets.car "$NAME.icns"; do
  if [ ! -f "$WORK/$f" ]; then
    cat "$WORK/actool.log" >&2
    echo "app icon: actool wrote no $f" >&2
    exit 1
  fi
  cp "$WORK/$f" "$RES/$f"
done

# Merge actool's CFBundleIconName and CFBundleIconFile into the bundle's plist.
for key in CFBundleIconName CFBundleIconFile; do
  value="$(/usr/libexec/PlistBuddy -c "Print :$key" "$WORK/partial.plist")"
  plutil -replace "$key" -string "$value" "$PLIST"
done
plutil -lint "$PLIST" >/dev/null
echo "==> app icon: Assets.car and $NAME.icns, CFBundleIconName=$NAME"
