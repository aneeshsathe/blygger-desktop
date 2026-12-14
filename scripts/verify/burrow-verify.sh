#!/usr/bin/env bash
# shellcheck disable=SC2153 # PID, BIN_STARTED, SCENE come from run.env (load_run)
#
# Run Burrow's real app on sample data, play a demo scene, and capture its
# own window as evidence. macOS only. See skills/verify-burrow/SKILL.md.
#
#   scripts/verify/burrow-verify.sh scenes                 list demo scenes
#   scripts/verify/burrow-verify.sh launch [--bundle [--register]] <scene> [VAR=value ...]
#                                                          start; prints the run dir
#   scripts/verify/burrow-verify.sh doctor <run dir>       read-only health check
#   scripts/verify/burrow-verify.sh ax <run dir>           read-only accessibility audit
#   scripts/verify/burrow-verify.sh menu <run dir>         read-only menu-bar dump
#   scripts/verify/burrow-verify.sh ax-all [scene ...]     launch, ax, stop per scene
#                                                          (default: every scene)
#   scripts/verify/burrow-verify.sh shot <run dir> [name]  capture the app's window(s)
#   scripts/verify/burrow-verify.sh stop <run dir>         stop it (by PID), drop its data
#   scripts/verify/burrow-verify.sh run [--bundle [--register]] <scene> [VAR=value ...]
#                                                          launch, doctor, (menu,) shot, stop
#   scripts/verify/burrow-verify.sh selftest               the script's own checks
#
# Safety, always: fake mode (sample data, an in-memory token store, never a
# real blyg), a throwaway config and data dir inside the run dir, a debug
# build only (never /Applications/Burrow.app), no activation (the app never
# takes focus), no update checks or downloads. Nothing is ever sent to the
# OS as keystrokes or clicks: a scene drives the app from inside
# (BLYGGER_DEMO). Only the PID this script started is ever signalled, and
# only the windows that PID owns are captured.
#
# --bundle wraps the debug binary in a throwaway "Burrow Verify.app" inside
# the run dir (Info.plist from packaging/Info.plist.in, bundle ID the real
# one plus .verify, never the real one; ad-hoc signed) and runs the binary
# inside it directly, so it is a bundled app with this script's PID and
# environment. --register also registers that bundle with LaunchServices,
# so its Services and URL schemes are offered system-wide for the run; stop
# unregisters and deletes every bundle it made.
#
# Evidence, always: no launch or shot while the screen is locked
# (IOConsoleLocked), and a shot that is one flat colour is renamed
# *.BLANK.png and fails the shot (exit 2).
#
# Environment:
#   BLYGGER_BIN        the binary (default: $CARGO_TARGET_DIR or ./target,
#                      then debug/blygger)
#   BURROW_VERIFY_OUT  where run dirs (the evidence) go
#                      (default: <repo>/target/verify)
#   BURROW_VERIFY_WAIT seconds to wait for the scene's ready line (default 120)
#   BURROW_VERIFY_HOLD seconds to wait after it, for a scene's last
#                      animation (default 1.5)
#   BURROW_VERIFY_CONFIG a config file to start from (copied into the run;
#                      only *.example.com / localhost URLs allowed)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
HERE="$ROOT/scripts/verify"
OUT="${BURROW_VERIFY_OUT:-$ROOT/target/verify}"
BIN="${BLYGGER_BIN:-${CARGO_TARGET_DIR:-$ROOT/target}/debug/blygger}"
WAIT="${BURROW_VERIFY_WAIT:-120}"
HOLD="${BURROW_VERIFY_HOLD:-1.5}"

die() {
  echo "burrow-verify: $*" >&2
  exit 2
}

# The demo scenes the app knows: its registry (crates/blyg-app/src/scenes.rs),
# printed by the binary itself, so this list and the app can't disagree.
scenes() {
  check_bin
  env -u BLYGGER_DEMO "$BIN" +scenes
}

# Refuse anything but a debug build of this repo's app.
check_bin() {
  case "$BIN" in
    /Applications/* | */release/* | *.app/Contents/*) die "refusing $BIN: debug builds only" ;;
    */debug/blygger) ;;
    *) die "refusing $BIN: expected a .../debug/blygger build" ;;
  esac
  [[ -x "$BIN" ]] || die "no binary at $BIN (cargo build -p blyg-app, or set BLYGGER_BIN)"
}

# packaging/config.env's value for a key (plain KEY=value lines; read, not
# sourced, so its names don't land in this script).
pkg() { sed -n "s/^$1=//p" "$ROOT/packaging/config.env" | head -1; }

VERIFY_SUFFIX=.verify
LSREGISTER=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister

# A throwaway bundle's ID is the real one plus .verify, and never the real
# one: LaunchServices, the Keychain, preferences and saved window state all
# key on it, so the real app's would be shared with the run.
check_bundle_id() {
  local real
  real="$(pkg BUNDLE_ID)"
  [[ -n "$real" ]] || die "no BUNDLE_ID in packaging/config.env"
  [[ "$1" != "$real" ]] || die "refusing bundle id $1: it is the real app's"
  [[ "$1" == "$real$VERIFY_SUFFIX" ]] || die "refusing bundle id $1: expected $real$VERIFY_SUFFIX"
}

