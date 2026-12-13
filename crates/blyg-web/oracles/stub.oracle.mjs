// The passage stub (www/stub.js `stubOnBlyg`), judged from outside against
// a model blyg.
//
// - P1: with a passage the blyg can make, one request: the passage as
//   `selection`; no note; the blyg's draft opens.
// - P2: a passage the blyg refuses (not matched, or any other refusal but
//   sign-in) is followed by exactly one request for the whole post (no
//   `selection`), after exactly one note in studio's words; what opens is
//   that second answer's.
// - P3: nothing is sent when the stub is made here (nothing selected, the
//   demo, offline, your own post), and nothing more after a 401, which
//   asks to sign in.
// - P4: what the reader is left reading says what was made: the stub
//   quoting the passage ("A stub quoting that passage"), or, when it fell
//   back, studio's note that it quotes the whole post, which nothing
//   shown after it covers (the 0.34.0 web pass, I2).
//
// Authority: blygger-studio 0.80.0's CHANGELOG ("Select a passage, then
// stub") and `src/ui/reading.tsx` `stub`: `openDraft({mode: 'response',
// source, selection})`, and on a throw the toast, then `openDraft({mode:
// 'response', source})`.
//
// Judgement is independent of stub.js (ORC-002): the model says, from the
// history alone, which requests must go and what must come back, and the
// check reads the calls the model blyg saw.
//
// Limits: the requests' bodies and the answers' reading are Burrow's Rust
// (src/read_api.rs `rd_stub_request`, `rd_stub_whole_request`,
// `rd_stub_answer`), judged by src/web080_tests.rs; here a stand-in `B`
// answers in their shapes, so these laws judge the sequencing only.

import fc from 'fast-check';
import { oracleProperty, pass, violation } from '@tanstack/oracles';
import { stubOnBlyg, stubSaid } from '../www/stub.js';

const SEEDS = [1, 2, 3];
const RUNS = 300;
const NOTE = 'That passage could not be matched to the version this node holds, so the stub quotes the whole post. Choose the passage in the stub editor.';
const KEY = 'sub-a|01txdes0000000000000000000';

const history = fc.record({
  // The stub is made on the blyg at all (live, online, someone else's post).
  onBlyg: fc.boolean(),
  passage: fc.constantFrom('', '   ', 'the spring tide', ' runs high '),
  first: fc.constantFrom(200, 201, 300, 422, 409, 401, 500),
  second: fc.constantFrom(200, 201, 300, 401, 500),
  // The Rust says the whole post is to be made here after all (it went
  // offline between the two asks).
  wholeHere: fc.boolean(),
  // How a refusal's words come back: with its text, or without.
  worded: fc.boolean(),
});

const resolve = (h) => ({ ...h, sent: h.onBlyg && h.passage.trim() !== '' });
const ok = (status) => status >= 200 && status <= 299;
const REFUSED = 'The blyg refused it';

function model(plan) {
  const selection = plan.passage.trim();
  if (!plan.sent) return { calls: 0, selection: null, notes: 0, result: 'local' };
  if (plan.first === 401) return { calls: 1, selection, notes: 0, result: 'signIn' };
  if (ok(plan.first)) return { calls: 1, selection, notes: 0, result: 'id' };
  if (plan.wholeHere) return { calls: 1, selection, notes: 0, result: 'local' };
  const result = ok(plan.second) ? 'id' : plan.second === 401 ? 'signIn' : 'error';
  return { calls: 2, selection, notes: 1, result, words: plan.worded ? 'refused' : REFUSED };
}

function reached(plan) {
  if (!plan.sent) return ['made here'];
  if (plan.first === 401) return ['sign in'];
  if (ok(plan.first)) return ['matched'];
  if (plan.wholeHere) return ['made here after all'];
  return [ok(plan.second) ? 'whole post' : 'whole post refused'];
}

/** A stand-in for the Rust's answers, in their shapes. */
function fakeB(plan) {
  const body = (selection) => ({ mode: 'response', source: { subscriptionId: 'sub-a', remoteId: '01txdes0000000000000000000' }, ...(selection === undefined ? {} : { selection }) });
  return {
    rd_stub_request: (key, passage) => JSON.stringify(plan.onBlyg && passage.trim() ? { req: { method: 'POST', path: '/api/items', body: body(passage.trim()) } } : { local: true }),
    rd_stub_whole_request: () => JSON.stringify(plan.onBlyg && !plan.wholeHere ? { req: { method: 'POST', path: '/api/items', body: body(undefined) }, toast: NOTE } : { local: true }),
    rd_stub_answer: (status) => JSON.stringify(ok(status) ? { id: 'local-1' } : { error: plan.worded ? { text: 'refused' } : { code: 'other' } }),
  };
}

