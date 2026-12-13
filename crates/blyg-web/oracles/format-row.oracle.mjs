// The Aa formatting row's wiring (www/format-row.js `press`, `applyEdit`,
// `TOOLS`, `SIZES`), judged against the Rust transforms themselves: the
// built wasm's `format_edit` (crates/blyg-web/src/web_format.rs over the
// desktop's crates/blyg-app/src/app/format_text.rs).
//
// - F1: pressing a button leaves the textarea holding exactly the text the
//   Rust transform's edit makes, with exactly the selection it names; a
//   button that can't act leaves the text and selection as they were and
//   says the Rust's refusal (nothing, for an empty one).
// - F2: every button of the row, and every image-size choice, names an
//   edit the Rust knows, in studio's order.
//
// Authority: studio 0.78's src/ui/more-tools.tsx (the row, its order and
// refusals); the maintainer's brief of 2026-12-11 ("share desktop's
// format_text.rs … don't rewrite it in JS"; "each button's edit equals the
// Rust transform's result (call the wasm export)").
//
// Judgement is independent of format-row.js (ORC-002): the model asks the
// wasm itself and applies its answer with string slicing (JavaScript
// strings count UTF-16 units, as the answer does), and the textarea is a
// model of its own.
//
// Limits:
// - It needs the built wasm (crates/blyg-web/dist/pkg, from
//   `serve.sh --build-only`). Where there is none (CI's oracle job builds
//   no Rust) the file says so and runs nothing: the Rust side of the same
//   law runs in every `cargo test` (web078_tests.rs,
//   `law_the_web_edit_is_the_desktops_holds`).
// - The textarea is a model: the browser's insertText (one undo step) is
//   replaced by a splice; that the page's insertText is one undoable edit
//   is the browser's, witnessed by the flow pass.
// - Known survivors (oracle-gaps): `press`'s return value (the page ignores
//   it), and its empty-refusal branch (only an unknown kind answers an
//   empty refusal, and every button names a known one: F2). The toggle,
//   its localStorage key and the DOM wiring (`rowOpen`, `rowHtml`,
//   `mountFormatRow`) are judged by no law here; the screenshots and the
//   flow pass witness them.

