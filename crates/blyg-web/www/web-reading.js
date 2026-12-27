// --- web-reading --- The Reader's side of Studio, in a browser: sources
// (smart feeds, Background, Mentions, hoppers, subscriptions) and the
// Threads / Fragments lens over the stream; subscriptions (subscribe with a
// preview, pause, rename, blogroll, unsubscribe, check now, resync, OPML in
// and out); mentions (yours, hide one, what you sent, the accept toggle);
// hoppers (make, rename, describe, public, delete); thumbs; peeking at a
// post you don't follow, and the browsing history.
//
// Every rule is Burrow's Rust (src/web_reading.rs, with the app's
// reading/sources_vm.rs); this draws and fetches. Live, every request goes
// through live.js `call` (same-origin /api/ only). Nothing here runs on
// start or on a keystroke: a list is read when its screen first opens.
//
// Desk: a sources pane left of the stream, with Subscribe, Subscriptions,
// Mentions, Hoppers, Peek and History named at its top. Phone: the same
// names in a row under the Read tab's search ("☰ Sources" opens the list
// as a sheet). Both layouts also list them on the Blyg tab (hub.js).

import { Pager } from './pkg/blyg_web.js';
import { $, $$, S, esc, now, persist, toast, isPhone, pref, finishPublish, publishedToast, outcome, leaveList, fillDone, trapTab } from './core.js';
import { call } from './live.js';
import { KEYS, kbd } from './keys.js'; // --- web-agentic ---

const panel = () => $('#wr-panel');
const body = () => $('#wr-body');
let screen = null;      // the panel's screen: { name, ...state }
let stack = [];         // screens to go back to
let back = null;        // focus before the panel opened
let use = {};           // the layouts' own: { phone: {openReading}, desk: {openReading} }
const loadedAt = {};    // list → when it was read (ms)
const loading = {};     // list → its read in flight

/** A layout hands over what the panel needs of it (`openReading`). */
export function wrUse(layout, fns) { use[layout] = fns; }

// --- web-parity --- Other modules' screens in this panel (parity.js):
// their screens and titles, and their clicks and form submits, asked
// first. A handler returns true when it took the event.
const extra = { clicks: [], submits: [] };
export function wrExtend({ screens = {}, titles = {}, click, submit } = {}) {
  Object.assign(SCREENS, screens);
  Object.assign(TITLES, titles);
  if (click) extra.clicks.push(click);
  if (submit) extra.submits.push(submit);
}
/** The panel's current screen (its state object), or null. */
export const wrScreen = () => screen;
/** Redraw the panel (keeps what's typed). */
export const wrRedraw = () => redraw();
// --- end web-parity ---

// ---------------------------------------------------------------- lists
/** Read `which` (subs, mentions, outbound, lens, history, settings,
    capabilities) if it isn't here or is older than `maxAge` ms. The demo's
    are here already. Resolves when it's read; redraws the panel. */
export async function ensure(which, maxAge = Infinity) {
  if (!S.B) return;
  if (!S.live) { S.B.wr_demo_lists(now()); return; }
  const at = loadedAt[which], has = S.B.wr_has(which);
  if (at === undefined ? has : Date.now() - at < (has ? maxAge : 15_000)) return;
  if (S.B.is_offline()) return;
  loading[which] ??= (async () => {
    try {
      const spec = JSON.parse(S.B.wr_list(which));
      if (!spec) return;
      let text;
      if (spec.one) {
        const r = await call('GET', spec.path + (spec.query ? `?${spec.query}` : ''));
        if (r.status !== 200) { failed(r); return; }
        text = r.body;
      } else {
        const p = new Pager(spec.path, spec.query, spec.limit);
        try {
          for (let next = p.next_path(); next !== undefined; next = p.next_path()) {
            const r = await call('GET', next);
            const err = JSON.parse(p.feed(r.status, r.body, r.retryAfter));
            if (err) { if (err.code !== 'not-found') toast(esc(err.text), 4200); return; }
          }
          text = p.items();
        } finally { p.free(); }
      }
      const out = JSON.parse(S.B.wr_loaded(which, text));
      if (out.error) toast(esc(out.error), 4200);
    } finally { loadedAt[which] = Date.now(); delete loading[which]; }
  })();
  await loading[which];
  redraw();
}
function failed(r) {
  const e = JSON.parse(S.B.constructor.api_error(r.status, r.body));
  if (e?.code === 'unauthorized') S.live?.signIn();
  else if (e && e.code !== 'not-found') toast(esc(e.text), 4200);
}

// ---------------------------------------------------------------- actions
/** Run an action: live, its request goes to the blyg and the answer back
    to Burrow; in the demo, the sample data changes. Returns the outcome. */
export async function act(action, args = {}) {
  let o = JSON.parse(S.B.wr_do(action, JSON.stringify(args), now()));
  if (o.open) { openHeld(o.open); return o; }
  if (o.req) {
    if (o.prev !== undefined) args = { ...args, prev: o.prev };
    redraw();
    const r = await call(o.req.method, o.req.path, o.req.body);
    o = JSON.parse(S.B.wr_done(action, JSON.stringify(args), r.status, r.body, now()));
    if (o.code === 'unauthorized') S.live?.signIn();
  }
  if (o.error) toast(esc(o.error), 4200);
  if (o.toast) toast(esc(o.toast), 3200);
  if (o.fire) call(o.fire.method, o.fire.path, o.fire.body);
  for (const what of o.reload ?? []) reload(what);
  if (o.next) return act(o.next.action, o.next.args);
  if (S.live && !o.error) persist({ quiet: true });
  S.render();
  redraw();
  return o;
}
function reload(what) {
  const later = what.endsWith('-later');
  const list = what.replace(/-later$/, '');
  const go = () => {
    if (list === 'reading') { S.B.wr_forget('lens'); S.live?.refresh(); }
    else { S.B.wr_forget(list); delete loadedAt[list]; ensure(list); }
  };
  if (later) setTimeout(go, 8000); else go();
}

/** A held post: open it in the reader. (--- web reading --- other
    modules' screens open one too.) */
export function openHeld(key) {
  closePanel();
  use[S.layout]?.openReading?.(key);
}

// ---------------------------------------------------------------- sources
/** The sources list (the desk's pane, the phone's sheet). */
function sourcesHtml(d, { manage = true } = {}) {
  const lens = (k, label) => `<button type="button" data-lens="${k}" class="${d.lens === k ? 'on' : ''}" aria-pressed="${d.lens === k}">${label}</button>`;
  const rows = d.rows.map((r) => {
    if (r.kind === 'heading') return `<div class="wr-h">${esc(r.label)}</div>`;
    const mark = r.count != null ? `<span class="wr-n">${r.count}</span>` : r.dot ? '<span class="wr-dot" aria-label="something to read"></span>' : '';
    const icon = r.kind === 'sub' ? `<span class="wr-let" aria-hidden="true">${esc(r.letter)}</span>`
      : r.kind === 'hopper' ? '<span class="wr-ico" aria-hidden="true">⊕</span>'
      : r.kind === 'mentions' ? '<span class="wr-ico" aria-hidden="true">@</span>'
      : '';
    return `<button type="button" class="wr-src${r.on ? ' on' : ''}" data-src="${esc(r.key)}" aria-pressed="${r.on}">${icon}<span class="wr-l">${esc(r.label)}${r.note ? `<small class="${/trouble/i.test(r.note) ? 'bad' : ''}">${esc(r.note)}</small>` : ''}</span>${mark}</button>`;
  }).join('');
  return `${manage ? `<div class="wr-more" role="toolbar" aria-label="Subscriptions and more">
      <button type="button" class="pri" data-go="subscribe"><span aria-hidden="true">＋</span> Subscribe</button>
      <button type="button" data-go="subs"><span aria-hidden="true">☷</span> Subscriptions</button>
      <button type="button" data-go="mentions"><span aria-hidden="true">↩</span> Responses</button>
      <button type="button" data-go="hoppers"><span aria-hidden="true">⊕</span> Hoppers</button>
      <button type="button" data-go="peek-url"><span aria-hidden="true">⌕</span> Peek</button>
      <button type="button" data-go="history"><span aria-hidden="true">⟲</span> History</button>
      <button type="button" data-go="reading"><span aria-hidden="true">⚙</span> Reading</button>
      ${markAllOffered() ? '<button type="button" data-go="markall" title="Mark every post here read (⌃⌥A)"><span aria-hidden="true">✓</span> Mark all read…</button>' : ''}
    </div>` : ''}
    <div class="wr-lens" role="group" aria-label="Lens">${lens('all', 'All')}${lens('thread', 'Threads')}${lens('fragment', 'Fragments')}</div>
    ${rows}`;
}
// --- reader order --- the Feed's order (src/web_feed.rs), chosen on the
// list's own header (`core.js` `orderBarHtml`) or with ⌃⇧O. Each order's
// list keeps its own place (`drawList`), so nothing here scrolls.
export async function chooseOrder(value) {
  const o = JSON.parse(S.B.wr_set_reader_order(value));
  if (o.error) { toast(o.error); return; }
  S.render();
  rankRefresh();
  if (!o.req) return;
  const r = await call(o.req.method, o.req.path, o.req.body);
  S.B.wr_reader_order_answer(o.at, r.status, r.body);
  if (r.status < 200 || r.status > 299) toast('The blyg didn’t keep that order');
  S.render();
  redraw();
}
/** ⌃⇧O: the other order, where the list follows the Feed's. */
export function toggleOrder() {
  const c = JSON.parse(S.B.wr_order_control());
  if (!c.shown) return false;
  chooseOrder(c.options.find((x) => !x.on)?.value ?? c.value);
  return true;
}
/** A cursor-paged list's items (JSON) through the Pager (cursor restarts
    and all), stopping once `want` are in; null on a failure.
    `{json, complete}`. */
