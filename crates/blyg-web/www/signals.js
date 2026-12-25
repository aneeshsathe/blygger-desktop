// --- web reading --- Signals (Blyg › Signals; src/parity/signals.rs): the
// studio's private record of what you marked more or less like this,
// collected in hoppers and responded to. Three tabs with the blyg's counts
// (More like this, Less like this, Activity), 50 to a page, "Load more"
// going on from the cursor. A row's label opens its source while you still
// follow it; an activity row in one of your posts opens that post.
//
// Labels are text (the studio's labelHtml is the target's own markup). Calls
// go through live.js `call` (same-origin /api/ only).

import { S, esc, toast } from './core.js';
import { call } from './live.js';
import { wrExtend, wrScreen, wrRedraw, ensure, closePanel } from './web-reading.js';

const J = (s) => JSON.parse(s);
const loadingP = '<p class="wr-muted">Reading it from the blyg…</p>';
const reading = {}; // view → its read in flight

/** Read `view` (`liked`, `disliked`, `activity`, `summary`): its first
    page, or with `more` the next. Redraws when it's read. */
function read(view, more = false) {
  if (reading[view] || !S.live || S.B.is_offline()) return;
  const o = J(S.B.sig_request(view, more));
  if (o.error) return;
  reading[view] = (async () => {
    try {
      const r = await call(o.req.method, o.req.path, o.req.body);
      const a = J(S.B.sig_loaded(view, more, r.status, r.body));
      if (a.code === 'unauthorized') S.live?.signIn();
      else if (a.error && more) toast(esc(a.error), 4200);
    } finally { reading[view] = null; wrRedraw(); }
  })();
}

function screen() {
  const s = wrScreen();
  s.view ??= 'liked';
  if (S.live && !S.B.wr_ops_known()) ensure('capabilities');
  const v = J(S.B.sig_view(s.view));
  if (v.state === 'demo') return '<p class="wr-muted">Signals are kept on your blyg: the more and less like this you mark, and what you collect and respond to. The demo has no blyg.</p>';
  if (v.state === 'unsupported') return '<p class="wr-muted">Your blyg doesn’t keep signals (blygger-studio 0.25 or later does).</p>';
  const known = !S.live || S.B.wr_ops_known();
  if (known && !s.counted) { s.counted = true; read('summary'); }
  const tabs = `<div class="wr-seg" role="tablist" aria-label="Signals view">${v.tabs.map((t) => `<button type="button" role="tab" id="sig-tab-${esc(t.key)}" aria-controls="sig-panel" class="wr-btn${t.on ? ' on' : ''}" aria-selected="${t.on}" data-sig-tab="${esc(t.key)}">${esc(t.label)}${t.n != null ? ` <small class="wr-n">${t.n}</small>` : ''}</button>`).join('')}</div>`;
  let list;
  if (v.state === 'loading') { if (known) read(s.view); list = loadingP; }
  else if (v.state === 'error') list = `<p class="bad" role="alert">${esc(v.error)}</p><div class="wr-acts"><button type="button" class="wr-btn" data-sig-reload>Try again</button></div>`;
  else if (!v.rows.length) list = `<p class="wr-muted">${esc(v.empty)}</p>`;
  else {
    list = v.rows.map((r) => {
      const label = r.sub ? `<button type="button" class="lin" data-show="${esc(r.sub)}">${esc(r.label)}</button>` : `<b>${esc(r.label)}</b>`;
      const what = r.what ? `${esc(r.what)}${r.own ? ` <button type="button" class="lin" data-sig-own="${esc(r.own)}">open your post</button>` : ''} · ` : '';
      return `<div class="wr-row"><div class="wr-l">${label}<small>${what}${esc(r.host)} · ${esc(r.when)}${r.note ? ` · ${esc(r.note)}` : ''}</small></div></div>`;
    }).join('');
    if (v.more) list += `<div class="wr-acts"><button type="button" class="wr-btn" data-sig-more ${reading[s.view] ? 'disabled' : ''}>${s.view === 'activity' ? 'Load more activity' : 'Load more'}</button></div>`;
  }
  return `<p class="wr-muted">${esc(v.note)}</p>${tabs}<div role="tabpanel" id="sig-panel" aria-labelledby="sig-tab-${esc(s.view)}" tabindex="0">${list}</div>`;
}

wrExtend({
  titles: { signals: 'Signals' },
  screens: { signals: screen },
  click(t, d, s) {
    if (s?.name !== 'signals') return false;
    if (d.sigTab) { s.view = d.sigTab; wrRedraw(); return true; }
    if ('sigMore' in d) { read(s.view, true); return true; }
    if ('sigReload' in d) { S.B.sig_forget(); s.counted = false; wrRedraw(); return true; }
    if (d.sigOwn) { closePanel(); S.writing?.openOwn(d.sigOwn); return true; }
    return false; // `data-show` opens the source (web-reading.js)
  },
});
