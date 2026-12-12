// The web app's one door to the network, www/net.js, judged from outside.
//
// The page holds the owner's Studio session (an HttpOnly cookie the browser
// attaches to every same-origin request), so a request that leaves the
// blyg's owner API reaches whatever else that origin serves, as the owner.
// `call` sends only what `apiPath` accepts, and the paths come from the
// WebAssembly, which splices ids from the blyg and from other blygs into
// them. These laws say what the door promises:
//
// - L1: every path `apiPath` accepts, on a page with a mount, is sent to a
//   URL that the browser resolves under `{origin}{mount}/api/`, and that
//   still resolves there when its encoded slashes and backslashes (`%2F`,
//   `%5C`) are read as slashes (a server that decodes before it routes);
//   a refused path is sent nowhere.
// - L2: `apiPath` never throws, whatever it is handed, and accepts nothing
//   on a page without a mount.
// - L3: every path the Rust builds (a template from crates/blyg-web/src with
//   each id passed through `enc`) is accepted, for every id that isn't made
//   only of dots and whose parts between slashes and backslashes are
//   neither empty nor only dots.
// - L4: a page whose address names a mount that the URL parser would not
//   keep as it is (`//evil.example`, a dot segment, a backslash, anything
//   percent-encoded or encoded on the way) has no mount (MOUNT is null).
// - enc-model: the JavaScript model of `enc` (enc-model.mjs) agrees with the
//   table both Rust copies are pinned to (enc-vectors.json).
//
// Authority: the doc comments of `apiPath` and `mountOf` in www/net.js and
// of `mount_of` in src/api.rs (the one rule, copied into net.js); the
// maintainer's decision of 2026-12-04 approving these four laws, and the
// one of 2026-12-11 that the Rust refuses an id made only of dots (so L3's
// domain leaves those ids out).
//
// Judgement is independent of net.js (ORC-002): nothing here reuses its
// regular expressions. Where a request goes is decided by WHATWG URL
// parsing (`new URL`, which is what the browser does with the string
// `fetch` gets) and a prefix check.
//
// Limits, shared by every law here:
// - Node's URL parser stands in for the browser's. Both implement the WHATWG
//   URL Standard, and that sameness is a premise this file does not check
//   (ORC-014): a browser whose parser strips or folds something else would
//   need its own witness (scripts/browser-web-*-check.sh drive real ones).
// - The pages here are at https://blyg.example.com, with `fetch`,
//   `location` and `localStorage` stubbed (page.mjs). Redirects, the
//   service worker and the Studio's own routing are out of scope: L1 says
//   where a request is sent, not what answers it.

import fc from 'fast-check';
import { oracleProperty, pass, violation } from '@tanstack/oracles';
import { open, fetchesDuring, ORIGIN } from './page.mjs';
import { encModel, dotOnly } from './enc-model.mjs';
import table from './enc-vectors.json' with { type: 'json' };

const SEEDS = [1, 2, 3];
const RUNS = 200;

/** Mounts a real blyg can have: the host root, one segment, two. */
const MOUNTS = ['', '/blog', '/a/b-c'];
const pageOf = (mount) => mount + '/burrow/';

/** Where the browser sends what `fetch` is handed, on the page at `href`:
    origin and path, or null when it isn't a URL at all. */
function resolved(url, href) {
  try {
    const u = new URL(url, href);
    return { origin: u.origin, pathname: u.pathname };
  } catch {
    return null;
  }
}

/** Whether `to` is under the owner API of the blyg at `mount`. */
const underApi = (to, mount) => to !== null && to.origin === ORIGIN && to.pathname.startsWith(mount + '/api/');

/** `path` as a server that decodes `%2F` and `%5C` before it routes reads
    it: those as `/` in the path (not the query). */
const decodedSlashes = (path) => {
  const q = path.indexOf('?');
  const [p, rest] = q < 0 ? [path, ''] : [path.slice(0, q), path.slice(q)];
  return p.replace(/%2f|%5c/gi, '/') + rest;
};

