// Burrow on a phone (700px wide or less), after the approved prototype:
// bottom tabs Write · Read · Shelf · Blyg and a ＋ for quick capture; the editor
// with its paged bar riding on the keyboard; the reading stream you swipe
// (right: read; left: quote, reply, hopper) and posts whose sentences you
// can hold. Every rule is Burrow's Rust; this draws and forwards.

import {
  $, $$, S, now, esc, persist, pref, touched, toast, shake, outcome, publishedToast, copyText,
  finishPublish, conflictBanner,
  showPreview, editorBar, runTool, renderPicks, insertPick, renderPost, holdSentences,
  swipeCards, swipePosts, arrive, cardHtml, draw, drawMore, onNearEnd, settle,
  shelfNote, shelfButton, publishState, keepPlace, drawList, placeDepth, orderBarHtml, keptDepth,
} from './core.js';
import { setOffline, resetData, LOADING_HTML } from './desk.js';
import { KEYS } from './keys.js';
// --- web-reading ---
import { phoneChip, opened, wrUse, chooseOrder, toggleOrder, rankEnsure } from './web-reading.js';
// --- end web-reading ---
// --- web-writing ---
import * as Wr from './writing.js';
// --- end web-writing ---
import { drawHub, hubUse } from './hub.js';
import { filterChips, pickFilter } from './parity.js'; // --- web-parity ---
import { agDraw } from './web-reading.js'; // --- web-agentic ---
import { call } from './live.js';

const app = $('#phone'), ta = $('#p-ta'), q = $('#p-q'), pv = $('#p-pv');
let V;
let pview = 'write';     // 'write' | 'edit' | 'read' | 'post' | 'blyg'
let shownId = null;      // the item the editor holds
let previewing = false;
let unreadOnly = false;
let readKey = null;      // the open reading post
let pickMode = 'link';   // the link sheet: 'link' | 'quote'
let savedSel = null;     // the editor's selection while a sheet is up
let sheetBack = null;    // what had focus before a sheet

// ---------------------------------------------------------------- views
const ROOT_OF = { edit: 'write', post: 'read' };
function show(v, { push = true } = {}) {
  const was = pview;
  pview = v;
  app.dataset.view = v;
  for (const n of ['write', 'edit', 'read', 'post', 'blyg']) {
    const el = $('#v-' + n);
    el.classList.remove('off-r', 'off-l');
    if (n === v) { el.removeAttribute('inert'); continue; }
    el.setAttribute('inert', '');
    // The root under an open detail slides left; the rest wait to the right.
    el.classList.add(ROOT_OF[v] === n ? 'off-l' : 'off-r');
  }
  const tab = ROOT_OF[v] ?? v;
  keepPlace(tab);
  $$('.tab').forEach((t) => t.classList.toggle('on', t.dataset.tab === tab));
  // A detail view is a history entry, so the system back gesture closes it.
  if (push && ROOT_OF[v] && !ROOT_OF[was]) { try { history.pushState({ burrow: v }, ''); } catch {} }
  if (!ROOT_OF[v] && ROOT_OF[was] && history.state?.burrow) { try { history.back(); } catch {} }
  render();
}
// The system's own back swipe has already slid the post away: running the
// views' slide as well played the move twice. Browsers that say so set
// `hasUAVisualTransition`; for the rest, a touch that began at a screen edge
// just before is the swipe.
let edgeTouchAt = 0;
document.addEventListener('touchstart', (e) => {
  const x = e.touches[0]?.clientX ?? 50;
  if (x < 30 || x > innerWidth - 30) edgeTouchAt = Date.now();
}, { passive: true, capture: true });
window.addEventListener('popstate', (e) => {
  if (S.layout !== 'phone') return;
  const swiped = e.hasUAVisualTransition || Date.now() - edgeTouchAt < 1500;
  if (swiped) app.classList.add('still');
  if (pview === 'edit') leaveEditor();
  else if (pview === 'post') show('read', { push: false });
  if (swiped) requestAnimationFrame(() => requestAnimationFrame(() => app.classList.remove('still')));
});

// ---------------------------------------------------------------- render
// Only the screen you're on is drawn, and long lists a page at a time
// (more as you scroll): a blyg can hold hundreds of posts and thousands to
// read, and a phone redrawing all of them on every change ran hot.
const PAGE = 40;
let listN = PAGE * 2;    // Write rows drawn
let streamN = PAGE;      // Read cards drawn
let sgrown = 0;          // how much of streamN is keptDepth's: the rank isn't read deeper for it

