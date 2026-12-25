// Shared by the desktop window (desk.js) and the phone app (phone.js): the
// wasm `Burrow`, storage, sync, toasts and sheets, the paged editor bar,
// and the Read tab's post view (sentences you can hold) and swipe cards.
// Every rule lives in Burrow's Rust; this draws and forwards.

export const $ = (s, root = document) => root.querySelector(s);
export const $$ = (s, root = document) => [...root.querySelectorAll(s)];
export const now = () => Date.now();
export const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
export const reducedMotion = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

export const S = {
  B: null,          // the wasm Burrow
  layout: null,     // 'desk' | 'phone'
  themes: [],
  theme: null,
  render: () => {}, // the active layout's render
  live: null,       // live.js, on a blyg (null: the demo)
};
export const isLive = () => !!S.live;
export const isPhone = () => S.layout === 'phone';

// ---------------------------------------------------------------- storage
// The store is one JSON value under one IndexedDB key: `store` for the
// demo's sample data, `live` for your blyg (its cache and outbox), so the
// two never mix. Live, the reading list is apart, under `live-reading`.
// Every call is guarded: a private window or blocked storage just means no
// persistence.
const DB = 'burrow-web', OS = 'kv';
const storeKey = () => (S.live ? 'live' : 'store');
function idb() {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB, 1);
    req.onupgradeneeded = () => req.result.createObjectStore(OS);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}
// One connection for every read and write (opening one costs a start
// tens of milliseconds).
let dbp;
export async function load(key = 'store') {
  try {
    dbp ??= idb();
    const db = await dbp;
    return await new Promise((resolve) => {
      const r = db.transaction(OS).objectStore(OS).get(key);
      r.onsuccess = () => resolve(typeof r.result === 'string' ? r.result : undefined);
      r.onerror = () => resolve(undefined);
    });
  } catch { dbp = undefined; return undefined; }
}
async function put(key, value) {
  try {
    dbp ??= idb();
    const db = await dbp;
    await new Promise((resolve, reject) => {
      const tx = db.transaction(OS, 'readwrite');
      tx.objectStore(OS).put(value, key);
      tx.oncomplete = resolve; tx.onerror = () => reject(tx.error);
    });
    return true;
  } catch { dbp = undefined; return false; }
}
let saving = null;
/** Write the store to IndexedDB. Live, a change saved this way (a read
    mark, a hopper, a delete) also goes to the blyg after a pause, unless
    `quiet` (the outbox's own writes). Calls in one turn make one write.
    The snapshot holds your posts, the outbox and your marks; the reading
    list (thousands of posts) has its own, `persistReading`. */
export function persist({ quiet = false } = {}) {
  if (S.live && !quiet) scheduleSend();
  saving ??= new Promise((resolve) => setTimeout(() => {
    saving = null;
    put(storeKey(), S.B.to_json()).then(resolve);
  }, 0));
  return saving;
}
/** Live: write the reading list, when it changed since it was last
    written (after a refresh read it, and when the page is hidden). */
export function persistReading() {
  if (!S.live || !S.B?.reading_dirty()) return Promise.resolve(true);
  return put('live-reading', S.B.reading_json());
}
export const pref = {
  get(k) { try { return localStorage.getItem('burrow-web.' + k); } catch { return null; } },
  set(k, v) { try { localStorage.setItem('burrow-web.' + k, v); } catch {} },
};

// ---------------------------------------------------------------- sync
// Each keystroke is in the store at once ("saved in this browser"); ~800 ms
// after typing stops the store is written to IndexedDB, the demo's push.
// Live, it is written at once and the outbox goes to the blyg after the
// pause (live.js), each edit with the revision it was based on.
let syncT;
function scheduleSend() {
  clearTimeout(syncT);
  if (!S.B.is_offline()) syncT = setTimeout(() => S.live.flush({ all: false }), 800);
}
export function touched() {
  S.render();
  clearTimeout(syncT);
  if (S.live) { persist(); return; }
  if (S.B.is_offline()) { persist(); return; }
  syncT = setTimeout(async () => {
    S.B.sync_phase('syncing'); S.render();
    const ok = await persist();
    setTimeout(() => { S.B.sync_phase(ok ? 'synced' : 'error'); S.render(); }, 350);
  }, 800);
}

// ---------------------------------------------------------------- drawing
/** Set `el`'s HTML, unless it's what is already there: a redraw that
    changes nothing (the 30 s tick, an outbox step) costs a string compare,
    not a rebuilt list, and leaves an open card or a scroll alone. */
export function draw(el, html) {
  if (el._html === html) return false;
  el.innerHTML = html;
  el._html = html;
  return true;
}
// ---------------------------------------------------------------- the list's place
// A list redrawn while you're scrolled down in it (a sync brought posts in,
// a read mark, a ranked order) keeps the card you were looking at where it
// was: the first card in view, at its offset from the list's top edge. If
// that card went, the first of the cards after it that's still there holds
// its own place instead. The rules are these pure functions
// (oracles/list-anchor.oracle.mjs judges them); `drawList` measures and
// scrolls.

/** How many cards after the one in view are remembered, for when it goes. */
export const ANCHOR_SPAN = 60;

/** The card the eye is on: the first whose bottom is below the list's top
    edge `top`, with the cards after it, each with its offset from that
    edge. `cards`: `[{key, top, bottom}]` in list order, in the viewport's
    coordinates. Null when no card is in view. */
export function anchorOf(cards, top) {
  const i = cards.findIndex((c) => c.bottom > top + 1);
  if (i < 0) return null;
  return { keys: cards.slice(i, i + ANCHOR_SPAN).map((c) => ({ key: c.key, offset: c.top - top })) };
}

/** The scroll that puts the anchored card back at its offset: `cards` are
    the redrawn list's `[{key, top}]`, measured at the scroll `scrollTop`.
    The first remembered card still drawn is held; with none, the scroll
    stays. */
export function anchoredScroll(anchor, cards, top, scrollTop) {
  if (!anchor) return scrollTop;
  const at = new Map(cards.map((c) => [c.key, c.top]));
  for (const a of anchor.keys) {
    if (at.has(a.key)) return scrollTop + (at.get(a.key) - top - a.offset);
  }
  return scrollTop;
}

