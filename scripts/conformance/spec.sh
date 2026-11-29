# The blygger-spec commit Burrow's conformance scripts run against, and how
# they get it. Sourced by scripts/reader-conformance.sh,
# scripts/schemas-conformance.sh and scripts/feeds-conformance.sh
# (docs/CONFORMANCE.md).
#
# Commit f74e484 is upstream main (2026-11-28): the conformance toolkit at
# protocol 0.4's twenty-fifth revision and studio 0.75.0. Against f5817bd (the
# pin for the 0.71.0 render re-sync) the reader suite's 112 fixtures and the
# feeds suite are byte-identical, and so are schemas' grammar corpus, harness
# and studio adapter; schemas gained §16.16's `generationSource` shape, which
# Burrow's adapter does not reach.
# Render target: blygger-studio v0.75.0 (Burrow 0.29.2, docs/RENDER.md).
SPEC_REPO=https://github.com/blygger/blygger-spec
SPEC_COMMIT=f74e48417fd1fcfd3bc597056cf8eb8f9580968a # upstream main

# spec_checkout <scratch dir>: prints the path of a blygger-spec checkout at
# SPEC_COMMIT: $BLYG_SPEC_DIR when set, else a shallow fetch into the
# scratch dir (nothing is written to this repo or to an existing checkout).
spec_checkout() {
  if [ -n "${BLYG_SPEC_DIR:-}" ]; then
    printf '%s\n' "$BLYG_SPEC_DIR"
    return
  fi
  local spec="$1/blygger-spec"
  git init -q "$spec"
  git -C "$spec" fetch -q --depth 1 "$SPEC_REPO" "$SPEC_COMMIT"
  git -C "$spec" -c advice.detachedHead=false checkout -q FETCH_HEAD
  printf '%s\n' "$spec"
}

# conformance_bin <root> <node>: prints the path of the blyg-conformance
# adapter binary: $BLYG_CONFORMANCE_BIN when set, else built.
conformance_bin() {
  if [ -n "${BLYG_CONFORMANCE_BIN:-}" ]; then
    printf '%s\n' "$BLYG_CONFORMANCE_BIN"
    return
  fi
  (cd "$1" && cargo build -q -p blyg-app --example blyg-conformance >&2)
  local target
  target="$(cd "$1" && cargo metadata --format-version 1 --no-deps |
    "$2" -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>console.log(JSON.parse(s).target_directory))')"
  printf '%s\n' "$target/debug/examples/blyg-conformance"
}
