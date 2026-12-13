// A list redrawn keeps every card it showed: posts that came in above
// push the cards below them down, and a page cut at the depth it had
// before dropped its last cards, which came back with the next page a
// frame later (www/core.js `keptDepth`; desk.js and phone.js draw that
// deep).
//
// - D1: after posts are inserted into the list and others removed, a page
//   drawn as deep as `keptDepth` says holds every card that was drawn and
//   is still in the list.
// - D2: it's never shallower than the depth asked for (a list that only
//   lost cards draws as deep as before, the list's length permitting).
//
// Authority: the 0.34 web flow pass (scripts/browser-web-flow-pass.sh):
// sync-reading on the phone lost 3 cards at the drawn page's end for
// 11-23 ms (removed with the new posts' draw, put back by the next page);
// the studio's list, on the same blyg, loses none.
//
// Judgement is independent of core.js (ORC-002): the model knows which
// cards were drawn and where each is in the list after, and asks only
// that each still there is within the page.
//
// Limits:
// - Insertions and removals only. A rank that moves a drawn card far down
//   (the pace-layered order read again) can take it off the page; that is
//   the order's to say, and the list keeps the card in view where it was
//   (list-anchor.oracle.mjs), not every card.
// - The depth is the page's; the browser's scroll is drawList's.

import fc from 'fast-check';
import { oracleProperty, pass, violation } from '@tanstack/oracles';
import { keptDepth } from '../www/core.js';

const SEEDS = [1, 2, 3];
const RUNS = 300;

// ------------------------------------------------------------ histories
// A list of 3–60 cards, the first `drawn` of them on show, and up to 12
// edits: a post inserted (at any place, a new key) or one removed.
const depthHistory = fc.record({
  n: fc.integer({ min: 3, max: 60 }),
  drawnPick: fc.double({ min: 0.01, max: 1, noNaN: true }),
  edits: fc.array(
    fc.record({
      op: fc.constantFrom('insert', 'insert', 'remove'),
      at: fc.double({ min: 0, max: 0.9999, noNaN: true }),
    }),
    { maxLength: 12 },
  ),
});

function resolve(h) {
  const before = Array.from({ length: h.n }, (_, i) => `k${i}`);
  const limit = Math.max(1, Math.ceil(h.n * h.drawnPick));
  const drawn = before.slice(0, limit);
  const after = [...before];
  let fresh = 0;
  for (const e of h.edits) {
    const i = Math.floor(e.at * (after.length + (e.op === 'insert' ? 1 : 0)));
    if (e.op === 'insert') after.splice(i, 0, `new${fresh++}`);
    else if (after.length > 1) after.splice(Math.min(i, after.length - 1), 1);
  }
  return { drawn, limit, after };
}

function model(plan) {
  const still = new Set(plan.after);
  return { kept: plan.drawn.filter((k) => still.has(k)), floor: Math.min(plan.limit, plan.after.length) };
}

function reached(plan, trace, expected) {
  const states = [];
  const drawn = new Set(plan.drawn);
  const lastKept = expected.kept.length ? plan.after.indexOf(expected.kept[expected.kept.length - 1]) : -1;
  if (plan.after.slice(0, lastKept + 1).some((k) => !drawn.has(k))) states.push('arrived above drawn cards');
  if (expected.kept.length < plan.drawn.length) states.push('drawn cards removed');
  return states;
}

function driver(plan, observe) {
  try {
    const depth = keptDepth(new Set(plan.drawn), plan.limit, (n) => plan.after.slice(0, n));
    observe('depth', depth);
    observe('page', plan.after.slice(0, depth));
  } catch (e) {
    observe('threw', String(e?.message ?? e));
  }
}

const at = (observations, c) => observations.find((o) => o.checkpoint === c)?.value;
const threw = (observations, law) => {
  const t = at(observations, 'threw');
  return t === undefined ? null : violation('threw', `core.js threw: ${t}`, law, { actual: t, expected: 'no throw' });
};

