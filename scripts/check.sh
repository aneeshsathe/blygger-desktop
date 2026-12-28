#!/usr/bin/env bash
# The checks every commit must pass: the same commands CI runs, in one place.
# CI calls this script step by step, so a check added here runs in CI too.
#
#   scripts/check.sh --fix        the gate before a commit: format the code,
#                                 then fmt, extensions, ci-skip, clippy,
#                                 clippy-release, test and wording, and web-oracles when
#                                 node and npm are installed (what CI's PR
#                                 jobs run, bar docs and deny)
#   scripts/check.sh              the same, failing on unformatted code
#   scripts/check.sh STEP...      only those steps, in that order
#   scripts/check.sh all          every step, docs and deny included
#
# Steps:
#   fmt         cargo fmt --check (with --fix, formats first)
#   clippy      clippy on every crate and target, warnings are errors
#   clippy-release
#               the same in the release profile, which is how the timing
#               step builds the tests: debug_assertions is off there, so a
#               test helper only cfg(debug_assertions) tests use is dead
#               code, a warning nobody saw in the non-blocking timing job
#               (0.36.0 shipped eleven, and #173 broke that build unseen).
#               A check, not a build: no code is generated, so it costs a
#               fraction of the timing job's release build. CI runs it on
#               every pull request, in its own job.
#   test        the workspace's tests
#   wording     the blyg-app tests Windows never runs, with UI text spelled as
#               Windows shows it (Ctrl+B, not ⌘B), so a test expecting Mac
#               glyphs fails on a Mac too (skills/burrow-cross-platform,
#               "Testing wording"). Those tests only: one that runs on both
#               platforms already gets Windows' wording from the windows job,
#               which runs the same cargo test natively, beside the macOS job
#               and minutes earlier — so the whole suite again was the check
#               job's 220s twice over, to cover 30 tests. The filters name
#               what Windows doesn't compile (the updater's tests, which drive
#               ditto and codesign; keymap::mac_only; the macOS spellchecker;
#               the hit-test method's; the real fonts'; the verification
#               script; Scan Text's real Vision helper), and
#               crates/blyg-core/tests/it/wording_scan.rs fails when such a
#               test isn't named here, or a filter names none of them.
#               Skipped by default on Windows, where it is the normal spelling.
#   extensions  format check of extensions/community.toml (no network)
#   ci-skip     no code reads a path CI may skip (scripts/ci-skip.py check)
#   web-oracles the web app's JavaScript oracles (crates/blyg-web/oracles,
#               every *.oracle.mjs; how to add one: its README.md), on
#               @tanstack/oracles with the versions crates/blyg-web's
#               package-lock.json pins. Installs them (npm ci) when
#               node_modules is missing or older than the lockfile. Each run
#               is the fixed seeds plus one random seed; a failure prints the
#               line that replays it. Needs node and npm: the default run
#               leaves it out without them, and says so.
#   docs        the docs site with the pinned mdBook (scripts/build-site.sh)
#   deny        cargo deny --locked check (deny.toml): advisories, licences,
#               bans, sources; needs cargo-deny (`cargo install cargo-deny
#               --locked`). Its halves: deny-policy (bans, licences, sources:
#               what this tree says) and deny-advisories (RustSec: what the
#               world found since), which CI runs on separate conditions.
#   timing      the wall-clock timing reports, in a release build (what the
#               budgets mean): every test named timing_… and
#               ignored with "timing: run by the CI timing job" (budgets go
#               through blyg_core::wait::Budget). They measure the machine as
#               much as the code, so CI's timing job runs them without
#               blocking a merge, and neither the default run nor `all` does.
#               --no-fail-fast: one overrun still lets every report run.
#               --show-output: a passing report's figures are printed too,
#               the data its budget is calibrated from (wait::Budget).
#               --test-threads=1: one report at a time. A test binary holds
#               several (four in blyg-core's perf target, six in blyg-app),
#               and libtest would run them on every core at once, so each
#               would time the others: that is what made the figures spread
#               2.4x to 5.6x between runs and move together
#               (crates/blyg-core/tests/it/timing_scan.rs holds the rule).
#
# docs and deny aren't in the default run: docs downloads mdBook on first use
# and checks only site/; deny needs a tool most machines lack and fetches the
# RustSec advisory database. CI runs both, in their own jobs. Run
# `scripts/check.sh docs` when you change site/, and `deny` when you change
# dependencies.
#
# On Windows, run it from Git Bash (`bash scripts/check.sh`); CI does the same.
# The Python steps use python3, or python where python3 doesn't run (as on
# a Windows machine with only the python.org installer).
# Cargo runs with --locked, so a stale Cargo.lock fails here as it does in CI.
set -euo pipefail
cd "$(dirname "$0")/.."

