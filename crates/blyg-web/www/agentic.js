// --- web-agentic --- Reading's Agentic feed tab, as studio 0.75 has it:
// the edition (a masthead, then sections of cards), who writes it (the
// built-in digest, an external agent, or nobody), Regenerate now (⌃⇧E)
// while the digest writes it, and the digest's entries from outside what
// you hold: a verified mention of your post (it opens the page that
// mentioned you; "your post" opens yours) and the latest on a blyg it met
// (read in Peek; Subscribe… with ⌃⇧U). j/k and ↑/↓ move through the
// cards, ⏎ opens the one selected.
//
// Blyg › Agentic feed holds the settings (a screen of the reading panel):
// who writes it, how often the digest does, hiding the tab while it's off,
// each shown only where the blyg has the key.
//
// Every rule is Burrow's Rust (src/web_agentic.rs); this draws and fetches,
// through live.js `call` (same-origin /api/ only). Everything in an
// edition is someone else's words: each field is escaped (`esc`), never
// drawn as HTML, and outside pages open with no opener or referrer.

import { $, $$, S, esc, now, toast } from './core.js';
import { call } from './live.js';
import { go, peek, panelOpen, wrExtend, wrScreen, wrRedraw, closePanel } from './web-reading.js';
import { KEYS, kbd } from './keys.js';

const SOURCE = 'smart:agentic';
const J = (s) => JSON.parse(s);
let sel = null;          // the selected card, "si:ei"
const opens = new Map(); // host → the layout's openReading

// ---------------------------------------------------------------- drawing
const gen = (on) => (on ? ' ag-gen' : '');

function cardHtml(c, small = false) {
  const id = `${c.si}:${c.ei}`;
  const yours = c.yourPost
    ? ` · <button type="button" class="ag-link" data-ag-yours="${esc(c.yourPost.key ?? '')}">your post</button>`
    : '';
  const what = c.kind === 'mention' ? 'A mention of your post'
    : c.kind === 'remote' ? 'A blyg you don’t follow' : 'A post';
  return `<div class="ag-card ag-${esc(c.kind)}${small ? ' ag-small' : ''}${sel === id ? ' cur' : ''}" data-ag-i="${esc(id)}" tabindex="0" role="button" aria-label="${esc(what)}: ${esc(c.headline)}">
    <div class="ag-hl${gen(c.generated)}">${c.generated ? '<span class="ag-mark" title="Written by your assistant">✦</span> ' : ''}${esc(c.headline)}</div>
    ${c.byline || yours ? `<div class="ag-by">${esc(c.byline)}${yours}</div>` : ''}
    ${!small && c.summary ? `<p class="ag-sum ag-gen">${esc(c.summary)}</p>` : ''}
    ${!small && c.excerpt ? `<p class="ag-ex">${esc(c.excerpt)}</p>` : ''}
    ${!small && c.reason ? `<p class="ag-why ag-gen">${esc(c.reason)}</p>` : ''}
    ${c.subscribe ? `<div class="ag-acts"><button type="button" class="ag-btn" data-ag-sub="${esc(c.subscribe)}" title="Preview it, then follow it (${esc(KEYS.subscribeBlyg)})">＋ Subscribe…</button></div>` : ''}
    ${c.also?.length ? `<div class="ag-also">${c.also.map((a) => cardHtml(a, true)).join('')}</div>` : ''}
  </div>`;
}

function regenHtml(r) {
  if (!r) return '';
  return `<div class="ag-regen"><button type="button" class="ag-btn" data-ag-regen ${r.busy ? 'disabled aria-busy="true"' : ''}>${esc(r.label)}${r.busy ? '' : ` ${kbd(KEYS.regenerate)}`}</button>
    ${r.failed ? `<p class="ag-failed">${esc(r.failed)}</p>` : ''}</div>`;
}