# Builds "<APP_NAME> Verify.app" in $1 around a copy of the debug binary and
# prints its path. The Info.plist is packaging/Info.plist.in, filled as
# scripts/bundle.sh fills it, but with the .verify ID and its own name (so
# its Services item reads "Capture in Burrow Verify"). Ad-hoc signed
# (codesign -s -), never through scripts/sign.sh, which notarizes when the
# release credentials are set. Callers check the status (`die` in $(...)).
make_bundle() {
  local dir="$1" real_name name exe id app version
  check_bin
  real_name="$(pkg APP_NAME)"
  name="$real_name Verify"
  exe="$(pkg BINARY_NAME)"
  id="$(pkg BUNDLE_ID)$VERIFY_SUFFIX"
  check_bundle_id "$id"
  [[ -n "$real_name" && -n "$exe" ]] || die "packaging/config.env has no APP_NAME or BINARY_NAME"
  app="$dir/$name.app"
  rm -rf "$app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  # A clone on APFS (no bytes copied), else a copy; never a link: signing
  # writes into the binary, and the debug build must stay as cargo made it.
  cp -c "$BIN" "$app/Contents/MacOS/$exe" 2>/dev/null || cp "$BIN" "$app/Contents/MacOS/$exe"
  version="$("$BIN" --version | awk '{ print $NF }')"
  [[ -n "$version" ]] || die "$BIN --version printed nothing"
  sed -e "s/@APP_NAME@/$name/g" \
    -e "s/@BINARY_NAME@/$exe/g" \
    -e "s/@BUNDLE_ID@/$id/g" \
    -e "s/@VERSION@/$version/g" \
    -e "s/@BUILD@/$version/g" \
    -e "s/@APP_CATEGORY@/$(pkg APP_CATEGORY)/g" \
    -e "s/@MACOS_MIN@/$(pkg MACOS_MIN)/g" \
    "$ROOT/packaging/Info.plist.in" >"$app/Contents/Info.plist"
  ! grep -q '@[A-Z_]*@' "$app/Contents/Info.plist" || die "unfilled placeholder in $app/Contents/Info.plist"
  plutil -lint -s "$app/Contents/Info.plist" >&2 || die "$app/Contents/Info.plist isn't a valid plist"
  # Read back what was written: the ID the system will see.
  check_bundle_id "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist")"
  printf 'APPL????' >"$app/Contents/PkgInfo"
  if [[ -f "$ROOT/packaging/Burrow.icns" ]]; then
    cp "$ROOT/packaging/Burrow.icns" "$app/Contents/Resources/$name.icns"
  fi
  codesign --force --sign - --timestamp=none "$app" >/dev/null 2>"$dir/codesign.err" ||
    die "codesign failed: $(cat "$dir/codesign.err")"
  rm -f "$dir/codesign.err"
  echo "$app"
}

