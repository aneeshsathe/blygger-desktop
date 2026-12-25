// --- web setup --- The studio's setup walk-through and its what's-new
// walk (blygger-studio setup.tsx), in the Settings sheet: one step at a
// time, then Review, then Read. Loaded when first opened (the hub's banner,
// or the sheet's "Walk through setup again"), never at start.
//
// Every rule is Burrow's Rust (src/web_setup.rs, `w_setup_*`): the steps,
// what changed, what a finish or a skip writes. Nothing is written until
// Review; a finish sends `setup`, `setupSeenVersion` and only what the walk
// changed, through live.js `call()` (same-origin /api/ only).

import { $, $$, S, esc, toast, persist } from './core.js';
import { call, SITE } from './live.js';
import { openSheet, closeSheet } from './writing.js';
import { go } from './web-reading.js';

const J = (s) => (typeof s === 'string' ? JSON.parse(s) : s);

/** The device's zone, as the studio starts an unset one. */
const deviceZone = () => { try { return Intl.DateTimeFormat().resolvedOptions().timeZone || ''; } catch { return ''; } };
const zones = () => { try { return Intl.supportedValuesOf('timeZone'); } catch { return []; } };

/** Open the walk (`onlyNew`: the what's-new walk, where there is any). */
export function openWalk({ onlyNew = false } = {}) {
  const view = J(S.B.w_setup_open(onlyNew));
  if (view.error) { toast(esc(view.error.text), 4200); return; }
  const draft = { ...view.draft };
  if ('timezone' in draft && !draft.timezone) draft.timezone = deviceZone();
  const steps = view.steps;
  const rows = Object.fromEntries(steps.flatMap((st) => st.rows.map((r) => [r.key, r])));
  let step = 0, busy = false, done = false;
  const state = () => J(S.B.w_setup_state(JSON.stringify(draft)));
  const s = openSheet(`<div id="sw" class="sw"></div>`, {
    label: view.title,
    close: () => S.B.w_setup_close(),
    // Closing with changes not yet saved asks first.
    ask: () => !done && state().any && ask(),
  });
  const host = $('#sw', s);

  const stepList = () => `<ol class="sw-steps" aria-label="Steps">${[...steps.map((x) => x.title), 'Review', view.read.title].map((t, i) => {
    const cur = i === (done ? steps.length + 1 : step) ? ' aria-current="step"' : '';
    return done || i > steps.length
      ? `<li${cur}><span>${i + 1}. ${esc(t)}</span></li>`
      : `<li${cur}><button type="button" class="w-link" data-step="${i}">${i + 1}. ${esc(t)}</button></li>`;
  }).join('')}</ol>`;

  /** A row's control, with the studio's label and its "new" mark. */
  const control = (r) => {
    const id = `sw-${r.key}`, v = draft[r.key];
    const isNew = r.isNew ? ' <span class="sw-new">new</span>' : '';
    const lbl = `<label class="w-lbl" for="${id}">${esc(r.label)}${isNew}</label>`;
    const hint = r.hint ? `<small class="w-muted sw-hint">${esc(r.hint)}</small>` : '';
    let c;
    switch (r.kind) {
      case 'check':
        c = `${lbl}<label class="w-check"><input type="checkbox" id="${id}" data-k="${r.key}" ${v ? 'checked' : ''}> <span data-onoff="${r.key}">${v ? 'on' : 'off'}</span></label>`;
        break;
      case 'radios':
        c = `<fieldset class="w-radios" role="radiogroup" aria-labelledby="${id}-l"><legend class="w-lbl" id="${id}-l">${esc(r.label)}${isNew}</legend>${r.choices.map(([val, l, h]) => `<label class="w-check"><input type="radio" name="${id}" data-k="${r.key}" value="${esc(val)}" ${v === val ? 'checked' : ''}> <span>${esc(l)}${h ? ` <small>${esc(h)}</small>` : ''}</span></label>`).join('')}</fieldset>`;
        break;
      case 'select': {
        const list = r.choices.some(([val]) => val === v) ? r.choices : [...r.choices, [v, `${v} (as set on the blyg)`]];
        c = `${lbl}<select id="${id}" class="w-in" data-k="${r.key}">${list.map(([val, l]) => `<option value="${esc(val)}" ${val === v ? 'selected' : ''}>${esc(l)}</option>`).join('')}</select>`;
        break;
      }
      case 'zone': {
        const list = [...new Set(['', v, ...zones()])];
        c = `${lbl}<select id="${id}" class="w-in" data-k="${r.key}">${list.map((z) => `<option value="${esc(z)}" ${z === v ? 'selected' : ''}>${esc(z || 'UTC (unset)')}</option>`).join('')}</select>`;
        break;
      }
      case 'area':
        c = `${lbl}<textarea id="${id}" class="w-ta short" data-k="${r.key}" ${r.key === 'authorLinks' ? 'spellcheck="false"' : ''}>${esc(v ?? '')}</textarea>`;
        break;
      default:
        c = `${lbl}<input id="${id}" class="w-in" type="${r.kind === 'url' ? 'url' : 'text'}" data-k="${r.key}" value="${esc(v ?? '')}" autocomplete="off">`;
    }
    return `<div class="sw-row" data-setting="${r.key}">${c}${hint}<p class="sw-meta" data-meta="${r.key}"></p></div>`;
  };

  /** Each row's "current" or "was …", and its default. */
  const metas = () => {
    const st = state();
    for (const el of $$('[data-meta]', host)) {
      const k = el.dataset.meta, m = st.meta[k];
      if (!m) continue;
      if (k === 'authorLinks') {
        el.innerHTML = m.changed ? '<button type="button" class="w-link" data-keep="authorLinks">Keep the current links</button>' : '<span>current</span>';
        continue;
      }
      const now = m.changed
        ? `<span>was ${esc(m.was)}</span> <button type="button" class="w-link" data-keep="${k}">Keep it</button>`
        : '<span>current</span>';
      const def = m.atDefault
        ? ' <span class="w-muted">· the default</span>'
        : (m.reset !== null && m.reset !== undefined ? ` <button type="button" class="w-link" data-reset="${k}">Reset to default (${esc(m.reset)})</button>` : '');
      el.innerHTML = now + def;
    }
    const fin = $('#sw-finish', host);
    if (fin) fin.textContent = st.any ? 'Save and finish' : 'Finish';
  };

  const review = () => {
    const st = state();
    const list = st.changes.map((c) => `<li><b>${esc(c.label)}</b>: ${esc(c.from)} → ${esc(c.to)}</li>`).join('')
      + (st.links ? '<li><b>Links about you</b>: changed</li>' : '');
    return `<section class="w-card sw-card" id="sw-review"><h5 tabindex="-1" id="sw-h">Review</h5>
      ${list ? `<ul class="sw-changes">${list}</ul>` : '<p>Nothing changed: your settings stay as they are.</p>'}
      <div class="w-row"><button type="button" data-nav="back">Back</button><span class="w-flex"></span>
      <button type="button" class="pri" id="sw-finish" data-nav="finish">${st.any ? 'Save and finish' : 'Finish'}</button></div></section>`;
  };

  const card = () => {
    const st = steps[step];
    return `<section class="w-card sw-card" data-step="${esc(st.id)}"><h5 tabindex="-1" id="sw-h">${esc(st.title)}</h5>
      <p class="w-muted">${esc(st.intro)}</p>
      ${st.rows.map(control).join('')}
      ${st.note ? `<p class="w-muted">${esc(st.note)}</p>` : ''}
      ${st.elsewhere.length ? `<p class="w-muted">Set in your studio’s Settings, not here: ${esc(st.elsewhere.join(', '))}.</p>` : ''}
      <div class="w-row">${step > 0 ? '<button type="button" data-nav="back">Back</button>' : ''}<span class="w-flex"></span>
      <button type="button" class="pri" data-nav="next">Next</button></div></section>`;
  };

  const finished = () => `<h4>Your blyg is set up</h4>${stepList()}
    <section class="w-card sw-card" data-step="read"><h5 tabindex="-1" id="sw-h">${esc(view.read.title)}</h5>
      <p>${esc(view.read.text)}</p><p class="w-muted">${esc(view.read.hint)}</p>
      <div class="w-row"><button type="button" class="pri" data-nav="subscribe">Find blygs to read</button>
      ${view.home ? `<a class="w-link" href="${esc(view.home)}" target="_blank" rel="noopener noreferrer">See your home page<span aria-hidden="true"> ↗</span></a>` : ''}
      <span class="w-flex"></span><button type="button" data-nav="close">Start writing</button></div></section>`;

  const draw = ({ focus = true } = {}) => {
    host.innerHTML = done ? finished() : `<h4>${esc(view.title)}</h4>
      ${view.whatsNew ? `<p class="w-muted">${esc(view.note)} <button type="button" class="w-link" data-nav="all">Walk through everything</button> instead.</p>` : ''}
      ${stepList()}
      ${step === steps.length ? review() : card()}
      <p class="w-err" id="sw-err" role="alert" hidden></p>
      <div class="w-ask" id="sw-ask" role="alertdialog" aria-labelledby="sw-askq" hidden><p id="sw-askq">Discard your changes to these settings?</p>
        <div class="w-row"><span class="w-flex"></span><button type="button" data-nav="keep">Keep editing</button><button type="button" class="danger" data-nav="discard">Discard changes</button></div></div>
      <p class="sw-skip"><button type="button" class="w-link" data-nav="skip">${esc(view.skip)}</button></p>`;
    if (!done) metas();
    // A step's change puts the keys on its first control.
    if (focus) setTimeout(() => ($('[data-k]', host) || $('#sw-h', host))?.focus({ preventScroll: true }), 0);
    host.closest('.w-sheet')?.scrollTo?.(0, 0);
  };

  const ask = () => {
    const a = $('#sw-ask', host);
    if (!a) return false;
    if (!a.hidden) { a.hidden = true; return true; } // Esc again: back to the walk
    a.hidden = false;
    $('[data-nav="keep"]', a).focus({ preventScroll: true });
    return true;
  };
  const fail = (text) => { const e = $('#sw-err', host); if (e) { e.textContent = text; e.hidden = false; } };

  const finish = async (save) => {
    if (busy) return;
    const r = J(S.B.w_setup_finish(JSON.stringify(draft), save));
    if (r.error) { fail(r.error.text); return; }
    if (r.req) {
      busy = true;
      $$('button', host).forEach((b) => b.setAttribute('aria-disabled', 'true'));
      const a = await call(r.req.method, r.req.path, r.req.body);
      const res = J(S.B.w_setup_answer(a.status, a.body, SITE));
      busy = false;
      $$('button', host).forEach((b) => b.removeAttribute('aria-disabled'));
      if (res.error) { fail(res.error.text || res.error.message || 'Couldn’t save the settings'); return; }
      await persist({ quiet: true });
      S.render();
    }
    if (save) { done = true; draw(); return; }
    closeSheet();
    toast('Everything stays as it is');
  };

  host.addEventListener('input', (e) => {
    const t = e.target, k = t.dataset?.k;
    if (!k) return;
    draft[k] = t.type === 'checkbox' ? t.checked : t.value;
    if (t.type === 'checkbox') { const o = $(`[data-onoff="${k}"]`, host); if (o) o.textContent = t.checked ? 'on' : 'off'; }
    metas();
  });
  host.addEventListener('change', (e) => {
    const t = e.target, k = t.dataset?.k;
    if (!k || t.type === 'text' || t.tagName === 'TEXTAREA') return;
    draft[k] = t.type === 'checkbox' ? t.checked : t.value;
    metas();
  });
  host.addEventListener('click', (e) => {
    const b = e.target.closest('button');
    if (!b || busy) return;
    const put = (k, v) => { draft[k] = v; draw({ focus: false }); $(`[data-setting="${k}"] [data-k]`, host)?.focus({ preventScroll: true }); };
    if (b.dataset.keep) { put(b.dataset.keep, view.draft[b.dataset.keep]); return; }
    if (b.dataset.reset) { put(b.dataset.reset, rows[b.dataset.reset].default); return; }
    if (b.dataset.step) { step = +b.dataset.step; draw(); return; }
    switch (b.dataset.nav) {
      case 'next': step += 1; draw(); break;
      case 'back': step -= 1; draw(); break;
      case 'finish': finish(true); break;
      case 'skip': finish(false); break;
      case 'keep': $('#sw-ask', host).hidden = true; ($('[data-k]', host) || $('#sw-h', host))?.focus({ preventScroll: true }); break;
      case 'discard': closeSheet(); break;
      case 'all': closeSheet(); openWalk(); break;
      case 'subscribe': closeSheet({ refocus: false }); go('subscribe'); break;
      case 'close': closeSheet(); break;
      default:
    }
  });
  // ⏎ in a one-line field is Next (Finish on Review), as the desktop's walk has it.
  host.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' || e.target.tagName !== 'INPUT' || e.target.type === 'checkbox' || e.target.type === 'radio') return;
    e.preventDefault();
    $('[data-nav="next"], #sw-finish', host)?.click();
  });
  draw();
}

/** The banner's dismiss: the skip's write, with no walk open. */
export async function dismissWalk() {
  const r = J(S.B.w_setup_dismiss());
  if (r.error) { toast(esc(r.error.text), 4200); return; }
  if (r.req) {
    const a = await call(r.req.method, r.req.path, r.req.body);
    const res = J(S.B.w_setup_answer(a.status, a.body, SITE));
    if (res.error) { toast(esc(res.error.text || res.error.message || 'Couldn’t save it'), 4200); return; }
    await persist({ quiet: true });
  }
  S.render();
}