// ------------------------------------------------------------------- L1
// Histories: a page (one of MOUNTS) and a path, built from a head and a
// list of pieces. The pieces are what the URL parser treats specially (dot
// segments, encoded dots and slashes, backslashes, TAB/LF/CR, which it
// deletes anywhere, C0 controls and spaces, which it trims from the ends,
// `?` and `#`, which end the path) mixed with arbitrary text, so the
// generated paths reach both sides of the boundary. The heads include
// paths that don't start with /api/ and absolute and scheme-relative URLs.
const PIECES = [
  '.', '..', '/', '//', '%2e', '%2E', '%2f', '%5c', '\\', '\t', '\n', '\r', '\0', ' ', '\x1f', '\x0b',
  '?', '#', '&', '=', ':', '@', '%', 'items', 'x',
];
const HEADS = ['/api/', '/api', '/', '', '/API/', '/api//', 'https://evil.example/api/', '//evil.example/api/'];
// Ordinary pieces are weighted up, so about half the generated paths are
// ones apiPath accepts and both sides of the boundary are searched.
const ORDINARY = ['items', 'x', '/', 'abc', '01H8', '.', '-', '_', '~', 'a.b', 'limit=1'];
const piece = fc.oneof(
  { weight: 6, arbitrary: fc.constantFrom(...ORDINARY) },
  { weight: 1, arbitrary: fc.constantFrom(...PIECES) },
  { weight: 1, arbitrary: fc.string({ unit: 'binary', maxLength: 4 }) },
);
const sentHistory = fc.record({
  mount: fc.constantFrom(...MOUNTS),
  head: fc.oneof({ weight: 6, arbitrary: fc.constant('/api/') }, { weight: 1, arbitrary: fc.constantFrom(...HEADS) }),
  pieces: fc.array(piece, { maxLength: 8 }),
});

/** Send `plan.path` through the door, as `call` does (a POST: a GET of a
    path read early would be answered without `fetch`), and record whether
    it was accepted and where each request it made goes. */
async function sendThroughCall(plan, observe) {
  const page = await open(pageOf(plan.mount));
  let accepted = true;
  const urls = await fetchesDuring(async () => {
    try {
      await page.net.call('POST', plan.path, undefined);
    } catch {
      accepted = false;
    }
  });
  observe('accepted', accepted);
  observe('requested', urls.map((u) => resolved(u, page.href)));
}