function html(v) {
  if (v.empty) {
    return `<div class="ag-edition ag-none">
      <p class="ag-empty">${esc(v.empty)}</p>
      ${regenHtml(v.regenerate)}
      ${v.settings ? '<div class="ag-acts"><button type="button" class="ag-btn" data-ag-settings>✦ Agentic feed settings…</button></div>' : ''}
      ${v.error ? `<p class="ag-failed">${esc(v.error)}</p>` : ''}
    </div>`;
  }
  const m = v.masthead;
  return `<div class="ag-edition">
    <header class="ag-mast"><h2>${esc(m.title)}</h2>
      <p class="ag-meta">${esc(m.meta)}</p>
      ${m.lede ? `<p class="ag-lede ag-gen">${esc(m.lede)}</p>` : ''}
      ${regenHtml(v.regenerate)}
      ${v.error ? `<p class="ag-failed">${esc(v.error)}</p>` : ''}
    </header>
    ${v.sections.map((s) => `<section class="ag-sec ag-k-${esc(s.kind)}">
      ${s.title ? `<h3>${esc(s.title)}</h3>` : ''}
      ${s.note ? `<p class="ag-note ag-gen">${esc(s.note)}</p>` : ''}
      ${s.cards.map((c) => cardHtml(c)).join('')}
    </section>`).join('')}
  </div>`;
}

/** The phone's row of sources leaves the tab out by the same rule as the
    sources pane (hidden only while the feed is off and the owner hid it). */
function syncStrip() {
  const b = document.querySelector(`#p-srcStrip [data-src="${SOURCE}"]`);
  if (b) b.hidden = !S.B.ag_tab_shown();
}

/** Draw the tab into `host` when it's the source shown; `open(key)` is the
    layout's way to read a held post. False: not the Agentic feed. */
export function agDraw(host, open) {
  if (!S.B || !host) return false;
  syncStrip();
  if (S.B.wr_source() !== SOURCE) return false;
  opens.set(host, open);
  if (!host._ag) { host._ag = true; host.addEventListener('click', (e) => onClick(e, host)); }
  readIfDue();
  const v = J(S.B.ag_view(now()));
  // The draw replaces the stream's own cards; `_html` keeps a redraw that
  // changes nothing cheap.
  const out = html(v);
  if (host._html !== out) { host.innerHTML = out; host._html = out; }
  return true;
}

// ---------------------------------------------------------------- reading it
async function readIfDue() {
  const o = J(S.B.ag_read_request(now()));
  if (!o) return;
  const r = await call(o.req.method, o.req.path);
  if (r.status === 401) S.live?.signIn();
  const a = J(S.B.ag_read_answer(r.status, r.body));
  if (a.error && S.B.wr_source() === SOURCE) toast(esc(a.error), 4200);
  S.render();
}

let settingsLoading = null;
/** Live: the blyg's settings again (who writes it may have moved). */
function readSettings() {
  if (!S.live || settingsLoading) return settingsLoading;
  settingsLoading = (async () => {
    try {
      const r = await call('GET', '/api/settings');
      if (r.status === 200) S.B.ag_set_settings(r.body);
      else if (r.status === 401) S.live?.signIn();
    } finally { settingsLoading = null; }
    S.render();
    wrRedraw();
  })();
  return settingsLoading;
}

// ---------------------------------------------------------------- actions
async function regenerate() {
  const o = J(S.B.ag_regenerate());
  if (o.nothing) { toast(esc(o.nothing)); return; }
  if (o.done) { toast(esc(o.done)); S.render(); return; }
  S.render(); // "Regenerating…"
  const r = await call(o.req.method, o.req.path);
  if (r.status === 401) S.live?.signIn();
  const a = J(S.B.ag_regenerated(r.status, r.body));
  if (a.done) toast(esc(a.done));
  if (a.settings) readSettings();
  S.render();
}

/** The card `id` ("si:ei") as last drawn, from the view. */
function cardOf(id) {
  const v = J(S.B.ag_view(now()));
  for (const s of v.sections) {
    for (const c of s.cards) {
      if (`${c.si}:${c.ei}` === id) return c;
      for (const a of c.also ?? []) if (`${a.si}:${a.ei}` === id) return a;
    }
  }
  return null;
}

function openCard(id, host) {
  const c = cardOf(id);
  if (!c) return;
  sel = id;
  if (c.kind === 'held') opens.get(host)?.(c.key);
  else if (c.kind === 'missing') toast('That post isn’t here yet: it arrives with the next refresh');
  else if (c.kind === 'mention') {
    if (c.page) window.open(c.page, '_blank', 'noopener,noreferrer');
    else toast('The mention gave no page to open');
  } else if (c.kind === 'remote') peek(c.origin, c.id, 'link');
  S.render();
}

