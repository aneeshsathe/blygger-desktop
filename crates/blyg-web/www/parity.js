// --- web-parity --- What the studio does that the web lacked:
//
// - Mark all read (✓ in the sources, ⌃⌥A on a desk): every unread post of
//   the chosen source and lens, after a confirmation, sent in batches of
//   500 to POST /api/reading/read; a batch that fails is put back.
// - The Posts filters (All · Drafts · Unpublished changes · Public · Withdrawn, with
//   counts) over the list; ⌃⌥F steps through them on a desk.
// - Stale Refs (⚙ Blyg › Stale Refs; was Updates): threads whose quotes
//   have newer versions, each quote's state, and Refresh (a row, or all,
//   asked first); quote refresh (schedule, Run now, the last runs) and the
//   editorial queue (flags, blocked threads, notice / mark / withdraw).
// - Client access (⚙ Blyg › Client access): list, create (shown once) and
//   revoke, one or all, each revoke confirmed.
//
// The screens are drawn in the reading panel (web-reading.js `wrExtend`).
// Every rule is Burrow's Rust (src/parity/); this draws and fetches. Every
// request goes through live.js `call` (same-origin /api/ only). Features
// are gated on the operation names /api/capabilities advertises.

import { $, S, esc, now, persist, persistReading, toast, copyText } from './core.js';
import { call, refresh } from './live.js';
import { wrExtend, wrScreen, wrRedraw, ensure, closePanel, go, selOf } from './web-reading.js';

const loadingP = '<p class="wr-muted">Reading it from the blyg…</p>';
const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
const body = () => $('#wr-body');

/** An answer's `{error, code}`: sign in again on `unauthorized`, else say it. */
function said(o) {
  if (o?.code === 'unauthorized') S.live?.signIn();
  else if (o?.error) toast(esc(o.error), 4200);
}

// ---------------------------------------------------------------- mark all read
function markAllScreen() {
  if (S.live && !S.B.wr_ops_known()) ensure('capabilities');
  const a = JSON.parse(S.B.mark_all_ask(now()));
  if (!a.known) return loadingP;
  if (!a.can) return '<p class="wr-muted">Your blyg doesn’t take read marks in bulk (it doesn’t offer markReadBatch). Mark posts read as you open them.</p>';
  if (a.offline) return '<p class="wr-muted">You’re offline. Mark all read when the blyg is back.</p>';
  if (!a.n) return `<p>Nothing unread in <b>${esc(a.label)}</b>.</p>`;
  return `<p>Mark <b>${plural(a.n, 'post')}</b> read in <b>${esc(a.label)}</b>?</p>
    <p class="wr-muted">Every unread post in this source and lens, not only the ones on screen. Posts updated since you read them count too.</p>
    <div class="wr-acts"><button type="button" class="wr-btn pri" data-markall-go autofocus>Mark ${a.n} read</button>
      <button type="button" class="wr-btn" data-wr-close>Cancel</button></div>`;
}

async function markAll() {
  const o = JSON.parse(S.B.mark_all_read(now()));
  closePanel();
  if (o.error) { toast(esc(o.error), 4200); return; }
  S.render();
  let failed = 0, signIn = false;
  for (const b of o.batches) {
    const r = await call(b.req.method, b.req.path, b.req.body);
    if (r.status >= 200 && r.status < 300) continue;
    S.B.mark_all_rollback(JSON.stringify(b.prior));
    failed += b.prior.length;
    if (r.status === 401) signIn = true;
  }
  if (signIn) S.live?.signIn();
  toast(failed
    ? `Marked ${o.n - failed} of ${o.n} read · ${failed} couldn’t reach the blyg`
    : `Marked ${plural(o.n, 'post')} read`, failed ? 4200 : 2400);
  persist({ quiet: true });
  persistReading();
  S.render();
}

// ---------------------------------------------------------------- posts filters
/** The filter chips over the Posts list: `{html, on, empty, all}`. */
export function filterChips() {
  const f = JSON.parse(S.B.post_filters());
  const html = f.chips.map((c) => `<button type="button" class="pf${c.on ? ' on' : ''}" data-pf="${c.key}" aria-pressed="${c.on}" title="${esc(c.tip)}">${esc(c.label)} <b>${c.n}</b></button>`).join('');
  return { html, on: f.on, empty: f.empty, all: f.chips[0]?.n ?? 0 };
}
/** Choose filter `key` (`next` steps on). `keep`: the open post stays open. */
export function pickFilter(key, keep) {
  const label = key === 'next' ? S.B.next_post_filter(keep) : S.B.set_post_filter(key, keep);
  return label;
}