async function pages(path, query, limit, want = Infinity) {
  const p = new Pager(path, query, limit);
  try {
    let n = 0;
    for (let next = p.next_path(); next !== undefined && n < want; next = p.next_path()) {
      const r = await call('GET', next);
      const err = JSON.parse(p.feed(r.status, r.body, r.retryAfter));
      if (err) return null;
      n = JSON.parse(p.so_far()).length;
    }
    return { json: p.items(), complete: p.next_path() === undefined };
  } finally { p.free(); }
}

// --- reader order --- The Feed's pace-layered order is the blyg's own
// (`GET /api/reading?order=pace-layered`, src/web_feed.rs `Ranked`): read
// when the list moved, and as deep as the list shows. One read at a time;
// a failed one waits a minute.
let rankBusy = false, rankWait = 0;
// A list that moved under a rank already drawn keeps what it shows until
// its rank is in (`plan.hold`, src/web_feed.rs `wr_rank_plan`), for at
// most RANK_HOLD_MAX_MS: drawn at once, what came in went on top, pushed
// the page's last cards off, and the rank moved both back a moment later.
const RANK_HOLD_MAX_MS = 1500;
let rankHeld = false, rankHoldT = 0;
function rankLetGo() {
  clearTimeout(rankHoldT);
  if (!rankHeld) return false;
  rankHeld = false;
  return true;
}
/** Read the rank when it's due. True while the stream should keep what
    it shows (desk.js and phone.js then don't redraw it). */
export function rankEnsure(need) {
  if (!S.live || !S.B || Date.now() < rankWait || S.B.is_offline()) return rankHeld;
  if (S.readingIn === false) return false; // the reading list is being read (live.js)
  if (rankBusy) {
    // The list came in while a rank was being read: that read ranks the
    // list before (`wr_rank_loaded_at` leaves it stale), so hold what's
    // shown for the read after it.
    if (!rankHeld && JSON.parse(S.B.wr_rank_plan(need))?.hold) rankHold();
    return rankHeld;
  }
  const plan = JSON.parse(S.B.wr_rank_plan(need));
  if (!plan) { fillDone(); return false; } // the list is in, its rank too: draw it
  rankBusy = true;
  if (plan.hold) rankHold();
  let changed = false;
  pages(plan.path, plan.query, plan.limit, plan.rows).then((got) => {
    if (!got) { rankWait = Date.now() + 60_000; return; }
    changed = JSON.parse(S.B.wr_rank_loaded_at(got.json, got.complete, plan.gen)).changed;
  }).finally(() => {
    rankBusy = false;
    // What was held is drawn now, ranked, even when the order stood (or
    // held again, when the list came in during the read).
    if (rankLetGo() || changed) S.render();
    fillDone();
  });
  return rankHeld;
}
function rankHold() {
  rankHeld = true;
  clearTimeout(rankHoldT);
  rankHoldT = setTimeout(() => { if (rankLetGo()) S.render(); }, RANK_HOLD_MAX_MS);
}
function rankRefresh() { rankEnsure(100); }
// --- end reader order ---
// --- web-parity --- hidden once the blyg is known not to take batches.
function markAllOffered() { return !(S.live && S.B.wr_ops_known() && !S.B.wr_can('markReadBatch')); }
// --- end web-parity ---
function chooseSource(key) {
  S.B.wr_set_source(key);
  use[S.layout]?.sourceChanged?.(); // the reader pane follows the list
  if (key === 'mentions') ensure('lens').then(() => S.render());
  if (key.startsWith('hopper:')) hopperMembers(key.slice(7)); // --- hoppers ---
  // Each source keeps its own place (`core.js` `drawList`).
  S.render();
}
function chooseLens(lens) {
  S.B.wr_set_lens(lens);
  S.render();
}
/** Clicks in a sources list: a source, the lens, or a "More" screen. */
function sourcesClick(e, { close = false } = {}) {
  const src = e.target.closest('[data-src]');
  if (src) { chooseSource(src.dataset.src); if (close) closePanel(); else redraw(); return true; }
  const l = e.target.closest('[data-lens]');
  if (l) { chooseLens(l.dataset.lens); redraw(); return true; }
  const g = e.target.closest('[data-go]');
  if (g) { go(g.dataset.go); return true; }
  return false;
}

// --- hoppers --- A hopper lists in the order its posts went in: its
// memberships say when, read once a session (`wr_hopper_wants`).
async function hopperMembers(id) {
  const want = JSON.parse(S.B.wr_hopper_wants(id));
  if (!want || !S.live) return;
  const got = await pages(want.path, want.query, want.limit);
  if (!got) return;
  S.B.wr_hopper_members(id, got.json);
  S.render();
}

let paneReady = false;
/** Desk: the sources pane, drawn with the reading view (and only then). */
export function deskSources() {
  const host = $('#d-wr-sources');
  if (!host || !S.B) return;
  if (!paneReady) {
    paneReady = true;
    host.addEventListener('click', (e) => sourcesClick(e));
    ensure('subs');
  }
  const html = sourcesHtml(JSON.parse(S.B.wr_sources(now())));
  if (host._html !== html) { host.innerHTML = html; host._html = html; }
  bgEnsure(); // --- background ---
}

// --- background --- The studio's Background lens (0.61), read again after
// the reading list or your posts were (Rust says when: `wr_bg_wanted`).
// One read at a time; a throttled `ensure` draws nothing, so no loop.
let bgBusy = false;
function bgEnsure() {
  if (!S.live || bgBusy || !S.B.wr_bg_wanted()) return;
  bgBusy = true;
  ensure('background').then(() => { bgBusy = false; if (!S.B.wr_bg_wanted()) S.render(); });
}
// --- end background ---

/** Phone: the line under the search saying what the stream shows. */
export function phoneChip() {
  const chip = $('#p-wrChip');
  if (!chip || !S.B) return;
  bgEnsure(); // --- background ---
  const src = S.B.wr_source();
  const label = S.B.wr_source_label();
  // The row of smart sources says which one is on; the chip is for the
  // rest (a subscription, a hopper, a lens), which the row doesn't show.
  let inStrip = false;
  for (const b of document.querySelectorAll('#p-srcStrip [data-src]')) {
    const on = b.dataset.src === src;
    inStrip ||= on;
    if (b.getAttribute('aria-pressed') !== String(on)) b.setAttribute('aria-pressed', String(on));
  }
  const filtered = !inStrip && (src !== 'smart:all' || label !== 'All');
  chip.hidden = !filtered;
  const html = filtered ? `<span>Showing <b>${esc(label)}</b></span><button type="button" data-clear aria-label="Show everything">✕</button>` : '';
  if (chip._html !== html) { chip.innerHTML = html; chip._html = html; }
}

// ---------------------------------------------------------------- the panel
/** Open the panel on `name` (sources, subs, subscribe, mentions, hoppers,
    peek-url, peek, history, opml), stacking the current one for ‹. */
