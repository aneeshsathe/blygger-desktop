// --- web reading --- Catch up (src/parity/catch_up.rs): the conversation a
// post carries, oldest first, each card only that post's own words. Offered
// under a post you read that draws on another (the studio's "catch up" on an
// entry), and from Blyg › Catch up for the post last opened. Loaded when a
// post first opens or the hub asks for it, never at start. "Whole
// conversation" adds the side branches; "Summarize" asks the blyg's text
// helpers for a few sentences, where it offers that.
//
// A card's HTML is the reader's, cleaned by Burrow's sanitiser against the
// post's origin; a cited excerpt and the summary are text. Calls go through
// live.js `call` (same-origin /api/ only).

import { S, esc, toast } from './core.js';
import { call } from './live.js';
import { wrExtend, wrScreen, wrRedraw, go, openHeld } from './web-reading.js';

const J = (s) => JSON.parse(s);
let last = null; // the reading key of the post last opened

/** Blyg › Catch up: the post last opened, else say how to get one. */
export function catchUpOpen() {
  if (last && S.B.cu_offered(last)) { go('catchup', { key: last, whole: false }); return; }
  toast(last ? 'This post draws on nothing known here: there’s no conversation before it' : 'No post to catch up on · Open a post in Reading first', 4200);
}

/** Under a post you read (web-reading.js `opened`): Catch up, where it
    draws on another. */
export function bar(key, host) {
  last = key;
  host.querySelector('.wr-catchup')?.remove();
  if (!S.B.cu_offered(key)) return;
  const b = document.createElement('div');
  b.className = 'wr-catchup wr-acts';
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.className = 'wr-btn';
  btn.textContent = 'Catch up';
  btn.title = 'The conversation this post carries, oldest first';
  btn.addEventListener('click', () => go('catchup', { key, whole: false }));
  b.append(btn);
  host.append(b);
}

function screen() {
  const s = wrScreen();
  const c = J(S.B.cu_view(s.key, !!s.whole));
  if (!c.found) return '<p class="wr-muted">That post isn’t here any more.</p>';
  const sum = c.summary;
  const summary = !sum.offered ? '' : sum.state === 'done'
    ? `<div class="wr-card cu-summary" data-generated="helper"><div class="wr-h">AI summary</div><p>${esc(sum.text)}</p><small class="wr-muted">${esc(sum.foot)}</small></div>`
    : `${sum.state === 'failed' ? `<p class="bad" role="alert">${esc(sum.text)}</p>` : ''}<div class="wr-acts"><button type="button" class="wr-btn" data-cu-sum ${s.busy ? 'disabled' : ''}>${s.busy ? 'Summarizing…' : 'Summarize'}</button></div>`;
  const card = (e) => {
    const body = e.kind === 'own' ? (e.html.trim() ? `<div class="item-content cu-body">${e.html}</div>` : '<p class="wr-muted">Only quotes, no words of its own.</p>')
      : e.kind === 'cited' ? `<p class="cu-cited"><small class="wr-muted">What the quoting post cited</small><br>${esc(e.text)}</p>`
        : e.kind === 'page' ? `<p class="wr-muted">A web page${e.url ? `: <a href="${esc(e.url)}" target="_blank" rel="noopener noreferrer">${esc(e.url)}</a>` : ''}</p>`
          : e.kind === 'notheld' ? '<p class="wr-muted">Not held here.</p>' : '<p class="wr-muted">A post that names no blyg: it can’t be found.</p>';
    const who = e.key ? `<button type="button" class="lin" data-cu-open="${esc(e.key)}">${esc(e.who)}</button>` : `<b>${esc(e.who)}</b>`;
    return `<li class="wr-card cu-card${e.start ? ' start' : ''}${e.side ? ' side' : ''} cu-d${Math.min(e.indent, 4)}">
      <p class="cu-meta">${who} <small>· ${esc(e.link)}${e.day ? ` · ${esc(e.day)}` : ''}</small></p>${body}</li>`;
  };
  return `<p class="wr-muted">${esc(c.span)} · ${c.n} post${c.n === 1 ? '' : 's'}. ${esc(c.hint)}</p>
    <label class="wr-toggle"><input type="checkbox" data-cu-whole ${s.whole ? 'checked' : ''}> Whole conversation <small>Side replies to the posts above, too</small></label>
    ${summary}
    ${c.empty ? `<p class="wr-muted">${esc(c.empty)}</p>` : ''}
    <ol class="cu-list" aria-label="The conversation, oldest first">${c.entries.map(card).join('')}</ol>`;
}

async function summarize(s) {
  const o = J(S.B.cu_summary_request(s.key));
  if (o.error) { toast(esc(o.error), 4200); return; }
  s.busy = true; wrRedraw();
  try {
    const r = await call(o.req.method, o.req.path, o.req.body);
    const a = J(S.B.cu_summary_answer(s.key, r.status, r.body));
    if (a.code === 'unauthorized') S.live?.signIn();
  } finally { s.busy = false; wrRedraw(); }
}

wrExtend({
  titles: { catchup: 'Catch up' },
  screens: { catchup: screen },
  async click(t, d, s) {
    if (s?.name !== 'catchup') return false;
    if ('cuSum' in d) { await summarize(s); return true; }
    if (d.cuOpen) { openHeld(d.cuOpen); return true; }
    return false;
  },
});

document.getElementById('wr-panel')?.addEventListener('change', (e) => {
  const s = wrScreen();
  if (!e.target.matches?.('[data-cu-whole]') || s?.name !== 'catchup') return;
  s.whole = e.target.checked;
  wrRedraw();
});