async function driver(plan, observe) {
  const calls = [];
  const notes = [];
  const statuses = [plan.first, plan.second];
  const call = async (method, path, body) => {
    calls.push({ method, path, body });
    const status = statuses[calls.length - 1] ?? 500;
    return { status, body: '{}' };
  };
  try {
    const out = await stubOnBlyg(KEY, plan.passage, { B: fakeB(plan), call, note: (t) => notes.push(t) });
    observe('calls', calls);
    observe('notes', notes);
    observe('result', out);
    // What a caller shows after the note: the reader is left reading the
    // last thing shown.
    const said = stubSaid(out);
    observe('shown', [...notes, ...(said ? [said] : [])].at(-1) ?? null);
  } catch (e) {
    observe('threw', String(e?.message ?? e));
  }
}

const at = (o, c) => o.find((x) => x.checkpoint === c)?.value;
const kind = (r) => (r?.local ? 'local' : r?.signIn ? 'signIn' : r?.id ? 'id' : r?.error ? 'error' : 'nothing');

const h = (o) => ({ onBlyg: true, passage: 'the spring tide', first: 201, second: 201, wholeHere: false, worded: true, ...o });
const constructed = [
  { name: 'nothing selected', enters: ['made here'], build: () => h({ passage: '   ' }) },
  { name: 'a matched passage', enters: ['matched'], build: () => h({ second: 500 }) },
  { name: 'an unmatched passage', enters: ['whole post'], build: () => h({ first: 422 }) },
  { name: 'the whole post refused too', enters: ['whole post refused'], build: () => h({ passage: ' runs high ', first: 409, second: 500, worded: false }) },
  { name: 'signed out', enters: ['sign in'], build: () => h({ first: 401 }) },
  { name: 'offline between the asks', enters: ['made here after all'], build: () => h({ first: 300, wholeHere: true }) },
];

const histories = { arbitrary: history, runs: RUNS, fixedSeeds: SEEDS, states: ['made here', 'matched', 'whole post', 'whole post refused', 'sign in', 'made here after all'], constructed };
const common = { histories, resolve, model, reached, driver };

function threw(o, law) {
  const t = at(o, 'threw');
  return t === undefined ? null : violation('threw', `stub.js threw: ${t}`, law, { actual: t, expected: 'no throw' });
}

oracleProperty({
  id: 'P1 a matched passage is one request with the selection',
  law: {
    statement: 'With a passage the blyg makes, one request goes, carrying the passage (trimmed) as `selection`, no note is shown, and the blyg’s draft opens.',
    authority: 'blygger-studio 0.80.0 CHANGELOG, “Select a passage, then stub”; src/ui/reading.tsx `stub` (other repo: blygger-studio).',
    limits: 'The body’s other fields are the Rust’s (src/web080_tests.rs).',
  },
  owns: ['www/stub.js#stubOnBlyg'],
  ...common,
  check: (plan, o, expected) => {
    const broke = threw(o, 'P1');
    if (broke) return broke;
    if (!plan.sent) return pass;
    const calls = at(o, 'calls');
    const first = calls[0];
    if (!first || first.body?.selection !== expected.selection) return violation('calls', `the first request’s selection is ${JSON.stringify(first?.body?.selection)}`, 'P1', { actual: first, expected: expected.selection });
    if (ok(plan.first)) {
      if (calls.length !== 1) return violation('calls', `${calls.length} requests for a matched passage`, 'P1', { actual: calls.length, expected: 1 });
      if (at(o, 'notes').length) return violation('notes', 'a note for a matched passage', 'P1', { actual: at(o, 'notes'), expected: [] });
      if (kind(at(o, 'result')) !== 'id') return violation('result', `the result is ${kind(at(o, 'result'))}, not the draft`, 'P1', { actual: at(o, 'result'), expected: 'id' });
    }
    return pass;
  },
  calibrations: [
    {
      name: 'the whole post asked for a matched passage',
      law: 'P1',
      difference: 'requests for a matched passage',
      history: { constructed: 'a matched passage' },
      driver: (plan, observe) => {
        observe('calls', [{ body: { selection: 'the spring tide' } }, { body: {} }]);
        observe('notes', []);
        observe('result', { id: 'x' });
      },
    },
  ],
});

oracleProperty({
  id: 'P2 a refused passage falls back to the whole post once, saying why',
  law: {
    statement: 'A passage the blyg refuses (but for a 401) is followed by exactly one request without `selection`, after exactly one note in studio’s words; the result is that second answer’s.',
    authority: 'blygger-studio 0.80.0 src/ui/reading.tsx `stub`: catch → toast → `openDraft({mode: \'response\', source})` (other repo: blygger-studio).',
    limits: 'Which statuses mean “not matched” isn’t distinguished, as studio’s catch doesn’t.',
  },
  owns: ['www/stub.js#stubOnBlyg'],
  ...common,
  check: (plan, o, expected) => {
    const broke = threw(o, 'P2');
    if (broke) return broke;
    if (expected.calls !== 2) return pass;
    const calls = at(o, 'calls');
    if (calls.length !== 2) return violation('calls', `${calls.length} requests after a refusal`, 'P2', { actual: calls.length, expected: 2 });
    if ('selection' in (calls[1].body ?? {})) return violation('calls', 'the fallback still carries a selection', 'P2', { actual: calls[1].body, expected: 'no selection' });
    const notes = at(o, 'notes');
    if (notes.length !== 1 || notes[0] !== NOTE) return violation('notes', `notes ${JSON.stringify(notes)}`, 'P2', { actual: notes, expected: [NOTE] });
    if (kind(at(o, 'result')) !== expected.result) return violation('result', `the result is ${kind(at(o, 'result'))}`, 'P2', { actual: at(o, 'result'), expected: expected.result });
    if (expected.result === 'error' && at(o, 'result').error !== expected.words) return violation('result', `the refusal reads “${at(o, 'result').error}”`, 'P2', { actual: at(o, 'result').error, expected: expected.words });
    return pass;
  },
  calibrations: [
    {
      name: 'a refusal shown as an error, no fallback',
      law: 'P2',
      difference: 'requests after a refusal',
      history: { constructed: 'an unmatched passage' },
      driver: (plan, observe) => {
        observe('calls', [{ body: { selection: 'the spring tide' } }]);
        observe('notes', []);
        observe('result', { error: 'refused' });
      },
    },
  ],
});