/** How many of `keys` (the redrawn list, in order) are new since `before`
    (a Set of the keys drawn before) and sit above `held` (the card the
    list holds; with none held, every new one). */
export function arrivedAbove(before, keys, held) {
  let n = 0;
  for (const k of keys) {
    if (k === held) break;
    if (!before.has(k)) n++;
  }
  return n;
}

/** How deep a list redrawn is drawn so that no card it showed drops off
    its end: posts that came in above push the cards below down, and a
    page cut at the old depth lost its last ones, which the next page put
    back a frame later (oracles/list-depth.oracle.mjs). `drawn`: the keys
    on show; `limit`: the depth asked for; `page(n)`: the list's first `n`
    keys; `grew`: how many more rows the list has than when it was drawn.
    Each arrival on the page adds one to the depth, looked at again until
    it holds (or the list ends), and never more than the list grew: a rank
    read again moves rows into the page without any coming in, and taking
    those for arrivals deepened the page, which read the rank deeper, which
    moved more rows in (flow pass: the rank read three times on draft-revise's
    "leave"). The last call is `page(depth)`. */
export function keptDepth(drawn, limit, page, grew) {
  let depth = limit;
  for (let i = 0; i < 16; i++) {
    const keys = page(depth);
    if (!drawn.size || grew <= 0 || keys.length < depth) return depth;
    let fresh = 0;
    for (const k of keys) if (!drawn.has(k)) fresh++;
    const next = limit + Math.min(fresh, grew);
    if (next <= depth) return depth;
    depth = next;
  }
  page(depth);
  return depth;
}

/** Each list's place while another is shown (a source, a lens, an order):
    list id → `{anchor, scrollTop}`. */
const places = new Map();

function measure(el) {
  const top = el.getBoundingClientRect().top;
  const cards = [...el.querySelectorAll('.card[data-key]')].map((c) => {
    const r = c.getBoundingClientRect();
    return { key: c.dataset.key, top: r.top, bottom: r.bottom };
  });
  return { top, cards };
}

/** The "N new ↑" pill over a list: posts that came in above the card held. */
function pillOf(el) {
  if (el._pill) return el._pill;
  const wrap = document.createElement('div');
  wrap.className = 'newpill-wrap';
  wrap.innerHTML = '<button type="button" class="newpill" hidden></button>';
  const b = wrap.firstChild;
  b.addEventListener('click', () => { el.scrollTop = 0; setPill(el, 0); });
  el.addEventListener('scroll', () => { if (el.scrollTop < 8 && el._newN) setPill(el, 0); }, { passive: true });
  el._pill = wrap;
  return wrap;
}
function setPill(el, n) {
  el._newN = n;
  const b = pillOf(el).firstChild;
  b.hidden = !n;
  b.textContent = n ? `${n} new ↑` : '';
  b.setAttribute('aria-label', n ? `${n} new post${n === 1 ? '' : 's'} above: back to the top` : '');
}

/** Draw a scrolling list (`el`, whose cards are `.card[data-key]`) whose
    identity is `id` (its source, lens, order and query): the same list
    drawn again keeps its place (above), and says how many came in above
    it; another list goes where it was when last shown, or to the top.
    Returns whether anything was drawn. */
export function drawList(el, html, id) {
  const same = el._listId === id;
  if (same && el._html === html) return false;
  const before = measure(el);
  if (!same && el._listId !== undefined) {
    places.set(el._listId, { anchor: el.scrollTop > 0 ? anchorOf(before.cards, before.top) : null, scrollTop: el.scrollTop, n: before.cards.length });
  }
  // At the top, the list stays at the top: there's no place to keep.
  const anchor = same && el.scrollTop > 0 ? anchorOf(before.cards, before.top) : null;
  const drawn = draw(el, html);
  el.prepend(pillOf(el));
  el._listId = id;
  if (!same) {
    const was = places.get(id);
    setPill(el, 0);
    if (!was) { el.scrollTop = 0; return drawn; }
    el.scrollTop = 0;
    const now = measure(el);
    const kept = was.anchor && now.cards.some((c) => was.anchor.keys.some((a) => a.key === c.key));
    el.scrollTop = kept ? anchoredScroll(was.anchor, now.cards, now.top, 0) : was.scrollTop;
    return drawn;
  }
  if (!anchor) return drawn;
  const after = measure(el);
  el.scrollTop = anchoredScroll(anchor, after.cards, after.top, el.scrollTop);
  const held = after.cards.find((c) => anchor.keys.some((a) => a.key === c.key))?.key;
  const n = arrivedAbove(new Set(before.cards.map((c) => c.key)), after.cards.map((c) => c.key), held);
  if (n) setPill(el, (el._newN || 0) + n);
  return drawn;
}

/** The Feed's order over the list (desk and phone): Pace-layered or
    Chronological, as the studio's reader header has it, from
    `wr_order_control` (`src/web_feed.rs`). Where the list keeps an order
    of its own (Raw, a hopper, Saved…) there is no control. Labels come from
    the Rust and are escaped all the same. */
export function orderBarHtml(o) {
  if (!o || !o.shown) return '';
  const b = (x) => `<button type="button" data-order="${esc(x.value)}" class="${x.on ? 'on' : ''}" aria-pressed="${!!x.on}" title="${esc(x.label)} (⌃⇧O)">${esc(x.label)}</button>`;
  return `<div class="orderbar" role="group" aria-label="Feed order">${o.options.map(b).join('')}${o.note ? `<small>${esc(o.note)}</small>` : ''}</div>`;
}

/** A list drawn by other means (the Agentic edition) now shows `id`: the
    list it replaced keeps its place for when it's back. */
export function leaveList(el, id) {
  if (el._listId === id) return;
  if (el._listId !== undefined) {
    const m = measure(el);
    places.set(el._listId, { anchor: el.scrollTop > 0 ? anchorOf(m.cards, m.top) : null, scrollTop: el.scrollTop, n: m.cards.length });
  }
  el._listId = id;
  setPill(el, 0);
}

/** How many cards the list `id` had drawn when last left (0: none), so a
    paged list draws at least as many again. */
export function placeDepth(id) {
  return places.get(id)?.n ?? 0;
}