oracleProperty({
  id: 'L1 accepted paths stay under the owner API',
  law: {
    statement:
      'On a page with a mount, every path apiPath accepts makes call send exactly one request, which the browser resolves under {origin}{mount}/api/, and which resolves there too with its %2F and %5C read as slashes; a path it refuses is sent nowhere.',
    authority: 'apiPath and call in crates/blyg-web/www/net.js (their doc comments); maintainer decision 2026-12-04 (L1); the brief of 2026-12-11 (the %2F question: allow an encoded slash only if no route is reached that the path does not name).',
    limits:
      'Under /api/ is a prefix check: a path that resolves to another resource under /api/ (a dot segment inside it) is not caught here, only one that leaves it. Pages with a null mount are L2. The URL parser is Node’s (see the file’s limits).',
  },
  // `call` is the door it drives, but its headers, bodies and early reads
  // are no part of this law: it owns only the check.
  owns: ['www/net.js#apiPath'],
  histories: {
    arbitrary: sentHistory,
    runs: RUNS,
    fixedSeeds: SEEDS,
    states: ['accepted', 'escape-shaped', 'escape when decoded'],
    measured: ['refused'],
    constructed: [
      {
        name: 'a plain item path',
        enters: ['accepted'],
        build: (g) => ({ ...g, head: '/api/', pieces: ['items', '/', 'x'] }),
      },
      // The escapes the 2026-12-04 probe found, each as a shape the
      // generated pieces then extend.
      {
        name: 'dot dot then a query',
        enters: ['escape-shaped'],
        build: (g) => ({ ...g, head: '/api/', pieces: ['..', '?', ...g.pieces.slice(0, 6)] }),
      },
      {
        name: 'dot dot then a fragment',
        enters: ['escape-shaped'],
        build: (g) => ({ ...g, head: '/api/', pieces: ['..', '#', ...g.pieces.slice(0, 6)] }),
      },
      {
        name: 'a tab inside dot dot',
        enters: ['escape-shaped'],
        build: (g) => ({ ...g, head: '/api/', pieces: ['.', '\t', '.'] }),
      },
      {
        name: 'dot dot then a trailing space',
        enters: ['escape-shaped'],
        build: (g) => ({ ...g, head: '/api/', pieces: ['..', ' '] }),
      },
      {
        name: 'dot dot then a trailing control',
        enters: ['escape-shaped'],
        build: (g) => ({ ...g, head: '/api/', pieces: ['..', '\0'] }),
      },
      // An id holding `/..` (a remote blyg's), as enc writes it: harmless
      // to the URL parser, out of the API to a server that decodes first.
      {
        name: 'encoded slashes around dot dot',
        enters: ['escape when decoded'],
        build: (g) => ({ ...g, head: '/api/', pieces: ['x', '%2f', '..', '%2f', '..', '%5c', '..', '%2f'] }),
      },
      {
        name: 'an encoded dot dot then a query',
        enters: ['escape-shaped'],
        build: (g) => ({ ...g, head: '/api/', pieces: ['.', '%2e', '?', ...g.pieces.slice(0, 5)] }),
      },
    ],
  },
  resolve: (h) => ({ mount: h.mount, path: h.head + h.pieces.join('') }),
  // The owed place, from the plan alone: the blyg's origin and its API.
  model: (plan) => ({ origin: ORIGIN, under: plan.mount + '/api/' }),
  // `escape-shaped`: the path, sent as it is, would resolve outside the API
  // (what a door that accepts everything would do with it).
  reached: (plan, trace) => {
    const states = [];
    const accepted = trace.find((o) => o.checkpoint === 'accepted');
    if (accepted) states.push(accepted.value ? 'accepted' : 'refused');
    const href = ORIGIN + pageOf(plan.mount);
    if (!underApi(resolved(plan.mount + plan.path, href), plan.mount)) states.push('escape-shaped');
    else if (!underApi(resolved(plan.mount + decodedSlashes(plan.path), href), plan.mount)) states.push('escape when decoded');
    return states;
  },
  driver: sendThroughCall,
  check: (plan, observations, expected) => {
    const accepted = observations.find((o) => o.checkpoint === 'accepted')?.value;
    const requested = observations.find((o) => o.checkpoint === 'requested')?.value ?? [];
    if (!accepted) {
      return requested.length === 0
        ? pass
        : violation('requested', `a refused path was sent: ${JSON.stringify(requested)}`, 'L1', { actual: requested, expected: [] });
    }
    if (requested.length !== 1) {
      return violation('requested', `an accepted path made ${requested.length} requests`, 'L1', { actual: requested.length, expected: 1 });
    }
    const [to] = requested;
    if (!underApi(to, plan.mount)) {
      return violation(
        'requested',
        `accepted ${JSON.stringify(plan.path)}, which the browser sends to ${to ? to.origin + to.pathname : 'no URL'}, outside ${expected.origin}${expected.under}`,
        'L1',
        { actual: to, expected },
      );
    }
    const decoded = resolved(plan.mount + decodedSlashes(plan.path), ORIGIN + pageOf(plan.mount));
    if (!underApi(decoded, plan.mount)) {
      return violation(
        'accepted',
        `accepted ${JSON.stringify(plan.path)}, which a server reading %2F and %5C as slashes routes to ${decoded ? decoded.pathname : 'no URL'}, outside ${expected.under}`,
        'L1',
        { actual: decoded, expected },
      );
    }
    return pass;
  },
  calibrations: [
    {
      // An apiPath that accepts everything: the door sends the path as it is.
      name: 'a door that accepts every path',
      law: 'L1',
      difference: 'outside',
      history: { constructed: 'dot dot then a query' },
      driver: async (plan, observe) => {
        const page = await open(pageOf(plan.mount));
        observe('accepted', true);
        observe('requested', [resolved(plan.mount + plan.path, page.href)]);
      },
    },
  ],
});