export function go(name, state = {}) {
  const p = panel();
  if (p.hidden) {
    back = document.activeElement;
    p.hidden = false;
    stack = [];
    document.documentElement.classList.add('wr-open');
  } else if (screen && screen.name !== name) stack.push(screen);
  screen = { name, ...state };
  draw({ focus: true });
}
function goBack() {
  if (!stack.length) { closePanel(); return; }
  screen = stack.pop();
  draw({ focus: true });
}
export function closePanel() {
  const p = panel();
  if (!p || p.hidden) return;
  p.hidden = true;
  screen = null; stack = [];
  const b = body(); b.innerHTML = ''; b._html = ''; // --- web-parity --- nothing shown stays (a token above all)
  document.documentElement.classList.remove('wr-open');
  if (back && document.contains(back)) back.focus?.({ preventScroll: true });
  back = null;
}
function redraw() { if (screen) draw(); }

const TITLES = {
  sources: 'Sources', subs: 'Subscriptions', subscribe: 'Subscribe', mentions: 'Responses',
  hoppers: 'Hoppers', 'peek-url': 'Peek at a post', peek: 'Peek', history: 'History', opml: 'Import OPML',
  reading: 'Reading', // --- reader view / changelog ---
};

/** A selector for `el` by its data attributes (a button or a box the
    redraw draws again), or '' when it has none. */
export function selOf(el) {
  const d = Object.entries(el?.dataset ?? {});
  return d.map(([k, v]) => `[data-${k.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}="${CSS.escape(v)}"]`).join('');
}

function draw({ focus = false } = {}) {
  if (!screen) return;
  $('#wr-h').textContent = screen.name === 'peek' && screen.view ? screen.view.host : TITLES[screen.name];
  $('#wr-back').hidden = !stack.length;
  const html = SCREENS[screen.name]?.() ?? '';
  const b = body();
  // Keep what's typed and the scroll across a redraw.
  const typed = $$('input[name], textarea[name]', b).map((el) => [el.name, el.value, el === document.activeElement, el.selectionStart]);
  const top = b.scrollTop;
  // Keep the focus too, on what's drawn again (a ticked box, the button
  // pressed): the 0.34.0 web pass, I6.
  const active = document.activeElement;
  const kept = !focus && active && active !== b && b.contains(active) && !active.name ? selOf(active) : '';
  if (b._html !== html) {
    b.innerHTML = html; b._html = html;
    if (kept) $(kept, b)?.focus({ preventScroll: true });
    for (const [n, val, had, at] of typed) {
      const el = $(`[name="${n}"]`, b);
      if (!el || el.value === val) continue;
      el.value = val;
      if (had) { el.focus({ preventScroll: true }); try { el.setSelectionRange(at, at); } catch {} }
    }
    b.scrollTop = focus ? 0 : top;
  }
  if (focus) ($('[autofocus]', b) || $('.wr-x', panel()))?.focus({ preventScroll: true });
}