/** The next page of a long list, added at its end: the rows above stay as
    they are (drawing them all again is what made scrolling a long stream
    stutter). `html` replaces the list's "N more…" line (`.stream-more`). */
export function drawMore(el, html) {
  el.querySelector(':scope > .stream-more')?.remove();
  const page = document.createElement('div');
  draw(page, html);
  el.append(...page.childNodes);
  el._html = null; // no longer one `draw`'s html: the next draw redraws
}
/** Long lists are drawn a page at a time: `more()` runs when `scroller`
    (an element, or `window` for the page) nears its end, to draw the next
    page. */
export function onNearEnd(scroller, more) {
  let queued = false;
  scroller.addEventListener('scroll', () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      const el = scroller === window ? document.scrollingElement : scroller;
      if (el.scrollTop + el.clientHeight > el.scrollHeight - 1200) more();
    });
  }, { passive: true });
}

// ---------------------------------------------------------------- toast
let toastT, toastEl;
/** While a panel or the sheet is open (body-level layers the desk's and
    the phone's own toasts sit under), toasts go to `#toast-over`, above
    them all (the 0.34.0 web pass, I1). */
const overlayOpen = () => !!document.querySelector('#wr-panel:not([hidden]), #w-sheet:not([hidden])');
export function toast(html, ms = 2400) {
  const t = $(overlayOpen() ? '#toast-over' : isPhone() ? '#p-toast' : '#toast');
  if (!t) return;
  if (toastEl && toastEl !== t) toastEl.classList.remove('show');
  toastEl = t;
  t.innerHTML = html; t.classList.add('show');
  clearTimeout(toastT); toastT = setTimeout(() => t.classList.remove('show'), ms);
}
export function shake(el) {
  if (!el || reducedMotion()) return;
  el.classList.remove('shake'); void el.offsetWidth; el.classList.add('shake');
}
/** Show what an `Outcome` from Rust says; returns it parsed. */
// --- shelf sync --- where the shelf lives, for its sheet (src/shelf.rs).
/** A line for Saved's sheet: synced, waiting, or this browser's. */
export function shelfNote() {
  const s = S.B?.shelf_state?.();
  if (!S.live) return '';
  return s === 'synced' ? 'Synced with your blyg.'
    : s === 'waiting' ? 'Changed here · syncing with your blyg…'
    : 'In this browser only: your blyg doesn’t keep Saved.';
}
/** "+ Save" on a reading post: its label and pressed state. */
export function shelfButton(btn, key) {
  if (!btn || !key) return;
  const on = !!S.B.reading_shelved(key);
  btn.innerHTML = on ? '<span aria-hidden="true">✓</span> Saved' : '<span aria-hidden="true">+</span> Save';
  btn.setAttribute('aria-pressed', String(on));
}
// --- end shelf sync ---
export function outcome(json, shakeEl) {
  const o = typeof json === 'string' ? JSON.parse(json) : json;
  // A refusal's second line says what to do (--- private items ---): it
  // stays long enough to read.
  if (o?.action === 'toast') toast(esc(o.message) + (o.sub ? `<br><small>${esc(o.sub)}</small>` : ''), o.sub || o.message?.length > 90 ? 7000 : undefined);
  if (o?.action === 'shake') { shake(shakeEl); toast(esc(o.message)); }
  return o;
}
export function publishedToast(r) {
  // --- private items --- kept in the notebook: a p-number, and no page.
  if (r.private_label) {
    toast(`Kept privately as ${esc(r.private_label)}${r.note ? ` · “${esc(r.note)}”` : ''}<br><small>In your notebook: no public page serves it, and nothing was announced.</small>`, 4200);
    return;
  }
  const where = esc(r.permalink.replace(/^https?:\/\//, ''));
  toast(`Published v${r.version}${r.note ? ` · “${esc(r.note)}”` : ''}<br><small>${S.live
    ? `<a href="${esc(r.permalink)}" target="_blank" rel="noopener">${where}</a>`
    : `${where} (a pretend blyg)`}</small>`, S.live ? 5200 : 3200);
}
/** Finish a publish: live, `remote_publish` goes to the blyg. */
export async function finishPublish(o) {
  return o?.action === 'remote_publish' && S.live ? await S.live.publish(o) : o;
}
/** Finish a discard: live, `remote_restore` goes to the blyg. */
export async function finishDiscard(o) {
  return o?.action === 'remote_restore' && S.live ? await S.live.restore(o) : o;
}
/** The conflict banner under the editor: the blyg's copy beside yours. */
export function conflictBanner(el, c, onChoose) {
  el.hidden = !c?.conflict;
  if (!c?.conflict) { el.innerHTML = ''; el._rev = null; return; }
  if (el._rev === c.conflict.server_rev) return;
  el._rev = c.conflict.server_rev;
  el.innerHTML = `<b>Changed elsewhere.</b> The blyg has a newer copy (revision ${c.conflict.server_rev})${c.conflict.excerpt ? `: <q>${esc(c.conflict.excerpt)}</q>` : ''}.
    <span class="cbtns"><button type="button" data-keep="mine">Keep mine</button><button type="button" data-keep="theirs">Use theirs</button></span>`;
  el.onclick = (e) => {
    const b = e.target.closest('[data-keep]');
    if (!b) return;
    outcome(S.B.resolve_conflict(b.dataset.keep === 'mine'));
    el._rev = null;
    onChoose();
  };
}
export async function copyText(text) {
  try { await navigator.clipboard.writeText(text); return true; } catch { return false; }
}

// ---------------------------------------------------------------- preview
export function nonce() {
  const a = new Uint8Array(16);
  crypto.getRandomValues(a);
  return [...a].map((b) => b.toString(16).padStart(2, '0')).join('');
}
/** Load the open post's preview into `frame`, unless it's already there. */
export function showPreview(frame) {
  const page = S.B.preview_page(nonce(), S.theme?.dark ?? false);
  const key = page.replace(/nonce-[0-9a-f]+|nonce="[0-9a-f]+"/g, '');
  if (frame._shown !== key) { frame.srcdoc = page; frame._shown = key; }
}

// ---------------------------------------------------------------- text edits
/** Replace the selection of `ta` with `text`, as typing would (so undo
    works where the browser supports it), and fire `input`. */
export function insertText(ta, text, selectFrom, selectTo) {
  ta.focus();
  const start = ta.selectionStart;
  let ok = false;
  try { ok = document.execCommand('insertText', false, text); } catch { ok = false; }
  if (!ok) {
    ta.setRangeText(text, ta.selectionStart, ta.selectionEnd, 'end');
    ta.dispatchEvent(new Event('input', { bubbles: true }));
  }
  if (selectFrom != null) ta.setSelectionRange(start + selectFrom, start + (selectTo ?? selectFrom));
}
function lineBounds(ta) {
  const v = ta.value;
  const a = v.lastIndexOf('\n', ta.selectionStart - 1) + 1;
  let b = v.indexOf('\n', ta.selectionEnd);
  if (b < 0) b = v.length;
  return [a, b];
}
/** Wrap the selection in `l`…`r` (or insert `l r` with the caret between). */
function wrap(ta, l, r = l, placeholder = '') {
  const sel = ta.value.slice(ta.selectionStart, ta.selectionEnd) || placeholder;
  insertText(ta, l + sel + r, l.length, l.length + sel.length);
}
/** Prefix every selected line (toggling it off when all have it). */
function prefixLines(ta, prefix, numbered = false) {
  const [a, b] = lineBounds(ta);
  const lines = ta.value.slice(a, b).split('\n');
  const re = numbered ? /^\d+\.\s/ : new RegExp('^' + prefix.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  const off = lines.every((l) => re.test(l));
  const out = lines.map((l, i) => (off ? l.replace(re, '') : (numbered ? `${i + 1}. ` : prefix) + l)).join('\n');
  ta.setSelectionRange(a, b);
  insertText(ta, out, out.length);
}
function block(ta, text, caretAt) {
  const v = ta.value, s = ta.selectionStart;
  const before = s > 0 && v[s - 1] !== '\n' ? '\n\n' : (s > 1 && v[s - 2] !== '\n' && s > 0 ? '\n' : '');
  const after = v[ta.selectionEnd] && v[ta.selectionEnd] !== '\n' ? '\n\n' : '';
  insertText(ta, before + text + after, before.length + (caretAt ?? text.length));
}

/** The Markdown helpers on the editor bar's second and third pages. */
export const MD = {
  bold: (ta) => wrap(ta, '**', '**', 'bold'),
  italic: (ta) => wrap(ta, '*', '*', 'italic'),
  strike: (ta) => wrap(ta, '~~', '~~', 'struck'),
  code: (ta) => wrap(ta, '`', '`', 'code'),
  heading: (ta) => prefixLines(ta, '## '),
  bullets: (ta) => prefixLines(ta, '- '),
  numbers: (ta) => prefixLines(ta, '', true),
  quote: (ta) => prefixLines(ta, '> '),
  fence: (ta) => {
    const sel = ta.value.slice(ta.selectionStart, ta.selectionEnd);
    block(ta, '```\n' + sel + '\n```', 4 + sel.length);
  },
  link: (ta) => {
    const sel = ta.value.slice(ta.selectionStart, ta.selectionEnd) || 'text';
    insertText(ta, `[${sel}](https://)`, sel.length + 3, sel.length + 11);
  },
  image: (ta) => insertText(ta, '![description](https://)', 2, 13),
  rule: (ta) => block(ta, '---'),
  tk: (ta) => {
    const sel = ta.value.slice(ta.selectionStart, ta.selectionEnd);
    insertText(ta, `[TK]${sel || 'what to write here'}[/TK]`, 4, 4 + (sel || 'what to write here').length);
  },
};

// ---------------------------------------------------------------- the editor bar
// Paged screens of tools above the keyboard, as Apple Notes does: swipe
// sideways (or drag with a mouse, or scroll with a trackpad) and they snap
// a page at a time; the dots show where you are and jump when tapped.
// Publish stays at the right on every page.
export const BAR_PAGES = [
  { name: 'Link and kind', tools: [
    ['link', '[[ link', 'Link a post'], ['quote', '❝ quote', 'Quote a post (threads)'],
    ['kind', '◦⇄≡', 'Fragment ⇄ thread'], ['tk', 'TK', 'Ask for generated text: [TK]…[/TK]'] ] },
  { name: 'Markdown', tools: [
    ['bold', '<b>B</b>', 'Bold'], ['italic', '<i>I</i>', 'Italic'], ['heading', 'H', 'Heading'],
    ['bullets', '•', 'Bulleted list'], ['numbers', '1.', 'Numbered list'], ['quoteBlock', '❝¶', 'Block quote'] ] },
  { name: 'More Markdown', tools: [
    ['code', '‹›', 'Inline code'], ['fence', '```', 'Code block'], ['mdlink', '🔗', 'Web link'],
    ['image', '🖼', 'Image'], ['rule', '―', 'Rule'], ['strike', '<s>S</s>', 'Strikethrough'] ] },
  { name: 'Post', tools: [['hide', '⌄ Done', 'Hide the keyboard']] },
];
// Shelve and Preview are named over the editor (the phone's top bar, the
// desk's action row), so the last page keeps the post's own sheet.
// --- web-writing --- The image tool uploads one (www/writing.js); the
// last page gains TK generation on the blyg and the post's ⋯ menu.
BAR_PAGES[2].tools[3] = ['upload', '🖼', 'Attach image or video'];
BAR_PAGES[3].tools.unshift(['more', '⋯ Post', 'This post: image, versions, TK, withdraw'], ['gen', '✦ Write TK', 'Generate the TK text on your blyg']);
// --- end web-writing ---

/** Publish in the editor bar says when there's nothing new to publish (a
    published post without edits): dimmed, with why in its tooltip. */
export function publishState(bar, c) {
  const b = bar?.querySelector('[data-tool="publish"]');
  if (!b) return;
  const done = !!c && c.published && !c.has_edits;
  // --- private items --- what Publish will do: Publish, Add version
  // (a notebook blyg) or Publish publicly (a private post).
  const label = c?.publish_button || 'Publish';
  if (b.textContent !== label) b.textContent = label;
  b.classList.toggle('idle', done);
  b.setAttribute('aria-disabled', String(done));
  b.title = done ? `${c.version}: nothing new to publish` : label;
}

/** Build the bar into `host`. `act(name)` runs a tool; returns the bar. */
export function editorBar(host, act) {
  host.classList.add('edbar');
  host.innerHTML = `
    <button type="button" class="pg-arrow prev" aria-label="Previous tools" tabindex="-1">‹</button>
    <div class="pager" role="toolbar" aria-label="Editing tools">${BAR_PAGES.map((p, i) => `
      <div class="page" role="group" aria-label="${esc(p.name)}" data-page="${i}">${p.tools.map(([id, label, title]) =>
        `<button type="button" data-tool="${id}" title="${esc(title)}" aria-label="${esc(title)}">${label}</button>`).join('')}</div>`).join('')}
    </div>
    <button type="button" class="pg-arrow next" aria-label="More tools" tabindex="-1">›</button>
    <div class="pgdots">${BAR_PAGES.map((p, i) => `<button type="button" class="pgdot${i ? '' : ' on'}" data-go="${i}" aria-label="${esc(p.name)}" tabindex="-1"></button>`).join('')}</div>
    <button type="button" class="pri" data-tool="publish">Publish</button>`;
  const pager = $('.pager', host);
  const page = () => Math.round(pager.scrollLeft / Math.max(1, pager.clientWidth));
  const go = (i) => {
    const n = Math.max(0, Math.min(BAR_PAGES.length - 1, i));
    pager.scrollTo({ left: n * pager.clientWidth, behavior: reducedMotion() ? 'auto' : 'smooth' });
  };
  const sync = () => {
    const p = page();
    $$('.pgdot', host).forEach((d, i) => d.classList.toggle('on', i === p));
    host.dataset.page = p;
    host.classList.toggle('at-start', p === 0);
    host.classList.toggle('at-end', p === BAR_PAGES.length - 1);
  };
  host.dataset.page = '0';
  host.classList.add('at-start');
  pager.addEventListener('scroll', () => requestAnimationFrame(sync), { passive: true });
  // Keep the caret (and the phone keyboard) in the textarea when a tool is
  // pressed: the press must not move focus.
  host.addEventListener('mousedown', (e) => { if (e.target.closest('button')) e.preventDefault(); });
  host.addEventListener('click', (e) => {
    if (host._dragged) return;
    const d = e.target.closest('[data-go]');
    if (d) { go(+d.dataset.go); return; }
    if (e.target.closest('.prev')) { go(page() - 1); return; }
    if (e.target.closest('.next')) { go(page() + 1); return; }
    const t = e.target.closest('[data-tool]');
    if (t) act(t.dataset.tool);
  });
  // A mouse drags the pages like a finger; a wheel turns them.
  let drag = null;
  pager.addEventListener('pointerdown', (e) => {
    if (e.pointerType !== 'mouse' || e.button !== 0) return;
    drag = { x: e.clientX, left: pager.scrollLeft, moved: false };
    host._dragged = false;
  });
  window.addEventListener('pointermove', (e) => {
    if (!drag) return;
    const dx = e.clientX - drag.x;
    if (Math.abs(dx) > 5) { drag.moved = true; pager.classList.add('dragging'); }
    if (drag.moved) pager.scrollLeft = drag.left - dx;
  });
  window.addEventListener('pointerup', () => {
    if (!drag) return;
    const moved = drag.moved, from = drag.left;
    drag = null;
    pager.classList.remove('dragging');
    if (moved) {
      host._dragged = true;
      setTimeout(() => { host._dragged = false; }, 0);
      const delta = pager.scrollLeft - from, w = pager.clientWidth;
      go(Math.round(from / w) + (Math.abs(delta) > w * 0.2 ? Math.sign(delta) : 0));
    }
  });
  let wheelT, wheelAcc = 0;
  pager.addEventListener('wheel', (e) => {
    if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) return; // a trackpad's sideways swipe scrolls natively
    e.preventDefault();
    wheelAcc += e.deltaY;
    clearTimeout(wheelT);
    wheelT = setTimeout(() => { if (Math.abs(wheelAcc) > 20) go(page() + Math.sign(wheelAcc)); wheelAcc = 0; }, 60);
  }, { passive: false });
  host.goToPage = go;
  host.page = page;
  return host;
}

/** Run an editor-bar tool on `ta`; `extra` handles the app-level ones. */
export function runTool(name, ta, extra) {
  const md = { bold: MD.bold, italic: MD.italic, heading: MD.heading, bullets: MD.bullets,
    numbers: MD.numbers, quoteBlock: MD.quote, code: MD.code, fence: MD.fence, mdlink: MD.link,
    image: MD.image, rule: MD.rule, strike: MD.strike, tk: MD.tk }[name];
  if (md) { md(ta); return; }
  if (name === 'hide') { ta.blur(); return; }
  extra(name);
}

// ---------------------------------------------------------------- the link/quote picker
// --- web 0.78 --- the picker's order, newest or oldest first, kept in
// this browser as the desktop keeps it in state.json.
export const PICK_SORT_KEY = 'burrow-web.pickSort';
export function pickSort() {
  try { return localStorage.getItem(PICK_SORT_KEY) === 'oldest' ? 'oldest' : 'newest'; } catch { return 'newest'; }
}
function setPickSort(sort) {
  try { localStorage.setItem(PICK_SORT_KEY, sort); } catch { /* private mode: this page only */ }
}
/** Fill `list` with what [[ link or ❝ quote can point at, in the order
    last chosen (the chip at the top turns it). */
export function renderPicks(list, query) {
  const sort = pickSort();
  const rows = JSON.parse(S.B.pick_targets_by(query, sort));
  list._pickQuery = query;
  if (!list._sortBound) {
    list._sortBound = true;
    list.addEventListener('mousedown', (e) => { if (e.target.closest('[data-pick-sort]')) e.preventDefault(); });
    list.addEventListener('click', (e) => {
      if (!e.target.closest('[data-pick-sort]')) return;
      e.stopPropagation();
      setPickSort(pickSort() === 'newest' ? 'oldest' : 'newest');
      renderPicks(list, list._pickQuery ?? '');
    }, true);
  }
  const chip = `<button type="button" class="pf pick-sort" data-pick-sort title="The order the picker lists posts in">${sort === 'oldest' ? 'oldest first ⇅' : 'newest first ⇅'}</button>`;
  list.innerHTML = chip + (rows.length
    ? rows.map((r) => `<button type="button" class="opt2" data-pick="${esc(r.id)}" data-label="${esc(r.label)}">${esc(r.title)}<small>${esc(r.sub)}</small></button>`).join('')
    : `<p class="muted">Nothing matches “${esc(query)}”.</p>`);
}
/** Insert a pick into `ta`: `[[id | label]]`, or a quote on its own line. */
export function insertPick(ta, id, label, quote) {
  const o = outcome(S.B.pick_markup(id, label, quote));
  if (o.action !== 'insert') return false;
  if (o.block) {
    const v = ta.value, s = ta.selectionStart;
    const pre = s > 0 && v[s - 1] !== '\n' ? '\n' : '';
    insertText(ta, `${pre}${o.text}\n`);
  } else insertText(ta, o.text);
  return true;
}

// ---------------------------------------------------------------- the post view
/** Split each paragraph's text into sentences you can hold. Only text
    nodes are touched; links, emphasis and quotes keep their markup. */
export function sentencify(root) {
  const blocks = $$('p, li', root).filter((b) => !b.closest('blockquote.blyg-transclusion, pre'));
  let n = 0;
  for (const b of blocks) {
    const walker = document.createTreeWalker(b, NodeFilter.SHOW_TEXT);
    const texts = [];
    while (walker.nextNode()) texts.push(walker.currentNode);
    for (const t of texts) {
      if (t.parentElement.closest('a, code')) continue;
      const parts = t.textContent.split(/(?<=[.?!…])\s+/);
      if (!t.textContent.trim()) continue;
      const frag = document.createDocumentFragment();
      parts.forEach((p, i) => {
        if (!p) return;
        const s = document.createElement('span');
        s.className = 's'; s.dataset.s = String(n++);
        s.textContent = p;
        frag.append(s);
        if (i < parts.length - 1) frag.append(' ');
      });
      t.replaceWith(frag);
    }
  }
}

/** Draw a post into `host` (`.post`): title, byline, lineage, its HTML. */
export function renderPost(host, p) {
  const lin = (l) => (l.key ? `<button type="button" class="lin" data-goto="${esc(l.key)}">${esc(l.text)}</button>` : `<span class="lin">${esc(l.text)}</span>`);
  const thread = /thread/.test(p.kind);
  host.innerHTML = `${thread ? `<h3>${esc(p.title)}</h3>` : ''}<div class="by">${esc(p.by)}</div>
    ${p.lineage.length || p.drawn_on_by.length ? `<div class="lineage" aria-label="Lineage">${p.lineage.map(lin).join('')}${p.drawn_on_by.map(lin).join('')}</div>` : ''}
    ${/* --- syndication --- escaped, https-checked HTML from src/syndication.rs */ S.B.reading_copies_html(p.key)}
    <div class="item-content">${p.html}</div>`;
  const content = $('.item-content', host);
  // A thread's first line is its title: shown above, so not twice. A
  // fragment has no title line; its text is the post.
  const first = content.firstElementChild;
  if (thread && first && first.nextElementSibling && first.textContent.trim() === p.title.trim()) first.remove();
  $$('a', content).forEach((a) => { a.target = '_blank'; a.rel = 'noopener noreferrer'; });
  $$('img', content).forEach((img) => { img.loading = 'lazy'; img.addEventListener('error', () => img.replaceWith(Object.assign(document.createElement('span'), { className: 'img-missing', textContent: `[image: ${img.alt || 'not available offline'}]` }))); });
  sentencify(content);
}

/** Hold a sentence (≈450 ms, without moving) to act on just that passage.
    `menu` is shown above it; `onPick(action, text)` runs the choice. */
export function holdSentences(host, menu, onPick) {
  let t = null, start = null;
  const clear = () => { clearTimeout(t); t = null; };
  host.addEventListener('pointerdown', (e) => {
    const s = e.target.closest('.s');
    if (!s || e.button > 0) return;
    start = { x: e.clientX, y: e.clientY };
    clear();
    t = setTimeout(() => select(s), 450);
  });
  host.addEventListener('pointermove', (e) => {
    if (t && start && Math.hypot(e.clientX - start.x, e.clientY - start.y) > 8) clear();
  });
  ['pointerup', 'pointercancel', 'pointerleave'].forEach((ev) => host.addEventListener(ev, clear));
  // The system's own long-press menu would cover ours.
  host.addEventListener('contextmenu', (e) => { if (e.target.closest('.s')) e.preventDefault(); });
  function select(s) {
    $$('.s.hl', host).forEach((x) => x.classList.remove('hl'));
    s.classList.add('hl');
    menu.dataset.text = s.textContent.trim();
    const box = menu.offsetParent?.getBoundingClientRect() ?? { top: 0, left: 0 };
    const r = s.getBoundingClientRect();
    menu.classList.add('on');
    const top = r.top - box.top - menu.offsetHeight - 8;
    menu.style.top = `${top < 4 ? r.bottom - box.top + 8 : top}px`;
    navigator.vibrate?.(10);
    $('button', menu)?.focus({ preventScroll: true });
  }
  menu.addEventListener('click', (e) => {
    const b = e.target.closest('[data-pm]');
    if (!b) return;
    const text = menu.dataset.text;
    hideMenu();
    onPick(b.dataset.pm, text);
  });
  function hideMenu() { menu.classList.remove('on'); $$('.s.hl', host).forEach((x) => x.classList.remove('hl')); }
  document.addEventListener('pointerdown', (e) => { if (!menu.contains(e.target) && !e.target.closest('.s')) hideMenu(); });
  return { hide: hideMenu, select };
}

// ---------------------------------------------------------------- swipe cards
/** Swipe a card right past the threshold to `onRight`, left to reveal its
    actions (`.acts`), which stay open until you tap or swipe elsewhere.
    Vertical scrolling is left to the browser (`touch-action: pan-y`). */
export function swipeCards(list, { onRight, onTap }) {
  let d = null;
  const OPEN = 168;
  const closeAll = (except) => $$('.card.open', list).forEach((c) => { if (c !== except) { c.classList.remove('open'); c.style.transform = ''; } });
  list.addEventListener('pointerdown', (e) => {
    const c = e.target.closest('.card');
    if (!c || e.target.closest('.acts button') || e.button > 0) return;
    d = { c, x: e.clientX, y: e.clientY, dx: 0, base: c.classList.contains('open') ? -OPEN : 0, axis: null, id: e.pointerId };
  });
  list.addEventListener('pointermove', (e) => {
    if (!d || e.pointerId !== d.id) return;
    const dx = e.clientX - d.x, dy = e.clientY - d.y;
    if (!d.axis && Math.hypot(dx, dy) > 8) d.axis = Math.abs(dx) > Math.abs(dy) ? 'x' : 'y';
    if (d.axis !== 'x') return;
    // Your own posts are never read or unread: no swipe to mark them.
    if (dx > 0 && d.base === 0 && d.c.classList.contains('own')) return;
    d.dx = dx;
    d.c.classList.add('dragging');
    try { d.c.setPointerCapture(d.id); } catch {}
    const x = Math.max(-OPEN - 40, d.base + dx);
    d.c.style.transform = `translateX(${x}px)`;
    d.c.parentElement.classList.toggle('to-read', x > 0);
  });
  const end = () => {
    if (!d) return;
    const { c, dx, base, axis } = d;
    d = null;
    c.classList.remove('dragging');
    if (axis !== 'x') return;
    c._swiped = true; setTimeout(() => { c._swiped = false; }, 50);
    const x = base + dx;
    if (x > 90) {
      c.style.transform = 'translateX(100%)';
      setTimeout(() => onRight(c.dataset.key, c), reducedMotion() ? 0 : 200);
    } else if (x < -70) {
      closeAll(c);
      c.classList.add('open');
      c.style.transform = `translateX(${-OPEN}px)`;
      $('.acts button', c.parentElement)?.focus({ preventScroll: true });
    } else { c.classList.remove('open'); c.style.transform = ''; }
  };
  list.addEventListener('pointerup', end);
  list.addEventListener('pointercancel', end);
  list.addEventListener('click', (e) => {
    const c = e.target.closest('.card');
    if (!c || c._swiped) return;
    if (c.classList.contains('open')) { closeAll(); return; }
    closeAll();
    onTap(c.dataset.key);
  });
  // From the keyboard: ⏎ or space opens the focused card, ↑↓ move between cards.
  list.addEventListener('keydown', (e) => {
    const c = e.target.closest?.('.card');
    if (!c || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); onTap(c.dataset.key); c.focus({ preventScroll: true }); }
    else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const cards = $$('.card', list);
      const n = cards[cards.indexOf(c) + (e.key === 'ArrowDown' ? 1 : -1)];
      if (n) { e.preventDefault(); n.focus(); n.scrollIntoView({ block: 'nearest' }); }
    }
  });
  return { closeAll };
}