// ------------------------------------------------------------------- L2
// Histories: a page (with a mount, or at an address whose mount net.js
// must refuse) and anything at all as the argument, strings and the paths
// L1 builds included.
const NO_MOUNT_PAGES = ['//evil.example/burrow/', '/a/../burrow/', '/./burrow/', '/%2e/burrow/', '/a\\b/burrow/', '/a//b/burrow/'];
const argHistory = fc.record({
  pathname: fc.constantFrom(...MOUNTS.map(pageOf), ...NO_MOUNT_PAGES),
  asPath: fc.boolean(),
  any: fc.oneof(fc.anything(), fc.string({ unit: 'binary', maxLength: 24 })),
  pieces: fc.array(piece, { maxLength: 6 }),
});

oracleProperty({
  id: 'L2 apiPath never throws and needs a mount',
  law: {
    statement: 'apiPath returns a boolean for any argument without throwing, and returns false on a page whose MOUNT is null.',
    authority: 'apiPath in crates/blyg-web/www/net.js (“none at all without a mount”); maintainer decision 2026-12-04 (L2).',
    limits:
      'Whether a page’s MOUNT is null is read from net.js (the premise); which addresses must have a null mount is L4. Arguments are fast-check’s `anything`, strings and /api/ paths: no proxies or objects whose getters throw.',
  },
  owns: ['www/net.js#apiPath'],
  histories: {
    arbitrary: argHistory,
    runs: RUNS,
    fixedSeeds: SEEDS,
    states: ['no mount', 'mount'],
    measured: ['accepted'],
    constructed: [
      { name: 'a page with no mount', enters: ['no mount'], build: (g) => ({ ...g, pathname: '//evil.example/burrow/' }) },
      { name: 'a page with a mount', enters: ['mount'], build: (g) => ({ ...g, pathname: '/blog/burrow/' }) },
    ],
  },
  // The argument: anything at all, or an /api/ path built from L1's pieces.
  resolve: (h) => ({ pathname: h.pathname, arg: h.asPath ? '/api/' + h.pieces.join('') : h.any }),
  model: () => ({ throws: false, type: 'boolean' }),
  driver: async (h, observe) => {
    const { net } = await open(h.pathname);
    observe('reach', net.MOUNT === null ? 'no mount' : 'mount');
    observe('mount is null', net.MOUNT === null);
    try {
      const r = net.apiPath(h.arg);
      observe('threw', false);
      observe('result', typeof r === 'boolean' ? r : `not a boolean: ${typeof r}`);
      if (r === true) observe('reach', 'accepted');
    } catch (e) {
      observe('threw', true);
      observe('result', String(e));
    }
  },
  check: (h, observations, expected) => {
    const at = (c) => observations.find((o) => o.checkpoint === c)?.value;
    if (at('threw') !== expected.throws) return violation('threw', `apiPath threw: ${at('result')}`, 'L2');
    if (typeof at('result') !== expected.type) return violation('result', `apiPath returned ${at('result')}`, 'L2');
    if (at('mount is null') && at('result') !== false) {
      return violation('result', 'apiPath accepted a path on a page with no mount', 'L2', { actual: at('result'), expected: false });
    }
    return pass;
  },
  calibrations: [
    {
      name: 'an apiPath that accepts without a mount',
      law: 'L2',
      difference: 'no mount',
      history: { constructed: 'a page with no mount' },
      driver: async (h, observe) => {
        observe('reach', 'no mount');
        observe('mount is null', true);
        observe('threw', false);
        observe('result', true);
        observe('reach', 'accepted');
      },
    },
  ],
});

