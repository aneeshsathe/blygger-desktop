# Web oracles

The web app's JavaScript, judged by laws rather than examples, with
[`@tanstack/oracles`](https://www.npmjs.com/package/@tanstack/oracles)
(`oracleProperty`, on fast-check and Vitest). Nothing here ships: the web
build copies only `www/`.

| File | What it is |
|---|---|
| `api-path.oracle.mjs` | `www/net.js`, the page's one door to the network: L1–L4 and the `enc` model's law |
| `list-anchor.oracle.mjs` | `www/core.js`'s list place (`anchorOf`, `anchoredScroll`, `arrivedAbove`): A1 the card in view stays put, A2 the "N new ↑" count |
| `list-depth.oracle.mjs` | `www/core.js`'s `keptDepth`: D1 a list redrawn keeps every card it drew when posts come in above, D2 never shallower than asked |
| `trash.oracle.mjs` | `www/trash.js`'s trash group: T1 shown exactly when there is a trash, T2 no buttons without writes |
| `trap.oracle.mjs` | `www/core.js`'s `tabStop`, a modal's Tab trap: K1 Tab never leaves the modal (round at the ends, from outside to the first or last), K2 inside, the browser moves the focus |
| `image-shrink.oracle.mjs` | `www/image-shrink.js` with a model codec: S1 never grows, S2 GIF/SVG/small untouched, S3 over a limit the best encoding tried, S4 the shape kept |
| `stub.oracle.mjs` | `www/stub.js`, the passage stub, against a model blyg: P1 a matched passage is one request with the selection, P2 a refused one falls back to the whole post once with studio's note, P3 nothing sent for a stub made here or after a 401, P4 the fallback’s note is the last thing shown |
| `format-row.oracle.mjs` | `www/format-row.js` against the built wasm's `format_edit`: F1 the row makes the Rust edit, F2 every button is a Rust edit (skips with no `dist/pkg`) |
| `page.mjs` | loads `www/net.js` as a page at a given address would, with `fetch`, `location` and `localStorage` stubbed |
| `enc-model.mjs`, `enc-vectors.json` | a JS model of the Rust `enc`, and the table both Rust copies and the model are checked against |
| `mutants/*.json` | authored mutants for `oracle-gaps --mutants` |
| `vitest.config.mjs` | runs every `*.oracle.mjs` in this directory |

## Run them

```sh
scripts/check.sh web-oracles     # installs (npm ci) when needed, then runs
```

`scripts/check.sh` runs this step by default when node and npm are
installed, and CI's `web oracles` job runs it on every pull request. Each
run is one campaign per fixed seed plus one with a random seed. A failure
prints a `Replay:` line that reruns exactly that history; run it from
`crates/blyg-web`.

## Add an oracle

1. Write `<area>.oracle.mjs` here. The config's glob picks it up: no list
   to edit. Name the production code it judges with `owns`
   (`www/<file>.js#<function>`).
2. Open it with the law, its authority (a doc comment or a dated
   maintainer decision; this repo is public, so no names) and its limits,
   and keep the parts apart: histories, `model`, `driver`, `check`.
3. Judge independently (ORC-002): don't reuse the regexes or rules of the
   code under test. Use the platform (`new URL`, the spec's algorithm) or a
   model of your own.
4. A `www/` module that touches `location`, `fetch`, `localStorage` or the
   DOM at load needs them stubbed before it is imported: reuse `page.mjs`
   or add a loader beside it.
5. Give each law a `calibration` (a mutant driver or a corrupted trace)
   that it must reject, and constructed histories for every state in
   `states`. A constructed history must stay inside the arbitrary's
   grammar (lengths included), or the property fails to load.
6. Check what the oracle misses, from `crates/blyg-web`:

   ```sh
   npx --no -- oracle-gaps --package . --source www/<file>.js \
     --config oracles/vitest.config.mjs --seed 1 --no-store --mutants oracles/mutants
   ```

   Every gap is a law missing or too weak; a survivor you keep is
   explained in the oracle's limits. Keep a driver cheap: the gap runner
   cuts a test that sits idle for half a second ("no progress") and counts
   it as a kill, so a slow driver gives kills its laws never judged.

The ESLint preset (`@tanstack/eslint-plugin-oracles`) isn't wired: the repo
has no ESLint, and adding it for one rule set costs more than it checks
here. `oracleProperty` itself enforces the campaigns and replay lines.
