# Conformance: Burrow against the blygger-spec suites

Burrow builds on the Blygger spec. It may add things the spec doesn't cover,
but it must not contradict the spec. The spec's conformance toolkit
(`conformance/` in blygger-spec) is how that is checked. This page lists
which suites apply to a client, how Burrow runs each one, and what the
latest run found.

## Pin

| | |
|---|---|
| Spec commit | `f74e48417fd1fcfd3bc597056cf8eb8f9580968a`, upstream `main` of `https://github.com/blygger/blygger-spec` (2026-11-28) |
| What it holds | protocol 0.4, twenty-fifth revision; the conformance toolkit at that revision and studio 0.75.0 |
| Studio | blygger-studio v0.75.0 (`3e018c4`, contract 7.3.0) is the toolkit's reference run, and Burrow's renderer is synced to it (`docs/RENDER.md`) |
| Burrow | 0.29.2 |

The pin is `SPEC_COMMIT` in `scripts/conformance/spec.sh`, which every
script below reads. It moved from `f5817bd` (2026-11-23, the pin since the
0.71.0 render re-sync) with the 0.75.0 render re-sync. Between the two the
reader suite's **112 fixtures did not move at all** — only its `README.md`,
its studio adapter and its committed `out/` changed — and `feeds/` is
byte-identical, as are `schemas/`'s grammar corpus, harness and studio
adapter. So this run measures Burrow, not fixture drift. What did change in
`schemas/` is `defs.schema.json`'s new `generationSource` (the `{id,
version, origin?}` / `{url, cited?}` `oneOf` of §16.16, decision #117) and
two semantic rules over it, which Burrow's adapter does not reach: it runs
`grammar()` only.

Clause ids: `P-16.16-01` is retired and `P-16.16-02` carries the §16.16
rule (#119), with `clauses/overrides.json`'s `clause_successors` mapping the
old id. Burrow cites exactly one clause id in its docs, `C-10.2-04` below,
which is live and unchanged at this pin.

## Results (Burrow 0.29.2)

| Suite | What it checks | Burrow | Before this run |
|---|---|---|---|
| `reader/` | `content_md` → `content_html`, `transclusions[]`, `generated[]` (112 fixtures) | **112 / 0 / 0** pass / warn / fail at `f74e484`. 77 pass outright; 35 pass what Burrow reports and are marked "unreported" (Burrow sends no `links[]`) | 112 / 0 / 0 at `f5817bd` (Burrow 0.28.0, the 0.71.0 re-sync): same 77 + 35 split |
| `schemas/` grammar | the §10.1 bracket grammar (28 cases), through Burrow's publish preview | **28 / 0 / 0** (studio 0.75.0: 28 / 0 / 0) | 28 / 0 / 0 at `f5817bd` (studio 0.69.0) |
| `feeds/` | the pace-layered order (RFC-3, 9 histories) | **9 / 0 / 0** (`pace_layered_order` and `reader_positions`) | 9 / 0 / 0; the fixtures are byte-identical at both pins |

The whole `schemas/` run, both adapters together and `--offline`, is **189
checks: 186 pass, 3 warn, 0 fail**. The spec's own committed run at this
pin is 253 checks (248 pass, 4 warn, 1 info, 0 fail); the difference is
exactly the 64 checks of its live snapshot of a real blyg
(`samples/live-venkateshrao`), which `scripts/schemas-conformance.sh`
skips with `--offline` — 253 − 64 = 189, 4 − 1 = 3 warns, 1 − 1 = 0 info.
All three remaining warns are the studio's own, on its own samples: an
`impyrt` entry with no `at` (§5.7 RECOMMENDS one, and the `impyrt` marker
has no slot for it), a `forked_from.cited.url` naming a version document
rather than a page, and an attachment `content_html` does not reference.
None is Burrow's.

Not run, because they don't apply to a client:

- `schemas/` `samples()`, `roundtrip()` and `staticFields()`. Burrow
  publishes through the studio API, so the documents it publishes are the
  studio's, and the studio's column covers them. Burrow imports and stores
  no item documents itself: the studio imports them, and Burrow reads the
  owner API. The owner API is checked separately, against the studio's
  contract (`crates/blyg-core/tests/fixtures/README.md`).
- `clauses/`, `live/`, `alloy/`, `model/`: the clause register and checks
  that span the whole network, for spec work.

## Deviations

There are none open: every case passes at the pin. Nothing was fixed in the
0.75.0 re-run, because nothing failed: no reader fixture nests a `[TK]`
scope and none names a private item, and no grammar case does either, so
the three behaviours the re-sync changed are reached by no fixture in
either suite. They are covered by
`crates/blyg-render/tests/it/resync_0_75.rs` and by the parity corpus
instead. Fixed in the run before this one (at `f5817bd`):

| Case | Decision | What changed |
|---|---|---|
| `closure-contains-self` (reader, §10.2, C-10.2-04) | Burrow bug, fixed | The preview didn't refuse a quote of one of your own threads that quotes back to the post being published. The studio refuses that publish. `StoreResolver::publishing` now names the post, and such a quote is unresolved (`Circular`), so the pre-publish check refuses it too (`crates/blyg-app/src/studio/resolver_closure_tests.rs`). |
| `whole-list-start-kept` (reader, §10.2, #114, SHOULD) | Burrow bug, fixed | Burrow's thread sanitizer dropped `start` on `ol`, but studio 0.69 keeps an integer `start`. `blyg-render` now keeps it. The 0.64.1 parity fixture that expected the drop is rewritten in `SPEC_REWRITES` (`crates/blyg-render/tests/it/list_start.rs`). |
| `partial-lazy-continuation`, `local-nested-thread`, `tk-output-own-line-directive`, `partial-of-thread-reaches-its-quote` | fixed earlier, or the fixture changed | These were in the old baseline or regressed at `510c76c`, and they pass at the new pin. The 0.64.1 re-sync adopted lazy continuation. The suite's fixtures now list the fragment that a local thread quotes, and they settled the generated-block placement. |

Known differences that the suite accepts:

- **No `links[]`** (35 reader cases "unreported"): the studio computes
  `links[]` at publish. Burrow's anchors, hrefs and text are checked and
  pass.
- **Partial quotes of lists keep their structure** since the 0.71.0 render
  re-sync (reader cases 104–109, #114; 111, #118): Burrow's preview now
  bakes the quoted items as list items, byte for byte the fixtures'
  `content_html` apart from its final newline. Before, it flattened them to
  paragraphs, which the suite also accepts.

Not reached by any fixture (`docs/CONFORMANCE-READER.md`, findings): the
AI crate's TK parser doesn't skip code, and it takes source ids from a
scope's output as well as its instruction.

## Re-running

```sh
scripts/reader-conformance.sh    # builds the adapter, fetches the pin, compares with scripts/reader-conformance.expected
scripts/schemas-conformance.sh   # the grammar corpus; needs a studio (STUDIO_DIR, or it clones and builds v0.75.0)
scripts/feeds-conformance.sh     # checks the vendored copy against the pin, then runs the test
```

All three take `BLYG_SPEC_DIR` (an existing spec checkout) and fetch
nothing into this repo. The reader and schemas scripts also take
`BLYG_CONFORMANCE_BIN` (a built adapter). Each exits non-zero only on a
regression against its `.expected` baseline. The feeds fixtures are
vendored in `crates/blyg-core/tests/fixtures/feeds/`, so their test runs in
every `cargo test`. The other suites need the network and Node 20, so CI
doesn't run them. Run them when the renderer, the order or the pin
changes, and before a release.

To move the pin: change `SPEC_COMMIT` in `scripts/conformance/spec.sh`, run
all three scripts, then follow what each one reports. Copy changed feeds
fixtures over the vendored ones. Remove fixed cases from the baselines.
Decide each new fail or warn: fix it (test first), keep it in the baseline
with the reason, or write it up for the spec. Then update this page.

The adapters: `crates/blyg-app/examples/blyg-conformance.rs` (the reader
suite's renderer, the app's own preview code; `docs/CONFORMANCE-READER.md`)
and `scripts/conformance/schemas-adapter.mjs` (the schemas suite's
`grammar()`, which drives the same binary).

**The schemas suite mints new item ids every run.** Its studio adapter
rebuilds `schemas/samples/studio/` from a synthetic scenario, so the
sample item ids and the files named after them all change: the 0.75.0
re-run replaced 13 ids with 13 different ones, none in common with the
committed set. Nothing in Burrow may depend on them, and nothing does —
`scripts/conformance/schemas-adapter.mjs` takes every remote id from the
suite's own `ctx` (`ctx.remote.targets`, `.items`, `.pins`) and substitutes
its own invented local id through `ctx.subst`, and both `.expected`
baselines list no ids at all (they are comments only, because nothing
fails). Keep it that way: pin the scenario's *shape*, never an id or a file
name, or the next regeneration breaks the baseline.