export function render({ loadEditor = false } = {}) {
  if (!S.B) return;
  V = JSON.parse(S.B.view(now()));
  if (S.layout === 'phone') document.title = pview === 'edit' ? V.title : 'Burrow';

  if (pview === 'write') renderList();

  // The editor.
  const c = V.current;
  if (pview === 'edit' && c) {
    const id = c.id ?? '(new)';
    if (loadEditor || id !== shownId || ta.value !== c.content && (document.activeElement !== ta || S.live)) {
      if (ta.value !== c.content) {
        const [a, b] = [ta.selectionStart, ta.selectionEnd];
        ta.value = c.content;
        if (document.activeElement === ta && id === shownId) ta.setSelectionRange(a, b);
        S.B.tk_given(); // --- web 0.78 --- the text the editor was given
      }
      ta.placeholder = c.status === 'new' ? 'Write something…' : '';
      shownId = id;
    }
    $('#p-kind').textContent = c.kind_label;
    const cnt = $('#p-cnt');
    cnt.textContent = c.counter;
    cnt.className = c.level || '';
    const ban = $('#p-ban');
    ban.textContent = c.banner || c.new_post || '';
    ban.className = 'flex' + (c.banner ? ' over' : '');
    $('#p-shelfBtn').setAttribute('aria-pressed', String(c.shelved));
    const so = $('#p-stubof');
    so.hidden = !c.stub_of; so.textContent = c.stub_of ?? '';
    conflictBanner($('#p-conflict'), c, () => { render({ loadEditor: true }); touched(); });
    // --- web 0.78 --- the TK position warning, and Discard in plain view.
    Wr.tkWarning($('#p-tkwarn'), c);
    $('#p-discard').hidden = !c.discard_offer;
    publishState($('#p-bar'), c);
    if (previewing) schedulePreview();
  }
  $('#p-mode').textContent = V.mode === 'live' ? 'Live' : 'Demo';
  $('#p-mode').title = V.mode_label;
  $('#p-mode').className = 'modebadge ' + V.mode;
  const sy = $('#p-sync');
  sy.className = 'psync ' + V.sync_dot;
  sy.querySelector('span').textContent = V.sync;

  renderStream();
  if (pview === 'blyg') drawHub($('#p-hub'), V);
}

/** Write: the shelf strip, then the posts (shelved first, a line under). */
function renderList() {
  draw($('#p-shelf'), V.shelf.length
    ? V.shelf.map((r) => `<button type="button" class="chip" data-shelf="${esc(r.id)}"><span aria-hidden="true">📚</span> ${esc(r.title)}</button>`).join('')
    : '<span class="empty">Hold a post to save it</span>');
  const query = V.query.trim();
  // --- web-parity --- the filters (hidden with no posts, and while searching).
  const pf = filterChips();
  const pfh = $('#p-pfilter');
  pfh.hidden = !pf.all || !!query;
  draw(pfh, pf.html);
  // --- end web-parity ---
  const rows = V.rows.slice(0, listN);
  draw($('#p-list'), rows.map((r, i) => `<button type="button" role="listitem" class="prow${i === V.shelf_len - 1 && V.rows.length > V.shelf_len ? ' shelved-last' : ''}" data-id="${esc(r.id)}" data-shelved="${r.shelved}">
      <div class="ti">${r.shelved ? '📚 ' : ''}${r.title_html}</div>
      <div class="meta">${esc(r.kind)} <span class="pill${r.pill_pub ? ' pub' : ''}">${esc(r.pill)}</span>${r.dot ? `<span class="dot${r.dot === 'amber' ? ' amber' : ''}" title="${esc(r.dot_tip || 'unpublished edits')}"></span>` : ''}<span>${esc(r.when)}</span></div></button>`).join('')
    + (V.rows.length > rows.length ? `<p class="list-more">${V.rows.length - rows.length} more…</p>` : '')
    + (!V.rows.length && !query && pf.on !== 'all' ? `<p class="list-more">${esc(pf.empty)}</p>` : '') // --- web-parity ---
    + (V.wants_create && query
      ? `<button type="button" class="prow start" data-new="1"><div class="ti">＋ Start “${esc(query)}”</div><div class="meta">${V.rows.length ? 'a new post' : 'no matches · tap to write it'}</div></button>`
      : ''));
}

