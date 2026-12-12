// The Subscriptions screen's trash group (www/trash.js `trashState`,
// `trashHtml`), judged from outside.
//
// - T1: the group is hidden exactly when the blyg keeps no trash or the
//   trash is empty; shown, it lists every entry once, in the order the
//   Rust gave, under "Trash · N".
// - T2: no row has a button unless this sign-in may write (restore and
//   delete); with writes, each row has Restore and Delete now, and only
//   the row whose Delete now was pressed once asks the second time, in
//   blyg-core's words.
//
// Authority: studio 0.78's trash (contract 7.5.0: `listSubscriptionTrash`,
// `restoreSubscription`, `purgeSubscriptionTrash`), the desktop's
// reading/trash.rs, and the maintainer's brief of 2026-12-11 for the web
// port ("hidden when there's no trash or it's empty", "no buttons without
// writes", Delete now with a second-click confirmation).
//
// Judgement is independent of trash.js (ORC-002): the model says what
// must show from the view's fields alone, and the check reads the drawn
// HTML as well as the state.
//
// Limits: the view itself (`wr_trash_view`: which entries, their lines,
// `served` and `writes` from the capabilities) is the Rust's, judged by
// crates/blyg-web/src/web078_tests.rs (`law_the_trash_view_holds`); these
// laws take it as given, including a view no Rust would build (writes
// without served), so the drawing holds for any view.
// - Known survivor (oracle-gaps): `view?.note` → `view.note` — the page
//   always hands a view (the Rust answers one even before the trash is
//   read), so no history passes none.

import fc from 'fast-check';
import { oracleProperty, pass, violation } from '@tanstack/oracles';
import { trashState, trashHtml, RESTORE, PURGE } from '../www/trash.js';

const SEEDS = [1, 2, 3];
const RUNS = 300;
const NOTE = 'deleted after 30 days';
const CONFIRM = 'Delete it and its marks for good?';
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const history = fc.record({
  served: fc.boolean(),
  writes: fc.boolean(),
  n: fc.integer({ min: 0, max: 6 }),
  pressed: fc.integer({ min: -1, max: 6 }),
});

function resolve(h) {
  const entries = Array.from({ length: h.n }, (_, i) => ({ id: `t${i}`, name: `Source ${i} <b>`, line: `${i} read · ${30 - i} days left` }));
  const confirming = h.pressed >= 0 && h.pressed < h.n ? `t${h.pressed}` : null;
  return { view: { served: h.served, writes: h.writes, loaded: true, entries, note: NOTE, purge_confirm: CONFIRM }, confirming };
}

function model(plan) {
  const v = plan.view;
  const hidden = !v.served || v.entries.length === 0;
  return {
    hidden,
    ids: hidden ? [] : v.entries.map((e) => e.id),
    buttons: !hidden && v.writes,
    confirming: plan.confirming,
  };
}

function reached(plan, trace, expected) {
  const v = plan.view;
  const s = [];
  if (!v.served) s.push('no trash');
  else if (v.entries.length === 0) s.push('empty');
  else s.push(v.writes ? 'shown with writes' : 'shown read-only');
  if (expected.buttons && plan.confirming) s.push('confirming');
  return s;
}

function driver(plan, observe) {
  try {
    const st = trashState(plan.view, { confirming: plan.confirming });
    observe('state', st);
    observe('html', trashHtml(st, esc));
  } catch (e) {
    observe('threw', String(e?.message ?? e));
  }
}

const at = (o, c) => o.find((x) => x.checkpoint === c)?.value;
const threw = (o) => {
  const t = at(o, 'threw');
  return t === undefined ? null : violation('threw', `trash.js threw: ${t}`, 'T1', { actual: t, expected: 'no throw' });
};

const constructed = [
  { name: 'a blyg with no trash', enters: ['no trash'], build: () => ({ served: false, writes: false, n: 3, pressed: -1 }) },
  { name: 'an empty trash', enters: ['empty'], build: () => ({ served: true, writes: true, n: 0, pressed: -1 }) },
  { name: 'a read-only sign-in', enters: ['shown read-only'], build: () => ({ served: true, writes: false, n: 2, pressed: 0 }) },
  { name: 'Delete now pressed once', enters: ['shown with writes', 'confirming'], build: () => ({ served: true, writes: true, n: 3, pressed: 1 }) },
];

const histories = { arbitrary: history, runs: RUNS, fixedSeeds: SEEDS, states: ['no trash', 'empty', 'shown with writes', 'shown read-only', 'confirming'], constructed };