function subscribe(origin) {
  go('subscribe', { url: origin });
}

function onClick(e, host) {
  const t = e.target.closest('[data-ag-regen], [data-ag-settings], [data-ag-sub], [data-ag-yours], [data-ag-i]');
  if (!t) return;
  const d = t.dataset;
  if ('agRegen' in d) { regenerate(); return; }
  if ('agSettings' in d) { go('agentic-settings'); return; }
  if (d.agSub) { subscribe(d.agSub); return; }
  if ('agYours' in d) {
    if (d.agYours) opens.get(host)?.(d.agYours);
    else toast('That post of yours isn’t here yet');
    return;
  }
  openCard(d.agI, host);
}

// ---------------------------------------------------------------- keys
/** The host showing the tab now, if one is on screen. */
function shownHost() {
  if (!S.B || S.B.wr_source() !== SOURCE) return null;
  for (const id of ['#d-stream', '#p-stream']) {
    const h = $(id);
    if (h?._ag && h.offsetParent !== null && h.querySelector('.ag-edition')) return h;
  }
  return null;
}

function step(host, d) {
  const ids = $$('[data-ag-i]', host).map((c) => c.dataset.agI);
  if (!ids.length) return;
  const i = ids.indexOf(sel);
  const next = i < 0 ? (d > 0 ? 0 : ids.length - 1) : Math.max(0, Math.min(ids.length - 1, i + d));
  sel = ids[next];
  for (const c of $$('.ag-card.cur', host)) c.classList.remove('cur');
  const c = host.querySelector(`[data-ag-i="${CSS.escape(sel)}"]`);
  c?.classList.add('cur');
  c?.scrollIntoView({ block: 'nearest' });
  // A held post opens as the list's do; an outside card waits for ⏎.
  if (cardOf(sel)?.kind === 'held') openCard(sel, host);
}

function onKey(e) {
  const host = shownHost();
  if (!host || panelOpen() || S.writing?.isOpen() || $('#sheet')?.classList.contains('show')) return;
  const t = e.target;
  const typing = t instanceof HTMLElement && (t.matches('textarea, select, [contenteditable]') || (t.matches('input') && t.id !== 'omni'));
  if (typing) return;
  const inOmni = t instanceof HTMLElement && t.id === 'omni';
  const mod = e.metaKey || e.ctrlKey || e.altKey;
  const take = () => { e.preventDefault(); e.stopPropagation(); };
  if (mod && e.shiftKey && e.code === 'KeyE') { take(); regenerate(); return; }
  if (mod && e.shiftKey && e.code === 'KeyU') {
    take();
    const c = sel && cardOf(sel);
    if (c?.kind === 'remote') subscribe(c.subscribe);
    else toast('Select a blyg’s card first (j/k): the latest from a blyg you don’t follow');
    return;
  }
  if (mod) return;
  const down = e.key === 'ArrowDown' || (!inOmni && e.key === 'j');
  const up = e.key === 'ArrowUp' || (!inOmni && e.key === 'k');
  if (down || up) { take(); step(host, down ? 1 : -1); return; }
  // ⏎ on a card that has focus (Tab), else on the one j/k selected.
  const focused = t instanceof HTMLElement && host.contains(t) ? t.closest('[data-ag-i]') : null;
  if (e.key === 'Enter' && focused && !t.closest('button')) { take(); openCard(focused.dataset.agI, host); return; }
  if (e.key === 'Enter' && sel && host.querySelector(`[data-ag-i="${CSS.escape(sel)}"]`)) { take(); openCard(sel, host); }
}

// ---------------------------------------------------------------- settings
const loadingP = '<p class="wr-muted">Reading it from the blyg…</p>';