/** Read: the unread counts always; the cards only on the Read screen (not
    under an open post, so marking it read redraws nothing you can't see). */
/** The list on show (its source, lens, order, query and the unread
    filter): each keeps its own place (core.js `drawList`). */
const listId = () => `${S.B.wr_view_id()}|${$('#p-rq').value}|${unreadOnly}`;
function renderStream() {
  const reading = pview === 'read';
  // A list come back to draws at least as deep as it was left.
  if (reading) streamN = Math.max(streamN, placeDepth(listId()));
  let asked = reading ? streamN : 0;
  let R = JSON.parse(S.B.reading_page(now(), $('#p-rq').value, unreadOnly, asked));
  const u = $('#p-unreadOnly');
  u.textContent = `● ${R.unread} unread`;
  u.setAttribute('aria-pressed', String(unreadOnly));
  u.setAttribute('aria-label', unreadOnly ? `Showing unread only (${R.unread}); show all` : `${R.unread} unread; show only those`);
  $('#p-tabn').textContent = R.unread ? String(R.unread) : '';
  if (!reading) return;
  phoneChip(); // --- web-reading --- what the stream shows --- end web-reading ---
  if (agDraw($('#p-stream'), (k) => openReading(k))) { streamShown = 0; return; } // --- web-agentic ---
  // --- reader order --- the blyg's rank, as deep as shown; a list that
  // moved keeps what it shows until its rank is in (web-reading.js).
  if (!rankEnsure(Math.max(1, streamN - sgrown)) || $('#p-stream')._listId !== listId()) {
    // The same list drawn again keeps every card it showed: what came in
    // above deepens the page (core.js `keptDepth`).
    if ($('#p-stream')._listId === listId()) {
      const was = streamN;
      streamN = keptDepth(new Set(streamKeys()), streamN, (n) => {
        if (n !== asked) { R = JSON.parse(S.B.reading_page(now(), $('#p-rq').value, unreadOnly, n)); asked = n; }
        return R.rows.map((r) => r.key);
      }, R.total - ($('#p-stream')._total ?? R.total));
      sgrown += streamN - was;
    }
    streamShown = R.rows.length;
    drawList($('#p-stream'), orderBarHtml(JSON.parse(S.B.wr_order_control())) + (R.rows.length && !S.readingFill
      ? R.rows.map(cardHtml).join('') + streamMore(R.total - R.rows.length)
      : R.loading || S.readingFill ? LOADING_HTML
      : `<p class="stream-empty">${esc(R.empty || (unreadOnly ? 'All read.' : 'Nothing matches.'))}</p>`), listId());
    $('#p-stream')._total = R.total;
  }
}
const streamMore = (n) => (n > 0 ? `<p class="stream-more">${n} more…</p>` : '');
let streamShown = 0; // Read cards on screen
/** The next page of the stream, below the cards drawn (not all of them
    again). */
function streamNext() {
  const R = JSON.parse(S.B.reading_range(now(), $('#p-rq').value, unreadOnly, streamShown, PAGE));
  if (!R.rows.length || R.total <= streamShown) { streamN += PAGE; sgrown = 0; renderStream(); return; }
  streamShown += R.rows.length;
  streamN = streamShown;
  sgrown = 0;
  drawMore($('#p-stream'), R.rows.map(cardHtml).join('') + streamMore(R.total - streamShown));
}
/** Back to the top of the stream: one page again. */
/** A new query or filter: from its first page (its list keeps its own
    place, core.js `drawList`). */
function streamFromTop() {
  streamN = PAGE;
  sgrown = 0;
}

let pvT;
function schedulePreview() { clearTimeout(pvT); pvT = setTimeout(() => showPreview(pv), 150); }

// ---------------------------------------------------------------- sheets
function sheet(id) {
  $$('.psheet').forEach((s) => s.classList.remove('on'));
  $('#p-scrim').classList.toggle('on', !!id);
  if (id) {
    sheetBack = document.activeElement;
    if (sheetBack === ta) savedSel = [ta.selectionStart, ta.selectionEnd];
    $('#' + id).classList.add('on');
    $$('.pview, .tabs, .fab').forEach((el) => el.setAttribute('aria-hidden', 'true'));
  } else {
    $$('.pview, .tabs, .fab').forEach((el) => el.removeAttribute('aria-hidden'));
  }
}
function closeSheet({ refocus = true } = {}) {
  sheet(null);
  if (refocus && pview === 'edit' && savedSel) {
    ta.focus({ preventScroll: true });
    ta.setSelectionRange(savedSel[0], savedSel[1]);
  } else if (refocus && sheetBack && sheetBack !== document.body && document.contains(sheetBack)) {
    sheetBack.focus?.({ preventScroll: true });
  }
  savedSel = null;
}