// ------------------------------------------------------------------- L3
// Histories: a page, one of the path templates the Rust builds (each `{}`
// a path segment, each `{q}` a query value, both through `enc`), and the
// ids it splices in: minted-looking ids, arbitrary text (controls, `/`,
// `%`, non-ASCII), and the ids near the dot-only boundary. Every id is
// non-empty, as the contract's path parameters are (`minLength: 1` in
// openapi-current.json); an empty one would make `//`.
const TEMPLATES = [
  '/api/items/{}', // api.rs item_path
  '/api/items/{}/versions?limit=100', // web_changelog.rs
  '/api/items/{}/refresh', // parity/updates.rs
  '/api/items/{}/freshness', // parity/updates.rs upd_probe_path
  '/api/imports/{}/{}/history', // web_changelog.rs
  '/api/subscriptions/{}', // web_reading.rs
  '/api/hoppers/{}', // web_reading.rs
  '/api/hoppers/{}/items/{}/{}', // api.rs hopper_item
  '/api/reading/{}/{}/read', // api.rs
  '/api/signals/{}/{}', // web_reading.rs
  '/api/mentions/{}', // web_reading.rs
  '/api/authorizations/{}', // parity/access.rs
  '/api/media/{}', // writing.rs
  '/api/fork-options?id={q}&sub={q}', // writing.rs
  '/api/peek?origin={q}&id={q}', // web_reading.rs
  '/api/items?limit=100&cursor={q}', // api.rs Pager
];
const NEAR_DOTS = ['.', '..', '...', '..a', 'a..', '.a.', '%2e%2e', '.%2e', '\t', ' ', '/', '\\', '?', '#', '%'];
const id = fc.oneof(
  fc.string({ unit: fc.constantFrom(...'abcdefghijklmnopqrstuvwxyz0123456789_-'), minLength: 1, maxLength: 26 }),
  fc.string({ unit: 'binary', minLength: 1, maxLength: 12 }),
  fc.constantFrom(...NEAR_DOTS),
);
const builtHistory = fc.record({
  mount: fc.constantFrom(...MOUNTS),
  template: fc.constantFrom(...TEMPLATES),
  ids: fc.array(id, { minLength: 3, maxLength: 3 }),
});

/** The template with its ids filled in (through the model of `enc`), and
    what is outside L3's domain about them: a path segment that got an id
    made only of dots, or one holding `/` or `\\` with a part between them
    (or at an end) that is empty or only dots: read as slashes, those
    would be dot or empty segments. */
function build(h) {
  let i = 0;
  let dotSegment = false;
  let separator = false;
  const path = h.template.replace(/\{q?\}/g, (slot) => {
    const v = h.ids[i++];
    if (slot === '{}' && dotOnly(v)) dotSegment = true;
    if (slot === '{}' && /[/\\]/.test(v) && v.split(/[/\\]/).some((part) => part === '' || dotOnly(part))) separator = true;
    return encModel(v);
  });
  return { mount: h.mount, path, dotSegment, separator };
}

