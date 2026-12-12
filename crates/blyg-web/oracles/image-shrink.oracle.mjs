// Images made smaller before they're sent (www/image-shrink.js
// `shrinkImage`, with `shrinkPlan`, `chooseResult`, `renamed`), judged
// with a model codec.
//
// - S1: an upload never grows: what is sent is the file chosen, or an
//   encoding of it strictly smaller.
// - S2: a GIF or an SVG goes as it is, never re-encoded; so does an image
//   within both limits (longest side ≤ 2400 px, ≤ 5 MB).
// - S3: over a limit, what is sent is at most 2400 px on its longest
//   side and is the smallest encoding tried (or the file, if none was
//   smaller); it fits under 5 MB whenever an encoding tried did; an
//   encoding counts only in the type it was asked for; a PNG whose own
//   encoding is still over 5 MB is tried as WebP at 0.9; JPEG and WebP
//   are asked at 0.85, PNG losslessly.
// - S4: a resize keeps the aspect ratio within a pixel.
//
// Authority: blygger-studio 0.78's src/ui/image-shrink.ts (MAX_EDGE 2400,
// UPLOAD_LIMIT 5 MB, quality 0.85, the PNG → WebP 0.9 retry, a blob counts
// only in the type asked), and the maintainer's brief of 2026-12-11 for
// the web port ("keep the result only if it is smaller"; "it never grows a
// file; GIF and SVG pass through; over a limit, the result fits or is the
// best encoding tried; the aspect ratio is kept within a pixel").
//
// Judgement is independent of image-shrink.js (ORC-002): the model
// computes the limits, the target size and the expected tries itself, and
// the codec is a model whose sizes come from the history.
//
// Limits:
// - The codec is a model (sizes proportional to the pixels, per type and
//   quality, with failures and a browser that answers in another type).
//   That a real canvas behaves within it is a premise: the browser checks
//   (scripts/browser-web-*-check.sh) drive a real one.
// - The page's wrapping of the result in a File is replaced by a plain
//   object (`wrap`); renaming is judged only as "the extension matches".
// - Known survivors (oracle-gaps): a zero-sized decode (`!(width > 0)`) and
//   `renamed`'s unknown type are guards no history reaches (the codec model
//   never answers 0 px; only JPEG, PNG and WebP are renamed); a tie between
//   two encodings of the same size (`<` → `<=` in `chooseResult`'s scan)
//   sends either, and the laws allow both; the GIF and SVG guard is in both
//   `shrinkImage` and `shrinkPlan`, so removing one alone changes nothing.
//   A first PNG encoding answered in another type never happens in the
//   model (only WebP is answered as PNG), so `attempt`'s null for it is
//   unreached; the page's default `wrap` is replaced.

import fc from 'fast-check';
import { oracleProperty, pass, violation } from '@tanstack/oracles';
import { shrinkImage } from '../www/image-shrink.js';

const SEEDS = [1, 2, 3];
const RUNS = 300;
const EDGE = 2400;
const LIMIT = 5 * 1024 * 1024;
const TYPES = ['image/jpeg', 'image/png', 'image/webp', 'image/gif', 'image/svg+xml'];
const EXT = { 'image/jpeg': 'jpg', 'image/png': 'png', 'image/webp': 'webp' };

const history = fc.record({
  type: fc.constantFrom(...TYPES),
  width: fc.integer({ min: 1, max: 9000 }),
  height: fc.integer({ min: 1, max: 9000 }),
  size: fc.integer({ min: 1, max: 14 * 1024 * 1024 }),
  // bytes per pixel the model codec writes, per type asked
  bpp: fc.record({ jpeg: fc.double({ min: 0.05, max: 3, noNaN: true }), png: fc.double({ min: 0.2, max: 6, noNaN: true }), webp: fc.double({ min: 0.03, max: 2, noNaN: true }) }),
  fails: fc.constantFrom('none', 'none', 'none', 'encode', 'decode', 'other-type'),
});

const resolve = (h) => ({ ...h, file: { type: h.type, size: h.size, name: 'photo.HEIC' } });