import { existsSync, readFileSync, writeFileSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import fc from 'fast-check';
import { test } from 'vitest';
import { oracleProperty, pass, violation } from '@tanstack/oracles';
import { press, TOOLS, SIZES } from '../www/format-row.js';

const SEEDS = [1, 2, 3];
const RUNS = 300;
const PKG = fileURLToPath(new URL('../dist/pkg/', import.meta.url));
const ENV = pathToFileURL(fileURLToPath(new URL('../www/env.js', import.meta.url))).href;

/** The built wasm, loaded as the page loads it (its `env` imports from
    www/env.js), or null when it isn't built. */
async function loadWasm() {
  if (!existsSync(join(PKG, 'blyg_web.js')) || !existsSync(join(PKG, 'blyg_web_bg.wasm'))) return null;
  const glue = readFileSync(join(PKG, 'blyg_web.js'), 'utf8').replace(/from ["']env["']/g, `from '${ENV}'`);
  const dir = mkdtempSync(join(tmpdir(), 'blyg-web-oracle-'));
  const file = join(dir, 'blyg_web.mjs');
  writeFileSync(file, glue);
  const m = await import(pathToFileURL(file).href);
  m.initSync({ module: readFileSync(join(PKG, 'blyg_web_bg.wasm')) });
  // A build from before the row (no `format_edit`) would fail every law
  // with a counterexample that says nothing about the row: say what it is.
  if (typeof m.format_edit !== 'function') {
    throw new Error(`${PKG} is a wasm build older than the Aa row (no format_edit): rebuild it with crates/blyg-web/serve.sh --build-only, or delete it to skip this file`);
  }
  return m;
}

const wasm = await loadWasm();

/** A textarea, as far as the row uses one. */
function textarea(value, a, b) {
  return {
    value, selectionStart: a, selectionEnd: b,
    setSelectionRange(x, y) { this.selectionStart = x; this.selectionEnd = y; },
    focus() {},
  };
}
/** insertText, modelled: the selection replaced, the caret after. */
function splice(ta, text) {
  const a = ta.selectionStart;
  ta.value = ta.value.slice(0, a) + text + ta.value.slice(ta.selectionEnd);
  ta.selectionStart = ta.selectionEnd = a + text.length;
}

const BITS = ['a', 'word', ' ', '\n', '\t', 'é', '🐟', '**', '~', '==', '- [ ] ', '- [x] ', '![cat](m.png)', '![dog|33%](d.png)', 'x2', 'H2O', '|', 'a\tb', '```', '> ', '![[0123456789abcdefghjkmnpqrs]]'];
const KINDS = [...TOOLS.map((t) => t[0]).filter((k) => k !== 'image-size'), ...SIZES.map((s) => s[0])];
const history = fc.record({
  bits: fc.array(fc.constantFrom(...BITS), { maxLength: 10 }),
  a: fc.double({ min: 0, max: 1, noNaN: true }),
  b: fc.double({ min: 0, max: 1, noNaN: true }),
  kind: fc.constantFrom(...KINDS),
});

/** A selection the browser could hold: never inside a surrogate pair. */
function snap(text, i) {
  const c = text.charCodeAt(i);
  return i > 0 && i < text.length && c >= 0xdc00 && c <= 0xdfff ? i - 1 : i;
}
function resolve(h) {
  const text = h.bits.join('');
  const at = (f) => snap(text, Math.floor(f * (text.length + 1)) > text.length ? text.length : Math.floor(f * (text.length + 1)));
  const [x, y] = [at(h.a), at(h.b)];
  return { text, from: Math.min(x, y), to: Math.max(x, y), kind: h.kind };
}

function model(plan) {
  const e = JSON.parse(wasm.format_edit(plan.kind, plan.text, plan.from, plan.to));
  if (e.refused !== undefined) return { refused: e.refused, value: plan.text, sel: [plan.from, plan.to] };
  return { value: plan.text.slice(0, e.from) + e.insert + plan.text.slice(e.to), sel: [e.start, e.end] };
}

function reached(plan, trace, expected) {
  const s = [];
  if (expected.refused !== undefined) s.push('refused');
  else s.push('edited');
  if (/[\uD800-\uDBFF]/.test(plan.text)) s.push('past the basic plane');
  if (plan.from !== plan.to) s.push('a selection');
  return s;
}

function driver(plan, observe) {
  const ta = textarea(plan.text, plan.from, plan.to);
  const toasts = [];
  try {
    press(plan.kind, ta, { formatEdit: wasm.format_edit, toast: (t) => toasts.push(t), insert: splice });
    observe('after', { value: ta.value, sel: [ta.selectionStart, ta.selectionEnd], toasts });
  } catch (e) {
    observe('threw', String(e?.message ?? e));
  }
}

const at = (o, c) => o.find((x) => x.checkpoint === c)?.value;

const constructed = [
  { name: 'superscript over a space', enters: ['refused', 'a selection'], build: () => ({ bits: ['H2O', ' ', 'word'], a: 0, b: 0.99, kind: 'sup' }) },
  { name: 'bold past the basic plane', enters: ['edited', 'past the basic plane', 'a selection'], build: () => ({ bits: ['🐟', ' ', 'word', ' ', '🐟'], a: 0.4, b: 0.8, kind: 'bold' }) },
  { name: 'an image sized', enters: ['edited'], build: () => ({ bits: ['![cat](m.png)'], a: 0.2, b: 0.2, kind: 'image-medium' }) },
  { name: 'a quote in a code block', enters: ['refused'], build: () => ({ bits: ['```', '\n', 'word'], a: 0.99, b: 0.99, kind: 'quote' }) },
];

if (!wasm) {
  test.skip('format-row oracles: no built wasm (crates/blyg-web/dist/pkg); run serve.sh --build-only first', () => {});
} else {
  oracleProperty({
    id: 'F1 the row makes the Rust edit',
    law: {
      statement: 'Pressing a button leaves the textarea holding exactly the text the Rust transform’s edit makes, with the selection it names; a refused press changes nothing and says the refusal.',
      authority: 'Studio 0.78 more-tools.tsx; the maintainer’s brief of 2026-12-11. press and applyEdit in crates/blyg-web/www/format-row.js.',
      limits: 'Needs the built wasm; the textarea and insertText are models (see the file’s limits).',
    },
    owns: ['www/format-row.js#press', 'www/format-row.js#applyEdit'],
    histories: { arbitrary: history, runs: RUNS, fixedSeeds: SEEDS, states: ['refused', 'edited', 'past the basic plane', 'a selection'], constructed },
    resolve,
    model,
    reached,
    driver,
    check: (plan, o, expected) => {
      const t = at(o, 'threw');
      if (t !== undefined) return violation('threw', `format-row.js threw: ${t}`, 'F1', { actual: t, expected: 'no throw' });
      const got = at(o, 'after');
      if (got.value !== expected.value) return violation('after', `${plan.kind} made ${JSON.stringify(got.value)}, the Rust ${JSON.stringify(expected.value)}`, 'F1', { actual: got.value, expected: expected.value });
      if (got.sel[0] !== expected.sel[0] || got.sel[1] !== expected.sel[1]) return violation('after', `${plan.kind} selected ${got.sel}, the Rust ${expected.sel}`, 'F1', { actual: got.sel, expected: expected.sel });
      const said = expected.refused ? [expected.refused] : [];
      if (JSON.stringify(got.toasts) !== JSON.stringify(said)) return violation('after', `said ${JSON.stringify(got.toasts)}`, 'F1', { actual: got.toasts, expected: said });
      return pass;
    },
    calibrations: [{
      name: 'a row that wraps in JavaScript',
      law: 'F1',
      difference: 'made',
      history: { constructed: 'bold past the basic plane' },
      driver: (plan, observe) => {
        const v = plan.text.slice(0, plan.from) + '__' + plan.text.slice(plan.from, plan.to) + '__' + plan.text.slice(plan.to);
        observe('after', { value: v, sel: [plan.from + 2, plan.to + 2], toasts: [] });
      },
    }],
  });

  oracleProperty({
    id: 'F2 every button is a Rust edit',
    law: {
      statement: 'Every button of the row and every image-size choice names an edit the Rust knows, in studio’s order.',
      authority: 'Studio 0.78 more-tools.tsx (bold, italic, link, strike, sup, sub, mark, task, table, image size), with studio 0.80 authoring.tsx\u2019s blockquote and code-block buttons before the image size. TOOLS and SIZES in crates/blyg-web/www/format-row.js.',
      limits: 'Needs the built wasm.',
    },
    owns: ['www/format-row.js#TOOLS', 'www/format-row.js#SIZES'],
    histories: { arbitrary: fc.constant(0), runs: 1, fixedSeeds: [1], states: ['row'], constructed: [{ name: 'the row', enters: ['row'], build: () => 0 }] },
    resolve: () => ({}),
    model: () => ({ order: ['bold', 'italic', 'link', 'strike', 'sup', 'sub', 'mark', 'task', 'table', 'quote', 'code', 'image-size'] }),
    reached: () => ['row'],
    driver: (plan, observe) => {
      observe('order', TOOLS.map((t) => t[0]));
      observe('unknown', KINDS.filter((k) => JSON.parse(wasm.format_edit(k, '![a](b.png) word', 2, 2)).refused === ''));
    },
    check: (plan, o, expected) => {
      const order = at(o, 'order');
      if (JSON.stringify(order) !== JSON.stringify(expected.order)) return violation('order', `the row is ${order}`, 'F2', { actual: order, expected: expected.order });
      const unknown = at(o, 'unknown');
      return unknown.length === 0 ? pass : violation('unknown', `the Rust knows no ${unknown}`, 'F2', { actual: unknown, expected: [] });
    },
    calibrations: [{
      name: 'a row out of order',
      law: 'F2',
      difference: 'the row is',
      history: { constructed: 'the row' },
      driver: (plan, observe) => { observe('order', ['italic', 'bold']); observe('unknown', []); },
    }],
  });
}