# Takes a bundle this script made back out of LaunchServices (whether
# --register put it there or the app's own check-in did). Only a .app under
# the evidence dir.
unregister_bundle() {
  local app="$1" out real
  out="$(cd "$OUT" 2>/dev/null && pwd -P)" || die "no evidence dir $OUT"
  real="$(cd "$app" 2>/dev/null && pwd -P)" || die "no bundle at $app"
  [[ "$real" == "$out"/*.app ]] || die "refusing to unregister $app: not a bundle under $OUT"
  "$LSREGISTER" -u "$real" >/dev/null 2>&1 || true
}

# Variables a caller may not override: they keep the run off real data.
check_assignment() {
  [[ "$1" == *=* ]] || die "expected VAR=value, got '$1'"
  case "${1%%=*}" in
    BLYGGER_FAKE | BLYGGER_DATA_DIR | BLYGGER_CONFIG | BLYGGER_EXTENSIONS_DIR | BLYGGER_TEST_TOKEN | BLYGGER_DEMO | HOME)
      die "refusing to override ${1%%=*}" ;;
  esac
}

# A config for the run may only name example or local hosts.
check_config() {
  [[ -f "$1" ]] || die "no config file $1"
  local host
  while read -r host; do
    case "$host" in
      '' | example.com | *.example.com | localhost | 127.0.0.1) ;;
      *) die "refusing config naming $host: use *.example.com" ;;
    esac
  done < <(grep -oE 'https?://[^/ "]+' "$1" | sed -E 's#^https?://##; s#:[0-9]+$##' | sort -u)
}

# A helper compiled once from scripts/verify/<name>.swift (cached in $OUT).
# Compiles a helper once and caches it. It builds to a private temp name and
# renames it into place, so two runs starting together never see a half-written
# binary. A failure prints swiftc's message. Callers check the status, because
# `die` inside $(...) only leaves the subshell.
swift_bin() {
  local cache="$OUT/.$1" tmp
  if [[ ! -x "$cache" || "$HERE/$1.swift" -nt "$cache" ]]; then
    mkdir -p "$OUT"
    tmp="$cache.$$.$RANDOM"
    if ! swiftc -O -o "$tmp" "$HERE/$1.swift" 2>"$tmp.err"; then
      cat "$tmp.err" >&2
      rm -f "$tmp" "$tmp.err"
      die "swiftc failed on $1.swift"
    fi
    rm -f "$tmp.err"
    mv -f "$tmp" "$cache"
  fi
  echo "$cache"
}
winid_bin() { swift_bin winid; }

# Is the console locked? Reads `ioreg -n Root -d1 -a` (a plist) on stdin.
# awk reads all of it (no early exit, so pipefail sees no SIGPIPE).
console_locked() {
  awk '/<key>IOConsoleLocked<\/key>/ { getline; if ($0 ~ /<true\/>/) locked = 1 }
    END { exit !locked }'
}

# A locked Mac still hands screencapture a picture of the window, but not of
# the screen a user sees: the 0.28 user-testing pass took its shots that way
# and missed obvious layout bugs. So no shot (and no launch) while locked.
check_unlocked() {
  if ioreg -n Root -d1 -a 2>/dev/null | console_locked; then
    die "refusing: the screen is locked (IOConsoleLocked), so a shot shows nothing a user would see; unlock the Mac and run again"
  fi
}

# A flat, one-colour shot (a window that drew nothing) is no evidence.
check_not_blank() {
  local sc
  sc="$(swift_bin shotcheck)" || return 2
  "$sc" "$1" >/dev/null
}

# Sets PID, BIN_STARTED, SCENE, STARTED, EXTRA (written by launch).
load_run() {
  local run="${1:-}"
  [[ -n "$run" && -f "$run/run.env" ]] || die "not a run dir: '$run'"
  # A run dir from before --bundle has none of these.
  SOURCE_BIN="" BUNDLE="" VERIFY_ID="" REGISTERED=0
  # shellcheck disable=SC1091,SC2153
  source "$run/run.env"
}

# The run is one of ours: in the evidence dir, started from a debug build
# (as itself, or as the bundle this script made of it inside the run dir).
check_run() {
  local run="$1" out real
  out="$(cd "$OUT" 2>/dev/null && pwd -P)" || die "no evidence dir $OUT"
  real="$(cd "$run" && pwd -P)"
  [[ "$real" == "$out"/* ]] || die "refusing $run: not a run dir under $OUT"
  case "${SOURCE_BIN:-$BIN_STARTED}" in
    /Applications/* | */release/*) die "refusing ${SOURCE_BIN:-$BIN_STARTED}: debug builds only" ;;
    */debug/blygger) ;;
    *) die "refusing ${SOURCE_BIN:-$BIN_STARTED}: expected a .../debug/blygger build" ;;
  esac
  if [[ -n "$BUNDLE" ]]; then
    check_bundle_id "$VERIFY_ID"
    [[ "$BIN_STARTED" == "$run/"*.app/Contents/MacOS/* ]] || die "refusing $BIN_STARTED: not the bundle this run made"
  fi
  [[ -x "${SOURCE_BIN:-$BIN_STARTED}" ]] || die "no binary at ${SOURCE_BIN:-$BIN_STARTED}"
}

alive() { kill -0 "$1" 2>/dev/null; }

# Is $PID still the binary this script started (not a recycled PID)?
ours() {
  alive "$PID" && [[ "$(ps -p "$PID" -o comm= 2>/dev/null)" == "$BIN_STARTED" ]]
}

launch() {
  local bundle=0 register=0
  while [[ "${1:-}" == -* ]]; do
    case "$1" in
      --bundle) bundle=1 ;;
      --register) register=1 ;;
      *) die "unknown launch option '$1' (--bundle, --register)" ;;
    esac
    shift
  done
  ((bundle || !register)) || die "--register needs --bundle"
  local scene="${1:-}"
  [[ -n "$scene" ]] || die "usage: launch [--bundle [--register]] <scene> [VAR=value ...]"
  shift
  [[ "$(uname)" == Darwin ]] || die "macOS only (window capture uses screencapture)"
  check_bin
  check_unlocked
  scenes | grep -qx -- "$scene" || die "unknown scene '$scene' (see: $0 scenes)"
  local a
  for a in "$@"; do check_assignment "$a"; done
  local run
  run="$OUT/$(date +%Y%m%d-%H%M%S)-$scene"
  mkdir -p "$run/data" "$run/config" "$run/shots"
  if [[ -n "${BURROW_VERIFY_CONFIG:-}" ]]; then
    check_config "$BURROW_VERIFY_CONFIG"
    cp "$BURROW_VERIFY_CONFIG" "$run/config/config"
  else
    : >"$run/config/config"
  fi
  # What runs: the debug binary, or the same bytes inside a throwaway bundle.
  local exe="$BIN" app="" id=""
  if ((bundle)); then
    app="$(make_bundle "$run")" || die "can't build the bundle in $run"
    id="$(pkg BUNDLE_ID)$VERIFY_SUFFIX"
    exe="$app/Contents/MacOS/$(pkg BINARY_NAME)"
    # Evidence of what the system was told, kept after stop deletes the bundle.
    cp "$app/Contents/Info.plist" "$run/bundle-Info.plist"
    if ((register)); then
      "$LSREGISTER" -f "$app" || die "lsregister refused $app"
    fi
  fi
  env -u BLYGGER_TEST_TOKEN \
    BLYGGER_FAKE=1 \
    BLYGGER_NO_ACTIVATE=1 \
    BLYGGER_NO_UPDATE=1 \
    BLYGGER_NO_BLOCKLIST_DOWNLOAD=1 \
    BLYGGER_BROWSER_EPHEMERAL=1 \
    BLYGGER_DATA_DIR="$run/data" \
    BLYGGER_CONFIG="$run/config/config" \
    BLYGGER_EXTENSIONS_DIR="$run/config/extensions" \
    BLYGGER_DEMO="$scene" \
    "$@" \
    "$exe" >"$run/app.log" 2>&1 &
  local pid=$!
  {
    echo "PID=$pid"
    echo "BIN_STARTED=$(printf %q "$exe")"
    echo "SOURCE_BIN=$(printf %q "$BIN")"
    echo "BUNDLE=$(printf %q "$app")"
    echo "VERIFY_ID=$id"
    echo "REGISTERED=$register"
    echo "SCENE=$scene"
    echo "STARTED=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    printf 'EXTRA=%q\n' "$*"
  } >"$run/run.env"
  # Readiness: the scene has played every step (demo.rs prints the line),
  # and the app owns an on-screen window.
  local deadline=$((SECONDS + WAIT))
  until grep -q "blygger: demo $scene ready" "$run/app.log"; do
    # stop as well: it unregisters and deletes a bundle, if this run made one.
    alive "$pid" || { tail -20 "$run/app.log" >&2; stop "$run" >/dev/null; die "the app exited before '$scene' was ready ($run)"; }
    ((SECONDS < deadline)) || { stop "$run" >/dev/null; die "'$scene' not ready after ${WAIT}s ($run/app.log)"; }
    sleep 0.25
  done
  local w
  w="$(winid_bin)" || die "can't build the window lister"
  until [[ -n "$("$w" "$pid")" ]]; do
    ((SECONDS < deadline)) || { stop "$run" >/dev/null; die "no window after ${WAIT}s"; }
    sleep 0.25
  done
  sleep "$HOLD"
  echo "$run"
}

doctor() {
  load_run "${1:-}"
  local run="$1" ok=1
  report() { printf '%-8s %s\n' "$1" "$2"; [[ "$1" == ok ]] || ok=0; }
  if ours; then report ok "pid $PID is $BIN_STARTED"; else report FAIL "pid $PID isn't running $BIN_STARTED"; fi
  case "${SOURCE_BIN:-$BIN_STARTED}" in
    */debug/blygger) report ok "debug build" ;;
    *) report FAIL "not a debug build" ;;
  esac
  if [[ -n "$BUNDLE" ]]; then
    if (check_bundle_id "$VERIFY_ID") 2>/dev/null && [[ "$BIN_STARTED" == "$run/"*.app/Contents/MacOS/* ]]; then
      report ok "bundle $VERIFY_ID in the run dir"
    else
      report FAIL "bundle $BUNDLE ($VERIFY_ID) isn't a throwaway one"
    fi
  fi
  if grep -q "blygger: demo $SCENE ready" "$run/app.log"; then report ok "scene $SCENE played"; else report FAIL "scene $SCENE not ready"; fi
  if grep -q "panicked" "$run/app.log"; then report FAIL "a panic in app.log"; else report ok "no panic in app.log"; fi
  local ids w
  w="$(winid_bin)" || die "can't build the window lister"
  ids="$("$w" "$PID" | tr '\n' ' ')"
  if [[ -n "$ids" ]]; then report ok "windows: $ids"; else report FAIL "no on-screen window"; fi
  if [[ -d "$run/data" ]] && [[ "$(cd "$run/data" && pwd)" == "$run/data" ]]; then
    report ok "data dir $run/data (throwaway)"
  else
    report FAIL "data dir missing"
  fi
  ((ok)) || exit 1
}

# HIG plan 01, O2: the running window's accessibility tree names the
# toolbar's buttons (this build's `blygger +toolbar`, with the run's own
# config) and every actionable element. Read-only: axdump.swift copies
# attributes and action names, and never performs an action or sets an
# attribute, so nothing reaches the app as input. Needs the TCC
# Accessibility grant for the terminal, so it runs locally, never on CI.
# Writes ax.jsonl (the dump), ax-toolbar.tsv and ax.txt (the verdict) into
# the run dir. Exit 0 PASS, 1 FAIL, 2 inconclusive or refused.
ax() {
  load_run "${1:-}"
  local run="$1" d status=0
  check_run "$run"
  d="$(swift_bin axdump)" || die "can't build the AX dumper"
  ours || die "pid $PID isn't the app this run started"
  "$d" --trusted || die "this terminal has no Accessibility grant (System Settings › Privacy & Security › Accessibility); the ax step only reads, but macOS asks for the grant to read at all"
  env -u BLYGGER_DEMO BLYGGER_FAKE=1 BLYGGER_CONFIG="$run/config/config" BLYGGER_DATA_DIR="$run/data" \
    "${SOURCE_BIN:-$BIN_STARTED}" +toolbar >"$run/ax-toolbar.tsv" || die "${SOURCE_BIN:-$BIN_STARTED} +toolbar refused (see above): nothing to check"
  ours || die "pid $PID isn't the app this run started"
  "$d" "$PID" >"$run/ax.jsonl" || die "axdump failed on pid $PID"
  # The PID might have been recycled while the dump ran.
  ours || die "pid $PID stopped being the app during the dump; $run/ax.jsonl is not evidence"
  python3 "$HERE/axcheck.py" --scene "$SCENE" "$run/ax.jsonl" "$run/ax-toolbar.tsv" >"$run/ax.txt" || status=$?
  cat "$run/ax.txt"
  echo "ax: dump in $run/ax.jsonl"
  ((status == 0)) || exit "$status"
}

# The run's app's menu bar through AX, read-only (`axdump --menu`: titles,
# key equivalents, marks, enabled state; nothing is opened or pressed), for
# HIG plan 04's menu checks. Writes menu.jsonl and menu.txt into the run
# dir. Needs the same Accessibility grant as ax. Exit 0, or 2 when there's
# no menu bar to read or the read can't be trusted.
menu() {
  load_run "${1:-}"
  local run="$1" d status=0
  check_run "$run"
  d="$(swift_bin axdump)" || die "can't build the AX dumper"
  ours || die "pid $PID isn't the app this run started"
  "$d" --trusted || die "this terminal has no Accessibility grant (System Settings › Privacy & Security › Accessibility); the menu step only reads, but macOS asks for the grant to read at all"
  "$d" --menu "$PID" >"$run/menu.jsonl" || die "axdump --menu failed on pid $PID"
  ours || die "pid $PID stopped being the app during the dump; $run/menu.jsonl is not evidence"
  menu_text "$run/menu.jsonl" >"$run/menu.txt" || status=$?
  cat "$run/menu.txt"
  echo "menu: dump in $run/menu.jsonl"
  ((status == 0)) || exit "$status"
}

# menu.jsonl as an indented outline: one line per item, its key (⌃⌥⇧⌘ and
# the character), its mark, › for a submenu, [disabled]; "-----" for a
# separator. Exit 2 when there's no menu bar or the read was capped or hit
# AX errors.
menu_text() {
  python3 - "$1" <<'PY'
import json, sys

rows = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8") if l.strip()]
if not rows or not rows[0].get("meta") or not rows[0].get("menu"):
    print("INCONCLUSIVE: not a menu dump (no header)")
    sys.exit(2)
meta, items = rows[0], rows[1:]
MODS = [(4, "⌃"), (2, "⌥"), (1, "⇧")]
for it in items:
    title = it.get("title", "")
    line = "  " * it.get("depth", 0)
    if not title and not it.get("submenu"):
        print(line + "-----")
        continue
    if it.get("mark"):
        line += it["mark"] + " "
    line += title or "(untitled)"
    key = it.get("cmd_char") or ""
    if not key and it.get("cmd_virtual_key") is not None:
        key = "key#%d" % it["cmd_virtual_key"]
    if key:
        m = it.get("cmd_modifiers") or 0
        line += "  " + "".join(s for b, s in MODS if m & b) + ("" if m & 8 else "⌘") + key
    if it.get("submenu"):
        line += " ›"
    if it.get("enabled") is False:
        line += "  [disabled]"
    print(line)
menus = meta.get("menus", [])
print("menu: %d menus (%s), %d items" % (len(menus), ", ".join(menus), len(items)))
why = []
if not menus:
    why.append("no menu bar")
if meta.get("capped"):
    why.append("capped")
if meta.get("errors"):
    why.append("%d AX error(s)" % meta["errors"])
if why:
    print("INCONCLUSIVE: " + "; ".join(why))
    sys.exit(2)
PY
}

# ax over many scenes (default: every one), one at a time: launch, ax,
# stop. Prints one verdict line per scene and a tally; exit 1 if any
# FAILed, else 2 if any was inconclusive or didn't launch, else 0.
ax_all() {
  local scene code worst=0 pass=0 fail=0 other=0
  local -a list
  # Ctrl-C (or a TERM) stops the app this loop started, by its PID, through
  # stop; an app still inside launch is stopped by launch's own deadline
  # only, so interrupt between scenes where you can.
  ax_all_run=""
  trap 'if [[ -n "$ax_all_run" ]]; then stop "$ax_all_run" >/dev/null 2>&1; fi; echo "ax-all: interrupted" >&2; exit 130' INT TERM
  if (($#)); then list=("$@"); else
    while IFS= read -r scene; do list+=("$scene"); done < <(scenes)
  fi
  for scene in "${list[@]}"; do
    if ! ax_all_run="$(launch "$scene")"; then
      ax_all_run=""
      echo "ERROR        $scene (didn't launch)"
      other=$((other + 1))
      continue
    fi
    local run="$ax_all_run"
    code=0
    (ax "$run") >"$run/ax-step.txt" 2>&1 || code=$?
    stop "$run" >/dev/null
    ax_all_run=""
    case "$code" in
      0) echo "PASS         $scene"; pass=$((pass + 1)) ;;
      1) echo "FAIL         $scene ($(grep -c '^FAIL ' "$run/ax-step.txt") violation(s); $run/ax.txt)"; fail=$((fail + 1)) ;;
      *) echo "INCONCLUSIVE $scene ($(grep -m1 -E 'INCONCLUSIVE|burrow-verify:' "$run/ax-step.txt"))"; other=$((other + 1)) ;;
    esac
  done
  trap - INT TERM
  echo "ax-all: $pass PASS, $fail FAIL, $other inconclusive or not launched, of ${#list[@]}"
  ((fail == 0)) || worst=1
  ((worst != 0 || other == 0)) || worst=2
  return "$worst"
}

shot() {
  load_run "${1:-}"
  local run="$1" name="${2:-$SCENE}" id n=0 blank=0 png w
  ours || die "pid $PID isn't the app this run started"
  check_unlocked
  w="$(winid_bin)" || die "can't build the window lister"
  for id in $("$w" "$PID"); do
    png="$run/shots/$name-$id.png"
    screencapture -x -o -l "$id" "$png"
    # Locked while capturing: this shot can't be trusted either.
    check_unlocked
    if check_not_blank "$png"; then
      echo "$png"
    else
      # Renamed, so nobody reads it as the screen.
      mv "$png" "${png%.png}.BLANK.png"
      echo "burrow-verify: BLANK SHOT: window $id of '$SCENE' is one flat colour (${png%.png}.BLANK.png); it shows nothing, so this scene FAILS" >&2
      blank=$((blank + 1))
    fi
    n=$((n + 1))
  done
  ((n > 0)) || die "no window to capture"
  ((blank == 0)) || die "$blank of $n shots blank: not evidence of anything"
}

stop() {
  load_run "${1:-}"
  local run="$1"
  if ours; then
    kill "$PID"
    local deadline=$((SECONDS + 10))
    while alive "$PID" && ((SECONDS < deadline)); do sleep 0.2; done
    alive "$PID" && kill -9 "$PID"
  fi
  if [[ -n "$BUNDLE" && -d "$BUNDLE" ]]; then
    unregister_bundle "$BUNDLE"
    rm -rf "$BUNDLE"
    # Services read LaunchServices' list: drop the run's item from it.
    ((REGISTERED == 0)) || /System/Library/CoreServices/pbs -update >/dev/null 2>&1 || true
    forget_verify_id
  fi
  # The throwaway data goes; the evidence (app.log, shots/, run.env) stays.
  rm -rf "$run/data" "$run/config"
  echo "stopped; evidence in $run"
}

# What macOS keeps per bundle ID outside the run dir (preferences, saved
# window state), for the .verify ID only: never the real app's.
forget_verify_id() {
  (check_bundle_id "$VERIFY_ID") 2>/dev/null || return 0
  defaults delete "$VERIFY_ID" >/dev/null 2>&1 || true
  rm -rf "$HOME/Library/Saved Application State/$VERIFY_ID.savedState"
}

run_all() {
  local run status=0
  run="$(launch "$@")"
  # Subshells: a refusal in doctor or shot (die exits) must still reach stop,
  # or the app is left on screen holding the screen lock.
  (doctor "$run") || status=$?
  # A bundled run is for its menus and Info.plist: dump the menu bar too.
  # Without the Accessibility grant that's a note, not a failure.
  if grep -q '^BUNDLE=.' "$run/run.env"; then
    (menu "$run") || echo "burrow-verify: no menu dump (see above)" >&2
  fi
  (shot "$run") || status=$?
  stop "$run"
  return "$status"
}

selftest() {
  local fails=0
  expect_fail() {
    if (eval "$1") >/dev/null 2>&1; then
      echo "FAIL: '$1' was allowed"
      fails=$((fails + 1))
    else echo "ok: refused $1"; fi
  }
  local n
  n="$(scenes | wc -l | tr -d ' ')"
  if ((n > 50)) && scenes | grep -qx rd-stream; then
    echo "ok: $n scenes, rd-stream among them"
  else
    echo "FAIL: scene list ($n)"
    fails=$((fails + 1))
  fi
  expect_fail 'BIN=/Applications/Burrow.app/Contents/MacOS/blygger check_bin'
  expect_fail 'BIN=/bin/sh check_bin'
  expect_fail 'check_assignment BLYGGER_DATA_DIR=/tmp/x'
  expect_fail 'check_assignment BLYGGER_TEST_TOKEN=x'
  expect_fail 'check_assignment HOME=/tmp'
  expect_fail 'check_assignment nonsense'
  expect_fail 'launch no-such-scene'
  expect_fail 'load_run /nonexistent'
  local cfg
  cfg="$(mktemp)"
  echo "blyg-url = https://my.real-blog.net" >"$cfg"
  expect_fail "check_config $cfg"
  echo "blyg = https://a.blyg.example.com" >"$cfg"
  if (check_config "$cfg") 2>/dev/null; then echo "ok: allowed an example.com config"; else
    echo "FAIL: example.com config refused"
    fails=$((fails + 1))
  fi
  rm -f "$cfg"
  # The lock refusal reads ioreg's plist; feed it both answers.
  local plist='<dict>
	<key>IOConsoleLocked</key>
	<%s/>
	<key>IOConsoleUsers</key>
</dict>'
  # shellcheck disable=SC2059 # the format is ours
  if printf "$plist" true | console_locked; then echo "ok: refused a locked console"; else
    echo "FAIL: a locked console was allowed"
    fails=$((fails + 1))
  fi
  # shellcheck disable=SC2059
  if printf "$plist" false | console_locked; then
    echo "FAIL: an unlocked console was refused"
    fails=$((fails + 1))
  else echo "ok: allowed an unlocked console"; fi
  # The blank-shot check: a flat image fails, a drawn one passes.
  local sc dir
  sc="$(swift_bin shotcheck)" || die "can't build the blank-shot check"
  dir="$(mktemp -d)"
  "$sc" --make flat "$dir/flat.png"
  "$sc" --make drawn "$dir/drawn.png"
  if (check_not_blank "$dir/flat.png") 2>/dev/null; then
    echo "FAIL: a blank shot was allowed"
    fails=$((fails + 1))
  else echo "ok: refused a blank shot"; fi
  if (check_not_blank "$dir/drawn.png") 2>/dev/null; then echo "ok: allowed a drawn shot"; else
    echo "FAIL: a drawn shot was called blank"
    fails=$((fails + 1))
  fi
  rm -rf "$dir"
  if (check_assignment BLYGGER_THEME=paper) 2>/dev/null; then echo "ok: allowed BLYGGER_THEME"; else
    echo "FAIL: BLYGGER_THEME refused"
    fails=$((fails + 1))
  fi
  ax_selftest
  bundle_selftest
  ((fails == 0)) || exit 1
}

# The throwaway bundle (built for real from $BIN, in a temp dir, never
# launched or registered), its refusals, and the menu step's reader over a
# canned dump. Bumps the caller's `fails`.
bundle_selftest() {
  local dir app real
  dir="$(mktemp -d)"
  # shellcheck disable=SC2064 # paths fixed now
  trap "rm -rf '$dir'" EXIT
  real="$(pkg BUNDLE_ID)"
  said() { # what, expected stderr text, command...
    local what="$1" pat="$2"
    shift 2
    if ("$@") >/dev/null 2>"$dir/err"; then
      echo "FAIL: allowed: $what"
      fails=$((fails + 1))
    elif grep -q -- "$pat" "$dir/err"; then echo "ok: refused $what"; else
      echo "FAIL: $what: refused, but not with '$pat': $(cat "$dir/err")"
      fails=$((fails + 1))
    fi
  }
  with_bin() { # binary, command... (in said's subshell, so BIN comes back)
    BIN="$1"
    shift
    "$@"
  }
  said "the real bundle id" "it is the real app's" check_bundle_id "$real"
  said "a bundle id without the .verify suffix" "expected $real$VERIFY_SUFFIX" check_bundle_id "$real.other"
  if (check_bundle_id "$real$VERIFY_SUFFIX") 2>/dev/null; then echo "ok: allowed the .verify bundle id"; else
    echo "FAIL: the .verify bundle id was refused"
    fails=$((fails + 1))
  fi
  said "to bundle a non-debug binary" "expected a .../debug/blygger build" with_bin /bin/sh make_bundle "$dir"
  said "to bundle an installed app's binary" "debug builds only" \
    with_bin "/Applications/$(pkg APP_NAME).app/Contents/MacOS/$(pkg BINARY_NAME)" make_bundle "$dir"
  said "launch --bundle with no scene" "usage: launch" launch --bundle
  said "an unknown launch option" "unknown launch option" launch --frobnicate tb-main
  mkdir -p "$dir/X.app"
  said "to unregister a bundle outside the evidence dir" "not a bundle under" unregister_bundle "$dir/X.app"

  if ! app="$(make_bundle "$dir" 2>"$dir/err")"; then
    echo "FAIL: couldn't build the bundle: $(cat "$dir/err")"
    fails=$((fails + 1))
  else
    local id name
    id="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist")"
    name="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleName' "$app/Contents/Info.plist")"
    if [[ "$id" == "$real$VERIFY_SUFFIX" ]]; then echo "ok: the bundle's Info.plist has the .verify id"; else
      echo "FAIL: the bundle's id is $id"
      fails=$((fails + 1))
    fi
    if [[ -n "$name" && "$name" != "$(pkg APP_NAME)" && "$(basename "$app")" != "$(pkg APP_NAME).app" ]]; then
      echo "ok: the bundle's name isn't the real app's"
    else
      echo "FAIL: the bundle is named $name ($app)"
      fails=$((fails + 1))
    fi
    if codesign --verify --strict "$app" 2>/dev/null && grep -q '^Signature=adhoc' <<<"$(codesign -dv "$app" 2>&1)"; then
      echo "ok: the bundle is ad-hoc signed"
    else
      echo "FAIL: the bundle isn't ad-hoc signed: $(codesign -dv "$app" 2>&1)"
      fails=$((fails + 1))
    fi
    if grep -q "^blygger " <<<"$("$app/Contents/MacOS/$(pkg BINARY_NAME)" --version)"; then
      echo "ok: the bundled binary runs (--version)"
    else
      echo "FAIL: the bundled binary didn't print its version"
      fails=$((fails + 1))
    fi
  fi

  # The menu reader over a canned dump.
  cat >"$dir/menu.jsonl" <<'JSON'
{"meta":true,"menu":true,"pid":1,"menus":["Apple","Burrow","File"],"items":7,"capped":false,"errors":0,"error_codes":{}}
{"depth":0,"path":["Burrow"],"role":"AXMenuBarItem","title":"Burrow","submenu":true,"enabled":true,"cmd_char":"","cmd_modifiers":null,"cmd_virtual_key":null,"mark":""}
{"depth":1,"path":["Burrow","About Burrow"],"role":"AXMenuItem","title":"About Burrow","submenu":false,"enabled":true,"cmd_char":"","cmd_modifiers":null,"cmd_virtual_key":null,"mark":""}
{"depth":1,"path":["Burrow",""],"role":"AXMenuItem","title":"","submenu":false,"enabled":false,"cmd_char":"","cmd_modifiers":null,"cmd_virtual_key":null,"mark":""}
{"depth":1,"path":["Burrow","Quit Burrow"],"role":"AXMenuItem","title":"Quit Burrow","submenu":false,"enabled":true,"cmd_char":"Q","cmd_modifiers":0,"cmd_virtual_key":null,"mark":""}
{"depth":0,"path":["File"],"role":"AXMenuBarItem","title":"File","submenu":true,"enabled":true,"cmd_char":"","cmd_modifiers":null,"cmd_virtual_key":null,"mark":""}
{"depth":1,"path":["File","Save As…"],"role":"AXMenuItem","title":"Save As…","submenu":false,"enabled":false,"cmd_char":"S","cmd_modifiers":1,"cmd_virtual_key":null,"mark":""}
{"depth":1,"path":["File","Focus Mode"],"role":"AXMenuItem","title":"Focus Mode","submenu":false,"enabled":true,"cmd_char":"F","cmd_modifiers":6,"cmd_virtual_key":null,"mark":"✓"}
JSON
  menu_text "$dir/menu.jsonl" >"$dir/menu.txt" 2>&1 || true
  if grep -qx 'Burrow ›' "$dir/menu.txt" && grep -qx '  Quit Burrow  ⌘Q' "$dir/menu.txt" &&
    grep -qx '  -----' "$dir/menu.txt" && grep -qx '  Save As…  ⇧⌘S  \[disabled\]' "$dir/menu.txt" &&
    grep -qx '  ✓ Focus Mode  ⌃⌥⌘F' "$dir/menu.txt" && grep -q '^menu: 3 menus' "$dir/menu.txt"; then
    echo "ok: menu text renders a canned menu dump"
  else
    echo "FAIL: menu text: $(cat "$dir/menu.txt")"
    fails=$((fails + 1))
  fi
  said "menu on a missing run dir" "not a run dir" menu /nonexistent
  local d
  if d="$(swift_bin axdump)"; then
    said "axdump --menu without a pid" "usage: axdump" "$d" --menu
  else
    echo "FAIL: can't build the AX dumper"
    fails=$((fails + 1))
  fi
  rm -rf "$dir"
  trap - EXIT
}

# The ax step's checker over canned dumps (no app, no AX calls), and its
# refusals. Bumps the caller's `fails`.
ax_selftest() {
  local dir tsv
  dir="$(mktemp -d)"
  # A refusal or failure part-way still cleans up (paths fixed now: the
  # trap runs after this function's locals are gone).
  # shellcheck disable=SC2064
  trap "rm -rf '$dir' '$OUT/selftest-$$'" EXIT
  tsv="$dir/toolbar.tsv"
  : >"$dir/config"
  env -u BLYGGER_DEMO BLYGGER_FAKE=1 BLYGGER_CONFIG="$dir/config" "$BIN" +toolbar >"$tsv"
  if grep -q $'^Publish\talways\ttoolbar.Publish\tPublish|' "$tsv"; then echo "ok: the toolbar list names Publish"; else
    echo "FAIL: the toolbar list has no Publish row: $(cat "$tsv")"
    fails=$((fails + 1))
  fi
  echo "show-buttons = false" >"$dir/config-off"
  if env -u BLYGGER_DEMO BLYGGER_FAKE=1 BLYGGER_CONFIG="$dir/config-off" "$BIN" +toolbar >/dev/null 2>"$dir/err" ||
    ! grep -q "show-buttons = false" "$dir/err"; then
    echo "FAIL: +toolbar listed buttons with show-buttons = false"
    fails=$((fails + 1))
  else echo "ok: +toolbar refused show-buttons = false"; fi

  # Canned dumps. el <window> <depth> <path> <role> <subrole> <identifier> <title> <press> [extra json]
  el() {
    printf '{"window":%s,"depth":%s,"path":"%s","role":"%s","subrole":"%s","identifier":"%s","title":"%s","description":"","press":%s%s}\n' \
      "$1" "$2" "$3" "$4" "$5" "$6" "$7" "$8" "${9:-}"
  }
  win() { el "$1" 0 "$1" AXWindow AXStandardWindow "" Burrow false; }
  # A button per row the law asks for (every `always`, the slot's first),
  # in window $1, named by its first name; rows matching $2 are left out.
  buttons() {
    awk -F'\t' -v w="$1" -v skip="${2:-^$}" '!/^#/ && $1 !~ skip && ($2 == "always" || ($2 == "one-of" && !slot++)) {
      split($4, n, "|"); i++
      printf "{\"window\":%s,\"depth\":2,\"path\":\"%s.0.%d\",\"role\":\"AXButton\",\"subrole\":\"\",\"identifier\":\"%s\",\"title\":\"%s\",\"description\":\"\",\"press\":true}\n", w, w, i, $3, n[1]
    }' "$tsv"
  }
  meta() { # meta <windows> [extra json]
    printf '{"meta":true,"pid":1,"windows":%s,"reads":5,"settled":true,"capped":false,"errors":0,"nodes":NODES%s}\n' "$1" "${2:-}"
  }
  # Writes the dump, fixing the header's node count unless told not to.
  dump() {
    local body n
    body="$(cat)"
    n="$(grep -vc '"meta":true' <<<"$body" || true)"
    if [[ "${1:-}" == wrong-count ]]; then n=$((n + 1)); fi
    sed "s/NODES/$n/" <<<"$body" >"$dir/dump.jsonl"
  }
  ax_case() { # what, expected status, [grep for in the output]; the dump on stdin
    local what="$1" want="$2" pat="${3:-}" got=0
    python3 "$HERE/axcheck.py" "$dir/dump.jsonl" "${tsv_case:-$tsv}" >"$dir/out.txt" 2>&1 || got=$?
    if [[ "$got" == "$want" ]] && { [[ -z "$pat" ]] || grep -q -- "$pat" "$dir/out.txt"; }; then
      echo "ok: axcheck $what"
    else
      echo "FAIL: axcheck $what: exit $got, wanted $want${pat:+ and '$pat'}"
      cat "$dir/out.txt"
      fails=$((fails + 1))
    fi
  }
  local close
  close="$(el 0 1 0.9 AXButton AXCloseButton "" "" true)"
  { meta 1; win 0; } | dump
  ax_case "failed a window with no toolbar buttons" 1 "no element with identifier toolbar.NewDraft"
  { meta 1; win 0; buttons 0; el 0 1 0.0 AXButton "" split-close "" true; } | dump
  ax_case "failed an unnamed press target" 1 "nameless actionable element: window 0 0.0 AXButton press=yes identifier=split-close"
  { meta 1; win 0; buttons 0; echo "$close"; } | dump
  ax_case "passed a named window" 0
  { meta 0; } | dump
  ax_case "failed a dump with no window" 1 "no window in the dump"
  { meta 1; win 0; buttons 0 '^NewDraft$'; el 0 2 0.0.99 AXButton "" toolbar.NewDraft "New folder" true; } | dump
  ax_case "failed a near-miss name" 1 "toolbar.NewDraft isn't named"
  { meta 1; win 0; buttons 0 '^NewDraft$'; el 0 2 0.0.99 AXButton "" toolbar.Other "New" true; } | dump
  ax_case "failed a right name with the wrong identifier" 1 "no element with identifier toolbar.NewDraft"
  { meta 1; win 0; buttons 0 '^(DeleteDraft|Withdraw)$'; } | dump
  ax_case "failed a one-of slot with neither present" 1 "none of the slot"
  { meta 1; win 0; buttons 0; } | dump
  ax_case "passed without an absent if-shown button" 0
  { meta 2; win 0; win 1; buttons 1; } | dump
  ax_case "passed a second window holding the toolbar" 0 "toolbar checked in window 1"
  { meta 2; win 0; win 1; buttons 0 '^(NewDraft|Publish)$'; buttons 1 '^(MakeDraft|ViewWrite|ViewSplit|ViewStudio|ShowVersions|AiGenerate|ShowCapture|DeleteDraft|Withdraw)$'; } | dump
  ax_case "failed a toolbar split across two windows" 1 "no element with identifier"
  { meta 1; win 0; buttons 0; el 0 3 0.0.5 AXButton AXCloseButton "" "" true; } | dump
  ax_case "failed a window-button subrole away from the title bar" 1 "nameless actionable element: window 0 0.0.5 AXButton/AXCloseButton"
  { meta 1; win 0; buttons 0; el 0 2 0.0.7 AXButton "" "" "" false; } | dump
  ax_case "failed a nameless button with no press action" 1 "0.0.7 AXButton press=no"
  { meta 1; win 0; buttons 0 '^Publish$'; el 0 2 0.0.8 AXButton "" toolbar.Publish "Publish" false; } | dump
  ax_case "failed a toolbar button with no press action" 1 "toolbar.Publish is named but has no press action"
  { meta 1; win 0; buttons 0; el 0 2 0.0.6 AXButton "" "" "×" true; } | dump
  ax_case "failed a name with no letter or digit" 1 "0.0.6 AXButton press=yes"
  { meta 1; win 0; buttons 0; el 0 2 0.0.6 AXButton "" "" "" true ',"titled_by":"Close split"'; } | dump
  ax_case "passed a button named by its title element" 0
  { meta 1; win 0; buttons 0; el 0 2 0.0.6 AXButton "" "" "" true ',"titled_by":""'; } | dump
  ax_case "didn't take an empty title element as a name" 1 "0.0.6 AXButton press=yes"
  { meta 2 ',"empty_views":[1]'; win 0; win 1; buttons 0 '^NewDraft$'; } | dump
  ax_case "failed a main window beside an empty second window" 1 "warning: window 1"
  { meta 1 ',"empty_views":[0]'; win 0; } | dump
  ax_case "called an empty toolbar window inconclusive" 2 "INCONCLUSIVE: window 0 (Burrow), the one the toolbar"
  { meta 0 ',"errors":1,"error_codes":{"-25204":1}'; } | dump
  ax_case "called a dump with AX errors and no window inconclusive" 2 "INCONCLUSIVE: 1 AX error"
  { meta 1 ',"settled":false,"unsettled":"window 0'"'"'s app view exposes no elements"'; win 0; } | dump
  ax_case "called a not-settled dump inconclusive" 2 "INCONCLUSIVE: not settled"
  { meta 1 ',"capped":true'; win 0; buttons 0; } | dump
  ax_case "called a capped dump inconclusive" 2 "INCONCLUSIVE: capped"
  { meta 1 ',"errors":2,"error_codes":{"-25204":2}'; win 0; buttons 0; } | dump
  ax_case "called a dump with AX errors inconclusive" 2 "INCONCLUSIVE: 2 AX error"
  { meta 1; win 0; buttons 0; } | dump wrong-count
  ax_case "called a dump whose count disagrees inconclusive" 2 "INCONCLUSIVE: the header says"
  { meta 1; win 0; buttons 0; } | dump
  sed 's/\talways\t/\tsometimes\t/' "$tsv" >"$dir/odd.tsv"
  tsv_case="$dir/odd.tsv" ax_case "refused a toolbar list with an unknown presence" 2 "unknown presence"
  grep -v $'\talways\t' "$tsv" >"$dir/none.tsv"
  tsv_case="$dir/none.tsv" ax_case "refused a toolbar list with no always rows" 2 "no \`always\` rows"

  # Refusals, each by its own message.
  refuses() { # what, expected stderr text, command...
    local what="$1" pat="$2"
    shift 2
    if ("$@") >/dev/null 2>"$dir/err"; then
      echo "FAIL: ax ran $what"
      fails=$((fails + 1))
    elif grep -q -- "$pat" "$dir/err"; then echo "ok: refused ax $what"; else
      echo "FAIL: ax $what: refused, but not with '$pat': $(cat "$dir/err")"
      fails=$((fails + 1))
    fi
  }
  refuses "on a missing run dir" "not a run dir" ax /nonexistent
  mkdir -p "$dir/run"
  printf 'PID=%s\nBIN_STARTED=%q\nSCENE=tb-main\n' "$$" "$BIN" >"$dir/run/run.env"
  refuses "on a run outside the evidence dir" "not a run dir under" ax "$dir/run"
  local own="$OUT/selftest-$$"
  mkdir -p "$own"
  printf 'PID=%s\nBIN_STARTED=%q\nSCENE=tb-main\n' "$$" "/bin/sh" >"$own/run.env"
  refuses "on a run whose binary isn't a debug build" "expected a .../debug/blygger build" ax "$own"
  printf 'PID=%s\nBIN_STARTED=%q\nSCENE=tb-main\n' "$$" "$BIN" >"$own/run.env"
  refuses "on a run whose app isn't ours" "isn't the app this run started" ax "$own"
  rm -rf "$own" "$dir"
  trap - EXIT
}

cmd="${1:-}"
shift || true
case "$cmd" in
  scenes) scenes ;;
  launch) launch "$@" ;;
  doctor) doctor "$@" ;;
  ax) ax "$@" ;;
  menu) menu "$@" ;;
  ax-all) ax_all "$@" ;;
  shot) shot "$@" ;;
  stop) stop "$@" ;;
  run) run_all "$@" ;;
  selftest) selftest ;;
  *) sed -n '4,20p' "$0" >&2; exit 2 ;;
esac