/** The model's own reading of the limits and the target. */
function model(plan) {
  const resizable = ['image/jpeg', 'image/png', 'image/webp'].includes(plan.type);
  const longest = Math.max(plan.width, plan.height);
  const over = resizable && (longest > EDGE || plan.size > LIMIT);
  const k = longest > EDGE ? EDGE / longest : 1;
  return { resizable, over, target: { w: plan.width * k, h: plan.height * k } };
}

function reached(plan, trace, expected) {
  const s = [];
  if (!expected.resizable) s.push('passes through by type');
  else if (!expected.over) s.push('within the limits');
  else {
    s.push('over a limit');
    if (plan.type === 'image/png') s.push('png over');
    if (plan.fails !== 'none') s.push('codec trouble');
  }
  return s;
}

const short = (t) => t.split('/')[1];

async function driver(plan, observe) {
  const calls = [];
  const codec = {
    async decode() {
      if (plan.fails === 'decode') throw new Error('undecodable');
      return { width: plan.width, height: plan.height, image: {} };
    },
    async encode(image, width, height, type, quality) {
      calls.push({ type, quality, width, height });
      if (plan.fails === 'encode') return null;
      const answered = plan.fails === 'other-type' && type !== 'image/jpeg' ? 'image/png' : type;
      const bpp = plan.bpp[short(answered)] ?? 1;
      return { type: answered, asked: type, size: Math.max(1, Math.round(width * height * bpp)), width, height };
    },
  };
  try {
    const out = await shrinkImage(plan.file, codec, (blob, name) => ({ ...blob, name }));
    observe('calls', calls);
    observe('result', out === plan.file ? { same: true } : { same: false, ...out });
  } catch (e) {
    observe('threw', String(e?.message ?? e));
  }
}

const at = (o, c) => o.find((x) => x.checkpoint === c)?.value;
const threw = (o, law) => {
  const t = at(o, 'threw');
  return t === undefined ? null : violation('threw', `image-shrink.js threw: ${t}`, law, { actual: t, expected: 'no throw' });
};

const constructed = [
  { name: 'a gif too big', enters: ['passes through by type'], build: () => ({ type: 'image/gif', width: 5000, height: 3000, size: 9_000_000, bpp: { jpeg: 1, png: 1, webp: 1 }, fails: 'none' }) },
  { name: 'a phone photo', enters: ['over a limit'], build: () => ({ type: 'image/jpeg', width: 4032, height: 3024, size: 6_000_000, bpp: { jpeg: 0.4, png: 3, webp: 0.3 }, fails: 'none' }) },
  { name: 'a big png screenshot', enters: ['over a limit', 'png over'], build: () => ({ type: 'image/png', width: 2000, height: 2000, size: 9_000_000, bpp: { jpeg: 0.5, png: 2, webp: 0.2 }, fails: 'none' }) },
  { name: 'a png the browser answers in png', enters: ['over a limit', 'png over', 'codec trouble'], build: () => ({ type: 'image/png', width: 3000, height: 2000, size: 9_000_000, bpp: { jpeg: 0.5, png: 2, webp: 0.2 }, fails: 'other-type' }) },
  { name: 'a small jpeg', enters: ['within the limits'], build: () => ({ type: 'image/jpeg', width: 1200, height: 800, size: 300_000, bpp: { jpeg: 1, png: 1, webp: 1 }, fails: 'none' }) },
  { name: 'at both limits exactly', enters: ['within the limits'], build: () => ({ type: 'image/jpeg', width: 2400, height: 1600, size: 5 * 1024 * 1024, bpp: { jpeg: 1, png: 1, webp: 1 }, fails: 'none' }) },
  { name: 'an encoding the same size as the file', enters: ['over a limit'], build: () => ({ type: 'image/jpeg', width: 3000, height: 2000, size: 3_840_000, bpp: { jpeg: 1, png: 1, webp: 1 }, fails: 'none' }) },
  { name: 'a png encoding exactly at the limit', enters: ['over a limit', 'png over'], build: () => ({ type: 'image/png', width: 2048, height: 2048, size: 9_000_000, bpp: { jpeg: 1, png: 1.25, webp: 1 }, fails: 'none' }) },
  { name: 'a wide compressible image that would grow', enters: ['over a limit'], build: () => ({ type: 'image/webp', width: 6000, height: 100, size: 20_000, bpp: { jpeg: 1, png: 1, webp: 1 }, fails: 'none' }) },
];
const histories = { arbitrary: history, runs: RUNS, fixedSeeds: SEEDS, states: ['passes through by type', 'within the limits', 'over a limit', 'png over', 'codec trouble'], constructed };
const common = { histories, resolve, model, reached, driver };
const AUTH = 'blygger-studio 0.78 src/ui/image-shrink.ts; the maintainer’s brief of 2026-12-11. crates/blyg-web/www/image-shrink.js.';
const LIMITS = 'A model codec stands in for the canvas (see the file’s limits).';

