// A list that is drawn again while you're scrolled down in it keeps the
// card you were looking at where it was (www/core.js `anchorOf`,
// `anchoredScroll`, `arrivedAbove`; `drawList` measures and scrolls).
//
// - A1: after any insertion or removal of cards above or below, the card
//   that was first in view is at the same offset from the list's top edge;
//   if that card itself went, the first of the cards after it that is
//   still drawn is at ITS old offset. With none left, the scroll stays.
// - A2: the "N new ↑" count is the number of cards above the held card
//   that weren't drawn before (with none held, every one not drawn before).
//
// Authority: the 0.33 web usability audit's finding F4 (a sync moved the
// list under a reader scrolled down in it by 56–134 px; the studio's own
// list doesn't move) and the maintainer's brief of 2026-12-11: "after any
// insertion or removal of rows above or below, the anchored card's
// viewport offset is unchanged, or, if the anchor itself was removed, the
// next surviving card is used".
//
// Judgement is independent of core.js (ORC-002): the model lays the list
// out itself (cards of given heights, stacked from the list's top, at a
// scroll), and says which card must hold and where, from the layout alone.
//
// Limits, shared by both laws:
// - The browser clamps a scroll to [0, content height − view height]; the
//   laws judge the scroll the functions ask for, not the clamped one (an
//   anchor near the top of a list that lost cards above it can't be held).
// - At the top of a list (scroll 0) `drawList` holds nothing, on purpose,
//   so a list you haven't scrolled shows what came in; that is `drawList`'s
//   policy, outside these pure functions, and is witnessed by the flow
//   pass (scripts/web-flow-burrow.mjs, `sync-reading`'s list step).
// - Only the first ANCHOR_SPAN cards from the held one are remembered; the
//   histories never remove that many.
// - anchorOf's "nothing in view" is `null`; `undefined` would do the same
//   (both read as no anchor), so oracle-gaps' null → undefined mutant is
//   equivalent and survives.

import fc from 'fast-check';
import { oracleProperty, pass, violation } from '@tanstack/oracles';
import { anchorOf, anchoredScroll, arrivedAbove } from '../www/core.js';

const SEEDS = [1, 2, 3];
const RUNS = 300;
const TOP = 120; // the list's top edge in the viewport (a header above it)

// ------------------------------------------------------------ histories
// A list of 3–40 cards of 20–240 px, a scroll into it, and up to 8 edits:
// an insertion (at any index, a new key), a removal (any card), or a card
// that changes height (a badge, an excerpt).
const listHistory = fc.record({
  heights: fc.array(fc.integer({ min: 20, max: 240 }), { minLength: 3, maxLength: 40 }),
  scrollPick: fc.double({ min: 0.01, max: 1, noNaN: true }), // 1: past the last card
  edits: fc.array(
    fc.record({
      op: fc.constantFrom('insert', 'insert', 'remove', 'resize'),
      at: fc.double({ min: 0, max: 0.9999, noNaN: true }),
      h: fc.integer({ min: 20, max: 240 }),
    }),
    { maxLength: 8 },
  ),
});

/** The plan: the cards before (keys and heights), the scroll, and the
    cards after the edits. */
function resolve(h) {
  const before = h.heights.map((height, i) => ({ key: `k${i}`, height }));
  const total = before.reduce((s, c) => s + c.height, 0);
  const scrollTop = Math.max(1, Math.floor(total * h.scrollPick));
  let after = before.map((c) => ({ ...c }));
  let fresh = 0;
  for (const e of h.edits) {
    const i = Math.floor(e.at * (after.length + (e.op === 'insert' ? 1 : 0)));
    if (e.op === 'insert') after.splice(i, 0, { key: `new${fresh++}`, height: e.h });
    else if (e.op === 'remove' && after.length > 1) after.splice(Math.min(i, after.length - 1), 1);
    else if (e.op === 'resize') after[Math.min(i, after.length - 1)].height = e.h;
  }
  return { before, after, scrollTop };
}

/** The model's layout: each card's top and bottom in the viewport, the
    list's top edge at TOP, scrolled by `scrollTop`. */
function layout(cards, scrollTop) {
  let y = TOP - scrollTop;
  return cards.map((c) => {
    const at = { key: c.key, top: y, bottom: y + c.height };
    y += c.height;
    return at;
  });
}