// ---------------------------------------------------------------- stale refs
// Studio 0.79's Stale Refs (was Updates; the screen's key stays `updates`):
// the counts, quote refresh (schedule, Refresh All, Run now, the last runs),
// the latest outcome, the editorial queue's flags, then what needs you and
// what is stale now. Every rule and sentence is src/parity/stale_refs.rs and
// updates.rs; each part shows only where its operation is offered.
let updLoading = null;
async function updLoad() {
  if (updLoading || !S.live) return;
  updLoading = (async () => {
    try {
      if (!S.B.wr_ops_known()) await ensure('capabilities');
      if (!S.B.wr_can('listStaleThreads')) return;
      const r = await call('GET', '/api/freshness');
      said(JSON.parse(S.B.upd_loaded(r.status, r.body)));
    } finally { updLoading = null; wrRedraw(); }
  })();
}
/** The runs and the queue, each once, where offered (the schedule line is
    the settings read at start). No polling: read on open and after each
    action, as the studio's page is. */
let srLoading = null;
async function srLoad() {
  if (srLoading || !S.live) return;
  const p = JSON.parse(S.B.sr_paths());
  if (!p.runs && !p.queue) return; // read already, or not offered: no redraw
  srLoading = (async () => {
    try {
      const jobs = [];
      if (p.runs) jobs.push(call('GET', p.runs).then((r) => said(JSON.parse(S.B.sr_runs_loaded(r.status, r.body)))));
      if (p.queue) jobs.push(call('GET', p.queue).then((r) => said(JSON.parse(S.B.sr_queue_loaded(r.status, r.body)))));
      await Promise.all(jobs);
    } finally { srLoading = null; wrRedraw(); }
  })();
}
async function updProbe(sid) {
  const r = await call('GET', S.B.upd_probe_path(sid));
  S.B.upd_probed(sid, r.status, r.body);
  if (r.status === 401) S.live?.signIn();
  wrRedraw();
}
/** --- the 0.34.0 web pass, I6 --- A question is asked at the page's top;
    where the press was (the sheet's place, the button) is kept and given
    back once it's answered, whatever the answer. */
function srAsk(s, ask, from) {
  s.ask = { ...ask, from: { top: body()?.scrollTop ?? 0, sel: from ? selOf(from) : '' } };
  wrRedraw();
  const b = body();
  if (!b) return;
  b.scrollTop = 0;
  $('[data-sr-yes]', b)?.focus({ preventScroll: true });
}
function srReturn(from) {
  const b = body();
  if (!from || !b) return;
  b.scrollTop = from.top;
  // The button pressed, else (its row gone) the outcome at the top.
  const el = (from.sel && $(from.sel, b)) || $('.sr-latest', b);
  el?.focus({ preventScroll: true });
}
/** A question asked in place before something that can't be undone. */
const askCard = (a) => `<div class="wr-card sr-ask${a.danger ? ' bad' : ''}" role="alertdialog" aria-label="${esc(a.title)}"><div class="wr-l"><b>${esc(a.title)}</b><small>${esc(a.body)}</small></div>
  <div class="wr-acts"><button type="button" class="wr-btn ${a.danger ? 'danger' : 'pri'}" data-sr-yes autofocus>${esc(a.ok)}</button><button type="button" class="wr-btn" data-sr-no>Cancel</button></div></div>`;