// ---------------------------------------------------------------- write
function openEditor({ caretEnd = true } = {}) {
  previewing = false; app.classList.remove('previewing'); pv.hidden = true;
  $('#p-prevBtn').setAttribute('aria-pressed', 'false');
  show('edit');
  render({ loadEditor: true });
  if (caretEnd) {
    ta.focus({ preventScroll: true });
    ta.setSelectionRange(ta.value.length, ta.value.length);
  }
}
function leaveEditor() {
  ta.blur();
  if (q.value) { q.value = ''; S.B.set_query(''); }
  show('write', { push: false });
}
function startFromQuery() {
  const title = V.query.trim();
  S.B.create_draft(title, now());
  q.value = '';
  openEditor(); touched();
}
function askPublish() {
  const o = outcome(S.B.publish_check(), $('.edstat'));
  if (o.action !== 'sheet') return;
  $('#p-pubH').textContent = `Publish “${o.title}” as v${o.next_version}`;
  $('#p-pubNote').value = '';
  sheet('sh-pub');
  Wr.publishSheet($('#sh-pub'), $('#p-pubNote')); // --- web-writing ---
}
function doPublish() {
  const note = $('#p-pubNote').value;
  closeSheet({ refocus: false });
  S.B.sync_phase('syncing'); render();
  $('#p-sync span').textContent = 'publishing…';
  setTimeout(async () => {
    const r = await finishPublish(Wr.withNote(JSON.parse(S.B.publish(note, now())), note)); // --- web-writing ---
    if (r.action === 'published') {
      await persist();
      S.B.sync_phase('synced');
      render({ loadEditor: true });
      publishedToast(r);
    } else outcome(r);
  }, S.live ? 0 : 450);
}
function openPicker(quote) {
  pickMode = quote ? 'quote' : 'link';
  $('#p-linkH').textContent = quote ? 'Quote a post' : 'Link a post';
  $('#p-linkQ').value = '';
  renderPicks($('#p-linkList'), '');
  sheet('sh-link');
}
function togglePreview() {
  previewing = !previewing;
  app.classList.toggle('previewing', previewing);
  pv.hidden = !previewing;
  pv._shown = null;
  if (previewing) { ta.blur(); showPreview(pv); }
  $('#p-prevBtn').setAttribute('aria-pressed', String(previewing));
  render();
}
function barTool(name) {
  if (Wr.W.barTool(name)) return; // --- web-writing ---
  if (name === 'link') openPicker(false);
  else if (name === 'quote') openPicker(true);
  else if (name === 'kind') { const o = outcome(S.B.toggle_kind(now()), $('.edstat')); if (o.action === 'toast') touched(); }
  else if (name === 'shelf') toggleShelf();
  else if (name === 'preview') togglePreview();
  else if (name === 'publish') askPublish();
}
function toggleShelf() {
  const o = outcome(S.B.toggle_shelf());
  if (/Saved/.test(o.message || '')) touched();
}

// ---------------------------------------------------------------- shelf
function renderShelfSheet() {
  const rows = V.shelf;
  $('#p-shelfNote').textContent = shelfNote(); // --- shelf sync ---
  $('#p-shelfNote').hidden = !shelfNote();
  $('#p-shelfSheet').innerHTML = rows.length
    ? rows.map((r, i) => `<div class="shrow"><span class="n">${i + 1}</span>
        <button type="button" class="opt2" data-shelf="${esc(r.id)}">${esc(r.title)}<small>${esc(r.kind)} · ${esc(r.pill)} · ${esc(r.when)}</small></button>
        <button type="button" class="ic" data-up="${esc(r.id)}" data-i="${i}" aria-label="Move up" ${i ? '' : 'disabled'}>▲</button>
        <button type="button" class="ic" data-down="${esc(r.id)}" data-i="${i}" aria-label="Move down" ${i < rows.length - 1 ? '' : 'disabled'}>▼</button>
        <button type="button" class="ic" data-off="${esc(r.id)}" aria-label="Remove from Saved">✕</button></div>`).join('')
    : '<p class="muted">None of your own posts are saved. Hold a post in Write, or tap 📚 Save in the editor. Others\u2019 posts you save are in Read, under Saved.</p>';
}
function openShelved(id) {
  closeSheet({ refocus: false });
  S.B.open_from_shelf(id);
  q.value = '';
  openEditor();
}

