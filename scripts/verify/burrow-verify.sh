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
# The system tools the bundle steps call, and where macOS keeps per-app
# files. Set here, not from the environment; the selftest swaps them inside
# its own subshells so it never registers, unregisters or deletes for real.
LSREGISTER=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
PBS=/System/Library/CoreServices/pbs
DEFAULTS=defaults
LIBRARY="$HOME/Library"
# Names the one live bundled run of the .verify ID (take_lock): a symlink to
# its run dir, in this account's own temp dir whatever TMPDIR says, so runs
# with different evidence dirs see each other.
VERIFY_LOCK="$(getconf DARWIN_USER_TEMP_DIR 2>/dev/null || echo "${TMPDIR:-/tmp}/")burrow-verify$VERIFY_SUFFIX.lock"

warn() { echo "burrow-verify: $*" >&2; }

# A directory's resolved path (symlinks, `..` and trailing slashes gone),
# or failure when it doesn't exist.
real_dir() { (cd "$1" 2>/dev/null && pwd -P); }

# The text, escaped to stand for itself on the right of a sed s/// command.
sed_escape() { printf '%s' "$1" | sed -e 's|[\/&]|\\&|g'; }

# The variables every run is given (launch's environment, and a bundle's
# LSEnvironment for when LaunchServices starts it without this script):
# fake mode, the run's own data, config and extensions dirs, no updates, no
# activation. One KEY=value per line.
forced_env() {
  local run="$1"
  printf '%s\n' BLYGGER_FAKE=1 BLYGGER_NO_ACTIVATE=1 BLYGGER_NO_UPDATE=1 \
    BLYGGER_NO_BLOCKLIST_DOWNLOAD=1 BLYGGER_BROWSER_EPHEMERAL=1 \
    "BLYGGER_DATA_DIR=$run/data" "BLYGGER_CONFIG=$run/config/config" \
    "BLYGGER_EXTENSIONS_DIR=$run/config/extensions"
}

# A bundle's Info.plist ($1) has an LSEnvironment holding forced_env for
# run dir $2, every key with its value, or this refuses it.
check_bundle_env() {
  local bad
  bad="$(python3 -c '
import plistlib, sys
with open(sys.argv[1], "rb") as f:
    got = plistlib.load(f).get("LSEnvironment", {})
want = dict(l.split("=", 1) for l in sys.stdin.read().splitlines() if l)
bad = [k for k, v in want.items() if got.get(k) != v]
print(" ".join(bad))
sys.exit(1 if bad else 0)
' "$1" < <(forced_env "$2"))" || die "refusing $1: its LSEnvironment lacks or changes ${bad:-?} (a bundle LaunchServices starts must be fake)"
}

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

# Builds "<APP_NAME> Verify.app" in run dir $1 around a copy of the debug
# binary and prints its path. The Info.plist is packaging/Info.plist.in,
# filled as scripts/bundle.sh fills it, but with the .verify ID and its own
# name (so its Services item reads "Capture in Burrow Verify"), and an
# LSEnvironment of forced_env: started by LaunchServices instead of this
# script (a Services pick, a Dock recent, reopen at login, a double-click),
# it is still fake and on the run's own dirs, and the app itself refuses a
# .verify bundle without them (platform::verify_bundle_refusal). Ad-hoc signed
# (codesign -s -), never through scripts/sign.sh, which notarizes when the
# release credentials are set. Callers check the status (`die` in $(...)).
make_bundle() {
  local dir real_name name exe id app version
  # Resolved: its paths go into LSEnvironment, read from no particular cwd.
  dir="$(real_dir "${1:-}")" || die "no run dir '${1:-}'"
  check_bin
  real_name="$(pkg APP_NAME)"
  name="$real_name Verify"
  exe="$(pkg BINARY_NAME)"
  id="$(pkg BUNDLE_ID)$VERIFY_SUFFIX"
  check_bundle_id "$id"
  [[ -n "$real_name" && -n "$exe" ]] || die "packaging/config.env has no APP_NAME or BINARY_NAME"
  [[ "$real_name$exe" != */* ]] || die "APP_NAME or BINARY_NAME has a /: not a file name"
  app="$dir/$name.app"
  rm -rf "$app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  # A clone on APFS (no bytes copied), else a copy; never a link: signing
  # writes into the binary, and the debug build must stay as cargo made it.
  cp -c "$BIN" "$app/Contents/MacOS/$exe" 2>/dev/null || cp "$BIN" "$app/Contents/MacOS/$exe"
  version="$("$BIN" --version | awk '{ print $NF }')"
  [[ -n "$version" ]] || die "$BIN --version printed nothing"
  sed -e "s/@APP_NAME@/$(sed_escape "$name")/g" \
    -e "s/@BINARY_NAME@/$(sed_escape "$exe")/g" \
    -e "s/@BUNDLE_ID@/$(sed_escape "$id")/g" \
    -e "s/@VERSION@/$(sed_escape "$version")/g" \
    -e "s/@BUILD@/$(sed_escape "$version")/g" \
    -e "s/@APP_CATEGORY@/$(sed_escape "$(pkg APP_CATEGORY)")/g" \
    -e "s/@MACOS_MIN@/$(sed_escape "$(pkg MACOS_MIN)")/g" \
    "$ROOT/packaging/Info.plist.in" >"$app/Contents/Info.plist"
  ! grep -q '@[A-Z_]*@' "$app/Contents/Info.plist" || die "unfilled placeholder in $app/Contents/Info.plist"
  plutil -lint -s "$app/Contents/Info.plist" >&2 || die "$app/Contents/Info.plist isn't a valid plist"
  # Read back what was written: the ID the system will see.
  check_bundle_id "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist")"
  # LSEnvironment, through plistlib so any run path stays one string.
  python3 -c '
import plistlib, sys
with open(sys.argv[1], "rb") as f:
    d = plistlib.load(f)
d["LSEnvironment"] = dict(l.split("=", 1) for l in sys.stdin.read().splitlines() if l)
with open(sys.argv[1], "wb") as f:
    plistlib.dump(d, f)
' "$app/Contents/Info.plist" < <(forced_env "$dir") || die "can't write LSEnvironment into $app"
  check_bundle_env "$app/Contents/Info.plist" "$dir"
  printf 'APPL????' >"$app/Contents/PkgInfo"
  # The icon scripts/bundle.sh ships (packaging/<APP_NAME>.icns), if built.
  if [[ -f "$ROOT/packaging/$real_name.icns" ]]; then
    cp "$ROOT/packaging/$real_name.icns" "$app/Contents/Resources/$name.icns"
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
  out="$(real_dir "$OUT")" || die "no evidence dir $OUT"
  real="$(real_dir "$app")" || die "no bundle at $app"
  [[ "$real" == "$out"/*.app ]] || die "refusing to unregister $app: not a bundle under $OUT"
  "$LSREGISTER" -u "$real" >/dev/null 2>&1 || true
}

# Unregisters and deletes a bundle under the evidence dir; a refusal is a
# warning, and the bundle is then left where it is.
drop_bundle() {
  if (unregister_bundle "$1"); then rm -rf "$1"; else warn "left $1 in place"; fi
}

# Before a bundled launch: every bundle under the evidence dir whose run's
# app is gone (a crash, a killed script) is unregistered and deleted. A
# bundled run that is still live is refused: both would be the same .verify
# ID to LaunchServices and macOS's per-app files. Live means its PID is
# still what it started, and it is bundled (BUNDLED=1, or a .app in it); a
# starting run's marker (write_marker) counts, so a launch that hasn't built
# its bundle yet isn't swept. $1, if given, is the caller's own run dir.
sweep_bundles() {
  local except="${1:-}" env dir app live=""
  for env in "$OUT"/*/run.env; do
    [[ -f "$env" ]] || continue
    dir="${env%/run.env}"
    [[ "$dir" != "$except" ]] || continue
    if (load_run "$dir" && ours) 2>/dev/null; then
      if is_bundled_run "$dir" 2>/dev/null; then live="$dir"; fi
      for app in "$dir"/*.app; do [[ -d "$app" ]] && live="$dir"; done
      continue
    fi
    for app in "$dir"/*.app; do
      [[ -d "$app" ]] || continue
      warn "sweeping $app (its run's app is gone)"
      drop_bundle "$app"
    done
  done
  [[ -z "$live" ]] || die "refusing --bundle: $live is a live bundled run, and two would share the $VERIFY_SUFFIX ID; stop it first"
}

# Takes the .verify ID's lock for run dir $1, or refuses beside a live
# bundled run. A lock whose run is gone (a crash, a killed script) is taken
# over. Two launches taking over the same dead lock at the same moment could
# both win; the sweep still keeps two runs in one evidence dir apart.
take_lock() {
  local held
  ln -sn "$1" "$VERIFY_LOCK" 2>/dev/null && return 0
  held="$(readlink "$VERIFY_LOCK")" || held=""
  if [[ -n "$held" ]] && (load_run "$held" && [[ "$BUNDLED" == 1 ]] && ours) 2>/dev/null; then
    die "refusing --bundle: $held is a live bundled run, and two would share the $VERIFY_SUFFIX ID; stop it first"
  fi
  rm -f "$VERIFY_LOCK"
  ln -sn "$1" "$VERIFY_LOCK" 2>/dev/null || die "can't take $VERIFY_LOCK"
}

# Gives the lock back, if it is run dir $1's (resolved).
drop_lock() {
  if [[ "$(readlink "$VERIFY_LOCK" 2>/dev/null)" == "$1" ]]; then rm -f "$VERIFY_LOCK"; fi
}

# A bundled launch's run.env until its app starts: the launching shell's
# PID, BUNDLED=1 and STARTING=1, so a concurrent sweep sees the run as live
# while its bundle is built. stop never signals a STARTING run's PID (it is
# the script, not the app). launch overwrites it with the app's, and removes
# it when it fails before that.
write_marker() {
  {
    echo "PID=$$"
    echo "BIN_STARTED=$(printf %q "$(ps -p $$ -o comm=)")"
    echo "LSTART=$(printf %q "$(started_at $$)")"
    echo "BUNDLED=1"
    echo "STARTING=1"
  } >"$1/run.env"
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
  LSTART="" SOURCE_BIN="" BUNDLE="" BUNDLED=0 VERIFY_ID="" STARTING=0
  # shellcheck disable=SC1091,SC2153
  source "$run/run.env"
}

# The run is one of ours: in the evidence dir, started from a debug build
# (as itself, or as the bundle this script made of it inside the run dir).
check_run() {
  local run="$1" out real
  out="$(real_dir "$OUT")" || die "no evidence dir $OUT"
  real="$(real_dir "$run")" || die "no run dir $run"
  [[ "$real" == "$out"/* ]] || die "refusing $run: not a run dir under $OUT"
  case "${SOURCE_BIN:-$BIN_STARTED}" in
    /Applications/* | */release/* | *.app/Contents/*) die "refusing ${SOURCE_BIN:-$BIN_STARTED}: debug builds only" ;;
    */debug/blygger) ;;
    *) die "refusing ${SOURCE_BIN:-$BIN_STARTED}: expected a .../debug/blygger build" ;;
  esac
  if [[ "$BUNDLED" == 1 ]]; then
    check_bundle_id "$VERIFY_ID"
    in_run_bundle "$real" || die "refusing $BIN_STARTED: not the bundle this run made"
  fi
  [[ -x "${SOURCE_BIN:-$BIN_STARTED}" ]] || die "no binary at ${SOURCE_BIN:-$BIN_STARTED}"
}