oracleProperty({
  id: 'L3 every path the Rust builds is accepted',
  law: {
    statement: 'On a page with a mount, apiPath accepts every path the Rust builds from its templates with ids passed through enc, unless an id in a path segment is made only of dots, or holds a slash or a backslash next to an empty or dot-only part.',
    authority: 'apiPath in crates/blyg-web/www/net.js; enc and the path builders in crates/blyg-web/src; maintainer decisions 2026-12-04 (L3) and 2026-12-11 (the Rust refuses a dot-only id).',
    limits:
      'enc is modelled in JS (enc-model.mjs); its match to the Rust is pinned only on the enc-vectors.json table (ORC-014). TEMPLATES is copied from crates/blyg-web/src by hand: a new template is not judged until it is added here. Dot-only ids in a path segment are outside the domain: the Rust refuses them, and apiPath refusing them is L1’s business. An id holding `/` or `\\` is in the domain (widened 2026-12-12, the %2F question: the contract allows any non-empty remoteId, a remote blyg’s blyg:id reaches the studio unchecked, and the studio’s routes decode %2F in a segment to the stored id, so `PUT /api/reading/{sub}/a%2Fb/read` marks the row `a/b`), unless a part of it between slashes is empty or only dots: read as a slash by a server that decodes first, that would be an empty or dot segment, and apiPath refuses it (L1’s decoded reading). Such an id’s path is refused, not sent elsewhere.',
  },
  owns: ['www/net.js#apiPath'],
  histories: {
    arbitrary: builtHistory,
    runs: RUNS,
    fixedSeeds: SEEDS,
    states: ['owed', 'dot-only id', 'separator id'],
    constructed: [
      { name: 'a minted item id', enters: ['owed'], build: (g) => ({ ...g, template: '/api/items/{}', ids: ['item01', 'b', 'c'] }) },
      { name: 'ids with special characters', enters: ['owed'], build: (g) => ({ ...g, template: '/api/signals/{}/{}', ids: ['a?#%\t :@', '..a', 'c'] }) },
      { name: 'a dot-only id in a path segment', enters: ['dot-only id'], build: (g) => ({ ...g, template: '/api/items/{}', ids: ['..', ...g.ids.slice(1)] }) },
      { name: 'an id with a slash in a path segment', enters: ['owed'], build: (g) => ({ ...g, template: '/api/reading/{}/{}/read', ids: ['s1', 'a/b\\c', g.ids[2]] }) },
      { name: 'an id with a slash next to dots', enters: ['separator id'], build: (g) => ({ ...g, template: '/api/items/{}', ids: ['a/../b', ...g.ids.slice(1)] }) },
    ],
  },
  resolve: build,
  model: (plan) => ({ owed: !plan.dotSegment && !plan.separator }),
  reached: (plan) => [plan.dotSegment ? 'dot-only id' : plan.separator ? 'separator id' : 'owed'],
  driver: async (plan, observe) => {
    const { net } = await open(pageOf(plan.mount));
    observe('accepted', net.apiPath(plan.path));
  },
  check: (plan, observations, expected) => {
    const accepted = observations.find((o) => o.checkpoint === 'accepted')?.value;
    if (expected.owed && accepted !== true) {
      return violation('accepted', `refused the Rust's path ${JSON.stringify(plan.path)}`, 'L3', { actual: accepted, expected: true });
    }
    return pass;
  },
  calibrations: [
    {
      name: 'a door that refuses every path',
      law: 'L3',
      difference: 'refused',
      history: { constructed: 'a minted item id' },
      driver: (plan, observe) => observe('accepted', false),
    },
  ],
});

// ------------------------------------------------------------------- L4
// Histories: the segments of the mount a page's address names (the app is
// served at {mount}/burrow/), from text the URL parser rewrites (empty and
// dot segments, encoded dots, backslashes, controls, `?`, `#`, non-ASCII)
// and arbitrary text. An empty first segment gives `//host`.
const mountSeg = fc.oneof(
  fc.constantFrom('', '.', '..', '%2e', '%2E%2e', 'evil.example', 'blog', 'a\\b', 'x:y', '@', '?', '#', '\t', ' ', '~', 'é', 'a-b_c.d'),
  fc.string({ unit: 'binary', maxLength: 5 }),
);
const mountHistory = fc.record({ segs: fc.array(mountSeg, { maxLength: 4 }) });

/** Whether `mount`, put in front of a path, is kept as it is by the URL
    parser on the blyg's origin: same origin, same path. */
function kept(mount) {
  const to = resolved(mount + '/api/x', ORIGIN + '/');
  return to !== null && to.origin === ORIGIN && to.pathname === mount + '/api/x';
}