function updatesScreen() {
  if (!S.live) return '<p class="wr-muted">Stale Refs lists your threads whose quotes have newer versions, on your blyg. The demo has none.</p>';
  const v = JSON.parse(S.B.upd_view());
  if (S.B.wr_ops_known() && !v.can) return noUpdates;
  if (!v.loaded) { updLoad(); return loadingP; }
  srLoad();
  const sr = JSON.parse(S.B.sr_view(now()));
  if (v.error) return `<p class="bad" role="alert">${esc(v.error)}</p><div class="wr-acts"><button type="button" class="wr-btn" data-upd-reload>Try again</button></div>`;
  const s = wrScreen();
  s.sel ??= new Set();
  const busy = s.busy ? 'disabled' : '';
  const outcome = (o) => o ? `<small class="sr-outcome${o.judgment ? ' warn' : ''}" role="status">${esc(o.text)}</small>` : '';
  // Studio 0.77 (a summary came with the list): needs you, then stale now.
  const heading = (t, i) => {
    if (v.summary == null || (i > 0 && v.rows[i - 1].needsYou === t.needsYou)) return '';
    return t.needsYou
      ? `<h3 class="wr-h upd-needs-you">Needs you</h3><p class="wr-muted">Quotes whose source is gone or changed under them. Nothing is wrong; each thread needs an editorial decision before it can be republished.</p>${bulk()}`
      : `<h3 class="wr-h upd-stale-now">Stale now</h3>${sr.canRun ? '<p class="wr-muted">The next run re-bakes these, oldest first.</p>' : ''}`;
  };
  const chosen = () => v.rows.filter((t) => t.needsYou && s.sel.has(t.sid)).map((t) => t.sid);
  const bulk = () => {
    const n = chosen().length;
    return sr.canAct && n ? `<div class="wr-acts sr-bulk"><span>${n} selected</span><button type="button" class="wr-btn" data-sr-act="notice" data-sr-bulk ${busy}>Replace with notices</button><button type="button" class="wr-btn" data-sr-act="mark" data-sr-bulk ${busy}>Mark for editing</button></div>` : '';
  };
  // A row's refresh: one run naming it where the blyg runs quote refresh;
  // the older refresh of one thread elsewhere.
  const refreshBtn = (t) => sr.canRun
    ? `<button type="button" class="wr-btn" data-sr-row="${esc(t.sid)}" ${busy}>Refresh</button>`
    : v.canRefresh ? `<button type="button" class="wr-btn pri" data-upd-refresh="${esc(t.sid)}" ${t.why || s.busy ? 'disabled' : ''} title="${esc(t.why || 'Publish the same words with the quotes brought up to date: a new version')}">Refresh</button>` : '';
  const actions = (t) => !(t.needsYou && sr.canAct) ? '' : `<div class="wr-acts sr-acts">
      <button type="button" class="wr-btn" data-sr-act="notice" data-sr-sid="${esc(t.sid)}" ${busy}>Notice</button>
      ${t.marked ? '' : `<button type="button" class="wr-btn" data-sr-act="mark" data-sr-sid="${esc(t.sid)}" ${busy}>Mark</button>`}
      <button type="button" class="wr-btn danger" data-sr-act="withdraw" data-sr-sid="${esc(t.sid)}" ${busy}>Withdraw…</button></div>`;
  const rows = v.rows.map((t, i) => `${heading(t, i)}<div class="wr-card${t.failed ? ' bad' : ''}${t.needsYou ? ' sr-blocked' : ''}" data-stale-row="${esc(t.sid)}"><div class="wr-row">
      ${t.needsYou && sr.canAct ? `<input type="checkbox" class="sr-pick" data-sr-pick="${esc(t.sid)}" aria-label="Select ${esc(t.title)}" ${s.sel.has(t.sid) ? 'checked' : ''}>` : `<span class="wr-ico" aria-hidden="true">${t.needsYou ? '!' : '↻'}</span>`}
      <div class="wr-l">${t.id ? `<button type="button" class="sr-title" data-sr-open="${esc(t.id)}" title="Open the thread">${esc(t.title)}</button>` : `<b>${esc(t.title)}</b>`}<small${t.needsYou ? ' class="warn"' : ''}>${esc(t.line)}</small>
      ${t.classes?.length || t.marked ? `<span class="sr-chips">${(t.classes || []).map((c) => `<span class="sr-chip warn">${esc(c)}</span>`).join('')}${t.marked ? '<span class="sr-chip">on the editing backlog</span>' : ''}</span>` : ''}
      ${!sr.canRun && t.why ? `<small class="wr-muted">${esc(t.why)}</small>` : ''}${t.failed ? `<small class="bad">${esc(t.failed)}</small>` : ''}${outcome(t.outcome)}</div>
      ${v.canProbe ? `<button type="button" class="wr-btn" data-upd-probe="${esc(t.sid)}" aria-expanded="${s.open === t.sid}">${s.open === t.sid ? '▴' : 'Quotes'}</button>` : ''}
      ${refreshBtn(t)}</div>
    ${actions(t)}
    ${s.open === t.sid ? `<div class="wr-manage">${t.quotes
      ? t.quotes.map((q) => `<div class="wr-row"><div class="wr-l"><b>${esc(q.label)}</b>${q.partial ? ' <small>excerpt</small>' : ''}<small class="${q.blocking ? 'warn' : ''}">${esc(q.words)}</small></div></div>`).join('') || '<p class="wr-muted">No quotes.</p>'
      : t.probe_error ? `<p class="bad" role="alert">${esc(t.probe_error)}</p>` : '<p class="wr-muted">Asking the quoted blygs…</p>'}</div>` : ''}
  </div>`).join('');
  // Quote refresh: its schedule, Refresh All (asked first), Run now, the runs.
  const anyReady = v.rows.some((t) => !t.needsYou);
  const refresh = sr.canRuns || sr.canRun ? `<section class="sr-refresh"><h3 class="wr-h">Quote refresh</h3>
      ${sr.schedule ? `<p class="wr-muted">${esc(sr.schedule)}. <button type="button" class="wr-link" data-sr-settings>Change</button></p>` : ''}
      ${sr.canRun ? `<div class="wr-acts top"><button type="button" class="wr-btn pri" data-sr-all ${anyReady && !s.busy ? '' : 'disabled'}>${s.busy === 'all' ? 'Refreshing…' : 'Refresh All'}</button><button type="button" class="wr-btn" data-sr-now ${busy}>Run now</button><button type="button" class="wr-btn" data-upd-reload ${busy}>Check again</button></div>` : ''}
      ${sr.runsError ? `<p class="bad" role="alert">${esc(sr.runsError)}</p>` : ''}
      ${sr.runs.length ? `<details class="sr-runs"><summary>Last run: ${esc(sr.runs[0])}</summary><ul>${sr.runs.map((l) => `<li>${esc(l)}</li>`).join('')}</ul></details>` : ''}
    </section>` : '';
  const latest = sr.outcome ? `<p class="sr-latest${sr.outcome.judgment ? ' warn' : ''}" role="status" tabindex="-1"><b>${esc(sr.outcome.title)}</b>: ${esc(sr.outcome.text)}</p>` : '';
  // The flags: a quote re-baked whose source's words changed, word by word.
  // `diff` is escaped HTML from src/writing.rs `diff_html` (its own <del>
  // and <ins> only), so it may be innerHTML.
  const flags = sr.flags.length ? `<section class="sr-flags"><h3 class="wr-h">Flagged, for a second look</h3>
      <p class="wr-muted">These quotes were re-baked and their source's words changed. Rewrite your own words around one if they no longer fit, or mark it fine.</p>
      ${sr.flags.map((f) => `<div class="wr-card sr-flag"><div class="wr-row"><div class="wr-l"><b>${esc(f.title)}</b> <span class="sr-chip warn">${esc(f.judged)}</span></div></div>
        ${f.unchanged ? `<p class="wr-muted sr-same">${esc(f.unchanged)}</p>` : ''}<p class="sr-diff">${f.diff}</p>
        <div class="wr-acts">${sr.canDismiss ? `<button type="button" class="wr-btn" data-sr-fine="${esc(f.id)}" ${busy}>Fine</button>` : ''}${f.open ? `<button type="button" class="wr-btn" data-sr-open="${esc(f.open)}">Open the thread</button>` : ''}</div></div>`).join('')}
    </section>` : '';
  const legacyAll = !sr.canRun && v.rows.length && v.canRefresh ? `<label class="wr-field">Edit note <input name="updnote" autocomplete="off" value="${esc(v.note)}"></label>
    <div class="wr-acts top"><button type="button" class="wr-btn pri" data-upd-all ${v.rows.some((t) => !t.why) && !s.busy ? '' : 'disabled'}>Refresh all</button><button type="button" class="wr-btn" data-upd-reload>Check again</button></div>` : '';
  return `${s.ask ? askCard(s.ask) : ''}<p class="wr-muted">${esc(sr.note)}</p>
    ${v.summary != null ? `<p class="upd-summary">${esc(v.summary)}</p>` : ''}
    ${refresh}${latest}${legacyAll}${flags}
    ${sr.queueError ? `<p class="bad" role="alert">${esc(sr.queueError)}</p>` : ''}
    ${rows || '<p class="wr-muted">Nothing is stale right now.</p>'}
    ${!v.rows.length && !sr.canRun ? '<div class="wr-acts"><button type="button" class="wr-btn" data-upd-reload>Check again</button></div>' : ''}`;
}
const noUpdates = '<p class="wr-muted">Your blyg doesn’t list stale quotes (it doesn’t offer listStaleThreads).</p>';