const loadingP = '<p class="wr-muted">Reading it from the blyg…</p>';
// --- web 0.78 --- the trash group's module, loaded the first time the
// Subscriptions screen is drawn (it isn't on the cold start's path).
let trashMod = null;
const trashGroup = (confirming) => {
  if (!trashMod) { import('./trash.js').then((m) => { trashMod = m; redraw(); }); return ''; }
  return trashMod.trashHtml(trashMod.trashState(JSON.parse(S.B.wr_trash_view(now())), { confirming }), esc);
};
const SCREENS = {
  // --- reader view / changelog --- this browser's author's-site choice,
  // and the blyg's changelog display (saved on the blyg).
  reading() {
    ensure('capabilities'); ensure('settings');
    const c = JSON.parse(S.B.wr_changelog_settings());
    const radios = (which, legend) => `<fieldset class="wr-fs"><legend>${legend}</legend>${c.modes.map((m) => `<label class="wr-row wr-radio"><input type="radio" name="cl-${which}" data-cl="${which}" value="${m.value}" ${c[which] === m.value ? 'checked' : ''}><div class="wr-l"><b>${esc(m.label)}</b><small>${esc(m.hint)}</small></div></label>`).join('')}</fieldset>`;
    return `<label class="wr-row wr-radio"><input type="checkbox" data-site-pref ${siteOn() ? 'checked' : ''}>
        <div class="wr-l"><b>Open posts on the author's site</b><small>A post you open also opens its own page, as its author styled it, in a new tab. This browser only.</small></div></label>
      ${c.served ? `${radios('reader', 'In your reader, show')}${radios('page', 'On your post pages, show')}
        <p class="wr-muted">Saved on your blyg. A summary is written from the notes by its change-notes model, labelled as AI, and only when you open a post.</p>`
        : !c.known && S.live ? loadingP : '<p class="wr-muted">Your blyg needs blygger-studio 0.58 or later to show more of a changelog.</p>'}
      ${bgRulesHtml()}`;
  },

  sources() {
    ensure('subs', 120_000);
    return `<div class="wr-sources in-sheet">${sourcesHtml(JSON.parse(S.B.wr_sources(now())), { manage: false })}</div>`;
  },

  subs() {
    ensure('subs', 60_000);
    ensure('trash', 60_000); // --- web 0.78 --- (asks nothing where there's none)
    const v = JSON.parse(S.B.wr_subs_view(now()));
    const rows = v.rows.map((s) => {
      const open = screen.open === s.id;
      return `<div class="wr-card${s.trouble ? ' bad' : ''}${s.paused ? ' paused' : ''}">
        <div class="wr-row"><span class="wr-let" aria-hidden="true">${esc(s.name.slice(0, 1).toUpperCase())}</span>
          <div class="wr-l"><b>${esc(s.name)}</b><small>${esc(s.host)} · ${s.kind}${s.held ? ` · ${s.held} held` : ''}${s.in_blogroll ? ' · on your blogroll' : ''}</small>
          ${s.state ? `<small class="${s.trouble ? 'bad' : ''}">${esc(s.state)}</small>` : ''}
          ${s.same_blyg ? `<small class="bad wr-same">${esc(s.same_blyg)}</small>` : ''}</div>
          <button type="button" class="wr-btn" data-show="${esc(s.id)}">Posts</button>
          <button type="button" class="wr-btn" data-open="${esc(s.id)}" aria-expanded="${open}" aria-label="Manage ${esc(s.name)}">${open ? '▴' : '⋯'}</button></div>
        ${open ? `<div class="wr-manage">
          <label class="wr-field">Name <input name="name-${esc(s.id)}" value="${esc(s.name)}" autocomplete="off"></label>
          <div class="wr-acts"><button type="button" class="wr-btn" data-rename="${esc(s.id)}">Rename</button>
            ${s.own_title ? `<button type="button" class="wr-btn" data-ownname="${esc(s.id)}">Use its own name</button>` : ''}</div>
          <div class="wr-acts">
            <button type="button" class="wr-btn" data-pause="${esc(s.id)}" data-on="${!s.paused}">${s.paused ? 'Resume' : 'Pause'}</button>
            <button type="button" class="wr-btn" data-blogroll="${esc(s.id)}" data-on="${!s.in_blogroll}" aria-pressed="${s.in_blogroll}">${s.in_blogroll ? '✓ On your blogroll' : 'Add to your blogroll'}</button>
            ${s.kind === 'blyg' ? `<button type="button" class="wr-btn" data-resync="${esc(s.id)}" title="Read every post of it again">Resync</button>` : ''}
            <button type="button" class="wr-btn danger" data-unsub="${esc(s.id)}">${screen.confirm === s.id ? esc(v.confirm) : 'Unsubscribe'}</button>
          </div>
          ${s.feed_url ? `<small class="wr-muted">${esc(s.feed_url)}</small>` : ''}
        </div>` : ''}</div>`;
    }).join('');
    return `<div class="wr-acts top">
        <button type="button" class="wr-btn pri" data-go="subscribe"><span aria-hidden="true">＋</span> Subscribe</button>
        <button type="button" class="wr-btn" data-poll>Resync all feeds</button>
        <button type="button" class="wr-btn" data-opml-in>Import OPML…</button>
        <button type="button" class="wr-btn" data-opml-out>Export OPML</button></div>
      ${!v.loaded ? loadingP : ''}
      ${rows || (v.loaded ? '<p class="wr-muted">No subscriptions yet. ＋ Subscribe to a blyg or a feed.</p>' : '')}
      ${trashGroup(screen.trashConfirm ?? null)}`;
  },

  subscribe() {
    const p = screen.preview;
    return `<form class="wr-form" data-form="subscribe">
        <label class="wr-field">A blyg's or a feed's address
          <input name="url" type="text" inputmode="url" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="blyg.example.com" autofocus value="${esc(screen.url ?? '')}"></label>
        ${p ? `<div class="wr-card"><div class="wr-l"><b>${esc(p.title || p.origin || '')}</b>
            <small>${p.kind === 'rss' ? 'a feed' : p.kind === 'hopper' ? 'a hopper' : 'a blyg'}${p.origin ? ` · ${esc(p.origin)}` : ''}</small>
            ${p.feedUrl ? `<small class="wr-muted">${esc(p.feedUrl)}</small>` : ''}
            ${p.hopper ? `<small>That's the hopper “${esc(p.hopper)}”. Burrow follows the whole blyg.</small>` : ''}
            ${p.mismatch ? `<small class="bad">⚠ ${esc(p.mismatch)}</small>` : ''}</div>
          <label class="wr-field">Call it <input name="title" autocomplete="off" value="${esc(p.title ?? '')}"></label></div>` : ''}
        <div class="wr-acts">${p
          ? '<button type="submit" class="wr-btn pri" data-sub>Subscribe</button><button type="button" class="wr-btn" data-repreview>Look again</button>'
          : '<button type="submit" class="wr-btn pri">Look it up</button>'}</div>
        ${screen.busy ? '<p class="wr-muted">Asking the blyg…</p>' : ''}
        ${!screen.busy && screen.error ? `<p class="wr-error" role="alert">${esc(screen.error)}</p>` : ''}
      </form>`;
  },

  mentions() {
    import('./responses.js'); // --- web reading --- a post's own choice
    ensure('mentions', 60_000); ensure('outbound', 60_000); ensure('settings', 300_000);
    const v = JSON.parse(S.B.wr_mentions_view(now()));
    // --- web reading --- a post's own choice of responses, and its link
    // notices apart under "Linked from" (src/parity/responses.rs).
    const choice = (g) => !g.responses || !g.item ? '' : `<div class="wr-seg" role="group" aria-label="${esc(g.responses.label)} ${esc(g.title)}"><small>${esc(g.responses.label)}</small>
      ${g.responses.options.map((o) => `<button type="button" class="wr-btn${o.on ? ' on' : ''}" data-rs-item="${esc(g.item)}" data-rs-mode="${esc(o.mode)}" aria-pressed="${o.on}">${esc(o.label)}</button>`).join('')}</div>`;
    const linked = (g, m, i) => m.notice && !g.rows[i - 1]?.notice ? `<div class="wr-h wr-sub">${esc(g.linkedFrom)} <small>· ${esc(g.notices)}</small></div>` : '';
    const groups = v.groups.map((g) => `<div class="wr-group"><div class="wr-h">${esc(g.title)}</div>${choice(g)}
      ${g.rows.map((m, i) => `${linked(g, m, i)}<div class="wr-row wr-mention${m.hidden ? ' hidden' : ''}">
        ${m.new ? '<span class="wr-dot" aria-label="new"></span>' : ''}
        <div class="wr-l"><b>${esc(m.who)}</b> ${esc(m.relation)} <small>${esc(m.origin)} · ${esc(m.when)}${m.status ? ` · ${esc(m.status)}` : ''}${m.hidden ? ' · hidden' : ''}</small></div>
        ${m.source ? `<a class="wr-btn" href="${esc(m.source)}" target="_blank" rel="noopener noreferrer">Open</a>` : ''}
        <button type="button" class="wr-btn" data-hide="${esc(m.id)}" data-on="${!m.hidden}">${m.hidden ? 'Show' : 'Hide'}</button></div>`).join('')}</div>`).join('');
    const out = v.outbound.map((o) => `<div class="wr-row${o.failed ? ' bad' : ''}"><div class="wr-l"><b>${esc(o.title)}</b> → ${esc(o.host)}
        <small>${esc(o.status)} · ${esc(o.when)}${o.error ? ` · ${esc(o.error)}` : ''}</small></div>
        ${o.target ? `<a class="wr-btn" href="${esc(o.target)}" target="_blank" rel="noopener noreferrer">Open</a>` : ''}</div>`).join('');
    return `<label class="wr-toggle"><input type="checkbox" data-accept ${v.accept ? 'checked' : ''} ${v.accept == null ? 'disabled' : ''}>
        Accept Webmentions <small>Other sites can tell your blyg they replied to, quoted or linked a post.</small></label>
      <div class="wr-h">Inbound</div>
      ${!v.loaded ? loadingP : groups || '<p class="wr-muted">No one has responded to a post of yours yet.</p>'}
      <div class="wr-h">Outbound</div>
      ${!v.outboundLoaded ? loadingP : out || '<p class="wr-muted">Nothing sent yet. Publishing a post that links another site tells it.</p>'}`;
  },

  hoppers() {
    const hs = JSON.parse(S.B.wr_hoppers_view());
    const rows = hs.map((h) => {
      const open = screen.open === h.id;
      return `<div class="wr-card"><div class="wr-row"><span class="wr-ico" aria-hidden="true">⊕</span>
          <div class="wr-l"><b>${esc(h.name)}</b><small>${h.held} held here${h.public ? ' · public' : ' · private'}</small>
          ${h.description ? `<small>${esc(h.description)}</small>` : ''}
          ${h.url ? `<small><a href="${esc(h.url)}" target="_blank" rel="noopener">${esc(h.url.replace(/^https?:\/\//, ''))}</a></small>` : ''}</div>
          <button type="button" class="wr-btn" data-show-hop="${esc(h.id)}">Posts</button>
          <button type="button" class="wr-btn" data-open="${esc(h.id)}" aria-expanded="${open}" aria-label="Edit ${esc(h.name)}">${open ? '▴' : '⋯'}</button></div>
        ${open ? `<div class="wr-manage">
          <label class="wr-field">Name <input name="hname-${esc(h.id)}" value="${esc(h.name)}" autocomplete="off"></label>
          <label class="wr-field">Description <textarea name="hdesc-${esc(h.id)}" maxlength="280" rows="2" placeholder="One line, shown on its page">${esc(h.description)}</textarea></label>
          <label class="wr-toggle"><input type="checkbox" name="hpub-${esc(h.id)}" ${h.public ? 'checked' : ''}> Public <small>Anyone can read it at your blyg's /h/ page and follow its feed.</small></label>
          <div class="wr-acts"><button type="button" class="wr-btn pri" data-hsave="${esc(h.id)}">Save</button>
            <button type="button" class="wr-btn danger" data-hdel="${esc(h.id)}">${screen.confirm === h.id ? 'Yes, delete it' : 'Delete'}</button></div>
          <small class="wr-muted">Deleting a hopper keeps its posts.</small></div>` : ''}</div>`;
    }).join('');
    return `<form class="wr-form wr-inline" data-form="hopper"><input name="newhop" placeholder="A new hopper's name" autocomplete="off" aria-label="A new hopper's name">
        <button type="submit" class="wr-btn pri">Create hopper</button></form>
      ${rows || '<p class="wr-muted">No hoppers yet. A hopper collects posts, yours and theirs; create one, and make it public to share it.</p>'}`;
  },

  'peek-url'() {
    return `<form class="wr-form" data-form="peek">
        <label class="wr-field">A post's address on its blyg
          <input name="peekurl" type="text" inputmode="url" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="https://blyg.example.com/t/…" autofocus></label>
        <div class="wr-acts"><button type="submit" class="wr-btn pri">Peek</button></div>
        <p class="wr-muted">Read a post from a blyg you don't follow, without subscribing. Links in posts you read open here too.</p>
      </form>`;
  },

  peek() {
    const p = screen.view;
    if (!p) return loadingP;
    return `<article class="post wr-peek"><div class="by">${esc(p.host)} · ${esc(p.kind)} · v${p.version}</div>
        <div class="item-content">${p.html}</div></article>
      <div class="wr-acts">${p.url ? `<a class="wr-btn" href="${esc(p.url)}" target="_blank" rel="noopener noreferrer">Open on its blyg</a>` : ''}
        ${p.followed ? '<span class="wr-muted">You follow this blyg</span>' : `<button type="button" class="wr-btn pri" data-follow="${esc(p.origin)}">Subscribe to ${esc(p.host)}</button>`}</div>`;
  },

  history() {
    ensure('history', 30_000);
    const v = JSON.parse(S.B.wr_history_view(now()));
    return `${!v.loaded ? loadingP : v.rows.length
      ? v.rows.map((r) => `<button type="button" class="wr-row wr-hist" data-peek-o="${esc(r.origin)}" data-peek-id="${esc(r.id)}"><div class="wr-l"><b>${esc(r.title)}</b><small>${esc(r.host)} · ${esc(r.when)}</small></div></button>`).join('')
        + `<div class="wr-acts"><button type="button" class="wr-btn danger" data-clear-hist>${screen.confirm ? 'Yes, clear it' : 'Clear history'}</button></div>`
      : '<p class="wr-muted">Nothing yet. Posts you peek at are listed here.</p>'}`;
  },

  opml() {
    const o = screen.opml;
    if (!o) return '';
    if (o.error) return `<p class="bad" role="alert">${esc(o.error)}</p>`;
    const fresh = o.feeds.filter((f) => !f.followed);
    const picked = screen.picked ?? new Set(fresh.map((f) => f.url));
    screen.picked = picked;
    const run = screen.run;
    return `<p>${o.feeds.length} feed${o.feeds.length === 1 ? '' : 's'} in the file${o.duplicates ? `, ${o.duplicates} listed twice` : ''}${o.withoutFeed ? `, ${o.withoutFeed} without a feed address (skipped)` : ''}. ${fresh.length ? '' : 'You follow every one already.'}</p>
      ${run ? `<p class="wr-prog">${run.done} of ${run.total}${run.failed ? ` · ${run.failed} failed` : ''}${run.over ? ' · done' : '…'}</p>` : ''}
      <div class="wr-opml">${o.feeds.map((f) => `<label class="wr-row${f.followed ? ' paused' : ''}"><input type="checkbox" data-feed="${esc(f.url)}" ${f.followed ? 'disabled' : picked.has(f.url) ? 'checked' : ''}>
        <div class="wr-l"><b>${esc(f.title)}</b><small>${esc(f.url)}${f.folder ? ` · ${esc(f.folder)}` : ''}${f.followed ? ' · following' : ''}${run?.errors?.[f.url] ? ` · <span class="bad">${esc(run.errors[f.url])}</span>` : ''}</small></div></label>`).join('')}</div>
      <div class="wr-acts">${run && !run.over
        ? '<button type="button" class="wr-btn" data-opml-stop>Stop</button>'
        : `<button type="button" class="wr-btn pri" data-opml-go ${picked.size ? '' : 'disabled'}>Subscribe to ${picked.size}</button>`}</div>`;
  },
};

// ---------------------------------------------------------------- the panel's events
async function onClick(e) {
  if (e.target.closest('[data-wr-close]')) { closePanel(); return; }
  // --- background judging --- the instruction, saved by its button.
  if (e.target.closest('[data-bg-judge-save]')) { await bgJudge('bgInstruction', $('#wr-bgInstruction')?.value ?? ''); return; }
  if (e.target.closest('#wr-back')) { goBack(); return; }
  if (screen?.name === 'sources' && sourcesClick(e, { close: true })) return;
  const t = e.target.closest('button, [data-feed]');
  if (!t) return;
  const d = t.dataset;
  for (const c of extra.clicks) if (await c(t, d, screen)) return; // --- web-parity ---
  if (d.go) { go(d.go); return; }
  // subscriptions
  if (d.show) { chooseSource(`sub:${d.show}`); closePanel(); return; }
  if (d.showHop) { chooseSource(`hopper:${d.showHop}`); closePanel(); return; }
  if (d.open) { screen.open = screen.open === d.open ? null : d.open; screen.confirm = null; draw(); return; }
  if (d.rename) { await act('rename', { id: d.rename, title: $(`[name="name-${CSS.escape(d.rename)}"]`, body())?.value ?? '' }); return; }
  if (d.ownname) { await act('rename', { id: d.ownname, title: '' }); return; }
  if (d.pause) { await act('pause', { id: d.pause, on: d.on === 'true' }); return; }
  if (d.blogroll) { await act('blogroll', { id: d.blogroll, on: d.on === 'true' }); return; }
  if (d.resync) { await act('resync', { id: d.resync }); return; }
  if (d.unsub) {
    if (screen.confirm !== d.unsub) { screen.confirm = d.unsub; draw(); return; }
    screen.confirm = null; screen.open = null;
    await act('unsubscribe', { id: d.unsub });
    return;
  }
  // --- web 0.78 --- the trash: Restore at once, Delete now asked twice.
  if (d.trashAct === 'trash_restore') { screen.trashConfirm = null; await act('trash_restore', { id: d.id }); return; }
  if (d.trashAct === 'trash_purge') {
    if (screen.trashConfirm !== d.id) { screen.trashConfirm = d.id; draw(); return; }
    screen.trashConfirm = null;
    await act('trash_purge', { id: d.id });
    return;
  }
  if ('poll' in d) { await act('poll'); return; }
  if ('opmlIn' in d) { $('#wr-opml-file').click(); return; }
  if ('opmlOut' in d) { download(S.B.wr_opml_export(), 'burrow-subscriptions.opml'); return; }
  // subscribe
  if ('repreview' in d) { screen.preview = null; draw(); return; }
  // mentions
  if (d.hide) { await act('mention_hide', { id: d.hide, on: d.on === 'true' }); return; }
  // hoppers
  if (d.hsave) {
    const id = d.hsave, f = (n) => $(`[name="${n}-${CSS.escape(id)}"]`, body());
    const o = await act('hopper_edit', { id, name: f('hname').value, description: f('hdesc').value, public: f('hpub').checked });
    if (!o.error) { screen.open = null; draw(); }
    return;
  }
  if (d.hdel) {
    if (screen.confirm !== d.hdel) { screen.confirm = d.hdel; draw(); return; }
    screen.confirm = null; screen.open = null;
    await act('hopper_delete', { id: d.hdel });
    return;
  }
  // peek, history
  if (d.follow) { go('subscribe', { url: d.follow }); return; }
  if (d.peekO) { peek(d.peekO, d.peekId, 'start'); return; }
  if ('clearHist' in d) {
    if (!screen.confirm) { screen.confirm = true; draw(); return; }
    screen.confirm = false;
    await act('history_clear');
    return;
  }
  // OPML
  if ('opmlGo' in d) { importOpml(); return; }
  if ('opmlStop' in d) { if (screen.run) screen.run.stop = true; return; }
}

async function onSubmit(e) {
  const f = e.target.closest('form[data-form]');
  if (!f) return;
  e.preventDefault();
  const kind = f.dataset.form;
  for (const h of extra.submits) if (await h(f, kind, screen)) return; // --- web-parity ---
  if (kind === 'subscribe') {
    const url = f.url.value.trim();
    if (!screen.preview || screen.url !== url) {
      screen.url = url; screen.busy = true; draw();
      if (S.live && !S.B.wr_has('capabilities')) await ensure('capabilities');
      const o = await act('preview', { url });
      if (screen?.name !== 'subscribe') return;
      screen.busy = false;
      screen.preview = o.preview ?? null;
      // A failed look-up says why in the form, not only in a passing toast.
      screen.error = o.error || null;
      if (!o.preview && o.toast) { closePanel(); return; } // subscribed without asking
      draw();
      $(o.preview ? '[name="title"]' : '[name="url"]', body())?.focus();
      return;
    }
    screen.busy = true; screen.error = null; draw();
    const o = await act('subscribe', { url, title: f.title?.value ?? '' });
    if (screen?.name !== 'subscribe') return;
    screen.busy = false;
    if (o.error) { screen.error = o.error; draw(); return; }
    screen.preview = null; screen.url = '';
    goBack();
    return;
  }
  if (kind === 'hopper') {
    const o = await act('hopper_new', { name: f.newhop.value });
    if (!o.error) { f.newhop.value = ''; draw(); }
    return;
  }
  if (kind === 'peek') {
    const url = f.peekurl.value.trim();
    screen.busy = true;
    const o = await act('peek_url', { url });
    if (o.peek) showPeek(o.peek);
  }
}

/** Read a post you don't follow, in the panel. */
export async function peek(origin, id, via = 'link') {
  if (!panel().hidden && screen?.name === 'peek') screen.view = null;
  else go('peek', { view: null });
  draw();
  const o = await act('peek', { origin, id, via });
  if (o.peek) showPeek(o.peek);
  else if (!o.open && screen?.name === 'peek' && !screen.view) goBack();
}
function showPeek(view) {
  if (screen?.name === 'peek') { screen.view = view; draw({ focus: true }); }
  else go('peek', { view });
  const art = $('.wr-peek .item-content', body());
  if (art) { $$('a', art).forEach((a) => { a.target = '_blank'; a.rel = 'noopener noreferrer'; }); classifyLinks(art); }
}

function download(text, name) {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(new Blob([text], { type: 'text/x-opml' }));
  a.download = name;
  document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

async function importOpml() {
  const o = screen.opml;
  const urls = o.feeds.filter((f) => !f.followed && screen.picked.has(f.url));
  const run = screen.run = { done: 0, total: urls.length, failed: 0, errors: {}, stop: false, over: false };
  draw();
  if (S.live && !S.B.wr_has('capabilities')) await ensure('capabilities');
  for (const f of urls) {
    if (run.stop) break;
    for (let tries = 0; tries < 3; tries++) {
      let x = JSON.parse(S.B.wr_do('subscribe', JSON.stringify({ url: f.url, title: f.title }), now()));
      if (x.req) {
        const r = await call(x.req.method, x.req.path, x.req.body);
        if (r.status === 429) { await new Promise((ok) => setTimeout(ok, (+r.retryAfter || 10) * 1000)); continue; }
        x = JSON.parse(S.B.wr_done('subscribe', JSON.stringify({ url: f.url }), r.status, r.body, now()));
      }
      if (x.error) { run.failed++; run.errors[f.url] = x.error; }
      break;
    }
    run.done++;
    if (screen?.run === run) draw();
  }
  run.over = true;
  if (screen?.run === run) {
    o.feeds = JSON.parse(S.B.wr_opml(screen.text)).feeds ?? o.feeds;
    screen.picked = new Set();
    draw();
  }
  toast(`Subscribed to ${run.done - run.failed} of ${run.total}${run.failed ? ` · ${run.failed} failed` : ''}`, 4200);
  if (S.live) setTimeout(() => S.live.refresh(), 4000);
  S.render();
}

// ---------------------------------------------------------------- a post you read
/** After a reading post is drawn into `host` (`key`): 👍 / 👎 under it, and
    its links to blyg posts open in Peek. */
export function opened(key, host) {
  if (!S.B || !host) return;
  const x = JSON.parse(S.B.wr_post_extra(key));
  host.querySelector('.wr-postbar')?.remove();
  if (x.can) {
    const bar = document.createElement('div');
    bar.className = 'wr-postbar';
    bar.dataset.key = key;
    bar.innerHTML = thumbs(x.thumb);
    host.append(bar);
  }
  if (!host._wr) {
    host._wr = true;
    host.addEventListener('click', async (e) => {
      const t = e.target.closest('.wr-postbar [data-thumb]');
      if (t) {
        const bar = t.closest('.wr-postbar');
        const cur = JSON.parse(S.B.wr_post_extra(bar.dataset.key)).thumb;
        const want = +t.dataset.thumb === cur ? 0 : +t.dataset.thumb;
        const o = act('thumb', { key: bar.dataset.key, thumb: want });
        bar.innerHTML = thumbs(want || null);
        await o;
        bar.innerHTML = thumbs(JSON.parse(S.B.wr_post_extra(bar.dataset.key)).thumb);
        return;
      }
      // A link in the post, or the "in response to" bar's button.
      const a = e.target.closest('[data-wr-id]');
      if (a && (a.tagName === 'BUTTON' || (!e.metaKey && !e.ctrlKey && !e.shiftKey))) { e.preventDefault(); peek(a.dataset.wrOrigin, a.dataset.wrId, 'link'); }
    });
  }
  const content = host.querySelector('.item-content');
  if (content) classifyLinks(content);
  irtBar(key, host); // --- web 0.80 --- in response to
  siteBar(key, host); // --- reader view ---
  changelogBlock(key, host); // --- changelog display ---
  bgBar(key, host); // --- background ---
  privateBar(key, host); // --- private items ---
  // --- web reading --- Catch up, under a post that draws on another
  // (loaded when a post first opens, not at start: the cold start's budget).
  import('./catch-up.js').then((m) => m.bar(key, host));
}

// ---------------------------------------------------------------- private items
// A private post of yours (src/parity/notebook.rs): marked private, with no
// public link, reply, quote, fork or [[ link (the post's action rows hide
// them while `reading-private` is on the page), and Make public, which asks
// first, naming the public hoppers it will join, then publishes it publicly
// as v1. Built with text nodes, never HTML.
function privateBar(key, host) {
  host.querySelector('.wr-private')?.remove();
  const x = JSON.parse(S.B.wr_private(key));
  document.body.classList.toggle('reading-private', !!x.private);
  if (!x.private) return;
  const bar = document.createElement('div');
  bar.className = 'wr-private wr-acts';
  const badge = document.createElement('span');
  badge.className = 'wr-badge-private'; badge.textContent = x.badge; badge.title = x.note;
  const note = document.createElement('small');
  note.className = 'wr-muted'; note.textContent = x.note;
  const raise = document.createElement('button');
  raise.type = 'button'; raise.className = 'wr-btn'; raise.textContent = x.raise; raise.title = x.raise_tip;
  raise.addEventListener('click', () => askRaise(key, host, bar));
  bar.append(badge, note, raise);
  host.prepend(bar);
}
async function askRaise(key, host, bar) {
  let q = JSON.parse(S.B.wr_raise_begin(key));
  if (q.error) { toast(esc(q.error), 4200); return; }
  if (q.req) {
    bar.querySelector('.wr-btn').disabled = true;
    const r = await call(q.req.method, q.req.path);
    q = JSON.parse(S.B.wr_raise_question(key, r.status, r.body));
  }
  bar.replaceChildren();
  const ask = document.createElement('p');
  ask.className = 'wr-ask'; ask.textContent = q.question;
  const yes = document.createElement('button');
  yes.type = 'button'; yes.className = 'wr-btn danger'; yes.textContent = `Yes, ${q.confirm.toLowerCase()}`;
  const no = document.createElement('button');
  no.type = 'button'; no.className = 'wr-btn'; no.textContent = 'Cancel';
  no.addEventListener('click', () => privateBar(key, host));
  yes.addEventListener('click', () => raise(key, host));
  bar.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.stopPropagation(); privateBar(key, host); } });
  bar.append(ask, yes, no);
  yes.focus();
}
async function raise(key, host) {
  const r = await finishPublish(JSON.parse(S.B.wr_raise(key, now())));
  if (r.action === 'published') {
    await persist();
    publishedToast(r);
    privateBar(key, host); // public now: the mark and the question go
    S.render();
    use[isPhone() ? 'phone' : 'desk']?.openReading?.(key);
  } else {
    outcome(r);
    privateBar(key, host);
  }
}
// --- end private items ---

// ---------------------------------------------------------------- background
// Under an open post, when the blyg serves Background (studio 0.61): move
// it to Background or back, clear the choice, move its whole blyg. Built
// with text nodes, never HTML.
function bgBar(key, host) {
  host.querySelector('.wr-bg')?.remove();
  const x = JSON.parse(S.B.wr_bg(key));
  if (!x.served) return;
  const bar = document.createElement('div');
  bar.className = 'wr-bg wr-acts';
  const button = (label, title, action) => {
    const b = document.createElement('button');
    b.type = 'button'; b.className = 'wr-btn'; b.textContent = label; b.title = title;
    b.addEventListener('click', () => bgAct(key, action, host));
    bar.append(b);
  };
  if (x.why) {
    const why = document.createElement('small');
    why.className = 'wr-muted';
    why.textContent = `In Background: ${x.why}`;
    bar.append(why);
  }
  if (x.on) button('↑ Foreground', 'Back to the main lists, whatever the rules say. Nothing is marked read.', 'place');
  else button('↓ Background', 'Moves this post to Background and out of every other list. Nothing is marked read.', 'place');
  if (x.placement) button('↺ Clear my choice', 'Background and Foreground follow the rules again.', 'clear');
  if (!x.own) {
    if (x.blyg) button('⇈ Blyg to Foreground', 'Brings this blyg’s posts back to the main lists.', 'blyg');
    else button('⇊ Blyg to Background', 'Moves every post of this blyg to Background, except any you moved to Foreground.', 'blyg');
  }
  host.append(bar);
}
async function bgAct(key, action, host) {
  const o = JSON.parse(S.B.wr_bg_act(key, action));
  if (o.error) { toast(esc(o.error), 4200); return; }
  const r = await call(o.req.method, o.req.path, o.req.body);
  const d = JSON.parse(S.B.wr_bg_done(key, action, r.status, r.body));
  if (r.status === 401) S.live?.signIn();
  if (d.error) toast(esc(d.error), 4200);
  else if (d.toast) toast(esc(d.toast), 3200);
  bgBar(key, host);
  S.render();
}
// --- end background ---

// ---------------------------------------------------------------- reader view / changelog
// "Open posts on the author's site": this browser's choice (localStorage),
// with an override per subscription. A post opened with a tap or a click
// also opens its own page in a new tab (never while moving with j/k); the
// post stays here, with a line to open the page again. No page: said
// quietly, and the post is read here.
const siteSubs = () => { try { return JSON.parse(pref.get('author-site-subs') || '{}'); } catch { return {}; } };
function siteOn(sub) {
  const per = sub ? siteSubs()[sub] : undefined;
  return per ?? pref.get('author-site') === 'true';
}
function setSiteSub(sub, on) {
  const m = siteSubs();
  if (on === null) delete m[sub]; else m[sub] = on;
  pref.set('author-site-subs', JSON.stringify(m));
}
// ---------------------------------------------------------------- in response to
/** --- web 0.80 --- A stub's full view leads with what it answers
    (src/read_api.rs `Irt`): the held copy opens here (`data-goto`), an
    unheld one on the peek page (`a[data-wr-id]`, above), a cited page in
    a new tab. `excerptHtml` went through `sanitize_at` in Rust. */
function irtBar(key, host) {
  host.querySelector('.wr-irt')?.remove();
  const i = JSON.parse(S.B.rd_irt(key));
  if (!i) return;
  const bar = document.createElement('div');
  bar.className = 'wr-irt';
  const label = esc(i.label);
  // Buttons drawn as links, not links to a bare hash: the phone's router reads
  // a move to `#` as Back (the 0.34.0 web pass, B1).
  const link = i.key ? `<button type="button" class="irt-a" data-goto="${esc(i.key)}">${label}</button>`
    : i.peek ? `<button type="button" class="irt-a" data-wr-origin="${esc(i.peek.origin)}" data-wr-id="${esc(i.peek.id)}">${label}</button>`
      : i.url && /^https?:\/\//i.test(i.url) ? `<a href="${esc(i.url)}" target="_blank" rel="noopener noreferrer">${label}</a>`
        : label;
  bar.innerHTML = `<span class="irt-h">${esc(i.lead)} ${link}</span>${i.excerptHtml ? `<div class="irt-ex">${i.excerptHtml}</div>` : ''}`;
  host.prepend(bar);
}

function siteBar(key, host) {
  host.querySelector('.wr-site')?.remove();
  const x = JSON.parse(S.B.wr_post_site(key));
  if (!siteOn(x.sub)) return;
  const bar = document.createElement('div');
  bar.className = 'wr-site';
  if (!x.page) {
    bar.innerHTML = '<span class="wr-muted">No page of its own · shown here</span>';
    host.prepend(bar);
    return;
  }
  // Only a page's address, and only http(s) (Rust checked it): a link, never HTML.
  const a = document.createElement('a');
  a.href = x.page; a.target = '_blank'; a.rel = 'noopener noreferrer';
  a.textContent = 'On the author’s site ↗';
  const never = document.createElement('button');
  never.type = 'button'; never.className = 'wr-btn';
  never.textContent = `Read ${x.subTitle || 'this blyg'} here instead`;
  never.addEventListener('click', () => { setSiteSub(x.sub, false); bar.remove(); toast('Its posts open here from now on · ⚙ Reading changes it'); });
  bar.append(a, never);
  host.prepend(bar);
  const ev = window.event;
  if (ev && (ev.type === 'click' || ev.type === 'pointerup' || (ev.type === 'keydown' && ev.key === 'Enter'))) {
    window.open(x.page, '_blank', 'noopener,noreferrer');
  }
}

// --- background --- ⚙ Reading's Background card: withdrawn always, and
// each rule the blyg has (studio 0.61); nothing on an older studio.
function bgRulesHtml() {
  const b = JSON.parse(S.B.wr_bg_rules());
  if (!b.served) return '';
  if (!b.known) return `<fieldset class="wr-fs"><legend>Background</legend>${loadingP}</fieldset>`;
  const rows = b.rules.map((r) => `<label class="wr-row wr-radio"><input type="checkbox" data-bg-rule="${esc(r.rule)}" ${r.on ? 'checked' : ''}><div class="wr-l"><b>${esc(r.label)}</b><small>${esc(r.hint)}</small></div></label>`).join('');
  return `<fieldset class="wr-fs"><legend>Background</legend>
      <label class="wr-row wr-radio"><input type="checkbox" checked disabled><div class="wr-l"><b>Withdrawn posts</b><small>Always in Background.</small></div></label>
      ${rows}${bgJudgingHtml()}<p class="wr-muted">Saved on your blyg. Background holds what you and these rules put there; every other list leaves it out. Nothing is marked read.</p></fieldset>`;
}
// --- background judging --- judging other blygs' changes, under the rules
// as the studio's card ends (src/web_judging.rs); each saved alone.
// --- ut 0.39 --- what is typed in the instruction stays across a redraw
// until it is saved; a switch is written once at a time.
let bgDraft = null;
const judgeBusy = new Set();
function bgJudgingHtml() {
  const j = JSON.parse(S.B.wr_bg_judging());
  if (!j.offered) return '';
  const text = bgDraft ?? j.text;
  return `<label class="wr-row wr-radio"><input type="checkbox" data-bg-judge="bgModelImported" ${j.on ? 'checked' : ''} ${j.enabled ? '' : 'disabled'}><div class="wr-l"><b>${esc(j.label)}</b><small>${esc(j.hint)}</small></div></label>
    ${j.instruction ? `<label class="wr-field">${esc(j.instructionLabel)}<textarea id="wr-bgInstruction" rows="3" maxlength="${j.max}" placeholder="${esc(j.placeholder)}">${esc(bgDraft ?? j.text)}</textarea></label>
    <div class="wr-acts"><button type="button" class="wr-btn" data-bg-judge-save>Save instruction</button></div>` : ''}
    ${j.flagOffered ? `<label class="wr-row wr-radio" id="wr-bgFlag" ${text.trim() ? '' : 'hidden'}><input type="checkbox" data-bg-judge="bgFlagDisagreement" ${j.flagOn ? 'checked' : ''}><div class="wr-l"><b>${esc(j.flagLabel)}</b><small>${esc(j.flagHint)}</small></div></label>` : ''}`;
}
/** One judging setting to the blyg: `value` is the switch's or the text. */
async function bgJudge(key, value) {
  if (judgeBusy.has(key)) return;
  const o = JSON.parse(S.B.wr_bg_judge(key, JSON.stringify(value)));
  if (o.error) { toast(esc(o.error)); redraw(); return; }
  if (o.nothing) { bgDraft = null; toast(esc(o.nothing)); return; }
  judgeBusy.add(key);
  const sw = $(`[data-bg-judge="${key}"]`);
  if (sw) sw.disabled = true;
  const r = await call(o.req.method, o.req.path, o.req.body);
  judgeBusy.delete(key);
  if (!S.B.wr_bg_judge_saved(r.status, r.body)) { const er = JSON.parse(S.B.constructor.api_error(r.status, r.body)); toast(esc(er?.text || 'Couldn’t save it'), 4200); }
  else { if (key === 'bgInstruction') bgDraft = null; toast('Saved on your blyg'); }
  redraw();
}

// Changelog display: only an opened post asks (never a card), once per
// post version; a summary is the blyg's, labelled as AI.
const clCache = new Map(); // `${key}@${version}` → {history, sStatus, sBody}
let clKey = null;          // the post the block is for (a newer open wins)
async function changelogBlock(key, host) {
  host.querySelector('.wr-changelog')?.remove();
  clKey = key;
  if (!S.B) return;
  const ask = JSON.parse(S.B.wr_changelog_ask(key));
  if (!ask) return;
  const ck = `${key}@${ask.version}`;
  let c = clCache.get(ck);
  const draw = () => {
    if (clKey !== key) return;
    const v = JSON.parse(S.B.wr_changelog_view(key, c.history || '', c.sStatus || 0, c.sBody || ''));
    host.querySelector('.wr-changelog')?.remove();
    if (v.kind === 'none') return;
    const box = document.createElement('div');
    box.className = 'wr-changelog';
    const rows = (v.rows || []).map((r) => `<li>${esc(r)}</li>`).join('');
    box.innerHTML = v.kind === 'summary'
      ? `<div class="wr-cl-h">${esc(v.heading)} <span class="wr-ai" title="${esc(v.label)}">AI summary</span></div><p>${esc(v.summary)}</p><small class="wr-muted">${esc(v.label)}</small>`
      : `${v.why ? `<p class="wr-muted">${esc(v.why)}</p>` : ''}<div class="wr-cl-h">${esc(v.heading)}</div><ol>${rows}</ol>`;
    const by = host.querySelector('.by');
    if (by) by.after(box); else host.prepend(box);
  };
  if (c) { draw(); if (c.history !== undefined && c.sStatus !== undefined) return; }
  else { c = {}; clCache.set(ck, c); }
  if (c.history === undefined) {
    if (!S.live) return;
    const r = await call('GET', ask.path);
    if (r.status !== 200) { clCache.delete(ck); return; }
    c.history = r.body;
    draw();
  }
  const sum = JSON.parse(S.B.wr_summary_ask(key, c.history));
  if (!sum || c.sStatus !== undefined) return;
  c.sStatus = 0;
  draw();
  const r = await call(sum.method, sum.path, sum.body);
  c.sStatus = r.status || 502; c.sBody = r.body;
  draw();
}
function thumbs(t) {
  return `<button type="button" data-thumb="1" aria-pressed="${t === 1}" class="${t === 1 ? 'on' : ''}" title="More like this (it goes in that feed)" aria-label="More like this">👍</button><button type="button" data-thumb="-1" aria-pressed="${t === -1}" class="${t === -1 ? 'on' : ''}" title="Less like this" aria-label="Less like this">👎</button>`;
}

const linkTargets = new Map(); // url → {origin, id} | null
/** Ask the blyg which of these links are blyg posts (one request, after
    the post is shown), and mark them to open in Peek. */
async function classifyLinks(root) {
  if (!S.live || S.B.is_offline()) return;
  const links = $$('a[href]', root).filter((a) => /^https?:/i.test(a.href) && new URL(a.href).origin !== location.origin && !a.closest('blockquote.blyg-transclusion'));
  if (!links.length) return;
  const ask = [...new Set(links.map((a) => a.href))].filter((u) => !linkTargets.has(u)).slice(0, 50);
  if (ask.length) {
    const r = await call('POST', '/api/peek/links', { urls: ask });
    if (r.status !== 200) return;
    try {
      for (const l of JSON.parse(r.body).links ?? []) linkTargets.set(l.url, l.target?.origin && l.target?.id ? l.target : null);
    } catch { return; }
    for (const u of ask) if (!linkTargets.has(u)) linkTargets.set(u, null);
  }
  for (const a of links) {
    const t = linkTargets.get(a.href);
    if (t) { a.dataset.wrOrigin = t.origin; a.dataset.wrId = t.id; a.title = a.title || 'Opens in Peek'; }
  }
}

// ---------------------------------------------------------------- start
export function initWebReading() {
  const p = panel();
  if (!p) return;
  p.addEventListener('click', onClick);
  p.addEventListener('submit', onSubmit);
  // --- ut 0.39 --- the instruction as typed: kept, and the flag row shown
  // while there is one.
  p.addEventListener('input', (e) => {
    if (e.target.id !== 'wr-bgInstruction') return;
    bgDraft = e.target.value;
    const flag = $('#wr-bgFlag');
    if (flag) flag.hidden = !bgDraft.trim();
  });
  p.addEventListener('change', async (e) => {
    const t = e.target;
    // --- reader view / changelog ---
    if (t.matches('[data-site-pref]')) { pref.set('author-site', String(t.checked)); toast(t.checked ? 'Posts open on their author’s site too' : 'Posts open here only'); return; }
    if (t.matches('[data-cl]')) {
      const o = JSON.parse(S.B.wr_set_changelog_display(t.dataset.cl, t.value));
      if (o.error) { toast(esc(o.error)); return; }
      if (o.req) {
        const r = await call(o.req.method, o.req.path, o.req.body);
        if (!S.B.wr_changelog_saved(r.status, r.body)) { const er = JSON.parse(S.B.constructor.api_error(r.status, r.body)); toast(esc(er?.text || 'Couldn’t save it'), 4200); }
        else toast('Saved on your blyg');
      }
      clCache.clear(); redraw(); return;
    }
    // --- end reader view / changelog ---
    // --- background judging --- a switch (only that key is written).
    if (t.matches('[data-bg-judge]')) {
      if (judgeBusy.has(t.dataset.bgJudge)) { t.checked = !t.checked; return; }
      await bgJudge(t.dataset.bgJudge, t.checked); return;
    }
    // --- background --- a rule on or off (only that key is written).
    if (t.matches('[data-bg-rule]')) {
      const o = JSON.parse(S.B.wr_bg_rule(t.dataset.bgRule, t.checked));
      if (o.error) { toast(esc(o.error)); return; }
      const r = await call(o.req.method, o.req.path, o.req.body);
      if (!S.B.wr_bg_rule_saved(r.status, r.body)) { const er = JSON.parse(S.B.constructor.api_error(r.status, r.body)); toast(esc(er?.text || 'Couldn’t save it'), 4200); }
      else { toast('Saved on your blyg'); S.render(); }
      redraw(); return;
    }
    if (t.matches('[data-accept]')) act('accept_mentions', { on: t.checked });
    else if (t.matches('[data-feed]') && screen?.picked) {
      if (t.checked) screen.picked.add(t.dataset.feed); else screen.picked.delete(t.dataset.feed);
      draw();
    }
  });
  // Esc closes the panel before anything else sees it.
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape' || p.hidden) return;
    e.preventDefault(); e.stopImmediatePropagation();
    if (stack.length) goBack(); else closePanel();
  }, true);
  // Keys typed in the panel belong to it, not to the window's shortcuts.
  p.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') e.stopPropagation();
    trapTab(e, $('.wr-box', p)); // --- ut 0.38 --- a modal keeps Tab inside (core.js `trapTab`)
  });
  $('#wr-opml-file').addEventListener('change', async (e) => {
    const f = e.target.files?.[0];
    e.target.value = '';
    if (!f) return;
    const text = await f.text();
    const o = JSON.parse(S.B.wr_opml(text));
    go('opml', { opml: o, text });
  });
  // Phone: the row under the Read tab's search, and the "Showing …" line's ✕.
  $('#p-wrBar')?.addEventListener('click', (e) => { const b = e.target.closest('[data-go]'); if (b) go(b.dataset.go); });
  // One tap from Feed to the Agentic feed, Saved, Background or Raw (the
  // studio's row of sources), instead of ☰ Sources and a sheet.
  $('#p-srcStrip')?.addEventListener('click', (e) => { const b = e.target.closest('[data-src]'); if (b) chooseSource(b.dataset.src); });
  $('#p-wrChip')?.addEventListener('click', (e) => {
    if (e.target.closest('[data-clear]')) { S.B.wr_clear_source(); S.render(); }
    else go('sources');
  });
}
export const panelOpen = () => !panel()?.hidden;
export { isPhone };

// --- web-agentic --- (0.31.1: here rather than in a module of its own, so a
// cold start asks for no more than it did; web_polish_tests.rs) Reading's Agentic feed tab, as studio 0.75 has it:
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
    ${c.subscribe ? `<div class="ag-acts"><button type="button" class="ag-btn" data-ag-sub="${esc(c.subscribe)}" title="Preview it, then follow it (${esc(KEYS.subscribeBlyg)})"><span aria-hidden="true">＋</span> Subscribe…</button></div>` : ''}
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
      ${v.settings ? '<div class="ag-acts"><button type="button" class="ag-btn" data-ag-settings><span aria-hidden="true">✦</span> Agentic feed settings…</button></div>' : ''}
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
  leaveList(host, SOURCE); // the list it replaces keeps its place
  opens.set(host, open);
  if (!host._ag) { host._ag = true; host.addEventListener('click', (e) => agOnClick(e, host)); }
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

function agOnClick(e, host) {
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
const agLoadingP = '<p class="wr-muted">Reading it from the blyg…</p>';

function settingsScreen() {
  const f = J(S.B.ag_settings_form());
  const s = wrScreen();
  if (!f.known) { readSettings(); return agLoadingP; }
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
    ${f.has.prompt ? `<label class="wr-field">${esc(f.promptLabel)} <textarea name="agprompt" rows="4" placeholder="${esc(f.promptPlaceholder)}">${esc(f.prompt)}</textarea></label>
      <p class="wr-muted">${esc(f.promptHint)}</p>` : ''}
    <div class="wr-acts"><button type="button" class="wr-btn pri" data-ag-save ${s.busy ? 'disabled' : ''}>Save</button><button type="button" class="wr-btn" data-wr-close>Cancel</button></div>`;
}

async function saveSettings() {
  const s = wrScreen();
  const form = { driver: s.driver ?? undefined, frequency: s.frequency, hidden: s.hidden };
  const title = $('#wr-body [name="agtitle"]');
  if (title) form.title = title.value;
  const prompt = $('#wr-body [name="agprompt"]'); // --- web reading ---
  if (prompt) form.prompt = prompt.value;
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
