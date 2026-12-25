// --- web reading --- Count an entry as read (Blyg › Count as read;
// src/parity/count_read.rs): the blyg's `readerMarkRead`, the studio's
// three choices in its words, saved alone (PATCH /api/settings
// {readerMarkRead}) and followed by this reader: under "Only when I mark it",
// opening a post leaves it unread. Shown where the blyg's settings have the
// key. Calls go through live.js `call` (same-origin /api/ only).

import { S, esc, toast } from './core.js';
import { call } from './live.js';
import { wrExtend, wrScreen, wrRedraw, ensure } from './web-reading.js';

const J = (s) => JSON.parse(s);

function screen() {
  const v = J(S.B.cr_view());
  if (!v.known) { ensure('settings'); return '<p class="wr-muted">Reading it from the blyg…</p>'; }
  if (!v.served) return '<p class="wr-muted">Your blyg doesn’t have this setting (blygger-studio 0.70 or later does). Opening a post marks it read.</p>';
  const s = wrScreen();
  // A named radio group; a busy choice stays focusable (aria-disabled,
  // refused in `choose`), so the focus isn't dropped while it saves.
  return `<fieldset class="wr-fs" role="radiogroup" aria-labelledby="cr-legend"><legend id="cr-legend">${esc(v.title)}</legend>${v.options.map((o) => `<button type="button" class="wr-row wr-radio" role="radio" aria-checked="${o.on}" data-cr="${esc(o.value)}" aria-disabled="${s.busy}"><span aria-hidden="true">${o.on ? '●' : '○'}</span><span class="wr-l"><b>${esc(o.label)}</b><small>${esc(o.hint)}</small></span></button>`).join('')}</fieldset>
    <p class="wr-muted">${esc(v.note)}</p>
    <p class="wr-muted">${v.live ? 'Saved on your blyg, for every device you read on.' : 'The demo’s pretend blyg: kept in this page only.'}</p>`;
}

async function choose(value) {
  const s = wrScreen();
  if (s.busy) return;
  const o = J(S.B.cr_choose(value));
  if (o.error) { toast(esc(o.error), 4200); return; }
  if (o.saved) { toast(esc(o.saved)); wrRedraw(); S.render(); return; }
  s.busy = true; wrRedraw();
  try {
    const r = await call(o.req.method, o.req.path, o.req.body);
    const a = J(S.B.cr_answer(r.status, r.body));
    if (a.code === 'unauthorized') S.live?.signIn();
    else if (a.error) toast(esc(a.error), 4200);
    else toast(esc(a.saved));
  } finally { s.busy = false; wrRedraw(); }
}

wrExtend({
  titles: { countread: 'Count as read' },
  screens: { countread: screen },
  async click(t, d, s) {
    if (s?.name !== 'countread' || !d.cr) return false;
    await choose(d.cr);
    return true;
  },
});