/** After a run or an action: everything is read again, and your posts too
    (a republish made new versions). */
function srAfter() {
  S.live && refresh();
  wrRedraw();
}
/** A run now: `scope` is `now`, `all` or a thread's server id. */
async function srRun(scope) {
  const s = wrScreen();
  const o = JSON.parse(S.B.sr_run_request(scope));
  if (o.error) { toast(esc(o.error), 4200); return; }
  s.busy = scope === 'all' ? 'all' : true; wrRedraw();
  try {
    const r = await call(o.req.method, o.req.path, o.req.body);
    const out = JSON.parse(S.B.sr_ran(scope, r.status, r.body));
    if (out.error) said(out);
    else if (out.toast) toast(esc(out.toast), 4200);
  } finally { s.busy = false; srAfter(); }
}
/** Notice, mark or withdraw for `sids`, asked first where it says so. */
async function srAct(action, sids, asked = false, from = null) {
  const s = wrScreen();
  const o = JSON.parse(S.B.sr_action_request(action, JSON.stringify(sids)));
  if (o.error) { toast(esc(o.error), 4200); return; }
  if (o.confirm && !asked) { srAsk(s, { ...o.confirm, then: () => srAct(action, sids, true) }, from); return; }
  s.busy = true; wrRedraw();
  try {
    const r = await call(o.req.method, o.req.path, o.req.body);
    const out = JSON.parse(S.B.sr_acted(action, r.status, r.body));
    if (out.error) said(out); else toast(esc(out.toast));
    s.sel?.clear();
  } finally { s.busy = false; srAfter(); }
}
async function srFine(id) {
  const o = JSON.parse(S.B.sr_dismiss_request(id));
  if (o.error) { toast(esc(o.error), 4200); return; }
  const r = await call(o.req.method, o.req.path, o.req.body);
  said(JSON.parse(S.B.sr_dismissed(id, r.status, r.body)));
  wrRedraw();
}

