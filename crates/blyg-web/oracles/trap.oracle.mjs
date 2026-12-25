// A modal's Tab trap (www/core.js `tabStop`), judged from outside.
//
// - K1: Tab and Shift-Tab never leave the modal. From any of its stops
//   (or from outside them), one press lands on a stop of the modal: the
//   next (Tab) or the previous (Shift-Tab), going round at the ends, and
//   from outside on the first (Tab) or the last (Shift-Tab). With no stop
//   the press is held, so the focus stays where it was.
// - K2: inside, away from the ends, the trap leaves the press to the
//   browser (it moves one stop as the trap would), so a radio group or a
//   field keeps its own Tab.
//
// Authority: the 0.38.0 web user test (I14: "neither modal traps Tab");
// WAI-ARIA Authoring Practices, the dialog (modal) pattern: "Tab: moves
// focus to the next tabbable element inside the dialog. If focus is on the
// last tabbable element inside the dialog, moves focus to the first
// tabbable element inside the dialog", and Shift-Tab the same way round.
//
// Judgement is independent of `tabStop` (ORC-002): the model is the
// pattern's wording, counted on a ring of n stops; the driver plays the
// browser for a press the trap lets go.
//
// Limits: which elements are stops (`trapTab`'s selector and the
// visibility test) is the DOM's and isn't judged here: the page has no DOM
// in Node. The two modals' wiring is checked by src/ut038_tests.rs.

import fc from 'fast-check';
import { oracleProperty, pass, violation } from '@tanstack/oracles';
import { tabStop } from '../www/core.js';

const SEEDS = [1, 2, 3];
const RUNS = 400;

const history = fc.record({
  n: fc.integer({ min: 0, max: 8 }),
  at: fc.integer({ min: -1, max: 8 }),
  back: fc.boolean(),
});

/** The focus: a stop's index, or -1 outside every stop. */
function resolve(h) {
  return { n: h.n, at: h.at < h.n ? h.at : -1, back: h.back };
}

function model(p) {
  if (p.n === 0) return { lands: p.at, browser: false };
  if (p.at < 0) return { lands: p.back ? p.n - 1 : 0, browser: false };
  const next = p.at + (p.back ? -1 : 1);
  const edge = next < 0 || next >= p.n;
  return { lands: (next + p.n) % p.n, browser: !edge };
}

function reached(p) {
  if (p.n === 0) return ['no stops'];
  if (p.at < 0) return ['from outside'];
  const next = p.at + (p.back ? -1 : 1);
  return [next < 0 || next >= p.n ? 'at an edge' : 'inside'];
}

/** The trap's answer, then the browser's move when it lets the press go. */
function driver(p, observe) {
  try {
    const r = tabStop(p.n, p.at, p.back);
    observe('answer', r);
    let lands;
    if (r === null) lands = p.at + (p.back ? -1 : 1); // the browser's own move
    else if (r.hold) lands = p.at;
    else lands = r.go;
    observe('lands', lands);
  } catch (e) {
    observe('threw', String(e?.message ?? e));
  }
}

const at = (o, c) => o.find((x) => x.checkpoint === c)?.value;

const constructed = [
  { name: 'an empty modal', enters: ['no stops'], build: () => ({ n: 0, at: -1, back: false }) },
  { name: 'Tab from outside', enters: ['from outside'], build: () => ({ n: 3, at: -1, back: false }) },
  { name: 'Tab on the last stop', enters: ['at an edge'], build: () => ({ n: 4, at: 3, back: false }) },
  { name: 'Shift-Tab in the middle', enters: ['inside'], build: () => ({ n: 4, at: 2, back: true }) },
];

const histories = { arbitrary: history, runs: RUNS, fixedSeeds: SEEDS, states: ['no stops', 'from outside', 'at an edge', 'inside'], constructed };

oracleProperty({
  id: 'K1 Tab never leaves the modal',
  law: {
    statement: 'One Tab or Shift-Tab lands on the next or previous stop of the modal, going round at the ends; from outside on the first or last; with no stop it is held.',
    authority: 'The 0.38.0 web user test (I14); WAI-ARIA Authoring Practices, dialog (modal) pattern, keyboard interaction. tabStop in crates/blyg-web/www/core.js.',
    limits: 'Which elements are stops is the DOM’s (trapTab) and not judged here.',
  },
  owns: ['www/core.js#tabStop'],
  histories,
  resolve,
  model,
  reached,
  driver,
  check: (p, o, expected) => {
    const t = at(o, 'threw');
    if (t !== undefined) return violation('threw', `tabStop threw: ${t}`, 'K1', { actual: t, expected: 'no throw' });
    const lands = at(o, 'lands');
    if (lands !== expected.lands) return violation('lands', `the focus lands on ${lands}, the pattern says ${expected.lands} (of ${p.n})`, 'K1', { actual: lands, expected: expected.lands });
    return pass;
  },
  calibrations: [
    {
      name: 'no trap: the browser goes on past the last stop',
      law: 'K1',
      difference: 'the focus lands on',
      history: { constructed: 'Tab on the last stop' },
      driver: (p, observe) => { observe('answer', null); observe('lands', p.at + 1); },
    },
  ],
});

oracleProperty({
  id: 'K2 inside, the browser moves the focus',
  law: {
    statement: 'Away from the ends, the trap lets the press go (answers null), so fields and radio groups keep their own Tab.',
    authority: 'The dialog pattern traps only at the ends; the 0.38.0 web user test. tabStop in crates/blyg-web/www/core.js.',
    limits: 'A browser that moves the focus differently inside (a radio group as one stop) is not modelled: the trap only acts at the ends.',
  },
  owns: ['www/core.js#tabStop'],
  histories,
  resolve,
  model,
  reached,
  driver,
  check: (p, o, expected) => {
    const t = at(o, 'threw');
    if (t !== undefined) return violation('threw', `tabStop threw: ${t}`, 'K2', { actual: t, expected: 'no throw' });
    const r = at(o, 'answer');
    if (expected.browser !== (r === null)) return violation('answer', `the trap ${r === null ? 'let go' : 'acted'} at ${p.at} of ${p.n}`, 'K2', { actual: r, expected: expected.browser ? null : 'an answer' });
    return pass;
  },
  calibrations: [
    {
      name: 'a trap that moves every press itself',
      law: 'K2',
      difference: 'the trap acted',
      history: { constructed: 'Shift-Tab in the middle' },
      driver: (p, observe) => { observe('answer', { go: p.at - 1 }); observe('lands', p.at - 1); },
    },
  ],
});