oracleProperty({
  id: 'P3 nothing sent for a stub made here, nothing more after a 401',
  law: {
    statement: 'No request goes when the stub is made here (nothing selected, the demo, offline, your own post), and the result says so, also when that is only known at the fallback; after a 401 nothing more is sent and the result asks to sign in.',
    authority: 'blygger-studio 0.80.0 (“With nothing selected it quotes the whole post, as before”); skills/client-security (the web’s calls are its own blyg’s, and a signed-out answer asks to sign in).',
    limits: 'Whether the stub is made here is the Rust’s decision (`rd_stub_request`), taken as given.',
  },
  owns: ['www/stub.js#stubOnBlyg'],
  ...common,
  check: (plan, o, expected) => {
    const broke = threw(o, 'P3');
    if (broke) return broke;
    const calls = at(o, 'calls');
    const got = kind(at(o, 'result'));
    if (!plan.sent && (calls.length || got !== 'local')) return violation('calls', `${calls.length} requests, result ${got}, for a stub made here`, 'P3', { actual: { calls: calls.length, got }, expected: { calls: 0, got: 'local' } });
    if (plan.sent && plan.first === 401 && (calls.length !== 1 || got !== 'signIn')) return violation('calls', `${calls.length} requests, result ${got}, after a 401`, 'P3', { actual: { calls: calls.length, got }, expected: { calls: 1, got: 'signIn' } });
    if (expected.calls === 1 && expected.result === 'local' && (calls.length !== 1 || got !== 'local')) return violation('calls', `${calls.length} requests, result ${got}, when the whole post is to be made here`, 'P3', { actual: { calls: calls.length, got }, expected: { calls: 1, got: 'local' } });
    return pass;
  },
  calibrations: [
    {
      name: 'a request for nothing selected',
      law: 'P3',
      difference: 'for a stub made here',
      history: { constructed: 'nothing selected' },
      driver: (plan, observe) => {
        observe('calls', [{ body: { selection: '' } }]);
        observe('notes', []);
        observe('result', { id: 'x' });
      },
    },
  ],
});

const MATCHED = 'A stub quoting that passage';

oracleProperty({
  id: 'P4 what is left showing says what was made',
  law: {
    statement: 'When the blyg made the stub, the last thing shown is “A stub quoting that passage” if it quotes the passage, and studio’s note if it fell back to the whole post (the result says `whole`); nothing shown after the note covers it.',
    authority: 'blygger-studio 0.80.0 src/ui/reading.tsx `stub` (on a fallback its toast is the last thing shown) (other repo: blygger-studio); the 0.34.0 web user-testing pass, finding I2.',
    limits: 'Only a made stub is judged; what an error or a sign-in shows is the caller’s.',
  },
  owns: ['www/stub.js#stubOnBlyg', 'www/stub.js#stubSaid'],
  ...common,
  check: (plan, o, expected) => {
    const broke = threw(o, 'P4');
    if (broke) return broke;
    if (expected.result !== 'id') return pass;
    const r = at(o, 'result');
    const fell = expected.calls === 2;
    if (!!r.whole !== fell) return violation('result', `whole is ${!!r.whole} when it ${fell ? 'fell back' : 'matched'}`, 'P4', { actual: r, expected: { whole: fell } });
    const want = fell ? NOTE : MATCHED;
    if (at(o, 'shown') !== want) return violation('shown', `left showing “${at(o, 'shown')}”`, 'P4', { actual: at(o, 'shown'), expected: want });
    return pass;
  },
  calibrations: [
    {
      name: 'the fallback’s note covered by “quoting that passage”',
      law: 'P4',
      difference: 'left showing',
      history: { constructed: 'an unmatched passage' },
      driver: (plan, observe) => {
        observe('calls', [{ body: { selection: 'the spring tide' } }, { body: {} }]);
        observe('notes', [NOTE]);
        observe('result', { id: 'x', whole: true });
        observe('shown', MATCHED);
      },
    },
  ],
});