/** Refresh thread `sid`; resolves to whether it did. */
async function refreshOne(sid) {
  const note = $('[name="updnote"]', body())?.value ?? '';
  const o = JSON.parse(S.B.upd_refresh_request(sid, note));
  if (o.error) { toast(esc(o.error), 4200); return false; }
  const r = await call(o.req.method, o.req.path, o.req.body);
  const out = JSON.parse(S.B.upd_refreshed(sid, r.status, r.body));
  // The post itself, as after a publish: read again, or the conflict shown.
  const a = JSON.parse(S.B.live_command_answer(o.id, r.status, r.body));
  if (a.fetch) {
    const g = await call('GET', a.fetch);
    if (a.conflict) S.B.live_conflict(a.conflict, g.status, g.body);
    else S.B.live_apply_item(o.id, g.status, g.body, '');
  }
  await persist({ quiet: true });
  S.render();
  if (out.error) { said(out); return false; }
  return out.toast;
}
async function refreshMany(sids) {
  const s = wrScreen();
  s.busy = true; wrRedraw();
  let ok = 0, last = '';
  try {
    for (const sid of sids) { const done = await refreshOne(sid); if (done) { ok++; last = done; } }
  } finally { s.busy = false; wrRedraw(); }
  if (sids.length === 1 && ok) toast(`Refreshed · ${esc(last)}`);
  else if (sids.length > 1) toast(ok === sids.length ? `Refreshed ${plural(ok, 'thread')}` : `Refreshed ${ok} of ${sids.length} threads · the list says what went wrong`, 4200);
}