/** What must hold, from the layouts alone: the first card in view (its
    bottom below the top edge), or the first after it still drawn, and its
    offset before. */
function model(plan) {
  const old = layout(plan.before, plan.scrollTop);
  const first = old.findIndex((c) => c.bottom > TOP + 1);
  const keys = new Set(plan.after.map((c) => c.key));
  const held = first < 0 ? undefined : old.slice(first).find((c) => keys.has(c.key));
  const oldKeys = new Set(plan.before.map((c) => c.key));
  // Above the held card; with none held, every new card.
  let newAbove = 0;
  for (const c of plan.after) {
    if (held && c.key === held.key) break;
    if (!oldKeys.has(c.key)) newAbove++;
  }
  return {
    held: held?.key ?? null,
    offset: held ? held.top - TOP : null,
    anchorGone: first >= 0 && !keys.has(old[first].key),
    newAbove,
  };
}

function reached(plan, trace, expected) {
  const states = [];
  if (expected.anchorGone) states.push('anchor removed');
  if (expected.newAbove > 0) states.push('inserted above');
  if (expected.held === null) states.push('nothing held');
  return states;
}

/** core.js on the plan: anchor at the old layout, redraw (the new layout
    at the old scroll), scroll as it says, and where the model's card is. */
function driver(plan, observe) {
  // A throw is an observation: the page would lose its list (drawList
  // runs these on every redraw), and no law allows it.
  try {
    const anchor = anchorOf(layout(plan.before, plan.scrollTop), TOP);
    const drawn = layout(plan.after, plan.scrollTop);
    const scroll = anchoredScroll(anchor, drawn, TOP, plan.scrollTop);
    observe('scroll', scroll);
    const shown = layout(plan.after, scroll);
    observe('offsets', Object.fromEntries(shown.map((c) => [c.key, c.top - TOP])));
    const held = shown.find((c) => anchor?.keys.some((a) => a.key === c.key))?.key;
    observe('new above', arrivedAbove(new Set(plan.before.map((c) => c.key)), plan.after.map((c) => c.key), held));
  } catch (e) {
    observe('threw', String(e?.message ?? e));
  }
}
/** A throw breaks every law. */
const threw = (observations) => {
  const t = at(observations, 'threw');
  return t === undefined ? null : violation('threw', `core.js threw: ${t}`, 'A1', { actual: t, expected: 'no throw' });
};

const at = (observations, c) => observations.find((o) => o.checkpoint === c)?.value;

const constructed = [
  { name: 'posts arrive above', enters: ['inserted above'], build: (g) => ({ heights: [80, 120, 90, 150, 60, 100], scrollPick: 0.5, edits: [{ op: 'insert', at: 0, h: 130 }, { op: 'insert', at: 0, h: 70 }] }) },
  { name: 'the card in view is removed', enters: ['anchor removed'], build: (g) => ({ heights: [100, 100, 100, 100, 100, 100], scrollPick: 0.34, edits: [{ op: 'remove', at: 0.34, h: 20 }] }) },
  { name: 'the card in view and the next are removed', enters: ['anchor removed'], build: (g) => ({ heights: [100, 100, 100, 100, 100, 100], scrollPick: 0.34, edits: [{ op: 'remove', at: 0.34, h: 20 }, { op: 'remove', at: 0.34, h: 20 }] }) },
  { name: 'cards above are removed', enters: [], build: (g) => ({ heights: [100, 100, 100, 100, 100, 100], scrollPick: 0.6, edits: [{ op: 'remove', at: 0, h: 20 }] }) },
  { name: 'every card goes but one', enters: ['nothing held'], build: (g) => ({ heights: [100, 100, 100], scrollPick: 0.9, edits: [{ op: 'remove', at: 0.9, h: 20 }, { op: 'remove', at: 0.9, h: 20 }] }) },
  // Scrolled past the last card (a list that shrank under the scroll):
  // nothing is in view, so nothing is held, and posts come in.
  { name: 'scrolled past every card', enters: ['nothing held'], build: (g) => ({ heights: [100, 100, 100], scrollPick: 1, edits: [{ op: 'insert', at: 0, h: 80 }] }) },
  // A card whose last pixel is the top edge's (bottom = top + 1) is not in
  // view: the next one is held. Resizing the first tells them apart.
  { name: 'a card one pixel into view is not held', enters: [], build: (g) => ({ heights: [100, 100, 100], scrollPick: 0.3300001, edits: [{ op: 'resize', at: 0, h: 50 }] }) },
];