oracleProperty({
  id: 'L4 a mount never leaves the blyg',
  law: {
    statement: 'mountOf gives null for a page address whose mount the URL parser would not keep as it is (another host, a dot segment, a backslash, anything encoded or re-encoded).',
    authority: 'mountOf in crates/blyg-web/www/net.js and mount_of in crates/blyg-web/src/api.rs (their doc comments); maintainer decision 2026-12-04 (L4).',
    limits:
      'One direction only: a mount the parser keeps may still be refused (net.js allows only letters, digits and -._~). The mount is the text before the last /burrow/ in the address, as the app is served.',
  },
  owns: ['www/net.js#mountOf'],
  histories: {
    arbitrary: mountHistory,
    runs: RUNS,
    fixedSeeds: SEEDS,
    states: ['rewritten', 'kept'],
    constructed: [
      { name: 'another host', enters: ['rewritten'], build: (g) => ({ segs: ['', 'evil.example', ...g.segs.slice(0, 2)] }) },
      { name: 'a dot segment', enters: ['rewritten'], build: (g) => ({ segs: ['blog', '..', ...g.segs.slice(0, 2)] }) },
      { name: 'a plain mount', enters: ['kept'], build: () => ({ segs: ['blog'] }) },
    ],
  },
  resolve: (h) => {
    const pathname = h.segs.map((s) => '/' + s).join('') + '/burrow/';
    return { pathname, mount: pathname.slice(0, pathname.lastIndexOf('/burrow/')) };
  },
  model: (plan) => ({ mustBeNull: !kept(plan.mount) }),
  reached: (plan, trace, expected) => [expected.mustBeNull ? 'rewritten' : 'kept'],
  // mountOf itself, on one page: a page per address would import net.js
  // hundreds of times, slow enough under the gap check that its idle cut
  // ("no progress") ended runs and killed mutants L4 never judged. That the
  // page's MOUNT is mountOf(its address) is L2's premise, which its
  // no-mount pages exercise.
  driver: async (plan, observe) => {
    const { net } = await open(pageOf(''));
    observe('MOUNT', net.mountOf(plan.pathname));
  },
  check: (plan, observations, expected) => {
    const mount = observations.find((o) => o.checkpoint === 'MOUNT')?.value;
    if (expected.mustBeNull && mount !== null) {
      return violation('MOUNT', `the page at ${JSON.stringify(plan.pathname)} took the mount ${JSON.stringify(mount)}`, 'L4', { actual: mount, expected: null });
    }
    return pass;
  },
  calibrations: [
    {
      name: 'a mountOf that takes any mount',
      law: 'L4',
      difference: 'took the mount',
      history: { constructed: 'another host' },
      driver: (plan, observe) => observe('MOUNT', plan.mount),
    },
  ],
});

// ------------------------------------------------------------ enc-model
// The premise L3 rests on: the model of `enc` gives what the Rust gives.
// Histories: every row of enc-vectors.json, whose second column the Rust
// tests check against both Rust copies.
oracleProperty({
  id: 'enc-model agrees with the Rust table',
  law: {
    statement: 'For every id in enc-vectors.json, the JS model of enc gives the encoding the table records for the Rust.',
    authority: 'enc in crates/blyg-web/src/api.rs and crates/blyg-core/src/api/mod.rs; the WHATWG application/x-www-form-urlencoded byte serializer.',
    limits: 'Agreement on the table’s rows only (ORC-014): the model and the Rust may still differ on an id the table lacks.',
  },
  histories: { enumerated: table.vectors },
  label: ([id]) => JSON.stringify(id),
  model: ([id]) => encModel(id),
  driver: ([, rust], observe) => observe('rust enc', rust),
  check: ([id], observations, expected) => {
    const rust = observations.find((o) => o.checkpoint === 'rust enc')?.value;
    return rust === expected
      ? pass
      : violation('rust enc', `enc(${JSON.stringify(id)}): the Rust gives ${rust}, the model ${expected}`, 'enc-model', { actual: expected, expected: rust });
  },
});