// ---------------------------------------------------------------- client access
let accLoading = null;
async function accLoad() {
  if (accLoading || !S.live) return;
  accLoading = (async () => {
    try {
      const r = await call('GET', '/api/authorizations');
      said(JSON.parse(S.B.acc_loaded(r.status, r.body)));
    } finally { accLoading = null; wrRedraw(); }
  })();
}
function accessScreen() {
  if (!S.live) return '<p class="wr-muted">Client access lets tools act as you on your blyg. The demo has no blyg.</p>';
  const v = JSON.parse(S.B.acc_view());
  if (v.state === 'loading') { accLoad(); return loadingP; }
  if (v.state === 'unsupported') return '<p class="wr-muted">Your blyg doesn’t offer client access (blygger-studio 0.56 or later does).</p>';
  if (v.state === 'error') return `<p class="bad" role="alert">${esc(v.error)}</p><div class="wr-acts"><button type="button" class="wr-btn" data-acc-reload>Try again</button></div>`;
  const s = wrScreen();
  s.scopes ??= new Set(['owner:read']);
  const once = s.token ? `<div class="wr-card wr-token" role="alert"><div class="wr-l"><b>Copy “${esc(s.token.name)}”’s token now</b>
      <small>It won’t be shown again. It expires in ${plural(s.token.days, 'day')}. Keep it in your tool’s own credential store.</small></div>
      <textarea class="wr-tok" data-token-once readonly rows="3" aria-label="The new access token" spellcheck="false">${esc(s.token.token)}</textarea>
      <div class="wr-acts"><button type="button" class="wr-btn pri" data-token-copy>Copy</button><button type="button" class="wr-btn" data-token-done>Done</button></div></div>` : '';
  const rows = v.rows.map((a) => `<div class="wr-card"><div class="wr-row"><span class="wr-ico" aria-hidden="true">🔑</span>
      <div class="wr-l"><b>${esc(a.name)}</b> <small>${esc(a.kind)} · ${esc(a.resource)}</small><small>${esc(a.scopes)}</small>
      <small class="wr-muted">made ${esc(a.created)}${a.times.map((t) => ` · ${esc(t.label)} ${esc(t.at)}`).join('')}</small></div>
      <button type="button" class="wr-btn danger" data-revoke="${esc(a.id)}">${s.confirm === a.id ? 'Yes, revoke' : 'Revoke'}</button></div></div>`).join('');
  return `${once}<p class="wr-muted">Tools and MCP apps that can act as you, without your password. Revoking one stops it at once; your Studio sign-in, and this app, stay signed in.</p>
    <div class="wr-h">Authorizations</div>
    ${rows || '<p class="wr-muted">Nothing can act as you yet.</p>'}
    ${v.rows.length ? `<div class="wr-acts"><button type="button" class="wr-btn danger" data-revoke="all">${s.confirm === 'all' ? 'Yes, revoke every one' : 'Revoke all client access'}</button></div>` : ''}
    <div class="wr-h">Create a manual token</div>
    <form class="wr-form" data-form="token">
      <p class="wr-muted">For a tool that can’t sign in with OAuth. It lasts 30 days and is shown once.</p>
      <label class="wr-field">Name <input name="tokname" maxlength="100" autocomplete="off" placeholder="The tool it’s for"></label>
      <label class="wr-field">For <select name="tokres"><option value="api">the REST API</option><option value="mcp">MCP</option></select></label>
      <fieldset class="wr-fs"><legend>It may</legend>${v.scopes.map((c) => `<label class="wr-row wr-radio"><input type="checkbox" data-tokscope="${esc(c.key)}" ${s.scopes.has(c.key) ? 'checked' : ''}><div class="wr-l"><b>${esc(c.key)}</b><small>${esc(c.label)}</small></div></label>`).join('')}</fieldset>
      <div class="wr-acts"><button type="submit" class="wr-btn pri" ${s.busy ? 'disabled' : ''}>Create token</button></div>
    </form>`;
}
async function makeToken(f) {
  const s = wrScreen();
  const o = JSON.parse(S.B.acc_create_request(f.tokname.value, JSON.stringify([...s.scopes]), f.tokres.value));
  if (o.error) { toast(esc(o.error), 4200); return; }
  s.busy = true; wrRedraw();
  try {
    const r = await call(o.req.method, o.req.path, o.req.body);
    const t = JSON.parse(S.B.acc_created(r.status, r.body));
    if (t.error) { said(t); return; }
    s.token = t; // in this screen only: gone with Done, or when the panel closes
    f.tokname.value = '';
  } finally { s.busy = false; wrRedraw(); }
  $('[data-token-once]', body())?.focus();
}
async function revoke(id) {
  const s = wrScreen();
  if (s.confirm !== id) { s.confirm = id; wrRedraw(); return; }
  s.confirm = null;
  const o = JSON.parse(S.B.acc_revoke_request(id));
  const r = await call(o.req.method, o.req.path, o.req.body);
  const out = JSON.parse(S.B.acc_revoked(id, r.status, r.body));
  if (out.toast) toast(esc(out.toast)); else said(out);
  wrRedraw();
}