/** After a swipe's action: a card the redraw kept (it was already read, so
    nothing changed) slides back into place. */
export function settle(c) {
  if (!c?.isConnected) return;
  c.style.transform = '';
  c.parentElement?.classList.remove('to-read');
}

/** A stream row: the card, with "✓ Read" under its left edge and the
    Quote / Reply / Hopper actions under its right. A private post of
    yours (--- private items ---) has Hopper only: a reply or quote would
    name it in a post, which the blyg refuses. --- web 0.80 --- A stub
    leads with what it answers: `irt.excerptHtml` is the target's words
    rendered and cleaned by `sanitize_at` in Rust, so it may be innerHTML
    (its links don't open from a card, which is one button); so is
    `titleHtml`, the title drawn as written where its marks would show
    (src/read_api.rs `title_html`). */
export function cardHtml(r) {
  return `<div class="swipewrap">
    ${r.own ? '' : '<div class="bgL" aria-hidden="true">✓ Read</div>'}
    <div class="acts" aria-label="Actions">${r.private ? '' : `<button type="button" data-act="quote" data-key="${esc(r.key)}"><span aria-hidden="true">❝</span><small>Quote</small></button><button type="button" data-act="reply" data-key="${esc(r.key)}"><span aria-hidden="true">↩</span><small>Reply</small></button>`}<button type="button" data-act="hopper" data-key="${esc(r.key)}"><span aria-hidden="true">⊕</span><small>Add to hopper…</small></button></div>
    <div class="card${r.unread ? ' unread' : ''}${r.own ? ' own' : ''}" data-key="${esc(r.key)}" tabindex="0" role="button" aria-label="${esc(r.who)}: ${esc(r.title)}">
      <div class="who">${r.unread ? '<span class="dot" aria-label="unread"></span>' : ''}<b>${esc(r.who)}</b> <span>${esc(r.host)} · ${esc(r.when)}</span>${r.glyph ? `<span class="glyph">${esc(r.glyph)}</span>` : ''}${r.badge && r.badge !== 'new' ? `<span class="badge">${esc(r.badge)}</span>` : ''}${(r.why || []).map((w) => `<span class="badge why">${esc(w)}</span>`).join('')}</div>
      ${r.irt ? `<div class="irt"><span class="irt-h">${esc(r.irt.lead)} <b>${esc(r.irt.label)}</b></span>${r.irt.excerptHtml ? `<div class="irt-ex">${r.irt.excerptHtml}</div>` : ''}</div>` : ''}
      <div class="ex"><i>${r.titleHtml ?? esc(r.title)}</i>${r.excerpt ? ' ' + esc(r.excerpt) : ''}</div>
      ${r.hoppers.length ? `<div class="hop">⊕ ${r.hoppers.map(esc).join(', ')}</div>` : ''}
    </div></div>`;
}