# Is BIN_STARTED inside a bundle in the (resolved) run dir $1?
in_run_bundle() {
  local d
  d="$(real_dir "$(dirname "$BIN_STARTED")")" || return 1
  [[ "$d" == "$1/"*.app/Contents/MacOS ]]
}

# The loaded run's bundle's LSEnvironment is forced_env for the resolved
# run dir $1 (the caller may have spelled it relative, or with a slash).
bundle_env_ok() {
  local real
  real="$(real_dir "$1")" || die "no run dir $1"
  check_bundle_env "$(dirname "$BIN_STARTED")/../Info.plist" "$real"
}

# Was this run (its run.env) a bundled one?
is_bundled_run() { (load_run "$1" && [[ "$BUNDLED" == 1 ]]); }

alive() { kill -0 "$1" 2>/dev/null; }

# When PID $1 started, the same text in every locale and time zone.
started_at() { LC_ALL=C TZ=UTC ps -p "$1" -o lstart= 2>/dev/null | sed 's/ *$//'; }

# Is $PID still the binary this script started (not a recycled PID)? By its
# path and, when run.env has it, its start time.
ours() {
  alive "$PID" && [[ "$(ps -p "$PID" -o comm= 2>/dev/null)" == "$BIN_STARTED" ]] &&
    [[ -z "$LSTART" || "$(started_at "$PID")" == "$LSTART" ]]
}