// ---------------------------------------------------------------- read
/** The stream's order when a post was opened from it, so ‹ › and a swipe
    walk the same list even as reading one drops it from "unread only". */
let readOrder = [];
function streamKeys() { return [...document.querySelectorAll('#p-stream .card')].map((c) => c.dataset.key); }
/** The next (1) or previous (-1) post: more of the stream is read when that
    runs past what's drawn. */
function stepPost(d) {
  if (!readOrder.includes(readKey)) readOrder = streamKeys();
  const i = readOrder.indexOf(readKey) + d;
  if (i >= readOrder.length) {
    const R = JSON.parse(S.B.reading_page(now(), $('#p-rq').value, unreadOnly, readOrder.length + PAGE));
    for (const r of R.rows) if (!readOrder.includes(r.key)) readOrder.push(r.key);
  }
  const k = readOrder[i];
  if (i < 0 || !k) { toast(d > 0 ? 'That’s the last one' : 'That’s the first one'); return; }
  openReading(k, { keepOrder: true });
  arrive($('#p-postBody'), d);
}
function stepButtons() {
  const i = readOrder.indexOf(readKey);
  $('#p-prevPost').disabled = i <= 0;
  $('#p-nextPost').disabled = i < 0;
}
function openReading(key, { keepOrder = false } = {}) {
  const p = JSON.parse(S.B.open_reading(key, now()));
  if (!p) return;
  if (!keepOrder) readOrder = streamKeys();
  readKey = key;
  stepButtons();
  renderPost($('#p-postBody'), p);
  // Your own posts are never unread: no ● Unread for them.
  $('#v-post [data-pa="unread"]').hidden = !!p.own;
  shelfButton($('#p-shelfRA'), key); // --- shelf sync ---
  opened(key, $('#p-postBody')); // --- web-reading --- thumbs, links to Peek --- end web-reading ---
  $('#v-post .pscroll').scrollTop = 0;
  persist();
  show('post');
}
async function reply(key, passage = '') {
  // --- web 0.80 --- a selected passage: the blyg makes the stub.
  if (passage.trim()) {
    const { stubOnBlyg, stubSaid } = await import('./stub.js');
    const b = await stubOnBlyg(key, passage, { B: S.B, call, note: (t) => toast(esc(t), 6000) });
    if (b.signIn) { S.live?.signIn(); return; }
    if (b.error) { toast(esc(b.error), 4800); return; }
    if (b.id) {
      q.value = '';
      openEditor();
      touched(); persist({ quiet: true });
      const said = stubSaid(b);
      if (said) toast(esc(said));
      return;
    }
  }
  const o = JSON.parse(S.B.reply_to(key, passage, now()));
  if (o.action !== 'create') return;
  q.value = '';
  openEditor();
  touched();
  toast(passage ? 'A stub replying to that passage' : 'A stub replying to this post');
}
function quote(key, passage = '') {
  const o = JSON.parse(S.B.quote_new(key, passage, now()));
  if (o.action !== 'create') return;
  q.value = '';
  openEditor({ caretEnd: false });
  ta.focus({ preventScroll: true }); ta.setSelectionRange(0, 0);
  touched();
  toast(passage ? 'A new thread quoting that passage' : 'A new thread quoting it');
}
function hopperSheet(key) {
  readKey = key;
  const hs = JSON.parse(S.B.hoppers(key));
  $('#p-hopList').innerHTML = hs.length
    ? hs.map((h) => `<button type="button" class="opt2${h.on ? ' on' : ''}" data-hop="${esc(h.id)}" aria-pressed="${h.on}">${h.on ? '✓ ' : ''}${esc(h.name)}</button>`).join('')
    : '<p class="muted">No hoppers yet.</p>';
  sheet('sh-hop');
}
function textSize(d) {
  const cur = parseFloat(pref.get('rsize')) || 1.2;
  const next = Math.max(0.9, Math.min(2, Math.round((cur + d) * 100) / 100));
  app.style.setProperty('--rsize', `${next}rem`);
  pref.set('rsize', String(next));
}