// ---------------------------------------------------------------- themes
const FALLBACK_SERIF = 'ETBook, "Iowan Old Style", Charter, Georgia, serif';
export function applyTheme(id, roots) {
  const t = S.themes.find((x) => x.id === id) || S.themes[0];
  if (!t) return;
  S.theme = t;
  const font = (f, fallback) => (f ? `"${f === 'ET Book' ? 'ETBook' : f}", ${fallback}` : fallback);
  for (const root of roots) {
    for (const [k, v] of t.vars) root.style.setProperty(k, v);
    root.style.setProperty('--fbody', font(t.font_writing, FALLBACK_SERIF));
    root.style.setProperty('--fui', font(t.font_ui, t.font_ui ? 'Inter, system-ui, sans-serif' : FALLBACK_SERIF));
    root.style.setProperty('--radius', `${t.radius}px`);
  }
  const bg = t.vars.find(([k]) => k === '--c-bar')?.[1];
  if (bg) $('meta[name="theme-color"]:not([media])')?.setAttribute('content', bg);
  pref.set('theme', t.id);
}

// ---------------------------------------------------------------- post to post
/** A sideways swipe on an open post: left for the next one, right for the
    previous. Touch only, mostly sideways and quick, and not from a screen
    edge (that's the system's back gesture). A hold on a sentence is slow,
    so it never counts. */