# May stop signal what run.env names? Only a debug build, or the binary in
# a bundle inside the (resolved) run dir $1: never a shell, whatever
# run.env says.
may_signal() {
  case "$BIN_STARTED" in
    */debug/blygger) return 0 ;;
    "${1:-/nonexistent}"/*.app/Contents/MacOS/"$(pkg BINARY_NAME)") return 0 ;;
  esac
  return 1
}

# The home folder's path in file $1, as ~: evidence gets shared.
redact_home() {
  python3 -c '
import os, sys
p = sys.argv[1]
with open(p, "rb") as f:
    b = f.read()
home = os.environ["HOME"].rstrip("/")
if home:
    b = b.replace(os.path.realpath(home).encode(), b"~").replace(home.encode(), b"~")
with open(p, "wb") as f:
    f.write(b)
' "$1"
}

# What a launch that didn't finish leaves behind, cleaned up from its EXIT
# trap. Once the app has started, stop does it (and keeps the evidence).
# Before that there is no evidence: the bundle, the lock and the run dir
# with its marker go.
abandon_launch() {
  local run="$1" started="$2" app
  [[ -n "$run" ]] || return 0
  if ((started)); then
    (stop "$run") >/dev/null 2>&1 || warn "couldn't stop $run"
    return 0
  fi
  for app in "$run"/*.app; do
    [[ ! -d "$app" ]] || drop_bundle "$app"
  done
  drop_lock "$run"
  rm -rf "$run"
}

# A subshell, so its traps are its own: whichever way it ends early (a
# refusal, a timeout, Ctrl-C, a TERM), nothing of the run is left live.
# Prints the run dir.
launch() (
  run="" started=0 finished=0
  trap '((finished)) || abandon_launch "$run" "$started"' EXIT
  trap 'exit 130' INT TERM
  start_run "$@"
  finished=1
)

# launch's steps. Sets its run and started.
start_run() {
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
  ((bundle == 0)) || sweep_bundles
  [[ "$(uname)" == Darwin ]] || die "macOS only (window capture uses screencapture)"
  check_bin
  check_unlocked
  scenes | grep -qx -- "$scene" || die "unknown scene '$scene' (see: $0 scenes)"
  local a
  for a in "$@"; do check_assignment "$a"; done
  # An absolute evidence dir: the run's paths go into the app's environment
  # and a bundle's LSEnvironment, where a relative one means nothing.
  mkdir -p "$OUT"
  OUT="$(real_dir "$OUT")" || die "no evidence dir $OUT"
  run="$OUT/$(date +%Y%m%d-%H%M%S)-$scene"
  mkdir -p "$run/data" "$run/config" "$run/shots"
  if ((bundle)); then
    # Live from now on to any other launch's sweep; then sweep again, past
    # the window between the first sweep and this marker.
    write_marker "$run"
    (sweep_bundles "$run") || die "not launching beside another bundled run (above)"
    (take_lock "$run") || die "not launching beside another bundled run (above)"
  fi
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
    redact_home "$run/bundle-Info.plist" || die "can't take the home folder out of $run/bundle-Info.plist"
    if ((register)); then
      # Quiet: launch's stdout is the run dir.
      "$LSREGISTER" -f "$app" >/dev/null 2>&1 || die "lsregister refused $app"
    fi
  fi
  local -a forced=()
  local line
  while IFS= read -r line; do forced+=("$line"); done < <(forced_env "$run")
  # A signal from here until run.env names the app waits for it: the trap
  # must know what to stop.
  local pending=0
  trap 'pending=1' INT TERM
  env -u BLYGGER_TEST_TOKEN \
    "${forced[@]}" \
    BLYGGER_DEMO="$scene" \
    "$@" \
    "$exe" >"$run/app.log" 2>&1 &
  local pid=$!
  {
    echo "PID=$pid"
    echo "BIN_STARTED=$(printf %q "$exe")"
    echo "LSTART=$(printf %q "$(started_at "$pid")")"
    echo "SOURCE_BIN=$(printf %q "$BIN")"
    echo "BUNDLE=$(printf %q "$app")"
    echo "BUNDLED=$bundle"
    echo "VERIFY_ID=$id"
    echo "REGISTERED=$register"
    echo "SCENE=$scene"
    echo "STARTED=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    printf 'EXTRA=%q\n' "$*"
  } >"$run/run.env"
  started=1
  trap 'exit 130' INT TERM
  ((pending == 0)) || exit 130
  # Readiness: the scene has played every step (demo.rs prints the line),
  # and the app owns an on-screen window.
  local deadline=$((SECONDS + WAIT))
  until grep -q "blygger: demo $scene ready" "$run/app.log"; do
    alive "$pid" || { tail -20 "$run/app.log" >&2; die "the app exited before '$scene' was ready ($run)"; }
    ((SECONDS < deadline)) || die "'$scene' not ready after ${WAIT}s ($run/app.log)"
    sleep 0.25
  done
  local w
  w="$(winid_bin)" || die "can't build the window lister"
  until [[ -n "$("$w" "$pid")" ]]; do
    ((SECONDS < deadline)) || die "no window after ${WAIT}s"
    sleep 0.25
  done
  sleep "$HOLD"
  echo "$run"
}

doctor() {
  load_run "${1:-}"
  local run="$1" ok=1 real
  real="$(real_dir "$run")"
  report() { printf '%-8s %s\n' "$1" "$2"; [[ "$1" == ok ]] || ok=0; }
  if ours; then report ok "pid $PID is $BIN_STARTED"; else report FAIL "pid $PID isn't running $BIN_STARTED"; fi
  case "${SOURCE_BIN:-$BIN_STARTED}" in
    */debug/blygger) report ok "debug build" ;;
    *) report FAIL "not a debug build" ;;
  esac
  if [[ "$BUNDLED" == 1 ]]; then
    if (check_bundle_id "$VERIFY_ID") 2>/dev/null && in_run_bundle "$real"; then
      report ok "bundle $VERIFY_ID in the run dir"
    else
      report FAIL "bundle $BUNDLE ($VERIFY_ID) isn't a throwaway one"
    fi
    if (bundle_env_ok "$run") 2>/dev/null; then
      report ok "bundle's LSEnvironment is fake and the run's"
    else
      report FAIL "bundle's LSEnvironment isn't fake mode on the run's dirs"
    fi
  fi
  if grep -q "blygger: demo $SCENE ready" "$run/app.log"; then report ok "scene $SCENE played"; else report FAIL "scene $SCENE not ready"; fi
  if grep -q "panicked" "$run/app.log"; then report FAIL "a panic in app.log"; else report ok "no panic in app.log"; fi
  local ids w
  w="$(winid_bin)" || die "can't build the window lister"
  ids="$("$w" "$PID" | tr '\n' ' ')"
  if [[ -n "$ids" ]]; then report ok "windows: $ids"; else report FAIL "no on-screen window"; fi
  if [[ -n "$real" && "$(real_dir "$run/data")" == "$real/data" ]]; then
    report ok "data dir $run/data (throwaway)"
  else
    report FAIL "data dir missing"
  fi
  ((ok)) || exit 1
}

# HIG plan 01, O2: the running window's accessibility tree names the
# toolbar's buttons (this build's `blygger +toolbar`, with the run's own
# config) and every actionable element, and the pointer finds each element at
# its own centre (what AX hit-tests there). Read-only: axdump.swift copies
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
# no menu bar to read or the read can't be trusted, or 3 when the dump held
# something personal (it is deleted).
menu() {
  load_run "${1:-}"
  local run="$1" d
  check_run "$run"
  d="$(swift_bin axdump)" || die "can't build the AX dumper"
  ours || die "pid $PID isn't the app this run started"
  "$d" --trusted || die "this terminal has no Accessibility grant (System Settings › Privacy & Security › Accessibility); the menu step only reads, but macOS asks for the grant to read at all"
  take_menu_dump "$run" "$d" --menu "$PID"
}

# Runs the dumper ($2...) and puts its output in run dir $1 as menu.jsonl,
# with menu.txt, only once it has passed the checks below: until then it is
# a hidden file that goes whichever way this ends. A subshell, for its traps.
take_menu_dump() (
  run="$1" status=0
  shift
  new="$run/.menu.$$"
  trap 'rm -f "$new"' EXIT
  trap 'exit 130' INT TERM
  rm -f "$run/menu.jsonl" "$run/menu.txt"
  "$@" >"$new" || die "axdump --menu failed on pid $PID"
  ours || die "pid $PID stopped being the app during the dump: no evidence kept"
  own_menus_only "$new"
  no_personal_names "$new"
  mv "$new" "$run/menu.jsonl"
  menu_text "$run/menu.jsonl" >"$run/menu.txt" || status=$?
  cat "$run/menu.txt"
  echo "menu: dump in $run/menu.jsonl"
  exit "$status"
)

# Deletes dump $1 and exits 3: it holds the user's own data ($2 says what
# kind, never the text itself).
private_dump() {
  rm -f "$1"
  warn "deleted the menu dump: $2"
  exit 3
}

# A menu dump holds the app's menus only. The bar's first menu is macOS's
# Apple menu, with the user's recent documents and account name, and the app
# menu's submenu is Services, with the tools this Mac has: axdump never
# reads into either, and a dump that did is deleted, before it is evidence.
own_menus_only() {
  python3 - "$1" <<'PY' || private_dump "$1" "it can't be read, or it goes into the Apple menu or Services, which hold the user's own data"
import json, sys

rows = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8") if l.strip()]
bar = (rows[0].get("menus") or []) if rows else []


def private(path):
    return path[:1] == bar[:1] or (len(path) > 2 and path[:1] == bar[1:2])


sys.exit(1 if bar and any(private(r.get("path") or []) for r in rows[1:]) else 0)
PY
}