oracleProperty({
  ...common,
  id: 'S1 an upload never grows',
  owns: ['www/image-shrink.js#shrinkImage', 'www/image-shrink.js#chooseResult'],
  law: { statement: 'What is sent is the file chosen, or an encoding of it strictly smaller.', authority: AUTH, limits: LIMITS },
  check: (plan, o) => {
    const broke = threw(o, 'S1');
    if (broke) return broke;
    const r = at(o, 'result');
    return r.same || r.size < plan.size ? pass : violation('result', `sent ${r.size} bytes for a ${plan.size}-byte file`, 'S1', { actual: r.size, expected: `< ${plan.size}` });
  },
  calibrations: [{
    name: 'always the re-encoding',
    law: 'S1',
    difference: 'sent',
    history: { constructed: 'a wide compressible image that would grow' },
    driver: (plan, observe) => { observe('calls', []); observe('result', { same: false, size: plan.size * 3, width: 2400, height: 40, type: plan.type, asked: plan.type, name: 'photo.webp' }); },
  }],
});

oracleProperty({
  ...common,
  id: 'S2 GIF, SVG and small images go as they are',
  owns: ['www/image-shrink.js#shrinkImage', 'www/image-shrink.js#shrinkPlan'],
  law: { statement: 'A GIF or an SVG, and any image within both limits, is sent as it is and never re-encoded.', authority: AUTH, limits: LIMITS },
  check: (plan, o, expected) => {
    const broke = threw(o, 'S2');
    if (broke) return broke;
    if (expected.over) return pass;
    const r = at(o, 'result');
    const calls = at(o, 'calls');
    return r.same && calls.length === 0 ? pass : violation('result', `a ${plan.type} within its rights was re-encoded (${calls.length} encodings)`, 'S2', { actual: calls, expected: 'untouched' });
  },
  calibrations: [{
    name: 'a gif re-encoded',
    law: 'S2',
    difference: 're-encoded',
    history: { constructed: 'a gif too big' },
    driver: (plan, observe) => { observe('calls', [{ type: 'image/gif' }]); observe('result', { same: false, size: 1, width: 2400, height: 1440, type: 'image/gif', asked: 'image/gif' }); },
  }],
});