fix=0
steps=()
for arg in "$@"; do
  case "$arg" in
    --fix) fix=1 ;;
    -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    all) steps+=(fmt extensions ci-skip clippy clippy-release test wording web-oracles docs deny) ;;
    fmt|clippy|clippy-release|test|wording|extensions|ci-skip|web-oracles|docs|deny|deny-policy|deny-advisories|timing) steps+=("$arg") ;;
    *) echo "check.sh: unknown step '$arg' (try --help)" >&2; exit 2 ;;
  esac
done
if [ ${#steps[@]} -eq 0 ]; then
  steps=(fmt extensions ci-skip clippy clippy-release test)
  case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) ;;
    *) steps+=(wording) ;;
  esac
  if command -v node >/dev/null 2>&1 && command -v npm >/dev/null 2>&1; then
    steps+=(web-oracles)
  else
    echo "check.sh: no node/npm here, so the web oracles don't run (CI runs them)" >&2
  fi
fi

if python3 -c '' >/dev/null 2>&1; then PY=python3; else PY=python; fi

run() {
  echo "==> $*" >&2
  "$@"
}

WEB=crates/blyg-web
web_oracles() {
  if [ ! -f "$WEB/node_modules/.package-lock.json" ] || [ "$WEB/package-lock.json" -nt "$WEB/node_modules/.package-lock.json" ]; then
    run npm --prefix "$WEB" ci --ignore-scripts --no-audit --no-fund
  fi
  run npm --prefix "$WEB" run --silent oracles
}

for step in "${steps[@]}"; do
  case "$step" in
    fmt)
      if [ "$fix" = 1 ]; then run cargo fmt --all; fi
      run cargo fmt --all -- --check ;;
    clippy) run cargo clippy --workspace --all-targets --locked -- -D warnings ;;
    clippy-release) run cargo clippy --workspace --all-targets --locked --release -- -D warnings ;;
    test) run cargo test --workspace --locked ;;
    wording) run env BLYGGER_TEST_SPELLING=windows cargo test -p blyg-app --locked -- \
      update::tests:: composer::spell_mac:: keymap::mac_only:: the_verify_script_ \
      platform::hit_test_tests:: real_fonts_tests:: \
      window_menu_tests::the_capture_panel_keeps_the_window_keys \
      window_menu_tests::a_dock_command_reopens_the_main_window_and_runs \
      menu_commands::cmd_period_cancels_a_sheet ocr::tests::vision:: ;;
    extensions) run "$PY" scripts/community-extensions.py check ;;
    ci-skip) run "$PY" scripts/ci-skip.py check ;;
    web-oracles) web_oracles ;;
    docs) run scripts/build-site.sh ;;
    deny) run cargo deny --locked check ;;
    deny-policy) run cargo deny --locked check bans licenses sources ;;
    deny-advisories) run cargo deny --locked check advisories ;;
    timing) run cargo test --workspace --locked --release --no-fail-fast -- --ignored --show-output --test-threads=1 timing_ ;;
  esac
done
echo "check.sh: passed (${steps[*]})" >&2