# This account's full and short names and this Mac's names, one per line.
# Asked for at run time; never written anywhere.
personal_names() {
  id -F 2>/dev/null || true
  id -un
  scutil --get ComputerName 2>/dev/null || true
  scutil --get LocalHostName 2>/dev/null || true
}

# Prints how many rows of dump $1 hold any of $NAMES (one per line; case
# and the kind of apostrophe don't matter). Exit 1 when some do, 2 when
# there are no names to look for.
rows_with_names() {
  python3 - "$1" <<'PY'
import json, os, sys, unicodedata


def plain(s):
    return unicodedata.normalize("NFKC", s).replace("\u2019", "'").casefold()


def texts(v):
    if isinstance(v, str):
        yield plain(v)
    elif isinstance(v, (list, dict)):
        for x in v if isinstance(v, list) else v.values():
            yield from texts(x)


names = [plain(n.strip()) for n in os.environ["NAMES"].splitlines() if n.strip()]
if not names:
    sys.exit(2)
rows = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8") if l.strip()]
hits = sum(any(n in t for t in texts(r) for n in names) for r in rows)
print(hits)
sys.exit(1 if hits else 0)
PY
}

# Deletes a menu dump with any of personal_names in its text, saying how
# many rows, not what. The names go through the environment: an argument
# shows in ps.
no_personal_names() {
  local names code=0 hits
  names="$(personal_names)" || names=""
  hits="$(NAMES="$names" rows_with_names "$1")" || code=$?
  case "$code" in
    0) ;;
    1) private_dump "$1" "${hits:-some} of its rows hold the account's or this Mac's name" ;;
    *) private_dump "$1" "can't read the names to check it against" ;;
  esac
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
# AX's kAXMenuItemCmdGlyphAttribute values (Carbon's kMenu…Glyph): keys
# with no character of their own.
GLYPHS = {2: "⇥", 4: "⌤", 9: "␣", 10: "⌦", 11: "↩", 23: "⌫", 27: "⎋",
          98: "⇞", 100: "←", 101: "→", 102: "↖", 104: "↑", 105: "↘",
          106: "↓", 107: "⇟"}