oracleProperty({
  id: 'T1 the trash shows exactly when there is one',
  law: {
    statement: 'The trash group is hidden exactly when the blyg keeps no trash or it is empty; shown, it is headed "Trash · N" and lists every entry once, in order.',
    authority: 'Studio 0.78 (contract 7.5.0); crates/blyg-app/src/reading/trash.rs; the maintainer’s brief of 2026-12-11. trashState in crates/blyg-web/www/trash.js.',
    limits: 'The view is taken as given (the Rust builds it; web078_tests.rs judges that).',
  },
  owns: ['www/trash.js#trashState', 'www/trash.js#trashHtml'],
  histories,
  resolve,
  model,
  reached,
  driver,
  check: (plan, o, expected) => {
    const broke = threw(o);
    if (broke) return broke;
    const st = at(o, 'state');
    const html = at(o, 'html');
    if (st.hidden !== expected.hidden) return violation('state', `hidden is ${st.hidden}, the view says ${expected.hidden}`, 'T1', { actual: st.hidden, expected: expected.hidden });
    if (expected.hidden !== (html === '')) return violation('html', `hidden ${expected.hidden}, yet ${html === '' ? 'nothing' : 'a group'} is drawn`, 'T1', { actual: html, expected: expected.hidden ? '' : 'a group' });
    const ids = [...html.matchAll(/data-trash="([^"]*)"/g)].map((m) => m[1]);
    if (JSON.stringify(ids) !== JSON.stringify(expected.ids)) return violation('html', `draws rows ${ids.join(',')}, the view holds ${expected.ids.join(',')}`, 'T1', { actual: ids, expected: expected.ids });
    if (!expected.hidden && !html.includes(`Trash · ${expected.ids.length}`)) return violation('html', 'the heading doesn’t count the entries', 'T1', { actual: st.title, expected: `Trash · ${expected.ids.length}` });
    if (!expected.hidden && !html.includes(esc(NOTE))) return violation('html', 'the heading doesn’t say when they go', 'T1', { actual: html, expected: NOTE });
    for (const e of expected.hidden ? [] : plan.view.entries) {
      if (!html.includes(`<b>${esc(e.name)}</b>`) || !html.includes(esc(e.line))) return violation('html', `row ${e.id} doesn’t show its name and what it kept`, 'T1', { actual: html, expected: [e.name, e.line] });
    }
    return pass;
  },
  calibrations: [
    {
      name: 'a group shown on a blyg with no trash',
      law: 'T1',
      difference: 'hidden is',
      history: { constructed: 'a blyg with no trash' },
      driver: (plan, observe) => { observe('state', { hidden: false, title: 'Trash · 3', rows: [] }); observe('html', '<section>'); },
    },
  ],
});

oracleProperty({
  id: 'T2 no buttons without writes',
  law: {
    statement: 'No row has a button unless the sign-in may restore and delete; with writes, each row has Restore and Delete now, and only the row pressed once asks again, in blyg-core’s words.',
    authority: 'Capability gating (skills/capability-gating): a write is offered only where its operations are listed; client-security (destructive actions are confirmed). trashState in crates/blyg-web/www/trash.js.',
    limits: 'The labels Restore and Delete now are trash.js’s; the confirmation text is the view’s (blyg-core `PURGE_CONFIRM`).',
  },
  owns: ['www/trash.js#trashState'],
  histories,
  resolve,
  model,
  reached,
  driver,
  check: (plan, o, expected) => {
    const broke = threw(o);
    if (broke) return broke;
    const html = at(o, 'html');
    const acts = [...html.matchAll(/class="wr-mini( wr-danger)?" data-trash-act="([^"]*)" data-id="([^"]*)">([^<]*)</g)].map((m) => ({ danger: !!m[1], act: m[2], id: m[3], label: m[4] }));
    if (!expected.buttons) {
      return acts.length === 0 ? pass : violation('html', `${acts.length} buttons drawn without writes`, 'T2', { actual: acts, expected: [] });
    }
    for (const id of expected.ids) {
      const mine = acts.filter((a) => a.id === id);
      const restore = mine.find((a) => a.act === 'trash_restore');
      const purge = mine.find((a) => a.act === 'trash_purge');
      if (mine.length !== 2 || !restore || !purge || restore.label !== RESTORE) return violation('html', `row ${id} has ${JSON.stringify(mine)}`, 'T2', { actual: mine, expected: 'Restore and Delete now' });
      const want = id === expected.confirming ? CONFIRM : PURGE;
      if (purge.label !== want) return violation('html', `row ${id}’s delete says “${purge.label}”, not “${want}”`, 'T2', { actual: purge.label, expected: want });
      if (purge.danger !== (id === expected.confirming) || restore.danger) return violation('html', `row ${id}’s second-ask mark is wrong`, 'T2', { actual: mine, expected: id === expected.confirming });
    }
    return pass;
  },
  calibrations: [
    {
      name: 'buttons for a read-only sign-in',
      law: 'T2',
      difference: 'buttons drawn without writes',
      history: { constructed: 'a read-only sign-in' },
      driver: (plan, observe) => {
        const st = trashState({ ...plan.view, writes: true }, { confirming: plan.confirming });
        observe('state', st);
        observe('html', trashHtml(st, esc));
      },
    },
  ],
});