export function swipePosts(host, step) {
  let t0 = null;
  host.addEventListener('touchstart', (e) => {
    const t = e.touches[0];
    t0 = e.touches.length === 1 && t.clientX > 30 && t.clientX < innerWidth - 30
      ? { x: t.clientX, y: t.clientY, at: Date.now() } : null;
  }, { passive: true });
  host.addEventListener('touchend', (e) => {
    const t = e.changedTouches[0];
    if (!t0 || !t) return;
    const dx = t.clientX - t0.x, dy = t.clientY - t0.y, ms = Date.now() - t0.at;
    t0 = null;
    if (ms > 600 || Math.abs(dx) < 70 || Math.abs(dx) < 2 * Math.abs(dy)) return;
    if (String(window.getSelection?.() ?? '').trim()) return; // selecting text
    step(dx < 0 ? 1 : -1);
  }, { passive: true });
  host.addEventListener('touchcancel', () => { t0 = null; }, { passive: true });
}

/** The post that just came in slides a little from the side it came from. */
export function arrive(el, d) {
  if (reducedMotion()) return;
  el.classList.remove('from-r', 'from-l');
  void el.offsetWidth; // restart the animation
  el.classList.add(d > 0 ? 'from-r' : 'from-l');
}

// ---------------------------------------------------------------- first fill
/** A first start (nothing held) on a live blyg holds the reading stream's
    placeholder until the list and its rank are in (live.js `start`), so
    the Feed is drawn once, not moved card by card as it fills. Ends the
    hold, and draws. */