GLYPHS.update({111 + i: "F%d" % (i + 1) for i in range(12)})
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
    glyph = it.get("cmd_glyph") or 0
    if glyph and (not key or not key.isprintable() or key.isspace()):
        key = GLYPHS.get(glyph, "glyph#%d" % glyph)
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
print("note: [disabled] is AppKit's last validation; a menu never opened may be stale")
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
  # stop; one still inside launch is stopped by launch's own traps.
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
  local run="$1" out real app bundled="$BUNDLED"
  real="$(real_dir "$run")" || real=""
  if [[ "$STARTING" != 1 ]] && ours; then
    if may_signal "$real"; then
      kill "$PID"
      local deadline=$((SECONDS + 10))
      while ours && ((SECONDS < deadline)); do sleep 0.2; done
      # Asked again: the PID may have gone to another process meanwhile.
      if ours; then kill -9 "$PID"; fi
    else
      warn "not signalling pid $PID: $BIN_STARTED isn't a build this script starts"
    fi
  fi
  # The bundles are whatever .app the run dir holds (not what run.env
  # says), and only in a run dir under the evidence dir. Each step warns
  # and goes on: a half-done stop leaves a registered debug app behind.
  out="$(real_dir "$OUT")" || out=""
  if [[ -n "$out" && -n "$real" && "$real" == "$out"/* ]]; then
    for app in "$real"/*.app; do
      [[ -d "$app" ]] || continue
      bundled=1
      drop_bundle "$app"
    done
  elif [[ "$bundled" == 1 ]]; then
    warn "$run isn't under $OUT: its bundle was left alone"
  fi
  if [[ "$bundled" == 1 ]]; then
    # The app's own check-in registers the bundle even without --register,
    # so Services are always refreshed after it goes.
    "$PBS" -update >/dev/null 2>&1 || warn "pbs -update failed"
    forget_verify_id
    drop_lock "$real"
  fi
  # The throwaway data goes; the evidence (app.log, shots/, run.env) stays.
  rm -rf "$run/data" "$run/config"
  echo "stopped; evidence in $run"
}

# What macOS keeps per bundle ID outside the run dir (preferences, saved
# window state), for the .verify ID only: never the real app's.
forget_verify_id() {
  local id
  id="$(pkg BUNDLE_ID)$VERIFY_SUFFIX"
  (check_bundle_id "$id") 2>/dev/null || return 0
  "$DEFAULTS" delete "$id" >/dev/null 2>&1 || true
  # `defaults delete` empties the domain but leaves its file.
  rm -f "$LIBRARY/Preferences/$id.plist"
  rm -rf "$LIBRARY/Saved Application State/$id.savedState" \
    "$LIBRARY/Caches/$id" "$LIBRARY/WebKit/$id" \
    "$LIBRARY/HTTPStorages/$id" "$LIBRARY/HTTPStorages/$id.binarycookies"
}

# run's interrupt handler: stops the run in run_all_run, if any.
run_all_run=""
run_interrupted() {
  if [[ -n "$run_all_run" ]]; then stop "$run_all_run" >/dev/null 2>&1; fi
  echo "run: interrupted" >&2
  exit 130
}

run_all() {
  local run status=0 code=0
  # Ctrl-C (or a TERM) stops the app and drops its bundle: in launch by its
  # own traps, from then on by this one.
  trap run_interrupted INT TERM
  run_all_run="$(launch "$@")"
  run="$run_all_run"
  # Subshells: a refusal in doctor or shot (die exits) must still reach stop,
  # or the app is left on screen holding the screen lock.
  (doctor "$run") || status=$?
  # A bundled run is for its menus and Info.plist: dump the menu bar too.
  # Without the Accessibility grant that's a note, not a failure.
  if is_bundled_run "$run"; then
    (menu "$run") || code=$?
    ((code == 0)) || warn "no menu dump (see above)"
    # But a dump that held something personal does fail the run.
    ((code != 3)) || status=3
  fi
  (shot "$run") || status=$?
  stop "$run"
  trap - INT TERM
  run_all_run=""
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
  # Resolved (/var is /private/var): make_bundle writes resolved paths.
  dir="$(real_dir "$(mktemp -d)")"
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
    # Read back with PlistBuddy, apart from check_bundle_env.
    local pl="$app/Contents/Info.plist" k v env_ok=1
    for k in BLYGGER_FAKE=1 BLYGGER_NO_UPDATE=1 BLYGGER_NO_ACTIVATE=1 "BLYGGER_DATA_DIR=$dir/data" \
      "BLYGGER_CONFIG=$dir/config/config" "BLYGGER_EXTENSIONS_DIR=$dir/config/extensions"; do
      v="$(/usr/libexec/PlistBuddy -c "Print :LSEnvironment:${k%%=*}" "$pl" 2>/dev/null)" || v="(none)"
      [[ "$v" == "${k#*=}" ]] || { env_ok=0; echo "FAIL: LSEnvironment ${k%%=*} is $v"; }
    done
    if ((env_ok)); then echo "ok: the bundle's LSEnvironment forces fake mode and the run's own dirs"; else
      fails=$((fails + 1))
    fi
    cp "$pl" "$dir/nofake.plist"
    /usr/libexec/PlistBuddy -c "Delete :LSEnvironment:BLYGGER_FAKE" "$dir/nofake.plist"
    said "a bundle whose LSEnvironment has no BLYGGER_FAKE" "BLYGGER_FAKE" check_bundle_env "$dir/nofake.plist" "$dir"
    bundle_refusal_selftest "$app/Contents/MacOS/$(pkg BINARY_NAME)"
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
{"depth":1,"path":["File","Send"],"role":"AXMenuItem","title":"Send","submenu":false,"enabled":true,"cmd_char":"","cmd_glyph":11,"cmd_modifiers":0,"cmd_virtual_key":null,"mark":""}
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
  if grep -qx '  Send  ⌘↩' "$dir/menu.txt"; then echo "ok: menu text shows a glyph key"; else
    echo "FAIL: menu text: no glyph key: $(cat "$dir/menu.txt")"
    fails=$((fails + 1))
  fi
  # The Apple menu is macOS's: its Recent Items name the user's documents and
  # its last items the account. A dump holding any of it is deleted.
  cat >"$dir/apple.jsonl" <<'JSON'
{"meta":true,"menu":true,"pid":1,"menus":["Apple","Burrow"],"items":3,"capped":false,"errors":0,"error_codes":{}}
{"depth":0,"path":["Apple"],"role":"AXMenuBarItem","title":"Apple","submenu":true,"enabled":true}
{"depth":2,"path":["Apple","Recent Items","private.pdf"],"role":"AXMenuItem","title":"private.pdf","submenu":false,"enabled":true}
{"depth":0,"path":["Burrow"],"role":"AXMenuBarItem","title":"Burrow","submenu":true,"enabled":true}
JSON
  said "a menu dump holding the Apple menu's items" "the user's own" own_menus_only "$dir/apple.jsonl"
  if [[ ! -e "$dir/apple.jsonl" ]]; then echo "ok: deleted a menu dump holding the Apple menu's items"; else
    echo "FAIL: kept a menu dump holding the Apple menu's items"
    fails=$((fails + 1))
  fi
  if (own_menus_only "$dir/menu.jsonl") && [[ -s "$dir/menu.jsonl" ]]; then
    echo "ok: kept a menu dump of the app's own menus"
  else
    echo "FAIL: refused a menu dump of the app's own menus"
    fails=$((fails + 1))
  fi
  menu_privacy_selftest
  bundle_safety_selftest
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

# What a menu dump may hold, over canned dumps with invented names: nothing
# from inside the Services submenu, no account or computer name, and no file
# left by a read that failed or was interrupted. Bumps `fails`.
menu_privacy_selftest() {
  local run="$dir/menurun" code
  local head='{"meta":true,"menu":true,"pid":1,"menus":["Apple","Burrow"],"items":3,"capped":false,"errors":0,"error_codes":{}}'
  local bar='{"depth":0,"path":["Burrow"],"role":"AXMenuBarItem","title":"Burrow","submenu":true,"enabled":true}'
  local services='{"depth":1,"path":["Burrow","Services"],"role":"AXMenuItem","title":"Services","submenu":true,"enabled":true}'
  item() { # title: an item of the app menu
    printf '{"depth":1,"path":["Burrow","%s"],"role":"AXMenuItem","title":"%s","submenu":false,"enabled":true}\n' "$1" "$1"
  }
  # The names on this "Mac". Defined in the subshells below, over the real one.
  invented() { printf '%s\n' "Ada Example" "adaex" "Ada’s Test Mac"; }
  check_names() { personal_names() { invented; }; no_personal_names "$1"; }
  take() { # dumper...: a take_menu_dump for a run that is this shell
    personal_names() { invented; }
    PID=$$ BIN_STARTED="$(ps -p $$ -o comm=)" LSTART=""
    take_menu_dump "$run" "$@"
  }
  printf '%s\n' "$head" "$bar" "$services" >"$dir/services.jsonl"
  if (own_menus_only "$dir/services.jsonl") 2>/dev/null && [[ -s "$dir/services.jsonl" ]]; then
    echo "ok: kept a menu dump with the Services submenu's title alone"
  else
    echo "FAIL: refused a menu dump with the Services submenu's title alone"
    fails=$((fails + 1))
  fi
  echo '{"depth":2,"path":["Burrow","Services","Invented Tool"],"role":"AXMenuItem","title":"Invented Tool","submenu":false,"enabled":true}' >>"$dir/services.jsonl"
  said "a menu dump holding the Services submenu's items" "the user's own" own_menus_only "$dir/services.jsonl"
  gone "the Services submenu's items" "$dir/services.jsonl"
  local what title
  while IFS='|' read -r what title; do
    { echo "$head"; echo "$bar"; item "$title"; } >"$dir/name.jsonl"
    said "a menu dump holding $what" "deleted" check_names "$dir/name.jsonl"
    gone "$what" "$dir/name.jsonl"
    if grep -qiE "adaex|example|test mac" "$dir/err"; then
      echo "FAIL: the refusal prints $what"
      fails=$((fails + 1))
    else echo "ok: the refusal doesn't print $what"; fi
  done <<'EOF'
the account's full name|Log Out ADA EXAMPLE…
the account's short name|Open Notes of adaex
the computer's name|Send to Ada's Test Mac
EOF
  said "a menu dump when no name can be read to check it against" "can't read" \
    no_names_known "$dir/menu.jsonl"

  mkdir -p "$run"
  { echo "$head"; echo "$bar"; item "About Burrow"; } >"$dir/fine.jsonl"
  { echo "$head"; echo "$bar"; item "Log Out Ada Example…"; } >"$dir/named.jsonl"
  if (take cat "$dir/fine.jsonl") >/dev/null 2>"$dir/err" && [[ -s "$run/menu.jsonl" && -s "$run/menu.txt" ]]; then
    echo "ok: a clean menu read is kept as evidence"
  else
    echo "FAIL: a clean menu read wasn't kept: $(cat "$dir/err")"
    fails=$((fails + 1))
  fi
  nothing_left() { # what, expected exit, dumper...
    local what="$1" want="$2"
    shift 2
    rm -rf "$run"
    mkdir -p "$run"
    code=0
    (take "$@") >/dev/null 2>"$dir/err" || code=$?
    if ((code == want)) && [[ -z "$(ls -A "$run")" ]]; then echo "ok: $what left no menu dump"; else
      echo "FAIL: $what: exit $code (wanted $want), left: $(ls -A "$run"): $(cat "$dir/err")"
      fails=$((fails + 1))
    fi
  }
  nothing_left "a failed read" 2 sh -c 'cat "$1"; exit 1' sh "$dir/fine.jsonl"
  # shellcheck disable=SC2016 # the dumper's own $PPID: the step reading it
  nothing_left "an interrupted read" 130 sh -c 'cat "$1"; kill -TERM $PPID; sleep 0.2' sh "$dir/fine.jsonl"
  nothing_left "a read holding a name" 3 cat "$dir/named.jsonl"
  rm -rf "$run"
}
no_names_known() { personal_names() { :; }; no_personal_names "$1"; }
gone() { # what, file: a refused dump is deleted
  if [[ ! -e "$2" ]]; then echo "ok: deleted a menu dump holding $1"; else
    echo "FAIL: kept a menu dump holding $1"
    fails=$((fails + 1))
  fi
}

# The app's own refusal, as main wires it, from the built bundle's binary
# ($1) with an environment of our choosing and HOME in the temp dir. Actions
# only, never an app start: if the refusal were gone, +validate-config would
# read a config that isn't there.
bundle_refusal_selftest() {
  local exe="$1" home="$dir/home" code
  mkdir -p "$home/Library/Application Support/$real" "$dir/own"
  refuses_env() { # what, expected stderr text, VAR=value...
    local what="$1" pat="$2"
    shift 2
    code=0
    env -i HOME="$home" "$@" "$exe" +validate-config >/dev/null 2>"$dir/err" </dev/null || code=$?
    if ((code == 2)) && grep -q "verification bundle" "$dir/err" && grep -q -- "$pat" "$dir/err"; then
      echo "ok: the bundle refuses $what"
    else
      echo "FAIL: the bundle with $what: exit $code: $(cat "$dir/err")"
      fails=$((fails + 1))
    fi
  }
  refuses_env "an empty environment" "BLYGGER_FAKE"
  refuses_env "an empty BLYGGER_DATA_DIR" "BLYGGER_DATA_DIR" \
    BLYGGER_FAKE=1 BLYGGER_DATA_DIR= BLYGGER_CONFIG="$dir/own/config"
  refuses_env "the default data dir by name" "BLYGGER_DATA_DIR" \
    BLYGGER_FAKE=1 BLYGGER_DATA_DIR="$home/Library/Application Support/$real" BLYGGER_CONFIG="$dir/own/config"
  refuses_env "an empty BLYGGER_CONFIG" "BLYGGER_CONFIG" \
    BLYGGER_FAKE=1 BLYGGER_DATA_DIR="$dir/own" BLYGGER_CONFIG=
  : >"$dir/own/config"
  code=0
  env -i HOME="$home" BLYGGER_FAKE=1 BLYGGER_DATA_DIR="$dir/own" BLYGGER_CONFIG="$dir/own/config" \
    "$exe" +validate-config >/dev/null 2>"$dir/err" </dev/null || code=$?
  if ((code == 0)); then echo "ok: the bundle runs with fake mode, its own data dir and config"; else
    echo "FAIL: the bundle with its own dirs: exit $code: $(cat "$dir/err")"
    fails=$((fails + 1))
  fi
  # A bundled extension is this binary run as `+ext <name>` with every
  # BLYGGER_* gone (blyg-ext's scrubbed_env). End of input ends it.
  local ext exts bad=""
  exts="$("$BIN" +ext 2>&1 | sed -n 's/^bundled: //p' | tr -d ,)" || true
  for ext in $exts; do
    env -i HOME="$home" PATH=/usr/bin:/bin "$exe" +ext "$ext" >/dev/null 2>"$dir/err" </dev/null ||
      bad="$bad $ext: $(cat "$dir/err")"
  done
  if [[ -n "$exts" && -z "$bad" ]]; then echo "ok: the bundle serves its extensions in their scrubbed environment"; else
    echo "FAIL: the bundle's extensions (${exts:-none listed}):$bad"
    fails=$((fails + 1))
  fi
}

# The bundle steps that would register, unregister or delete for real, each
# in a subshell with its own evidence dir and the system tools swapped for
# `true`: the stale-bundle sweep and the live-run refusal, stop finding a
# bundle run.env doesn't name, forgetting the .verify ID's files, the
# BUNDLED test, resolved run dirs, and sed escaping. Uses bundle_selftest's
# `said` and `dir`, and bumps `fails`.
bundle_safety_selftest() {
  local out="$dir/out" dead real
  real="$(pkg BUNDLE_ID)"
  mkdir -p "$out"
  true &
  dead=$!
  wait "$dead" || true
  # run_dir <name> <pid> <bin started> [extra run.env lines]: a run dir in $out
  run_dir() {
    mkdir -p "$out/$1/Burrow Verify.app/Contents/MacOS" "$out/$1/data"
    printf 'PID=%s\nBIN_STARTED=%q\nSCENE=tb-main\n%s' "$2" "$3" "${4:-}" >"$out/$1/run.env"
  }
  local me
  me="$(ps -p $$ -o comm=)"
  run_dir live $$ "$me" $'BUNDLED=1\n'
  run_dir dead "$dead" "$BIN" $'BUNDLED=1\n'
  (
    OUT="$out" LSREGISTER=true PBS=true DEFAULTS=true LIBRARY="$dir/lib"
    sweep_bundles
  ) >/dev/null 2>&1 || true
  if [[ ! -e "$out/dead/Burrow Verify.app" ]]; then echo "ok: swept a dead run's bundle"; else
    echo "FAIL: a dead run's bundle is still there"
    fails=$((fails + 1))
  fi
  if [[ -d "$out/live/Burrow Verify.app" ]]; then echo "ok: kept a live run's bundle while sweeping"; else
    echo "FAIL: swept a live run's bundle"
    fails=$((fails + 1))
  fi
  in_out() { OUT="$out" LSREGISTER=true PBS=true DEFAULTS=true LIBRARY="$dir/lib" "$@"; }
  said "launch --bundle beside a live bundled run" "is a live bundled run" in_out launch --bundle tb-main
  rm -rf "$out/live"

  # stop: the run.env names no bundle, the run dir holds one.
  run_dir quiet "$dead" "$BIN" "BUNDLE=''"$'\n'
  (in_out stop "$out/quiet") >/dev/null 2>&1 || true
  if [[ ! -e "$out/quiet/Burrow Verify.app" && ! -e "$out/quiet/data" ]]; then
    echo "ok: stop cleaned a bundle its run.env doesn't name"
  else
    echo "FAIL: stop left $(ls "$out/quiet")"
    fails=$((fails + 1))
  fi
  if is_bundled_run "$out/quiet"; then
    echo "FAIL: BUNDLE='' read as a bundled run"
    fails=$((fails + 1))
  else echo "ok: a run.env with an empty BUNDLE isn't a bundled run"; fi

  # forget_verify_id: the .verify ID's files go, the real ID's stay.
  local lib="$dir/lib" id="$real$VERIFY_SUFFIX"
  mkdir -p "$lib/Caches/$id" "$lib/WebKit/$id" "$lib/HTTPStorages/$id" \
    "$lib/Saved Application State/$id.savedState" "$lib/Caches/$real" "$lib/WebKit/$real"
  mkdir -p "$lib/Preferences"
  : >"$lib/Preferences/$id.plist"
  : >"$lib/Preferences/$real.plist"
  (in_out forget_verify_id) >/dev/null 2>&1 || true
  if [[ ! -e "$lib/Preferences/$id.plist" && -e "$lib/Preferences/$real.plist" ]]; then
    echo "ok: stop dropped the .verify id's preferences file and kept the real one"
  else
    echo "FAIL: stop left the .verify id's preferences file, or took the real one"
    fails=$((fails + 1))
  fi
  if [[ ! -e "$lib/Caches/$id" && ! -e "$lib/WebKit/$id" && ! -e "$lib/HTTPStorages/$id" &&
    ! -e "$lib/Saved Application State/$id.savedState" && -d "$lib/Caches/$real" && -d "$lib/WebKit/$real" ]]; then
    echo "ok: forgot the .verify ID's files and kept the real ID's"
  else
    echo "FAIL: forget_verify_id: $(find "$lib" -mindepth 2 -maxdepth 2)"
    fails=$((fails + 1))
  fi

  # check_run on a relative run dir with a trailing slash.
  run_dir rel "$dead" "$out/rel/Burrow Verify.app/Contents/MacOS/blygger" \
    "SOURCE_BIN=$(printf %q "$BIN")"$'\n'"BUNDLED=1"$'\n'"VERIFY_ID=$id"$'\n'
  if (cd "$out" && OUT="$out" && load_run "rel/" && check_run "rel/") >/dev/null 2>"$dir/err"; then
    echo "ok: check_run took a relative bundled run dir with a trailing slash"
  else
    echo "FAIL: check_run refused a relative run dir: $(cat "$dir/err")"
    fails=$((fails + 1))
  fi
  run_dir inapp "$dead" "$dir/X.app/Contents/debug/blygger"
  said "ax on a run whose binary is inside an app bundle" "debug builds only" in_out ax "$out/inapp"

  # A bundle made in a relative dir, and doctor's check of it through a
  # relative run dir with a trailing slash.
  mkdir -p "$out/envrun"
  local app2 v2
  if app2="$(cd "$out" && make_bundle envrun 2>"$dir/err")"; then
    v2="$(/usr/libexec/PlistBuddy -c "Print :LSEnvironment:BLYGGER_DATA_DIR" "$app2/Contents/Info.plist")"
    if [[ "$v2" == /*/envrun/data ]]; then echo "ok: a bundle made in a relative dir holds absolute paths"; else
      echo "FAIL: a relative-dir bundle's BLYGGER_DATA_DIR is $v2"
      fails=$((fails + 1))
    fi
    printf 'PID=%s\nBIN_STARTED=%q\nBUNDLED=1\n' "$dead" "$app2/Contents/MacOS/$(pkg BINARY_NAME)" >"$out/envrun/run.env"
    if (cd "$out" && load_run envrun/ && bundle_env_ok envrun/) >/dev/null 2>"$dir/err"; then
      echo "ok: doctor's bundle check took a relative run dir with a trailing slash"
    else
      echo "FAIL: doctor's bundle check: $(cat "$dir/err")"
      fails=$((fails + 1))
    fi
  else
    echo "FAIL: couldn't build a bundle in a relative dir: $(cat "$dir/err")"
    fails=$((fails + 1))
  fi
  rm -rf "$out/envrun"

  # A starting bundled run (its marker, no bundle yet) is live to a sweep.
  mkdir -p "$out/starting"
  write_marker "$out/starting"
  if (in_out sweep_bundles) >/dev/null 2>"$dir/err" || ! grep -q "is a live bundled run" "$dir/err"; then
    echo "FAIL: a starting run's marker wasn't live: $(cat "$dir/err")"
    fails=$((fails + 1))
  else echo "ok: a starting bundled run reads as live before its bundle exists"; fi
  rm -rf "$out/starting"

  pid_selftest
  launch_failure_selftest
  lock_selftest
  shot_selftest

  # The Info.plist kept as evidence names no home folder (a run dir is often
  # under one, and evidence gets shared).
  printf '<string>%s/work/data</string>\n' "$dir" >"$dir/kept.plist"
  (HOME="$dir" redact_home "$dir/kept.plist") 2>"$dir/err" || true
  if [[ "$(cat "$dir/kept.plist")" == "<string>~/work/data</string>" ]]; then
    echo "ok: the kept Info.plist says ~ for the home folder"
  else
    echo "FAIL: the kept Info.plist: $(cat "$dir/kept.plist") $(cat "$dir/err")"
    fails=$((fails + 1))
  fi

  local esc
  esc="$(printf 'X\n' | sed "s/X/$(sed_escape 'a/b&c\d')/")"
  if [[ "$esc" == 'a/b&c\d' ]]; then echo "ok: sed replacements keep / & and \ literal"; else
    echo "FAIL: sed_escape gave $esc"
    fails=$((fails + 1))
  fi
}