oracleProperty({
  id: 'A1 the card in view stays where it was',
  law: {
    statement: 'After cards are inserted, removed or resized above or below, the card that was first in view (or, if it went, the first card after it still drawn) is at the offset from the list’s top edge it had before; with none left, the scroll stays.',
    authority: 'Finding F4 of the 0.33 web usability audit; the maintainer’s brief of 2026-12-11 (anchor restore). anchorOf and anchoredScroll in crates/blyg-web/www/core.js.',
    limits: 'The scroll asked for, not the browser’s clamped one; drawList’s at-the-top policy is outside (see the file’s limits).',
  },
  owns: ['www/core.js#anchorOf', 'www/core.js#anchoredScroll'],
  histories: {
    arbitrary: listHistory,
    runs: RUNS,
    fixedSeeds: SEEDS,
    states: ['inserted above', 'anchor removed', 'nothing held'],
    constructed,
  },
  resolve,
  model,
  reached,
  driver,
  check: (plan, observations, expected) => {
    const broke = threw(observations);
    if (broke) return broke;
    const scroll = at(observations, 'scroll');
    if (expected.held === null) {
      return scroll === plan.scrollTop ? pass : violation('scroll', `nothing to hold, yet the scroll moved from ${plan.scrollTop} to ${scroll}`, 'A1', { actual: scroll, expected: plan.scrollTop });
    }
    const got = at(observations, 'offsets')[expected.held];
    return got === expected.offset
      ? pass
      : violation('offsets', `${expected.held} was ${expected.offset} px below the top edge and is now ${got}`, 'A1', { actual: got, expected: expected.offset });
  },
  calibrations: [
    {
      name: 'a list that resets to the top',
      law: 'A1',
      difference: 'is now',
      history: { constructed: 'posts arrive above' },
      driver: (plan, observe) => {
        observe('scroll', 0);
        observe('offsets', Object.fromEntries(layout(plan.after, 0).map((c) => [c.key, c.top - TOP])));
        observe('new above', 0);
      },
    },
    {
      name: 'a list that keeps its scroll',
      law: 'A1',
      difference: 'is now',
      history: { constructed: 'posts arrive above' },
      driver: (plan, observe) => {
        observe('scroll', plan.scrollTop);
        observe('offsets', Object.fromEntries(layout(plan.after, plan.scrollTop).map((c) => [c.key, c.top - TOP])));
        observe('new above', 0);
      },
    },
  ],
});

oracleProperty({
  id: 'A2 the new-posts count is what came in above',
  law: {
    statement: 'The "N new ↑" count after a redraw is the number of cards above the held card that were not drawn before (with no card held, every card not drawn before).',
    authority: 'The maintainer’s brief of 2026-12-11 (a small "N new ↑" pill). arrivedAbove in crates/blyg-web/www/core.js.',
    limits: 'The count of one redraw; drawList adds them up until the list is back at the top.',
  },
  owns: ['www/core.js#arrivedAbove'],
  histories: {
    arbitrary: listHistory,
    runs: RUNS,
    fixedSeeds: SEEDS,
    states: ['inserted above', 'anchor removed', 'nothing held'],
    constructed,
  },
  resolve,
  model,
  reached,
  driver,
  check: (plan, observations, expected) => {
    const broke = threw(observations);
    if (broke) return broke;
    const n = at(observations, 'new above');
    return n === expected.newAbove
      ? pass
      : violation('new above', `counted ${n} new above, the layout has ${expected.newAbove}`, 'A2', { actual: n, expected: expected.newAbove });
  },
  calibrations: [
    {
      name: 'a count of every new card, below too',
      law: 'A2',
      difference: 'counted',
      history: { constructed: 'posts arrive above' },
      driver: (plan, observe) => {
        observe('scroll', plan.scrollTop);
        observe('offsets', {});
        const old = new Set(plan.before.map((c) => c.key));
        observe('new above', plan.after.filter((c) => !old.has(c.key)).length + 1);
      },
    },
  ],
});