// ---------------------------------------------------------------- the keyboard
// iOS Safari and Android Chrome shrink the visual viewport, not the
// layout one, when the keyboard opens. Pin the app to the visual viewport
// so the editor bar rides on the keyboard, and drop the tabs while typing.
function trackViewport() {
  const vv = window.visualViewport;
  const set = () => {
    const h = vv ? vv.height : window.innerHeight;
    const top = vv ? vv.offsetTop : 0;
    app.style.setProperty('--vv-h', `${h}px`);
    app.style.setProperty('--vv-top', `${top}px`);
    const typing = document.activeElement?.matches?.('#phone textarea, #phone input');
    app.classList.toggle('kb', !!typing && window.innerHeight - h > 120);
  };
  vv?.addEventListener('resize', set);
  vv?.addEventListener('scroll', set);
  window.addEventListener('resize', set);
  document.addEventListener('focusin', () => setTimeout(set, 50));
  document.addEventListener('focusout', () => setTimeout(set, 50));
  set();
}

// ---------------------------------------------------------------- events
export function initPhone() {
  trackViewport();
  wrUse('phone', { openReading }); // --- web-reading --- --- end web-reading ---
  // The app never scrolls as a whole: focusing a field in a sheet or view
  // that is still sliding in would otherwise scroll it out of place.
  for (const el of [app, ...$$('.pview', app)]) el.addEventListener('scroll', () => { el.scrollTop = 0; el.scrollLeft = 0; });
  const rs = parseFloat(pref.get('rsize'));
  if (rs) app.style.setProperty('--rsize', `${rs}rem`);

  // tabs, ＋
  $('#p-tabs').addEventListener('click', (e) => {
    const t = e.target.closest('.tab'); if (!t) return;
    if (t.dataset.tab === 'shelf') { renderShelfSheet(); sheet('sh-shelf'); return; }
    if (t.dataset.tab === 'read') streamFromTop();
    show(t.dataset.tab);
  });
  $('#p-fab').addEventListener('click', () => {
    $('#p-capTa').value = ''; capCount();
    sheet('sh-cap');
    $('#p-capTa').focus({ preventScroll: true });
  });
  $('#p-scrim').addEventListener('click', () => closeSheet());
  document.addEventListener('keydown', (e) => {
    if (S.layout !== 'phone') return;
    if (e.key === 'Escape' && $('.psheet.on')) { e.preventDefault(); closeSheet(); }
    // --- reader order --- a phone with a keyboard: as on the desk.
    else if (e.ctrlKey && e.shiftKey && !e.altKey && !e.metaKey && e.code === 'KeyO' /* KEYS.order */ && pview === 'read' && toggleOrder()) e.preventDefault();
  });

  // write
  q.addEventListener('input', () => { S.B.set_query(q.value); listN = PAGE * 2; render(); });
  onNearEnd($('#p-writeScroll'), () => { if (pview === 'write' && V.rows.length > listN) { listN += PAGE * 2; renderList(); } });
  q.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    const o = JSON.parse(S.B.enter(now()));
    q.blur();
    if (o.action === 'create') { q.value = ''; openEditor(); touched(); toast('New draft created'); }
    else if (o.action === 'open') openEditor();
  });
  // --- web-parity --- the Posts filters.
  $('#p-pfilter').addEventListener('click', (e) => {
    const b = e.target.closest('[data-pf]');
    if (b) { pickFilter(b.dataset.pf, false); render(); }
  });
  // --- end web-parity ---
  let hold = null;
  const list = $('#p-list');
  list.addEventListener('pointerdown', (e) => {
    const r = e.target.closest('.prow[data-id]'); if (!r) return;
    const at = { x: e.clientX, y: e.clientY };
    clearTimeout(hold?.t);
    hold = { r, at, fired: false, t: setTimeout(() => {
      hold.fired = true;
      const on = r.dataset.shelved !== 'true';
      const o = outcome(S.B.set_on_shelf(r.dataset.id, on));
      if (o.action === 'nothing') { toast(on ? 'Saved 📚' : 'Removed from Saved'); navigator.vibrate?.(10); touched(); }
    }, 550) };
  });
  list.addEventListener('pointermove', (e) => { if (hold && Math.hypot(e.clientX - hold.at.x, e.clientY - hold.at.y) > 8) clearTimeout(hold.t); });
  ['pointerup', 'pointercancel'].forEach((ev) => list.addEventListener(ev, () => clearTimeout(hold?.t)));
  list.addEventListener('contextmenu', (e) => { if (e.target.closest('.prow')) e.preventDefault(); });
  list.addEventListener('click', (e) => {
    if (hold?.fired) { hold = null; return; }
    if (e.target.closest('[data-new]')) { startFromQuery(); return; }
    const r = e.target.closest('.prow[data-id]'); if (!r) return;
    S.B.open(r.dataset.id); q.value = ''; openEditor();
  });
  $('#p-shelf').addEventListener('click', (e) => { const c = e.target.closest('[data-shelf]'); if (c) openShelved(c.dataset.shelf); });

  // editor
  $('#p-back').addEventListener('click', () => leaveEditor());
  ta.addEventListener('input', () => { if (S.B.edit(ta.value, now())) touched(); else render(); });
  $('#p-kind').addEventListener('click', () => barTool('kind'));
  $('#p-shelfBtn').addEventListener('click', toggleShelf);
  $('#p-prevBtn').addEventListener('click', togglePreview);
  editorBar($('#p-bar'), (tool) => runTool(tool, ta, barTool));
  // --- web-writing ---
  Wr.attachEditor(ta);
  Wr.setWritingHooks('phone', { openEditor: () => openEditor(), afterDelete: () => leaveEditor() });
  $('#p-wmenu').addEventListener('click', () => Wr.openPostMenu());
  $('#p-discard').addEventListener('click', () => Wr.askDiscard()); // --- web 0.78 ---
  Wr.mountFormat($('#p-fmt'), ta); // --- web 0.78 --- the Aa row
  $('#p-wfork').addEventListener('click', () => Wr.askFork(readKey));
  // --- end web-writing ---
  hubUse('phone', {
    shelf: () => { renderShelfSheet(); sheet('sh-shelf'); },
    offline: () => setOffline(!S.B.is_offline()),
    reset: async () => { readKey = null; await resetData(); show('write'); },
  });

  // the link/quote sheet
  $('#p-linkQ').addEventListener('input', () => renderPicks($('#p-linkList'), $('#p-linkQ').value));
  $('#p-linkList').addEventListener('click', (e) => {
    const b = e.target.closest('[data-pick]'); if (!b) return;
    closeSheet();
    if (insertPick(ta, b.dataset.pick, b.dataset.label, pickMode === 'quote')) {
      toast(pickMode === 'quote' ? 'Quoted · it shows in the preview' : 'Linked · they can see the thread now');
    }
  });

  // publish
  $('#p-pubCancel').addEventListener('click', () => closeSheet());
  $('#p-pubGo').addEventListener('click', doPublish);

  // capture
  const capTa = $('#p-capTa');
  function capCount() {
    const c = JSON.parse(S.B.constructor.capture_counter(capTa.value));
    const el = $('#p-capCnt'); el.textContent = c.label; el.className = c.level || '';
  }
  capTa.addEventListener('input', capCount);
  const capture = async (publish) => {
    const text = capTa.value;
    let o = JSON.parse(S.B.capture(text, publish, now()));
    if (o.action === 'toast' && /Nothing/.test(o.message)) { shake($('#sh-cap')); toast(esc(o.message)); return; }
    capTa.blur();
    closeSheet({ refocus: false });
    if (o.action === 'remote_publish') { render(); o = await finishPublish(o); }
    if (o.action === 'published') {
      publishedToast(o);
      persist();
    } else {
      outcome(o);
      touched();
    }
    show('write');
    $('#p-writeScroll').scrollTop = 0;
  };
  $('#p-capKeep').addEventListener('click', () => capture(false));
  $('#p-capPub').addEventListener('click', () => capture(true));

  // shelf sheet
  $('#p-shelfSheet').addEventListener('click', (e) => {
    const b = e.target.closest('button'); if (!b) return;
    if (b.dataset.shelf) { openShelved(b.dataset.shelf); return; }
    if (b.dataset.up) S.B.move_on_shelf(b.dataset.up, +b.dataset.i - 1);
    else if (b.dataset.down) S.B.move_on_shelf(b.dataset.down, +b.dataset.i + 1);
    else if (b.dataset.off) { outcome(S.B.set_on_shelf(b.dataset.off, false)); toast('Removed from Saved'); }
    touched();
    renderShelfSheet();
  });

  // read
  $('#p-rq').addEventListener('input', () => { streamFromTop(); renderStream(); });
  $('#p-unreadOnly').addEventListener('click', () => { unreadOnly = !unreadOnly; streamFromTop(); renderStream(); });
  onNearEnd($('#p-stream'), () => {
    if (pview !== 'read' || !$('#p-stream .stream-more')) return;
    streamNext();
  });
  swipeCards($('#p-stream'), {
    onRight: (key, c) => { outcome(S.B.set_read(key, true)); persist(); renderStream(); settle(c); },
    onTap: (key) => openReading(key),
  });
  $('#p-stream').addEventListener('click', (e) => {
    const o = e.target.closest('.orderbar [data-order]'); // --- reader order ---
    if (o) { chooseOrder(o.dataset.order); return; }
    const b = e.target.closest('.acts [data-act]'); if (!b) return;
    const key = b.dataset.key;
    if (b.dataset.act === 'quote') quote(key);
    else if (b.dataset.act === 'reply') reply(key);
    else hopperSheet(key);
  });
  $('#p-back2').addEventListener('click', () => show('read'));
  $('#p-prevPost').addEventListener('click', () => stepPost(-1));
  $('#p-nextPost').addEventListener('click', () => stepPost(1));
  swipePosts($('#v-post .pscroll'), stepPost);
  // The post's action row, by name: what swiping a card and holding a
  // sentence also offer.
  // "⋯ More" shows a second row: the less common keepers (hopper, shelf,
  // link), as the desktop app keeps them in a menu.
  $('#p-moreBtn').addEventListener('click', () => {
    const more = $('#p-pmore');
    more.hidden = !more.hidden;
    $('#p-moreBtn').setAttribute('aria-expanded', String(!more.hidden));
  });
  const postAction = (e) => {
    const b = e.target.closest('[data-pa]'); if (!b || !readKey) return;
    const a = b.dataset.pa;
    if (a === 'quote') quote(readKey);
    else if (a === 'reply') { const passage = picked || selectedPassage(); picked = ''; reply(readKey, passage); }
    else if (a === 'hopper') hopperSheet(readKey);
    else if (a === 'shelf') { outcome(S.B.toggle_reading_shelf(readKey)); shelfButton($('#p-shelfRA'), readKey); persist(); } // --- shelf sync ---
    else if (a === 'link') copyText(S.B.link_markup(readKey)).then((ok) => toast(ok ? 'Copied [[id]] · paste it into a post' : 'Couldn’t reach the clipboard'));
    else if (a === 'unread') { outcome(S.B.set_read(readKey, false)); persist(); renderStream(); }
  };
  // --- web 0.80 --- Reply with text selected in the post quotes just that
  // passage, as on the desk: read the selection before the press clears it
  // (the 0.34.0 web pass, I3).
  let picked = '';
  const selectedPassage = () => {
    const sel = window.getSelection?.();
    if (!sel || sel.isCollapsed || !sel.rangeCount) return '';
    return $('#p-postBody').contains(sel.getRangeAt(0).commonAncestorContainer) ? String(sel).trim() : '';
  };
  $('#p-pacts').addEventListener('pointerdown', (e) => { if (e.target.closest('[data-pa="reply"]')) picked = selectedPassage(); });
  $('#p-pacts').addEventListener('click', postAction);
  $('#p-pmore').addEventListener('click', postAction);
  $('#p-smaller').addEventListener('click', () => textSize(-0.1));
  $('#p-bigger').addEventListener('click', () => textSize(0.1));
  $('#p-postBody').addEventListener('click', (e) => { const g = e.target.closest('[data-goto]'); if (g) openReading(g.dataset.goto); });
  holdSentences($('#p-postBody'), $('#p-pmenu'), (a, text) => {
    if (a === 'reply') reply(readKey, text);
    else if (a === 'quote') quote(readKey, text);
    else copyText(S.B.link_markup(readKey)).then((ok) => toast(ok ? 'Copied [[id]] · paste it into a post' : 'Couldn’t reach the clipboard'));
  });
  $('#p-hopList').addEventListener('click', (e) => {
    const b = e.target.closest('[data-hop]'); if (!b) return;
    outcome(S.B.toggle_hopper(readKey, b.dataset.hop));
    closeSheet({ refocus: false });
    persist(); renderStream();
  });

  app.dataset.view = 'write';
}

/** `place`: the view a reload comes back to (core.js `placeOnStart`). */
export function showPhone(place) {
  const v = { reading: 'read', posts: 'write' }[place] ?? place;
  if (['read', 'blyg'].includes(v) && pview !== v) show(v, { push: false });
  render({ loadEditor: true });
  $('#p-loading').classList.add('gone');
}
