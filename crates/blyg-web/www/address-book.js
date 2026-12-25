// --- web reading --- The Address book (Blyg › Address book;
// src/parity/contacts.rs): the studio's Settings › Address book. Your
// contacts, a form to add one (handle, display name, URL, checked as the
// studio checks them), and Remove, asked first: the button's second press
// removes. After an add, the blyg reads the person's page for the addresses
// it lists (best effort). The `@` list while writing reads the same book.
//
// Names and addresses are text; an address is a link only when it's http(s).
// Calls go through live.js `call` (same-origin /api/ only).

import { S, esc, toast } from './core.js';
import { call } from './live.js';
import { wrExtend, wrScreen, wrRedraw, ensure } from './web-reading.js';

const J = (s) => JSON.parse(s);
const loadingP = '<p class="wr-muted">Reading it from the blyg…</p>';
let loading = null;

function said(o) {
  if (o?.code === 'unauthorized') S.live?.signIn();
  else if (o?.error) toast(esc(o.error), 4200);
}

function load() {
  if (loading || !S.live || S.B.is_offline()) return;
  loading = (async () => {
    try {
      const r = await call('GET', '/api/contacts');
      said(J(S.B.ab_loaded(r.status, r.body)));
    } finally { loading = null; wrRedraw(); }
  })();
}

function screen() {
  if (S.live && !S.B.wr_ops_known()) ensure('capabilities');
  const v = J(S.B.ab_view());
  if (v.state === 'demo') return '<p class="wr-muted">Your address book is kept on your blyg: the people you mention as @handle. The demo has no blyg.</p>';
  if (v.state === 'unsupported') return '<p class="wr-muted">Your blyg doesn’t keep contacts. They need blygger-studio 0.56 or later.</p>';
  if (v.state === 'loading') { if (S.B.wr_ops_known()) load(); return loadingP; }
  if (v.state === 'error') return `<p class="bad" role="alert">${esc(v.error)}</p><div class="wr-acts"><button type="button" class="wr-btn" data-ab-reload>Try again</button></div>`;
  const s = wrScreen();
  const rows = v.rows.map((c) => `<div class="wr-card"><div class="wr-row"><span class="wr-ico" aria-hidden="true">@</span>
      <div class="wr-l"><b>@${esc(c.handle)}</b> <span>${esc(c.name)}</span>
        <small>${c.link ? `<a href="${esc(c.link)}" target="_blank" rel="noopener noreferrer">${esc(c.url)}</a>` : esc(c.url)}${c.checked ? ` · ${c.checked} checked identifier${c.checked === 1 ? '' : 's'}` : ''}</small></div>
      <button type="button" class="wr-btn danger" data-ab-remove="${esc(c.id)}" aria-label="${esc(s.confirm === c.id ? c.confirm : c.ask)}">${s.confirm === c.id ? 'Yes, remove' : 'Remove'}</button></div></div>`).join('');
  return `<p class="wr-muted">${esc(v.note)}</p>
    ${rows || '<p class="wr-muted">No contacts yet.</p>'}
    <div class="wr-h">Add a contact</div>
    <form class="wr-form" data-form="contact">
      <label class="wr-field">Handle <input name="abhandle" autocomplete="off" spellcheck="false" placeholder="lin"><small class="wr-muted">private to you</small></label>
      <label class="wr-field">Display name <input name="abname" autocomplete="off" maxlength="200"><small class="wr-muted">Displayed on public page</small></label>
      <label class="wr-field">URL <input name="aburl" inputmode="url" spellcheck="false" autocomplete="off" placeholder="https://"><small class="wr-muted">Where the person can be found, such as a blyg address or social feed profile</small></label>
      <div class="wr-acts"><button type="submit" class="wr-btn pri" aria-disabled="${!!s.busy}">Add contact</button></div>
    </form>`;
}

async function add(f) {
  const s = wrScreen();
  if (s.busy) return; // aria-disabled: it keeps the focus while it adds
  const o = J(S.B.ab_add_request(f.abhandle.value, f.abname.value, f.aburl.value));
  if (o.error) { toast(esc(o.error), 4200); return; }
  s.busy = true; wrRedraw();
  try {
    const r = await call(o.req.method, o.req.path, o.req.body);
    const a = J(S.B.ab_added(r.status, r.body));
    if (a.error) { said(a); return; }
    toast(`${esc(a.toast)} · ${esc(a.sub)}`);
    for (const k of ['abhandle', 'abname', 'aburl']) f[k].value = '';
    if (a.resolve) {
      // Best effort: a page that can't be read leaves a contact that works.
      call(a.resolve.method, a.resolve.path, a.resolve.body).then((x) => { S.B.ab_resolved(x.status, x.body); wrRedraw(); }, () => {});
    }
  } finally { s.busy = false; wrRedraw(); }
}

async function remove(id) {
  const s = wrScreen();
  if (s.confirm !== id) { s.confirm = id; wrRedraw(); return; }
  s.confirm = null;
  const o = J(S.B.ab_remove_request(id));
  const r = await call(o.req.method, o.req.path, o.req.body);
  const a = J(S.B.ab_removed(id, r.status, r.body));
  if (a.toast) toast(`${esc(a.toast)} · ${esc(a.sub)}`); else said(a);
  wrRedraw();
}

wrExtend({
  titles: { contacts: 'Address book' },
  screens: { contacts: screen },
  async click(t, d, s) {
    if (s?.name !== 'contacts') return false;
    if ('abReload' in d) { S.B.ab_forget(); wrRedraw(); return true; }
    if (d.abRemove) { await remove(d.abRemove); return true; }
    return false;
  },
  async submit(f, kind) {
    if (kind !== 'contact') return false;
    await add(f);
    return true;
  },
});