export function fillDone() {
  if (!S.readingFill) return;
  // A placeholder that has faded in (style.css `.stream-loading`, after
  // --loading-delay) stays a moment: one gone within 150 ms is a flash.
  const shown = fillShownAt ? Date.now() - fillShownAt : Infinity;
  if (shown < FILL_MIN_SHOWN_MS) { setTimeout(fillDone, FILL_MIN_SHOWN_MS - shown); return; }
  S.readingFill = false;
  queueMicrotask(() => S.render());
}
// From the fade's start: it reads as shown some frames into its .3 s.
const FILL_MIN_SHOWN_MS = 250;
let fillShownAt = 0;
globalThis.document?.addEventListener('animationstart', (e) => {
  if (S.readingFill && e.target.classList?.contains('stream-loading')) fillShownAt = Date.now();
});

// ---------------------------------------------------------------- kept place
/** The view a reload comes back to, kept in the address's fragment
    (`#reading`, `#read`): a reload put the phone back on Write and the desk
    on Posts, where the studio keeps its place in the address. Replaces the
    entry, so it adds nothing to back. */
export function keepPlace(view) {
  try {
    const h = view ? '#' + view : '';
    if (location.hash !== h) history.replaceState(history.state, '', location.pathname + location.search + h);
  } catch {}
}
/** The view the address names, if any (app.js passes it to the layout). */
export function placeOnStart() {
  try { return decodeURIComponent(location.hash.slice(1)) || null; } catch { return null; }
}

