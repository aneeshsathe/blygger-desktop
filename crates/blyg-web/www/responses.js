// --- web reading --- Responses, per post (src/parity/responses.rs): on the
// Responses screen, each of your posts chooses what its public page shows
// (Show, Hide, Site default), one PATCH /api/items/{id} {expectedRevision,
// responses} sent as the desktop sends it; the blyg's answer is the post as
// it holds it. Its link notices are listed apart, under "Linked from"
// (web-reading.js draws both). Calls go through live.js `call`.

import { S, esc, toast } from './core.js';
import { call } from './live.js';
import { wrExtend, wrRedraw } from './web-reading.js';

const J = (s) => JSON.parse(s);

async function choose(id, mode) {
  const o = J(S.B.rs_set_request(id, mode));
  if (o.error) { toast(esc(o.error), 4200); return; }
  if (o.toast) { toast(esc(o.toast)); wrRedraw(); return; }
  const r = await call(o.req.method, o.req.path, o.req.body);
  const a = J(S.B.rs_set_answer(id, r.status, r.body));
  if (a.code === 'unauthorized') S.live?.signIn();
  else if (a.error) toast(esc(a.error), 4200);
  else toast(`${esc(a.toast)}${a.sub ? ` · ${esc(a.sub)}` : ''}`);
  wrRedraw();
}

wrExtend({
  async click(t, d, s) {
    if (s?.name !== 'mentions' || !d.rsItem) return false;
    if (t.getAttribute('aria-pressed') === 'true') return true;
    await choose(d.rsItem, d.rsMode);
    return true;
  },
});