# stop signals the app it started and nothing else. The process standing in
# for an unrelated one is a shell started here. Uses bundle_safety_selftest's
# run_dir, in_out and out.
pid_selftest() {
  local other comm
  bash -c 'while :; do sleep 1; done' &
  other=$!
  sleep 0.2 # past its fork: ps then names bash
  comm="$(ps -p "$other" -o comm=)"
  survives() { # what, run name
    (in_out stop "$out/$2") >/dev/null 2>&1 || true
    if kill -0 "$other" 2>/dev/null; then echo "ok: stop left $1 running"; else
      echo "FAIL: stop killed $1"
      fails=$((fails + 1))
      bash -c 'while :; do sleep 1; done' &
      other=$!
      sleep 0.2
    fi
  }
  run_dir marked "$other" "$comm" $'BUNDLED=1\nSTARTING=1\n'
  survives "the shell of a run that never started its app" marked
  run_dir shell "$other" "$comm"
  survives "a shell that run.env calls the app" shell
  # Same PID, same name, another start: a recycled PID.
  run_dir recycled "$other" "$comm" "LSTART='Thu Jan  1 00:00:00 1970'"$'\n'
  if (load_run "$out/recycled" && ours) 2>/dev/null; then
    echo "FAIL: a process that started at another time is the run's"
    fails=$((fails + 1))
  else echo "ok: a PID with another start time isn't the run's"; fi
  mkdir -p "$out/mark"
  write_marker "$out/mark"
  if grep -q '^LSTART=.*[0-9]' "$out/mark/run.env" && (load_run "$out/mark" && ours) 2>/dev/null; then
    echo "ok: a run records when its process started"
  else
    echo "FAIL: run.env has no start time: $(cat "$out/mark/run.env")"
    fails=$((fails + 1))
  fi
  kill "$other" 2>/dev/null || true
  wait "$other" 2>/dev/null || true
  rm -rf "$out/marked" "$out/shell" "$out/recycled" "$out/mark"
}