function settingsScreen() {
  const f = J(S.B.ag_settings_form());
  const s = wrScreen();
  if (!f.known) { readSettings(); return loadingP; }
  if (!f.has.driver && !f.has.title) {
    return '<p class="wr-muted">Your blyg’s studio doesn’t say who writes its Agentic feed. With studio 0.75 or later you choose it here: the built-in digest, an external agent, or off.</p>';
  }
  s.driver ??= f.driver;
  s.frequency ??= f.frequency;
  s.hidden ??= f.hidden;
  const driverRows = f.has.driver ? `<fieldset class="wr-fs"><legend>Who writes it</legend>${f.drivers.map((d) => {
    const on = s.driver === d.wire;
    return `<button type="button" class="wr-row wr-radio ag-choice" data-ag-driver="${esc(d.wire)}" aria-pressed="${on}"><span class="ag-tick" aria-hidden="true">${on ? '●' : '○'}</span><span class="wr-l"><b>${esc(d.label)}</b><small>${esc(d.hint)}</small></span></button>`;
  }).join('')}</fieldset>` : '';
  const freq = f.has.driver && s.driver === 'resident' && f.keys.frequency
    ? `<label class="wr-field">How often <select data-ag-set="frequency">${f.frequencies.map((x) => `<option value="${esc(x.wire)}" ${s.frequency === x.wire ? 'selected' : ''}>${esc(x.label)}</option>`).join('')}</select></label>
      <p class="wr-muted">${esc(f.frequencyHint)}</p>` : '';
  const external = f.has.driver && s.driver === 'external' ? `<p class="wr-muted">${esc(f.externalHint)}</p>` : '';
  const hide = f.has.driver && s.driver === 'off' && f.keys.hidden
    ? `<label class="wr-row wr-radio"><input type="checkbox" data-ag-set="hidden" ${s.hidden ? 'checked' : ''}><span class="wr-l"><b>Hide the tab in Reading</b><small>While the feed is off</small></span></label>` : '';
  return `<p class="wr-muted">${f.live ? 'Your blyg’s Agentic feed: a digest of your reading, in sections. Saved on your blyg.' : 'The demo’s pretend blyg: kept in this page only.'}</p>
    ${f.has.title ? `<label class="wr-field">The tab’s name <input name="agtitle" autocomplete="off" maxlength="${f.titleMax}" placeholder="Agentic feed" value="${esc(f.title)}"></label>` : ''}
    ${driverRows}${freq}${external}${hide}
    <div class="wr-acts"><button type="button" class="wr-btn pri" data-ag-save ${s.busy ? 'disabled' : ''}>Save</button><button type="button" class="wr-btn" data-wr-close>Cancel</button></div>`;
}

async function saveSettings() {
  const s = wrScreen();
  const form = { driver: s.driver ?? undefined, frequency: s.frequency, hidden: s.hidden };
  const title = $('#wr-body [name="agtitle"]');
  if (title) form.title = title.value;
  const o = J(S.B.ag_settings_save(JSON.stringify(form)));
  if (o.error) { toast(esc(o.error), 4200); return; }
  if (o.nothing) { toast(esc(o.nothing)); closePanel(); return; }
  if (o.saved) { toast(esc(o.saved)); closePanel(); S.render(); return; }
  s.busy = true; wrRedraw();
  const r = await call(o.req.method, o.req.path, o.req.body);
  s.busy = false;
  if (r.status === 401) { S.live?.signIn(); wrRedraw(); return; }
  const a = J(S.B.ag_settings_answer(r.status, r.body));
  if (a.error) { toast(esc(a.error), 4200); wrRedraw(); return; }
  toast(esc(a.saved));
  closePanel();
  S.render();
}

wrExtend({
  screens: { 'agentic-settings': settingsScreen },
  titles: { 'agentic-settings': 'Agentic feed' },
  click(t, d, screen) {
    if (screen?.name !== 'agentic-settings') return false;
    if (d.agDriver) { screen.driver = d.agDriver; wrRedraw(); return true; }
    if ('agSave' in d) { saveSettings(); return true; }
    return false;
  },
});

/** Once, at start: the keys, and the settings screen's switches. */
export function initAgentic() {
  document.addEventListener('keydown', onKey, true);
  $('#wr-panel')?.addEventListener('change', (e) => {
    const t = e.target;
    const s = wrScreen();
    if (!t.matches?.('[data-ag-set]') || s?.name !== 'agentic-settings') return;
    if (t.dataset.agSet === 'hidden') s.hidden = t.checked;
    else s[t.dataset.agSet] = t.value;
    wrRedraw();
  });
}