const constructed = [
  { name: 'posts arrive on top', enters: ['arrived above drawn cards'], build: () => ({ n: 10, drawnPick: 0.4, edits: [{ op: 'insert', at: 0 }, { op: 'insert', at: 0 }, { op: 'insert', at: 0 }] }) },
  // More arrivals than the page held: one look at the page isn't enough.
  { name: 'more posts arrive than were drawn', enters: ['arrived above drawn cards'], build: () => ({ n: 10, drawnPick: 0.3, edits: Array.from({ length: 7 }, () => ({ op: 'insert', at: 0 })) }) },
  { name: 'drawn cards go', enters: ['drawn cards removed'], build: () => ({ n: 10, drawnPick: 0.5, edits: [{ op: 'remove', at: 0 }, { op: 'remove', at: 0.2 }] }) },
  { name: 'posts arrive among the drawn and some go', enters: ['arrived above drawn cards', 'drawn cards removed'], build: () => ({ n: 12, drawnPick: 0.5, edits: [{ op: 'insert', at: 0.2 }, { op: 'remove', at: 0 }, { op: 'insert', at: 0.1 }] }) },
];

const histories = {
  arbitrary: depthHistory,
  runs: RUNS,
  fixedSeeds: SEEDS,
  states: ['arrived above drawn cards', 'drawn cards removed'],
  constructed,
};

oracleProperty({
  id: 'D1 a redrawn list keeps every card it drew',
  law: {
    statement: 'After posts are inserted and others removed, the page drawn as deep as keptDepth says holds every card that was drawn and is still in the list.',
    authority: 'The 0.34 web flow pass: sync-reading on the phone lost 3 cards at the page’s end for 11-23 ms. keptDepth in crates/blyg-web/www/core.js.',
    limits: 'Insertions and removals only; a rank that moves a drawn card far down is the order’s to say (see the file’s limits).',
  },
  owns: ['www/core.js#keptDepth'],
  histories,
  resolve,
  model,
  reached,
  driver,
  check: (plan, observations, expected) => {
    const broke = threw(observations, 'D1');
    if (broke) return broke;
    const page = new Set(at(observations, 'page'));
    const lost = expected.kept.filter((k) => !page.has(k));
    return lost.length === 0
      ? pass
      : violation('page', `drawn before and still in the list, but off the page: ${lost.join(', ')}`, 'D1', { actual: lost.length, expected: 0 });
  },
  calibrations: [
    {
      name: 'a page as deep as before',
      law: 'D1',
      difference: 'off the page',
      history: { constructed: 'posts arrive on top' },
      driver: (plan, observe) => {
        observe('depth', plan.limit);
        observe('page', plan.after.slice(0, plan.limit));
      },
    },
    {
      name: 'one look at the page',
      law: 'D1',
      difference: 'off the page',
      history: { constructed: 'more posts arrive than were drawn' },
      driver: (plan, observe) => {
        const drawn = new Set(plan.drawn);
        const depth = plan.limit + plan.after.slice(0, plan.limit).filter((k) => !drawn.has(k)).length;
        observe('depth', depth);
        observe('page', plan.after.slice(0, depth));
      },
    },
  ],
});

oracleProperty({
  id: 'D2 never shallower than asked',
  law: {
    statement: 'The depth keptDepth gives is at least the depth asked for, as far as the list goes.',
    authority: 'The same pass: a list redrawn is drawn at least as deep as it was (core.js `placeDepth`).',
    limits: 'The list’s length bounds what can be drawn.',
  },
  owns: ['www/core.js#keptDepth'],
  histories,
  resolve,
  model,
  reached,
  driver,
  check: (plan, observations, expected) => {
    const broke = threw(observations, 'D2');
    if (broke) return broke;
    const depth = at(observations, 'depth');
    return Math.min(depth, plan.after.length) >= expected.floor
      ? pass
      : violation('depth', `drew ${depth} deep, asked for ${plan.limit}`, 'D2', { actual: depth, expected: expected.floor });
  },
  calibrations: [
    {
      name: 'only the cards still there',
      law: 'D2',
      difference: 'asked for',
      history: { constructed: 'drawn cards go' },
      driver: (plan, observe) => {
        const still = new Set(plan.after);
        observe('depth', plan.drawn.filter((k) => still.has(k)).length);
        observe('page', []);
      },
    },
  ],
});
