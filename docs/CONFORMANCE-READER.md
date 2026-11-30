# Reader conformance: Burrow against the blygger-spec reader suite

blygger-spec's reader suite (`conformance/reader/`, blygger-spec#22) is 112
fixtures: an item's `content_md` and the items it refers to, and what the
0.4 text says the published `content_html`, `transclusions[]`, `links[]` and
`generated[]` must contain. Expectations are written from the spec, not
recorded from a client; the reference studio is checked like any other
renderer. This page is how Burrow runs it and what it found.

## What is being tested

Burrow publishes through the studio API, so the **wire document is rendered
by the studio**, not by Burrow. What Burrow computes itself is the
**preview**, which is built to match what publish produces. The adapter,
`crates/blyg-app/examples/blyg-conformance.rs`, drives that preview with the
app's own code:

- `blyg_render::render_preview`;
- the studio module's `StoreResolver` (your posts first, then imported
  reading items) and quoted-HTML sanitizer, compiled in from `src/` as they
  are;
- the TK provenance the app records when it generates a scope
  (`generate::prepare_fill` and `provenance_with`).

Each case becomes a local store: `items` with `local: true` are your posts
(their `content_md` only; Burrow holds no `content_html` for its own posts),
the rest are reading items, and `self` is the post being published (public at
v1 when the case has `prior_content_md`, otherwise a draft; either way its
working copy is the case's `content_md`). A publish the studio would refuse
for something the preview counts (an unresolved quote or link, an
ungenerated or malformed TK scope) is reported as `{error}`.

Output: `content_html` without `data-line` or the provenance line (the public
page adds that, not the wire), `transclusions[]` and `generated[]`.
**`links[]` is not reported**: Burrow never computes it (the studio does at
publish). The suite counts a case that passes everything else but leaves out
an expected array as "unreported" (status `info`), not as a pass or a fail.
The script counts those with the passes.

## Running it

```sh
scripts/reader-conformance.sh                 # build, fetch the suite, run, compare
scripts/reader-conformance.sh --only label    # a subset (any run.mjs option)
```

It builds the example, shallow-fetches blygger-spec at the pinned commit into
a temp dir, runs the suite in batch mode with `--out` in that temp dir (never
the suite's own `out/`), and compares every case with
`scripts/reader-conformance.expected`. Environment: `BLYG_SPEC_DIR` uses an
existing checkout instead of fetching, `BLYG_CONFORMANCE_BIN` an existing
adapter binary instead of building, `BLYG_READER_KEEP=1` keeps the temp dir
(for `report.html`), `NODE` picks Node 20+.

**Exit status** is non-zero only on a regression: a case that passes in the
baseline and now warns or fails, or warns and now fails (or a baseline case
that left the suite). Known fails are listed, not errors, and a case that
got better is reported as fixed so the baseline can be tightened. The suite
itself exits 1 on any fail, which would make the script useless as a check
while known divergences remain, so its exit code is ignored.

**Not in CI.** It needs the network (a fetch from GitHub) and Node 20. Run
it by hand when `blyg-render` changes or the pin moves.

By hand, without the script:

```sh
cargo build -p blyg-app --example blyg-conformance
cd <blygger-spec>/conformance/reader
node run.mjs --cmd "<target>/debug/examples/blyg-conformance --batch" --batch \
    --out <scratch dir> --name burrow
```

## Pin and results

The pin, the per-suite results and the deviations are in
`docs/CONFORMANCE.md`. At blygger-spec `f74e484` (112 fixtures, Burrow
0.29.2 with the studio 0.75.0 render re-sync), every case passes: 77
outright and 35 "unreported" — they pass on everything Burrow reports, but
Burrow sends no `links[]`. The same 77 + 35 at the previous pin,
`f5817bd`, because the 112 fixtures are byte-identical at the two
commits (only the suite's `README.md`, its studio adapter and its
committed `out/` moved). The suite's committed `out/` is its own self-check
run, at studio 0.75.0: 112 pass, 0 fail, 0 warn.

The suite marks some fixtures ambiguous, where the spec text allows more
than one reading. Burrow's readings: an inline `![[id@vN]]` is inert text;
a directive in a fragment is a publish error (#102); a tab-indented line is
code; a link label is literal, escaped text; a withdrawn remote with a
retained pin bakes the pin; a remote with no `page` links to its item
document; a relative URL in a baked remote is resolved against its origin.
Since the suite's fixture changed, an own-line directive in generated
output bakes as the fixture reads it.


## Findings

Findings from earlier runs, checked against the code.

### Fixed

- **`data-blyg-label` is baked** (the `directive-label*` cases), since the
  0.64.1 re-sync. The same re-sync made a partial selection follow lazy
  continuation (`partial-lazy-continuation`).
- **A local closure that contains the publishing thread is refused**
  (`closure-contains-self`, §10.2). The resolver didn't know which post was
  being published, so it found the cycle only one level down and showed it
  as a nested marker. Now `StoreResolver::publishing` names the post, and
  the quote is unresolved at the top, where the pre-publish check counts it.
- **An ordered list keeps its integer `start`** (`whole-list-start-kept`),
  as studio 0.69's sanitizer does (#114).
- **The TK grammar has one parser** (what were findings 3, 4 and 5). The AI
  crate had a second port of `tk.ts::parseScopes`, and all three findings
  were its drift from the renderer's: it read a `[TK]` written in code as
  grammar (so one scope index meant two different scopes, #68), it took a
  scope's source ids from the output as well as the instruction (studio
  0.32.2, #60), and its nested-scope reason was the pre-0.72 wording — a
  string a user reads, through `prompts::tk_input`'s "working copy has
  malformed TK scopes: {reason}". `blyg_ai::prompts` now re-exports
  `blyg_render::parse_scopes`, `TkScope` and `NESTED_SCOPE_REASON`, and
  `crates/blyg-render/tests/it/one_tk_parser.rs` refuses a second scanner or
  a second copy of the reason. `blyg_core::tk::parse` (the parser the
  position-keyed provenance uses) is still its own scan; it skips code and
  gives no reason of its own, so it agrees with the renderer on every
  well-formed text, and it is on that check's reviewed list until it is
  folded in too.

### Open, not reached by any fixture

1. **Relative URLs the author writes stay relative in the preview.** The
   studio makes them absolute at publish, so the wire document is fine.
   The suite's `markdown-relative-*` cases pass, because the adapter makes
   links absolute under `self.origin` as publish would.
2. **Your own posts are baked from their working copy.** `StoreResolver::own`
   re-renders the post's `content_md` rather than baking the published
   `content_html`. So a post with unpublished edits previews differently
   from what publish bakes.
3. **Burrow discloses a hydrated source as nothing at all.** The studio
   discloses every source a generation read, the items a gap only *links*
   included (`tk-generate.ts`'s `for (const {id, target} of
   hydration.items) await addItem(...)`, unfiltered). Burrow reads and feeds
   such an item (`generate::with_links`) but then drops it from the
   provenance: `generate::provenance_with` keeps only sources the scope
   *quotes*, because `blyg_core::tk::validate` refuses a provenance source
   the scope doesn't quote — a rule written against a pre-0.70 studio, when
   a generation's sources could only be the scope's own `![[id]]` refs. So
   a `[[id]]` naming a held item is read, fed to the model, and disclosed
   nowhere.

   The rule the studio now holds is "disclose every source that was read",
   not "every source the scope quotes". Taking it would touch three places:
   `blyg_core::tk::validate`'s last check (a provenance source must be
   quoted), `generate::provenance_with`'s filter, and `tk::remap`, which
   drops a source the new scope no longer quotes when provenance is carried
   across an edit. Two of the three are in `blyg-core`, and the change
   alters what Burrow puts on the wire as disclosure, so it is the
   maintainer's call; it also depends on the §16.3 question open upstream
   (what a client must disclose for a source it only read). Nothing here
   implements it.


### Adapter-model artefacts

- **Your own posts hold no `content_html`**: the adapter re-renders a local
  item from its `content_md`, as the app does. So a fixture must list every
  local item that a local thread quotes. The current fixtures do; the
  `local-nested-thread` and `partial-of-thread-reaches-its-quote` failures
  at `510c76c` came from fixtures that didn't.
- **`links[]` is not reported**, so those cases count as unreported (above).
- **TK generation is simulated**: every scope with output is treated as
  generated in the app, with `prepare_fill` listing its sources. That is the
  app's real code path, but it means `generated[]` is what Burrow would
  record, not what the studio stores.

## Updating

When the pin moves or `blyg-render` changes: run the script, update
`docs/CONFORMANCE.md`, and take fixed cases out of
`scripts/reader-conformance.expected`. The pin is `SPEC_COMMIT` in
`scripts/conformance/spec.sh`.