# A bundled launch that fails or is interrupted cleans up after itself: no
# marker, no bundle, no app. No Burrow starts here: the "app" is a few lines
# of C that say the scene is ready and sleep (macOS kills a copied /bin tool).
launch_failure_selftest() {
  local lout="$dir/launches" fake="$dir/fakeapp"
  mkdir -p "$lout"
  cat >"$fake.c" <<'EOF'
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
int main(void) {
  FILE *f = fopen(getenv("FAKE_PID"), "w");
  fprintf(f, "%d\n", getpid());
  fclose(f);
  puts("blygger: demo tb-main ready");
  fflush(stdout);
  sleep(60);
}
EOF
  if ! cc -o "$fake" "$fake.c" 2>"$dir/err"; then
    echo "FAIL: can't build the stand-in app: $(cat "$dir/err")"
    fails=$((fails + 1))
    return 0
  fi
  stub() { # the launch under test, off the real system and screen
    OUT="$lout" LSREGISTER=true PBS=true DEFAULTS=true LIBRARY="$dir/lib" VERIFY_LOCK="$dir/lock" HOLD=0 WAIT=10
    check_unlocked() { :; }
    winid_bin() { echo echo; }
  }
  fake_bundle() {
    make_bundle() {
      local a="$1/Burrow Verify.app"
      mkdir -p "$a/Contents/MacOS"
      cp "$fake" "$a/Contents/MacOS/blygger"
      : >"$a/Contents/Info.plist"
      echo "$a"
    }
  }
  no_bundle() { stub; make_bundle() { die "no bundle"; }; launch --bundle tb-main; }
  early_int() {
    stub
    BURROW_VERIFY_CONFIG=x
    # shellcheck disable=SC2016 # sh's own $PPID
    check_config() { sh -c 'kill -TERM $PPID'; command sleep 0.2; }
    launch --bundle tb-main
  }
  no_lister() { stub; fake_bundle; winid_bin() { return 1; }; launch --bundle tb-main "FAKE_PID=$dir/fake.pid"; }
  late_int() {
    stub
    fake_bundle
    # The first wait once the app is up is where the signal lands.
    sleep() {
      if [[ -s "$dir/fake.pid" && ! -e "$dir/hit" ]]; then
        : >"$dir/hit"
        # shellcheck disable=SC2016
        sh -c 'kill -TERM $PPID'
      fi
      command sleep 0.2
    }
    launch --bundle tb-main "FAKE_PID=$dir/fake.pid"
  }
  cleaned() { # what, whether a fake app must have run, command
    local what="$1" app="$2" pid="" left
    rm -rf "$lout" "$dir/fake.pid" "$dir/hit" "$dir/lock"
    mkdir -p "$lout"
    if ("$3") >/dev/null 2>"$dir/err" </dev/null; then
      echo "FAIL: $what: launch succeeded"
      fails=$((fails + 1))
    fi
    [[ ! -s "$dir/fake.pid" ]] || pid="$(cat "$dir/fake.pid")"
    left="$(find "$lout" -name '*.app' -o -name data)$(grep -ls '^STARTING=1' "$lout"/*/run.env || true)"
    [[ ! -L "$dir/lock" ]] || left="$left lock"
    if [[ -n "$pid" ]] && kill -0 "$pid" 2>/dev/null; then
      left="$left its app"
      kill "$pid"
    fi
    if [[ "$app" == app && -z "$pid" ]]; then left="$left (its app never ran)"; fi
    if [[ -z "$left" ]]; then echo "ok: $what left nothing behind"; else
      echo "FAIL: $what left: $left: $(cat "$dir/err")"
      fails=$((fails + 1))
    fi
  }
  cleaned "a launch whose bundle wouldn't build" none no_bundle
  cleaned "a launch interrupted before its app started" none early_int
  cleaned "a launch with no window lister" app no_lister
  cleaned "a launch interrupted after its app started" app late_int
  rm -rf "$lout"
}