oracleProperty({
  ...common,
  id: 'S3 over a limit, the best encoding tried',
  owns: ['www/image-shrink.js#shrinkImage', 'www/image-shrink.js#shrinkPlan', 'www/image-shrink.js#chooseResult', 'www/image-shrink.js#renamed'],
  law: {
    statement: 'Over a limit, what is sent is at most 2400 px on its longest side, is the smallest encoding tried in the type asked (or the file, if none was smaller), and fits under 5 MB whenever an encoding tried did; a PNG still over 5 MB is tried as WebP at 0.9; JPEG and WebP are asked at 0.85, PNG losslessly.',
    authority: AUTH,
    limits: LIMITS,
  },
  check: (plan, o, expected) => {
    const broke = threw(o, 'S3');
    if (broke) return broke;
    if (!expected.over) return pass;
    const r = at(o, 'result');
    const calls = at(o, 'calls');
    const no = (why, actual, want) => violation('result', why, 'S3', { actual, expected: want });
    if (plan.fails === 'decode') return r.same ? pass : no('an image that couldn’t be read was changed', r, 'the file');
    const first = calls[0];
    if (!first || first.type !== plan.type) return no(`first asked for ${first?.type}, not ${plan.type}`, first, plan.type);
    const wantQ = plan.type === 'image/png' ? undefined : 0.85;
    if (first.quality !== wantQ) return no(`asked ${plan.type} at ${first.quality}`, first.quality, wantQ);
    if (Math.max(first.width, first.height) > EDGE) return no(`asked for ${first.width}×${first.height}`, first, `≤ ${EDGE}`);
    // What the model codec gave, in the types asked.
    const got = calls.map((c) => {
      if (plan.fails === 'encode') return null;
      const answered = plan.fails === 'other-type' && c.type !== 'image/jpeg' ? 'image/png' : c.type;
      return answered === c.type ? Math.max(1, Math.round(c.width * c.height * plan.bpp[short(answered)])) : null;
    });
    const pngOver = plan.type === 'image/png' && (got[0] === null || got[0] > LIMIT);
    const webp = calls.find((c) => c.type === 'image/webp' && c.quality === 0.9);
    if (pngOver && !webp) return no('a PNG still over 5 MB wasn’t tried as WebP at 0.9', calls, 'a WebP 0.9 try');
    if (!pngOver && calls.length !== 1) return no(`tried ${calls.length} encodings where one was enough`, calls, 'one try');
    const valid = got.filter((g) => g !== null);
    const best = valid.length ? Math.min(...valid) : null;
    if (best !== null && best < plan.size) {
      if (r.same) return no(`kept the ${plan.size}-byte file over a ${best}-byte encoding`, r, best);
      if (r.size !== best) return no(`sent ${r.size} bytes, the smallest tried was ${best}`, r.size, best);
      if (r.type !== r.asked) return no(`sent a ${r.type} asked as ${r.asked}`, r.type, r.asked);
      if (!r.name.endsWith(`.${EXT[r.type]}`)) return no(`named ${r.name} for a ${r.type}`, r.name, EXT[r.type]);
      if (valid.some((g) => g <= LIMIT) && r.size > LIMIT) return no('over 5 MB though an encoding fitted', r.size, LIMIT);
    } else if (!r.same) return no('sent an encoding no smaller than the file', r, 'the file');
    return pass;
  },
  calibrations: [{
    name: 'a PNG never tried as WebP',
    law: 'S3',
    difference: 'WebP at 0.9',
    history: { constructed: 'a big png screenshot' },
    driver: (plan, observe) => { observe('calls', [{ type: 'image/png', quality: undefined, width: 2000, height: 2000 }]); observe('result', { same: true }); },
  }],
});

oracleProperty({
  ...common,
  id: 'S4 a resize keeps the shape',
  owns: ['www/image-shrink.js#shrinkPlan'],
  law: { statement: 'A resized image keeps the aspect ratio within a pixel.', authority: AUTH, limits: LIMITS },
  check: (plan, o) => {
    const broke = threw(o, 'S4');
    if (broke) return broke;
    for (const c of at(o, 'calls')) {
      const offW = Math.abs(c.width - c.height * (plan.width / plan.height));
      const offH = Math.abs(c.height - c.width * (plan.height / plan.width));
      if (offW > 1 && offH > 1) return violation('calls', `${plan.width}×${plan.height} encoded as ${c.width}×${c.height}`, 'S4', { actual: [c.width, c.height], expected: plan.width / plan.height });
    }
    return pass;
  },
  calibrations: [{
    name: 'squashed to a square',
    law: 'S4',
    difference: 'encoded as',
    history: { constructed: 'a phone photo' },
    driver: (plan, observe) => { observe('calls', [{ type: plan.type, quality: 0.85, width: 2400, height: 2400 }]); observe('result', { same: true }); },
  }],
});