// ---------------------------------------------------------------- the Tab trap
// --- ut 0.38 --- A modal keeps Tab inside it (the WAI-ARIA dialog
// pattern): Tab on its last stop goes round to the first, Shift-Tab on the
// first to the last, and from outside its stops to the first (or last).
// Away from the ends the browser moves the focus itself, so a field or a
// radio group keeps its own Tab. The two modals (writing.js's sheet,
// web-reading.js's panel) call `trapTab` from their keydown.
//
// `tabStop` decides from counts alone; oracles/trap.oracle.mjs judges it.
// (Here in core.js, not a module of its own: a cold start's requests are
// budgeted, web_polish_tests.rs.)

/** Where one press goes in a modal of `n` stops, the focus on stop `at`
    (-1: on none of them), `back` for Shift-Tab: `{go: i}` (focus stop i),
    `{hold: true}` (no stop: keep the focus where it is), or null (the
    browser's own move stays inside). */
export function tabStop(n, at, back) {
  if (n <= 0) return { hold: true };
  if (at < 0 || at >= n) return { go: back ? n - 1 : 0 };
  if (back && at === 0) return { go: n - 1 };
  if (!back && at === n - 1) return { go: 0 };
  return null;
}

const STOPS = 'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/** Whether `el` is drawn (a stop inside a `hidden` part isn't). */
const shown = (el) => el.getClientRects().length > 0;

/** A radio group is one stop, as the browser tabs it: its checked radio
    (or its first when none is). */
const oneStop = (el, i, all) => {
  if (el.type !== 'radio' || !el.name) return true;
  const group = all.filter((x) => x.type === 'radio' && x.name === el.name);
  return el === (group.find((x) => x.checked) || group[0]);
};

/** A Tab or Shift-Tab keydown `e` in the modal `root`: kept inside it. */
export function trapTab(e, root) {
  if (e.key !== 'Tab' || e.altKey || e.ctrlKey || e.metaKey || !root) return;
  const stops = [...root.querySelectorAll(STOPS)].filter(shown).filter(oneStop);
  const active = document.activeElement;
  const at = stops.indexOf(active);
  if (at < 0 && active !== root && root.contains(active)) {
    // On something inside that isn't a stop (a card given the focus):
    // the browser goes on from it while a stop lies that way.
    const after = (x) => active.compareDocumentPosition(x) & Node.DOCUMENT_POSITION_FOLLOWING;
    if (e.shiftKey ? stops.some((x) => !after(x)) : stops.some(after)) return;
  }
  const r = tabStop(stops.length, at, e.shiftKey);
  if (!r) return;
  e.preventDefault();
  if (r.go !== undefined) stops[r.go].focus();
}