# A shot is of every window the app owns, and only those. A scene that opens
# Settings (a window of its own since 0.36.0) ends with two: Settings, and
# the main window behind it; the shot has both. No screen is read here: the
# lister and screencapture are stand-ins.
shot_selftest() {
  local run="$dir/shotrun"
  mkdir -p "$run/shots"
  printf 'PID=%s\nBIN_STARTED=x\nSCENE=settings\n' "$$" >"$run/run.env"
  printf '#!/bin/sh\necho 101\necho 202\n' >"$dir/lister"
  chmod +x "$dir/lister"
  : >"$dir/captured"
  (
    ours() { :; }
    check_unlocked() { :; }
    check_not_blank() { :; }
    winid_bin() { echo "$dir/lister"; }
    screencapture() { # -x -o -l <id> <png>
      echo "$4" >>"$dir/captured"
      : >"$5"
    }
    shot "$run"
  ) >/dev/null 2>"$dir/err" || true
  if [[ "$(tr '\n' ' ' <"$dir/captured")" == "101 202 " && -f "$run/shots/settings-101.png" &&
    -f "$run/shots/settings-202.png" ]]; then
    echo "ok: a shot is of each window the app owns (Settings and the main window), and no other"
  else
    echo "FAIL: the shot captured windows '$(tr '\n' ' ' <"$dir/captured")', not 101 and 202: $(cat "$dir/err")"
    fails=$((fails + 1))
  fi
  rm -rf "$run" "$dir/lister" "$dir/captured"
}

# One bundled run per .verify ID on this Mac, whichever evidence dir it uses.
lock_selftest() {
  local far="$dir/far" dead
  true &
  dead=$!
  wait "$dead" || true
  mkdir -p "$out/mine" "$far/live" "$far/gone"
  write_marker "$far/live"
  write_marker "$out/mine"
  printf 'PID=%s\nBIN_STARTED=%q\nBUNDLED=1\n' "$dead" "$BIN" >"$far/gone/run.env"
  locked() { VERIFY_LOCK="$dir/lock" in_out "$@"; }
  ln -sfn "$far/live" "$dir/lock"
  said "a bundled launch beside a live one in another evidence dir" "is a live bundled run" locked take_lock "$out/mine"
  ln -sfn "$far/gone" "$dir/lock"
  if (locked take_lock "$out/mine") 2>"$dir/err" && [[ "$(readlink "$dir/lock")" == "$out/mine" ]]; then
    echo "ok: took over a dead run's lock"
  else
    echo "FAIL: a dead run's lock held: $(cat "$dir/err")"
    fails=$((fails + 1))
  fi
  (locked drop_lock "$far/live") 2>/dev/null || true
  if [[ -L "$dir/lock" ]]; then echo "ok: a run leaves another run's lock alone"; else
    echo "FAIL: a run dropped another run's lock"
    fails=$((fails + 1))
  fi
  (locked stop "$out/mine") >/dev/null 2>&1 || true
  if [[ ! -L "$dir/lock" ]]; then echo "ok: stop dropped its run's lock"; else
    echo "FAIL: stop left its run's lock"
    fails=$((fails + 1))
  fi
  rm -rf "$far" "$out/mine" "$dir/lock"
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
  # AccessKit puts a ListBoxOption's label in AXValue (static text), and
  # VoiceOver reads it there; a button's value is its state, not its name.
  { meta 1; win 0; buttons 0; el 0 3 0.0.5.0 AXStaticText "" posts.row-1 "" true ',"value_text":"A post title"'; } | dump
  ax_case "passed a pressable static text named by its value" 0
  { meta 1; win 0; buttons 0; el 0 3 0.0.5.0 AXStaticText "" posts.row-1 "" true ',"value_text":""'; } | dump
  ax_case "failed a pressable static text with no value text" 1 "0.0.5.0 AXStaticText press=yes"
  { meta 1; win 0; buttons 0; el 0 2 0.0.6 AXButton "" "" "" true ',"value_text":"1"'; } | dump
  ax_case "didn't take a button's value as its name" 1 "0.0.6 AXButton press=yes"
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
  # The pointer law: "hit" is what AX finds at the element's own centre.
  hit() { printf ',"hit":{"path":%s,"window":%s,"web":%s,"role":"%s","identifier":"","holds":%s}' "$@"; }
  local tab=(el 0 2 0.0.50 AXRadioButton "" view.posts Posts true)
  { meta 1 ',"hits":1'; win 0; buttons 0; "${tab[@]}" "$(hit '"0"' true false AXWindow true)"; } | dump
  ax_case "failed a tab the pointer finds only the window at" 1 "view.posts, AX finds the window (AXWindow)"
  { meta 1 ',"hits":1'; win 0; buttons 0; "${tab[@]}" "$(hit '"0.0"' false false AXGroup true)"; } | dump
  ax_case "failed a tab the pointer finds only its container at" 1 "view.posts, AX finds its container 0.0"
  { meta 1 ',"hits":1'; win 0; buttons 0; "${tab[@]}" ',"hit":{"error":-25208}'; } | dump
  ax_case "failed a tab the pointer finds nothing at" 1 "view.posts, AX finds nothing (AX error -25208)"
  { meta 1 ',"hits":1'; win 0; buttons 0; "${tab[@]}" "$(hit '"0.0.51"' false false AXButton false)"; } | dump
  ax_case "failed a tab the pointer finds a button elsewhere at" 1 "view.posts, AX finds AXButton 0.0.51"
  {
    meta 1 ',"hits":5'; win 0; buttons 0; echo "$close"
    "${tab[@]}" "$(hit '"0.0.50"' false false AXRadioButton true)"
    el 0 2 0.0.60 AXGroup "" reading.body Reading false "$(hit '"0.0.60.1"' false false AXList true)"
    el 0 2 0.0.61 AXGroup "" reading.post-pane Post false "$(hit null false true AXStaticText true)"
    el 0 2 0.0.62 AXStaticText "" sources.sub-x "" false "$(hit '"0.0.63"' false false AXTextArea true)"
    el 0 2 0.9.0 AXGroup "" "" "" false "$(hit '"0.9"' false false AXButton true)"
  } | dump
  ax_case "passed itself, inside, a web view, one drawn over, and a title-bar button" 0 "pointer: of 5 centre(s): itself or inside 2"
  { meta 1 ',"hits":0'; win 0; buttons 0; } | dump
  ax_case "called a dump with nothing hit-tested inconclusive" 2 "INCONCLUSIVE: the header says 0"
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