// ---------------------------------------------------------------- the panel
wrExtend({
  titles: { markall: 'Mark all read', updates: 'Stale Refs', access: 'Client access' },
  screens: { markall: markAllScreen, updates: updatesScreen, access: accessScreen },
  async click(t, d, s) {
    if ('markallGo' in d) { markAll(); return true; }
    if ('updReload' in d) { S.B.upd_forget(); S.B.sr_forget_all(); wrRedraw(); return true; }
    if (d.updProbe) {
      s.open = s.open === d.updProbe ? null : d.updProbe;
      wrRedraw();
      if (s.open) updProbe(d.updProbe);
      return true;
    }
    if (d.updRefresh) { await refreshMany([d.updRefresh]); return true; }
    // --- web 0.80 --- Stale Refs
    if ('srYes' in d) { const a = s.ask; s.ask = null; await a?.then(); srReturn(a?.from); return true; }
    if ('srNo' in d) { const from = s.ask?.from; s.ask = null; wrRedraw(); srReturn(from); return true; }
    if (d.srRow) { await srRun(d.srRow); return true; }
    if ('srNow' in d) { await srRun('now'); return true; }
    if ('srAll' in d) {
      const a = JSON.parse(S.B.sr_all_prompt());
      srAsk(s, { title: a.title, body: a.body, ok: 'Refresh all', danger: false, then: () => srRun('all') }, t);
      return true;
    }
    if (d.srAct) {
      const sids = 'srBulk' in d ? JSON.parse(S.B.upd_view()).rows.filter((t) => t.needsYou && s.sel?.has(t.sid)).map((t) => t.sid) : [d.srSid];
      await srAct(d.srAct, sids, false, t);
      return true;
    }
    if (d.srFine) { await srFine(d.srFine); return true; }
    if (d.srOpen) { closePanel(); S.writing?.openOwn(d.srOpen); return true; }
    // Settings at Housekeeping; closed, saved or not, back here (I5).
    if ('srSettings' in d) { closePanel(); S.writing?.openSettings({ section: 'housekeeping', then: () => go('updates') }); return true; }
    if ('updAll' in d) {
      const v = JSON.parse(S.B.upd_view());
      await refreshMany(v.rows.filter((r) => !r.why).map((r) => r.sid));
      return true;
    }
    if ('accReload' in d) { S.B.acc_forget(); wrRedraw(); return true; }
    if (d.revoke) { await revoke(d.revoke); return true; }
    if ('tokenCopy' in d) { if (s.token) await copyText(s.token.token); toast('Copied'); return true; }
    if ('tokenDone' in d) { s.token = null; wrRedraw(); return true; }
    return false;
  },
  async submit(f, kind) {
    if (kind !== 'token') return false;
    await makeToken(f);
    return true;
  },
});

// --- web 0.80 --- the blocked threads chosen for a bulk action.
$('#wr-panel')?.addEventListener('change', (e) => {
  const c = e.target.closest?.('[data-sr-pick]');
  const s = wrScreen();
  if (!c || !s?.sel) return;
  if (c.checked) s.sel.add(c.dataset.srPick); else s.sel.delete(c.dataset.srPick);
  wrRedraw();
});

// The token form's permissions live on its screen, so a redraw keeps them.
$('#wr-panel')?.addEventListener('change', (e) => {
  const c = e.target.closest?.('[data-tokscope]');
  const s = wrScreen();
  if (!c || !s?.scopes) return;
  if (c.checked) s.scopes.add(c.dataset.tokscope); else s.scopes.delete(c.dataset.tokscope);
});
