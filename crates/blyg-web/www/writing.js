// --- web-writing --- The writing and blyg side of Studio, for both
// layouts: images (file picker, paste, drop; the photo picker on a phone)
// with alt text, and video clips (src/web_clips.rs); your post's versions (history, view, word diff, restore,
// pin), withdraw, forking a pinned version; TK generation on the blyg; the
// publish sheet's drafted note and change kind; the blyg's settings; and
// the `@` list with your contacts.
//
// Every rule is Burrow's Rust (src/writing.rs, `w_*`): it says what to ask
// the blyg and what the answer means. This draws, and fetches through
// live.js `call()` (same-origin /api/ only). Nothing here runs while you
// type, except the `@` list once you type an `@`.

import { Pager, format_edit } from './pkg/blyg_web.js';
import { $, $$, S, now, esc, persist, touched, toast, outcome, insertText, nonce, isPhone, MD, trapTab } from './core.js';
import { call, SITE } from './live.js';

const W = {};
S.writing = W;
/** Set by each layout (`phone`, `desk`): `openEditor()` opens the editor
    on the selected post; `afterDelete()` tidies up after a delete. */
const hooks = {};
export function setWritingHooks(layout, h) { hooks[layout] = h; }
const hook = (name) => hooks[S.layout]?.[name]?.();

const live = () => !!S.live;
const J = (s) => (typeof s === 'string' ? JSON.parse(s) : s);
const errText = (o) => o?.error?.text || o?.error?.message || o?.why || '';
/** The editor on screen: the phone's or the desk's. */
const editor = () => (isPhone() ? $('#p-ta') : $('#ed'));
const currentId = () => J(S.B.view(now())).current?.id ?? null;

/** A whole cursor-paged list, as live.js reads its own. */
async function readList(path) {
  const p = new Pager(path, '', 100);
  try {
    for (let next = p.next_path(); next !== undefined; next = p.next_path()) {
      const r = await call('GET', next);
      const err = J(p.feed(r.status, r.body, r.retryAfter));
      if (err) return { error: err };
    }
    return { json: p.items() };
  } finally { p.free(); }
}

/** Send what waits first, so the blyg has your words and their revision. */
async function flushed() { if (live()) await S.live.flush(); }

/** A command on item `id` (pin, withdraw, generate): send it, then read the
    item again, as publish does. `ok(body)` says what happened. */
async function command(id, req, ok) {
  const r = await call(req.method, req.path, req.body);
  const a = J(S.B.live_command_answer(id, r.status, r.body));
  if (a.conflict) {
    const g = await call('GET', a.fetch);
    S.B.live_conflict(id, g.status, g.body);
    await persist({ quiet: true });
    S.render({ loadEditor: true });
    toast('Changed elsewhere since you opened it. Choose which copy to keep, then try again.', 4200);
    return false;
  }
  if (a.error) { toast(esc(a.error.text), 4200); return false; }
  const g = await call('GET', a.fetch);
  const res = J(S.B.live_apply_item(id, g.status, g.body, ''));
  await persist({ quiet: true });
  S.render({ loadEditor: true });
  if (res.error) { toast(esc(res.error.text), 4200); return false; }
  toast(esc(ok(r.body)), 3600);
  S.live?.changedHere(); // what else it moved, now
  return true;
}

// ---------------------------------------------------------------- the sheet
// One sheet for everything here: a bottom sheet on a phone, a panel over
// the window on a desk.
let back = null, savedSel = null, onClose = null, onAsk = null;
function sheetEls() {
  let s = $('#w-sheet');
  if (!s) {
    document.body.insertAdjacentHTML('beforeend', `<div class="w-scrim" id="w-scrim" hidden></div>
      <div class="w-sheet" id="w-sheet" role="dialog" aria-modal="true" hidden></div>`);
    s = $('#w-sheet');
    $('#w-scrim').addEventListener('click', () => tryClose());
    s.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); tryClose(); }
      else trapTab(e, s); // a modal keeps Tab inside (core.js `trapTab`)
    });
  }
  return s;
}
/** A scrim tap or Esc: the sheet's `ask` (a sheet with unsaved edits)
    may hold it open and ask first; else it closes. */
function tryClose() {
  if (onAsk && onAsk()) return;
  closeSheet();
}
/** `focus`: a selector for what takes the focus (else `[autofocus]`, else
    the first field or button); `ask`: true when closing would lose
    something, so a scrim tap or Esc asks first. */
export function openSheet(html, { label = '', close, focus, ask } = {}) {
  const s = sheetEls();
  if (s.hidden) {
    back = document.activeElement;
    const ta = editor();
    savedSel = back === ta ? [ta.selectionStart, ta.selectionEnd] : null;
  }
  onClose = close || null;
  onAsk = ask || null;
  s.innerHTML = `<div class="w-grab"></div>${html}`;
  s.setAttribute('aria-label', label);
  s.hidden = false; $('#w-scrim').hidden = false;
  document.documentElement.classList.add('w-open');
  const f = (focus && s.querySelector(focus)) || s.querySelector('[autofocus]') || s.querySelector('input, textarea, button');
  setTimeout(() => f?.focus({ preventScroll: true }), 60);
  return s;
}
export function closeSheet({ refocus = true } = {}) {
  const s = $('#w-sheet');
  if (!s || s.hidden) return;
  s.hidden = true; $('#w-scrim').hidden = true;
  s.innerHTML = '';
  document.documentElement.classList.remove('w-open');
  onAsk = null;
  const c = onClose; onClose = null; c?.();
  if (!refocus) return;
  const ta = editor();
  if (savedSel && back === ta) { ta.focus({ preventScroll: true }); ta.setSelectionRange(savedSel[0], savedSel[1]); }
  else if (back && back !== document.body && document.contains(back)) back.focus?.({ preventScroll: true });
}
W.isOpen = () => !!$('#w-sheet') && !$('#w-sheet').hidden;
/** --- web 0.80 --- Open your post `id` (a local id) in the editor. */
W.openOwn = (id) => { S.B.open_from_shelf(id); hook('openEditor'); };

// ---------------------------------------------------------------- the ⋯ menu
export function openPostMenu() {
  const m = J(S.B.w_post_menu());
  if (!m.items.length) { toast('Open a post first'); return; }
  const s = openSheet(`<h4>This post</h4><div class="w-list">${m.items.map((i) =>
    `<button type="button" class="w-opt" data-act="${esc(i.act)}" ${i.on ? '' : 'disabled'}>${i.icon ? `<span class="w-ico" aria-hidden="true">${esc(i.icon)}</span>` : ''}${esc(i.label)}<small>${esc(i.sub)}</small></button>`).join('')}</div>`, { label: 'This post' });
  s.onclick = (e) => {
    const b = e.target.closest('[data-act]'); if (!b || b.disabled) return;
    const act = b.dataset.act;
    closeSheet({ refocus: act === 'image' });
    if (act === 'image') pickImage();
    else if (act === 'tk') openTk();
    else if (act === 'history') openHistory();
    else if (act === 'withdraw') askWithdraw();
    else if (act === 'copies') openCopies(); // --- syndication ---
    else if (act === 'discard') askDiscard();
    else if (act === 'delete') askDelete();
  };
}

/** Editor-bar tools that are this module's. True when handled. */
W.barTool = (name) => {
  if (name === 'upload') { pickImage(); return true; }
  if (name === 'gen') { openTk(); return true; }
  if (name === 'more') { openPostMenu(); return true; }
  return false;
};

// ---------------------------------------------------------------- images
let fileInput = null;
export function pickImage() {
  if (!currentId() && !editor().value) { toast('Write something first, then attach an image or video'); return; }
  const plan = J(S.B.w_image_plan('image/png', 1));
  if (plan.plan === 'refuse') {
    if (!live()) { insertText(editor(), '![description](https://)', 2, 13); toast(esc(plan.why), 4200); return; }
    toast(esc(plan.why), 4200); return;
  }
  if (!fileInput) {
    // --- video clips --- the studio's "attach image or video".
    fileInput = Object.assign(document.createElement('input'), { type: 'file', accept: S.B.w_upload_accept(), hidden: true });
    document.body.append(fileInput);
    fileInput.addEventListener('change', () => { const f = fileInput.files?.[0]; fileInput.value = ''; if (f) attach(f); });
  }
  const ta = editor();
  savedSel = [ta.selectionStart, ta.selectionEnd];
  back = ta;
  fileInput.click();
}

/** --- video clips --- An image or a clip pasted into the editor. A paste
    answers only for those, as the studio's does: any other file on the
    clipboard is left to the textarea. A drop takes its first file, which
    goes up or is named with the reason it can't. */
function mediaFrom(dt) {
  return [...(dt?.files || [])].find((f) => /^(image|video)\//.test(f.type) || (!f.type && /\.mov$/i.test(f.name)));
}

/** A picked, pasted or dropped file: an image asks for its alt text; anything
    else is checked as a clip. */
function attach(file) {
  if ((file.type || '').startsWith('image/')) askAlt(file);
  else attachClip(file);
}

/** Where the caret is in the editor, or its end when it isn't there. */
function caretSel() {
  const ta = editor();
  return document.activeElement === ta || back === ta ? [ta.selectionStart, ta.selectionEnd] : [ta.value.length, ta.value.length];
}

/** An upload's placeholder, on its own paragraph at `sel`, as typing would.
    The open post's id, or null. */
function placeUpload(sel, placeholder) {
  const ta = editor();
  ta.focus({ preventScroll: true });
  ta.setSelectionRange(sel[0], sel[1]);
  const v = ta.value, at = sel[0];
  const pre = at === 0 ? '' : v.slice(0, at).endsWith('\n\n') ? '' : v.slice(0, at).endsWith('\n') ? '\n' : '\n\n';
  const post = v.slice(sel[1]).startsWith('\n\n') ? '' : v.slice(sel[1]).startsWith('\n') ? '\n' : '\n\n';
  insertText(ta, pre + placeholder + post);
  return currentId();
}

/** `w_upload_answer`'s reading `a` of an upload for placeholder `n` of post
    `id`: the Markdown in its place, true; or its place emptied (and the
    upload removed when its place was gone), false. */
function landed(id, n, a, what) {
  if (a.error) {
    finish(id, n, '');
    toast(`Upload failed: ${esc(a.error.text)}`, 4800);
    return false;
  }
  if (!finish(id, n, a.md)) {
    // The placeholder went before the upload landed: nothing refers to it.
    const d = J(S.B.w_media_delete(a.id));
    call(d.req.method, d.req.path, d.req.body);
    toast(`The ${what}’s place was gone, so it was removed again`);
    return false;
  }
  return true;
}

/** --- video clips --- A clip, checked first (`w_clip_plan`: its type by its
    bytes, clips on, the blyg's size limit), then sent as it is with a poster
    picked as the studio picks one (www/clip-poster.js), when it fits. */
async function attachClip(file) {
  const sel = caretSel();
  let head = new Uint8Array(0);
  try { head = new Uint8Array(await file.slice(0, 64).arrayBuffer()); } catch { /* unreadable: the sniff refuses it */ }
  let plan = J(S.B.w_clip_plan(file.type || '', file.name || '', file.size, head));
  if (plan.plan === 'whole') {
    // QuickTime (an iPhone's .mov): its codec is in its boxes, often at
    // the end, so it's read whole; H.264 goes up as .mp4.
    let all = new Uint8Array(0);
    try { all = new Uint8Array(await file.arrayBuffer()); } catch { /* unreadable: refused */ }
    plan = J(S.B.w_clip_quicktime(file.name || '', all));
  }
  if (plan.plan === 'refuse') { toast(esc(plan.why), 6000); return; }
  const begin = J(S.B.w_upload_begin());
  const id = placeUpload(sel, begin.placeholder);
  if (!id) { toast('Couldn’t place the clip'); return; }
  toast('Uploading the clip…', 8000);
  let poster = null;
  try {
    const m = await import('./clip-poster.js');
    const still = await m.pickPoster(file);
    if (still && S.B.w_clip_poster_ok(file.size, new Uint8Array(await still.arrayBuffer()))) poster = still;
  } catch { /* no poster: it plays from its first frame */ }
  await flushed();
  const fd = new FormData();
  fd.append('file', new File([file], `clip.${plan.ext}`, { type: plan.mime }));
  if (poster) fd.append('poster', poster, 'poster.jpg');
  fd.append('inline', 'true');
  const r = await call('POST', '/api/media', fd);
  if (!landed(id, begin.n, J(S.B.w_upload_answer(r.status, r.body, '', '')), 'clip')) return;
  const mb = (file.size / 1024 / 1024).toFixed(1).replace(/\.0$/, '');
  toast(`Clip added (${mb} MB${poster ? ', with a poster' : ''})`);
}

function askAlt(file) {
  const plan = J(S.B.w_image_plan(file.type || 'application/octet-stream', file.size));
  if (plan.plan === 'refuse') { toast(esc(plan.why), 4200); return; }
  const ta = editor();
  const sel = caretSel();
  const url = URL.createObjectURL(file);
  const s = openSheet(`<h4>Add an image</h4>
    <div class="w-img"><img src="${url}" alt=""><small>${esc(file.name || 'pasted image')} · ${Math.round(file.size / 1024)} KB${plan.plan === 'reencode' ? ' · resized to fit the blyg’s 5 MB' : ''}</small></div>
    <label class="w-lbl" for="w-alt">Alt text: what's in it, for someone who can't see it</label>
    <textarea id="w-alt" class="w-ta short" placeholder="A loaf of bread cooling on a window sill" autofocus></textarea>
    <div class="w-row"><span class="w-flex"></span><button type="button" data-x="cancel">Cancel</button><button type="button" class="pri" data-x="go">Upload</button></div>`,
  { label: 'Add an image', close: () => URL.revokeObjectURL(url) });
  savedSel = sel; back = ta;
  const go = () => { const alt = $('#w-alt').value.trim(); closeSheet(); upload(file, alt, plan.plan === 'reencode', sel); };
  s.onclick = (e) => { const b = e.target.closest('[data-x]'); if (!b) return; if (b.dataset.x === 'go') go(); else closeSheet(); };
  $('#w-alt').addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); go(); } });
}

async function upload(file, alt, reencode, sel) {
  const begin = J(S.B.w_upload_begin());
  const id = placeUpload(sel, begin.placeholder);
  if (!id) { toast('Couldn’t place the image'); return; }
  toast('Uploading the image…', 8000);
  let blob = file, thumb = '';
  try {
    // --- web 0.78 --- JPEG, PNG and WebP made smaller as studio 0.78 does
    // (www/image-shrink.js); anything else the blyg doesn't take goes as JPEG.
    const sized = await shrunk(file);
    if (sized !== file) blob = sized;
    else if (reencode) blob = await shrink(file, 2560, 5 * 1024 * 1024);
    thumb = await shrink(file, 720, 300_000, true);
  } catch {
    if (reencode) { finish(id, begin.n, ''); toast('That image couldn’t be read here. Try a JPEG or PNG.', 4200); return; }
  }
  await flushed();
  const fd = new FormData();
  const ext = (blob.type.split('/')[1] || 'png').replace('jpeg', 'jpg').replace('svg+xml', 'svg');
  fd.append('file', blob, `image.${ext}`);
  if (alt) fd.append('alt', alt);
  fd.append('inline', 'true');
  const r = await call('POST', '/api/media', fd);
  if (!landed(id, begin.n, J(S.B.w_upload_answer(r.status, r.body, alt, thumb)), 'image')) return;
  toast(`Image added (${Math.round(blob.size / 1024)} KB)`);
}

/** Put `md` where placeholder `n` is (empty: take it out). */
function finish(id, n, md) {
  const ta = editor();
  if (currentId() === id) {
    const at = J(S.B.w_placeholder_at(ta.value, n));
    if (!at) return false;
    const [a, b] = [ta.selectionStart, ta.selectionEnd];
    let to = at.to;
    if (!md && ta.value.slice(to, to + 2) === '\n\n') to += 2;
    ta.setSelectionRange(at.from, to);
    insertText(ta, md);
    const delta = md.length - (to - at.from);
    const fix = (p) => (p >= to ? p + delta : p <= at.from ? p : at.from + md.length);
    ta.setSelectionRange(fix(a), fix(b));
    return true;
  }
  const ok = S.B.w_replace_placeholder(id, n, md, now());
  if (ok) touched();
  return ok;
}

/** --- web 0.78 --- `file` resized before it goes, where studio 0.78 would
    (www/image-shrink.js, loaded when an image is first sent). */
export async function shrunk(file) {
  const m = await import('./image-shrink.js');
  if (!m.RESIZABLE.includes(file.type)) return file;
  return m.shrinkImage(file, m.browserCodec());
}

/** An image as a smaller JPEG (or a `data:` URL for the preview). */
async function shrink(file, maxSide, maxBytes, dataUrl = false) {
  const img = await decode(file);
  let scale = Math.min(1, maxSide / Math.max(img.width, img.height));
  for (let i = 0; i < 6; i++) {
    const c = document.createElement('canvas');
    c.width = Math.max(1, Math.round(img.width * scale));
    c.height = Math.max(1, Math.round(img.height * scale));
    c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
    if (dataUrl) {
      const u = c.toDataURL('image/jpeg', 0.72);
      if (u.length <= maxBytes || i === 5) return u;
    } else {
      const b = await new Promise((res) => c.toBlob(res, 'image/jpeg', 0.85));
      if (b && (b.size <= maxBytes || i === 5)) return b;
    }
    scale *= 0.75;
  }
  throw new Error('too big');
}
function decode(file) {
  if (window.createImageBitmap) return createImageBitmap(file).catch(() => decodeImg(file));
  return decodeImg(file);
}
function decodeImg(file) {
  return new Promise((res, rej) => {
    const u = URL.createObjectURL(file);
    const i = new Image();
    i.onload = () => { URL.revokeObjectURL(u); res(i); };
    i.onerror = () => { URL.revokeObjectURL(u); rej(new Error('undecodable')); };
    i.src = u;
  });
}

// ---------------------------------------------------------------- versions
export async function openHistory() {
  const b = J(S.B.w_versions_begin());
  if (b.error) { toast(esc(b.error.text)); return; }
  let json = '';
  if (b.path) {
    openSheet('<h4>Versions</h4><p class="w-muted">Reading your versions…</p>', { label: 'Versions' });
    const l = await readList(b.path);
    if (l.error) { closeSheet(); toast(esc(l.error.text), 4200); return; }
    json = l.json;
  }
  showHistory(b.id, J(S.B.w_versions_view(b.id, json, now())));
}

function showHistory(id, h) {
  if (h.error) { toast(esc(errText(h))); return; }
  const s = openSheet(`<h4>Versions · ${esc(h.title)}</h4>
    <p class="w-muted">${h.status === 'withdrawn' ? 'Withdrawn.' : `v${h.current} is public${h.dirty ? ', and you have unpublished edits' : ''}.`} Only pinned versions are public; the rest are yours.</p>
    <div class="w-list w-vers">${h.rows.map((r) => `<div class="w-ver" data-v="${r.version}">
      <div class="w-vh"><b>v${r.version}</b>${r.badge ? ` <span class="w-badge${r.badge === '📌' ? ' pin' : ''}">${esc(r.badge === '📌' ? '📌 pinned' : r.badge)}</span>` : ''}<span class="w-flex"></span><small>${esc(r.when)}</small></div>
      <div class="w-note">${esc(r.note)}</div>
      <div class="w-acts">${r.actions.map((a) => `<button type="button" data-act="${a.act}" data-v="${r.version}" ${a.on ? '' : 'disabled'} title="${esc(a.tip)}">${esc(a.label)}</button>`).join('')}</div>
    </div>`).join('')}</div>
    <div class="w-row"><span class="w-flex"></span><button type="button" data-x="close">Close</button></div>`, { label: 'Versions' });
  s.onclick = async (e) => {
    if (e.target.closest('[data-x="close"]')) { closeSheet(); return; }
    const b = e.target.closest('[data-act]'); if (!b || b.disabled) return;
    const v = +b.dataset.v;
    const act = b.dataset.act;
    if (act === 'view' || act === 'diff') showVersion(id, v, act, h);
    else if (act === 'pin') askPin(id, v, h);
    else if (act === 'restore') askRestore(id, v, h, false);
    else if (act === 'discard') askRestore(id, v, h, true);
    else if (act === 'fork') { closeSheet({ refocus: false }); forkFlow(id, true, v); }
  };
}

async function reopenHistory(id) {
  const h = J(S.B.w_versions_view(id, '', now()));
  if (live()) { await openHistory(); return; }
  showHistory(id, h);
}

async function showVersion(id, v, how, h) {
  const b = J(S.B.w_version_begin(id, v));
  if (b.error) { toast(esc(b.error.text)); return; }
  if (b.path) {
    const r = await call('GET', b.path);
    const e = J(S.B.w_version_answer(id, v, r.status, r.body));
    if (e) { toast(esc(e.error.text), 4200); return; }
  }
  const row = h.rows.find((x) => x.version === v);
  const restore = row?.actions.find((a) => (a.act === 'restore' || a.act === 'discard') && a.on);
  const s = openSheet(`<h4>v${v}${how === 'diff' ? ' → the text now' : ''}</h4>
    <div class="w-seg"><button type="button" data-how="view" class="${how === 'view' ? 'on' : ''}">As published</button><button type="button" data-how="diff" class="${how === 'diff' ? 'on' : ''}">Diff vs now</button></div>
    ${how === 'diff'
      ? `<div class="w-diff">${S.B.w_version_diff(id, v)}</div><p class="w-muted"><del>struck</del> is in v${v} and not now; <ins>marked</ins> is new since.</p>`
      : '<iframe class="w-frame" title="The version as published" sandbox="allow-scripts allow-popups"></iframe>'}
    <div class="w-row"><button type="button" data-x="back"><span aria-hidden="true">‹</span> Versions</button><span class="w-flex"></span>${restore ? `<button type="button" data-x="restore">${esc(restore.label)}</button>` : ''}</div>`, { label: `Version ${v}` });
  if (how !== 'diff') $('.w-frame', s).srcdoc = S.B.w_version_page(id, v, nonce(), S.theme?.dark ?? false);
  s.onclick = (e) => {
    const m = e.target.closest('[data-how]');
    if (m) { showVersion(id, v, m.dataset.how, h); return; }
    const x = e.target.closest('[data-x]'); if (!x) return;
    if (x.dataset.x === 'back') showHistory(id, J(S.B.w_versions_view(id, '', now())));
    else askRestore(id, v, h, restore.act === 'discard');
  };
}

function askRestore(id, v, h, discard) {
  const s = openSheet(`<h4>${discard ? 'Discard unpublished changes?' : `Restore v${v}?`}</h4>
    <p>${discard ? `The editor goes back to v${v} as published. You can't undo this.` : `The editor gets v${v}'s text back, to publish as v${h.current + 1} when you're ready. What you have now is replaced.`}</p>
    <div class="w-row"><span class="w-flex"></span><button type="button" data-x="no">Cancel</button><button type="button" class="pri" data-x="yes" autofocus>${discard ? 'Discard' : `Restore v${v}`}</button></div>`, { label: 'Restore' });
  s.onclick = async (e) => {
    const x = e.target.closest('[data-x]'); if (!x) return;
    if (x.dataset.x === 'no') { showHistory(id, J(S.B.w_versions_view(id, '', now()))); return; }
    closeSheet({ refocus: false });
    await flushed();
    let o = J(S.B.w_restore(id, v, now()));
    if (o.action === 'remote_restore') o = await S.live.restore(o);
    outcome(o);
    S.render({ loadEditor: true });
    touched();
  };
}

function askPin(id, v, h) {
  const s = openSheet(`<h4>Pin v${v} forever?</h4>
    <p>A pin is a promise: v${v} stays public at its own address forever, even if you edit or withdraw the post later. Others can quote it and fork it. You can't unpin.</p>
    <label class="w-lbl" for="w-pinw">Type <b>pin</b> to confirm</label>
    <input id="w-pinw" class="w-in" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="pin" autofocus>
    <p class="w-err" id="w-pinerr" role="alert" hidden></p>
    <div class="w-row"><span class="w-flex"></span><button type="button" data-x="no">Cancel</button><button type="button" class="pri" data-x="yes">Pin v${v}</button></div>`, { label: 'Pin' });
  const go = async () => {
    await flushed();
    const r = J(S.B.w_pin(id, v, $('#w-pinw').value));
    if (r.error) { const e = $('#w-pinerr'); e.textContent = r.error.text; e.hidden = false; return; }
    if (r.done) { toast(esc(r.done)); reopenHistory(id); return; }
    $('#w-pinerr').hidden = true;
    $$('button', s).forEach((b) => { b.disabled = true; });
    if (await command(id, r.req, () => `Pinned v${v}: public forever`)) reopenHistory(id);
    else closeSheet();
  };
  $('#w-pinw').addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); go(); } });
  s.onclick = (e) => {
    const x = e.target.closest('[data-x]'); if (!x) return;
    if (x.dataset.x === 'no') showHistory(id, J(S.B.w_versions_view(id, '', now())));
    else go();
  };
}

// ---------------------------------------------------------------- copies elsewhere
// --- syndication --- (src/syndication.rs) where a published post is also
// posted: GET/PUT /api/items/:id/syndication. Each change is one PUT with
// the item's revision, an in-place rewrite: never a new version. Removing
// one asks first.
export async function openCopies() {
  const b = J(S.B.w_copies_begin());
  if (b.error) { toast(esc(b.error.text)); return; }
  openSheet('<h4>Copies elsewhere</h4><p class="w-muted">Reading the list…</p>', { label: 'Copies elsewhere' });
  const g = await call('GET', b.path);
  const v = J(S.B.w_copies_view(g.status, g.body));
  if (v.error) { closeSheet(); toast(esc(v.error.text), 4200); return; }
  showCopies(b, v, '');
}

function showCopies(b, v, error) {
  const { entries, served } = v;
  const s = openSheet(`<h4>Copies elsewhere · ${esc(b.title)}</h4>
    <p class="w-muted">Where you've posted this elsewhere. It's listed on the post as your claim; changing it never publishes a new version.</p>
    ${served ? '' : '<p class="w-muted">Your blyg doesn\'t keep this list yet (it needs a newer studio).</p>'}
    <div class="w-list">${entries.length ? entries.map((e, i) => `<div class="w-row w-copy"><b>${esc(e.host)}</b><span class="w-flex w-muted" title="${esc(e.url)}">${esc(e.url)}</span><small>v${esc(String(e.version))}</small><button type="button" data-rm="${i}">Remove</button></div>`).join('') : '<p class="w-muted">None listed yet.</p>'}</div>
    <label class="w-lbl" for="w-curl">Add a copy: its https: address, and the version it was made from (blank: v${esc(String(b.current))})</label>
    <div class="w-row"><input id="w-curl" class="w-in w-flex" autocomplete="off" inputmode="url" placeholder="https://…"><input id="w-cver" class="w-in" style="width:4.5rem" autocomplete="off" placeholder="v${esc(String(b.current))}"></div>
    ${error ? `<p class="w-err" role="alert">${esc(error)}</p>` : ''}
    <div class="w-row"><span class="w-flex"></span><button type="button" data-x="close">Close</button><button type="button" data-x="add" ${served ? '' : 'disabled'}>Add</button></div>`, { label: 'Copies elsewhere' });
  const put = async (remove, url, ver) => {
    const r = J(S.B.w_copies_put(b.path, JSON.stringify(entries), remove, url, ver, b.current, v.revision));
    if (r.error) { showCopies(b, v, r.error.text); return; }
    const a = await call(r.req.method, r.req.path, r.req.body);
    const ans = J(S.B.w_copies_answer(b.id, v.revision, a.status, a.body));
    if (ans.error) { showCopies(b, v, ans.error.text); return; }
    await persist({ quiet: true });
    showCopies(b, { entries: ans.entries, revision: ans.revision, served: true }, '');
  };
  const add = () => { if (served) put('', $('#w-curl').value, $('#w-cver').value); };
  $('#w-curl').addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); add(); } });
  $('#w-cver').addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); add(); } });
  s.onclick = (e) => {
    const rm = e.target.closest('[data-rm]');
    if (rm) {
      const it = entries[+rm.dataset.rm];
      if (it && window.confirm(`Take ${it.host} off this post's copies elsewhere? The copy itself stays where it is.`)) put(it.url, '', '');
      return;
    }
    const x = e.target.closest('[data-x]'); if (!x) return;
    if (x.dataset.x === 'add') add(); else closeSheet();
  };
}
W.openCopies = openCopies;

// ---------------------------------------------------------------- withdraw, delete, discard
export function askWithdraw() {
  const o = J(S.B.w_withdraw_check());
  if (o.action !== 'confirm') { outcome(o); return; }
  const id = currentId();
  const s = openSheet(`<h4>${esc(o.title)}</h4><p>${esc(o.body)}</p>
    <label class="w-lbl" for="w-wnote">A note (optional), e.g. “no longer accurate”</label>
    <input id="w-wnote" class="w-in" autocomplete="off">
    <div class="w-row"><span class="w-flex"></span><button type="button" data-x="no" autofocus>Keep it</button><button type="button" class="danger" data-x="yes">Withdraw</button></div>`, { label: 'Withdraw' });
  const go = async () => {
    const note = $('#w-wnote').value;
    closeSheet({ refocus: false });
    await flushed();
    const r = J(S.B.w_withdraw(id, note, now()));
    if (r.error) { toast(esc(r.error.text), 4200); return; }
    if (r.done) { toast(esc(r.done), 4200); S.render({ loadEditor: true }); touched(); return; }
    await command(id, r.req, () => S.B.w_withdrawn_toast(id, note));
  };
  $('#w-wnote').addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); go(); } });
  s.onclick = (e) => { const x = e.target.closest('[data-x]'); if (!x) return; if (x.dataset.x === 'yes') go(); else closeSheet(); };
}
W.askWithdraw = askWithdraw;

function askDelete() {
  const o = J(S.B.delete_check());
  if (o.action === 'ask_withdraw') { askWithdraw(); return; }
  if (o.action !== 'confirm') { outcome(o); return; }
  const s = openSheet(`<h4>${esc(o.title)}</h4><p>${esc(o.body)}</p>
    <div class="w-row"><span class="w-flex"></span><button type="button" data-x="no" autofocus>Keep it</button><button type="button" class="danger" data-x="yes">${esc(o.ok)}</button></div>`, { label: o.ok });
  s.onclick = (e) => {
    const x = e.target.closest('[data-x]'); if (!x) return;
    closeSheet({ refocus: false });
    if (x.dataset.x !== 'yes') return;
    outcome(S.B.delete());
    persist();
    hook('afterDelete');
    S.render({ loadEditor: true });
  };
}

export function askDiscard() {
  const o = J(S.B.discard_check());
  if (o.action !== 'confirm') { outcome(o); return; }
  const s = openSheet(`<h4>${esc(o.title)}</h4><p>${esc(o.body)}</p>
    <div class="w-row"><span class="w-flex"></span><button type="button" data-x="no" autofocus>Keep the edits</button><button type="button" class="danger" data-x="yes">${esc(o.ok)}</button></div>`, { label: o.ok });
  s.onclick = async (e) => {
    const x = e.target.closest('[data-x]'); if (!x) return;
    closeSheet({ refocus: false });
    if (x.dataset.x !== 'yes') return;
    let r = J(S.B.discard(now()));
    if (r.action === 'remote_restore') { await flushed(); r = await S.live.restore(r); }
    outcome(r);
    S.render({ loadEditor: true });
    touched();
  };
}

// ---------------------------------------------------------------- fork
/** Fork a pinned version: of a post you read (`key`), or your own (`own`). */
export async function askFork(key, own = false, only = null) { return forkFlow(key, own, only); }
async function forkFlow(key, own, only) {
  if (!key) { toast('Open a post to fork it'); return; }
  const p = J(S.B.w_fork_options_path(key, own));
  if (p.error) { toast(esc(p.error.text), 4800); return; }
  openSheet('<h4>Fork a pinned version</h4><p class="w-muted">Asking for its pins…</p>', { label: 'Fork' });
  const r = await call('GET', p.path);
  const rid = new URLSearchParams(p.path.split('?')[1]).get('id');
  const o = J(S.B.w_fork_options(r.status, r.body, rid, now()));
  if (o.error) { closeSheet({ refocus: false }); toast(esc(o.error.text), 5200); return; }
  const versions = only ? o.versions.filter((x) => x.version === only) : o.versions;
  const s = openSheet(`<h4>Fork a pinned version</h4>
    <p class="w-muted">A fork is a new draft of yours that starts as that pin's text, recorded as forked from it. It isn't a quote or a reply: it says where your text came from.</p>
    <div class="w-list">${versions.map((x) => `<button type="button" class="w-opt" data-v="${x.version}"><span aria-hidden="true">📌</span> v${x.version} · ${esc(x.when)}<small>${esc(x.note)}</small></button>`).join('')}</div>
    <div class="w-row"><span class="w-flex"></span><button type="button" data-x="no">Cancel</button></div>`, { label: 'Fork' });
  s.onclick = async (e) => {
    if (e.target.closest('[data-x]')) { closeSheet(); return; }
    const b = e.target.closest('[data-v]'); if (!b) return;
    closeSheet({ refocus: false });
    const q = J(S.B.w_fork_request(o.origin, o.id, +b.dataset.v));
    const a = await call(q.req.method, q.req.path, q.req.body);
    const res = J(S.B.w_fork_answer(a.status, a.body));
    if (res.error) { toast(`Couldn’t fork: ${esc(res.error.text)}`, 4800); return; }
    await persist({ quiet: true });
    hook('openEditor');
    toast(`A new draft, forked from 📌 v${b.dataset.v}`);
  };
}

// ---------------------------------------------------------------- TK
export function openTk() {
  const t = J(S.B.w_tk_view());
  const s = openSheet(`<h4>✦ TK: text the blyg writes</h4>
    <p class="w-muted">Write <code>[TK]what to write here[/TK]</code> where you want generated text; the blyg's model fills it, and it's disclosed as generated when you publish.${t.live ? '' : ' The demo has no model: try it on your blyg.'}</p>
    ${t.errors.length ? `<p class="w-err" role="alert">${t.errors.map(esc).join('<br>')}</p>` : ''}
    <div class="w-list">${t.scopes.length ? t.scopes.map((x) => `<div class="w-tk"><span>${esc(x.instruction)}${x.sources ? `<small>draws on ${x.sources} post${x.sources === 1 ? '' : 's'}</small>` : ''}</span>
      ${x.imported ? '<small>generated elsewhere</small>' : `<button type="button" data-gen="${x.index}" class="${x.done ? '' : 'pri'}">${x.done ? 'Regenerate' : 'Generate'}</button>`}</div>`).join('')
    : '<p class="w-muted">No TK scopes in this post yet.</p>'}</div>
    <div class="w-row"><button type="button" data-x="insert">Insert a TK here</button><span class="w-flex"></span><button type="button" data-x="close">Close</button></div>`, { label: 'TK' });
  s.onclick = async (e) => {
    const x = e.target.closest('[data-x]');
    if (x?.dataset.x === 'close') { closeSheet(); return; }
    if (x?.dataset.x === 'insert') { closeSheet(); setTimeout(() => MD.tk(editor()), 80); return; }
    const g = e.target.closest('[data-gen]'); if (!g) return;
    $$('[data-gen]', s).forEach((b) => { b.disabled = true; });
    g.textContent = 'Generating…';
    await flushed();
    const r = J(S.B.w_generate_request(+g.dataset.gen));
    if (r.error) { toast(esc(r.error.text), 4800); openTk(); return; }
    const ok = await command(r.id, r.req, (body) => {
      const m = S.B.constructor.w_generated_with(body);
      return m ? `Generated with ${m}. It's marked as generated when you publish.` : 'Generated';
    });
    if (W.isOpen()) openTk();
    if (!ok) return;
  };
}

// ---------------------------------------------------------------- the publish sheet
let note = null; // { id, el, offer, busy }
/** Mount the drafted note and change kind in a publish sheet: `host` holds
    them, `el` is the note's field. */
export function publishSheet(host, el) {
  notebookSheet(host, el); // --- private items ---
  const id = currentId();
  let box = host.querySelector('.w-pub');
  const offer = id ? J(S.B.w_note_offer(id)) : { draft: false, classify: false };
  S.B.w_note_begin(el.value, !!offer.in_note);
  note = { id, el, offer, busy: 0, model: null, prob: null, category: null, reason: '' };
  if (!offer.draft && !offer.classify) { box?.remove(); return; }
  if (!box) {
    box = document.createElement('div');
    box.className = 'w-pub';
    el.before(box);
  }
  box.onclick = (e) => {
    const c = e.target.closest('[data-cat]');
    if (c) { const t = J(S.B.w_note_choose(c.dataset.cat, el.value)); el.value = t.text; note.category = t.category; drawNote(); return; }
    if (e.target.closest('[data-x="draft"]')) draftNote();
  };
  if (!el._wNote) { el._wNote = true; el.addEventListener('input', drawNote); }
  drawNote();
  if (offer.classify) classify();
  if (offer.auto && !el.value.trim()) draftNote();
}
function drawNote() {
  if (!note) return;
  const box = note.el.parentElement?.querySelector('.w-pub');
  if (!box) return;
  const o = note.offer;
  const gen = S.B.w_note_generated(note.el.value);
  box.innerHTML = `${o.classify ? `<div class="w-cats" role="radiogroup" aria-label="Kind of change"><span>Kind</span>${note.busy & 2 ? '<small>classifying…</small>' : o.categories.map((c) => `<button type="button" role="radio" aria-checked="${note.category === c}" class="w-chip${note.category === c ? ' on' : ''}" data-cat="${c}">${c}${note.model === c && note.prob != null ? ` · ${Math.round(note.prob * 100)}%` : ''}</button>`).join('')}</div>
    ${!(note.busy & 2) && !note.model ? `<small class="w-muted">No kind suggested${note.reason ? `: ${esc(note.reason)}` : ''}. Choose one, or publish without.</small>` : ''}` : ''}
    ${o.draft ? `<div class="w-noterow"><button type="button" data-x="draft" ${note.busy & 1 ? 'disabled' : ''}>${note.busy & 1 ? 'Drafting a note…' : '✦ Draft a note'}</button>${gen ? '<small>Drafted by the model: it’s marked as generated unless you edit it.</small>' : ''}</div>` : ''}`;
}
async function draftNote() {
  if (!note || note.busy & 1) return;
  const n = note;
  n.busy |= 1; drawNote();
  await flushed();
  const r = J(S.B.w_note_request(n.id, 'note-draft'));
  let t;
  if (r.error) t = r;
  else { const a = await call(r.req.method, r.req.path, r.req.body); t = J(S.B.w_note_drafted(a.status, a.body)); }
  if (note !== n) return;
  n.busy &= ~1;
  if (t.error) toast(`No note could be drafted: ${esc(t.error.text)}. Write one, or publish without.`, 4800);
  else n.el.value = t.text;
  drawNote();
}
async function classify() {
  if (!note) return;
  const n = note;
  n.busy |= 2; drawNote();
  await flushed();
  const r = J(S.B.w_note_request(n.id, 'classify'));
  let c;
  if (r.error) c = { category: null, probability: null, reason: r.error.text, text: n.el.value };
  else { const a = await call(r.req.method, r.req.path, r.req.body); c = J(S.B.w_note_classified(a.status, a.body, n.el.value)); }
  if (note !== n) return;
  n.busy &= ~2;
  n.model = c.category; n.category = c.category; n.prob = c.probability; n.reason = c.reason || '';
  n.el.value = c.text;
  drawNote();
}
// --- private items --- (src/parity/notebook.rs) What this publish is, as
// the blyg's defaultVisibility and the post decide it: the heading ("Add a
// private version of “…” (p2)", "Publish “…” publicly as v1"), ⏎'s verb,
// Notebook mode's note, and on an ordinary blyg's never-published post,
// "Publish privately" (⇧⏎ in the note field, or a click). The Rust words
// it; this only puts the words in the sheet the layout drew.
function notebookSheet(host, el) {
  const c = J(S.B.w_publish_choice());
  host.querySelectorAll('.w-nb').forEach((x) => x.remove());
  el._wNb = null;
  if (!c) return;
  const h = host.querySelector('h4');
  if (h) h.textContent = c.heading;
  if (c.note && h) {
    const p = document.createElement('p');
    p.className = 'w-muted w-nb';
    p.textContent = c.note;
    h.after(p);
  }
  const go = host.querySelector('#p-pubGo');
  if (go) go.textContent = c.button;
  const verb = host.querySelector('.sk span');
  if (verb) verb.innerHTML = `<kbd>⏎</kbd> ${esc(c.verb)}`;
  if (c.offers_private) {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'w-nb w-priv';
    b.title = 'Kept in your notebook: no public page serves it, and nothing is announced';
    b.innerHTML = `<kbd>${esc(c.private_key)}</kbd> ${esc(c.private_label)}`;
    b.addEventListener('click', () => publishPrivately(host));
    if (go) go.before(b);
    else if (verb) verb.after(b);
    else host.append(b);
    el._wNb = host;
  }
  if (!el._wNbKey) {
    el._wNbKey = true;
    el.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter' || !e.shiftKey || !el._wNb) return;
      e.preventDefault(); e.stopPropagation();
      publishPrivately(el._wNb);
    });
  }
}
/** "Publish privately": the sheet's own publish, with the choice made. The
    phone's sheet has its Publish button; the desk's publishes on ⏎, which
    its sheet listens for (desk.js `openSheet`). */
function publishPrivately(host) {
  S.B.w_publish_choose('private');
  const go = host.querySelector('#p-pubGo');
  if (go) { go.click(); return; }
  host.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
}

/** The publish outcome, with the note's provenance and kind for the blyg. */
export function withNote(o, text) {
  const f = J(S.B.w_note_finish(text));
  note = null;
  // --- private items --- kept beside the visibility the sheet chose.
  if (o?.action === 'remote_publish' && (f.generated || f.classified)) o.ex = { ...(o.ex || {}), ...f };
  return o;
}
/** live.js asks: the publish request with what the sheet decided. */
W.openSettings = (o) => openSettings(o); // --- web 0.80 --- from Stale Refs
W.publishRequest = (o) => S.B.w_publish_request(o.id, o.note ?? '', !!o.ex.generated, !!o.ex.classified, o.ex.category ?? undefined, o.ex.visibility ?? undefined);
W.publishWarning = (r) => { const w = S.B.constructor.w_publish_warning(r.status, r.body); if (w) setTimeout(() => toast(esc(w), 6000), 5400); };

// ---------------------------------------------------------------- settings
/** `section`: `housekeeping` opens at Housekeeping, `dictionary` at the
    dictionary (--- web reading ---); `then`: called when
    the sheet closes, saved or not (Stale Refs' Change comes back to Stale
    Refs: the 0.34.0 web pass, I5). */
export async function openSettings({ section, then } = {}) {
  if (live() && !J(S.B.w_settings_form()).known) {
    if (S.B.is_offline()) { then?.(); toast('Your blyg’s settings are on the blyg: this needs a connection'); return; }
    const r = await call('GET', '/api/settings');
    if (r.status === 200) S.B.w_set_settings(r.body);
    else { then?.(); toast(esc(J(S.B.constructor.api_error(r.status, r.body))?.text || 'Couldn’t read the settings'), 4200); return; }
  }
  // --- web settings --- what the sheet's cards need besides the settings
  // (src/web_settings.rs): the capabilities (the studio's extensions, the
  // dictionary's operations) and its AI models, read once.
  if (live() && !S.B.is_offline()) {
    const reads = [];
    if (!S.B.wr_ops_known()) reads.push(call('GET', '/api/capabilities').then((r) => { if (r.status === 200) S.B.wr_loaded('capabilities', r.body); }));
    if (!S.B.w_ai_models_known()) reads.push(call('GET', '/api/ai/models').then((r) => S.B.w_ai_models_set(r.status, r.body)));
    await Promise.all(reads).catch(() => {});
  }
  const sheet = J(S.B.w_settings_form());
  const f = sheet.form, ch = sheet.choices;
  const has = (k) => f[k] !== null && f[k] !== undefined;
  // --- web 0.78 --- a switch the blyg reports (null: it doesn't; no row).
  const opt = (k) => !has(k) ? '' : `<label class="w-check"><input type="checkbox" id="ws-${k}" ${f[k] ? 'checked' : ''}> ${esc(sheet.labels[k][0])}${sheet.labels[k][1] ? `<small>${esc(sheet.labels[k][1])}</small>` : ''}</label>`;
  /** A switch with the studio's words. */
  const box = (k, label, hint = '') => !has(k) ? '' : `<label class="w-check"><input type="checkbox" id="ws-${k}" ${f[k] ? 'checked' : ''}> <span>${esc(label)}${hint ? `<small>${esc(hint)}</small>` : ''}</span></label>`;
  /** A choice of one, from Burrow's list: [id, label, hint?]. */
  const radios = (k, legend, list = ch[k]) => !has(k) ? '' : `<fieldset class="w-radios" role="radiogroup"><legend class="w-lbl">${esc(legend)}</legend>${list.map(([v, l, h]) => `<label class="w-check"><input type="radio" name="ws-${k}" value="${esc(v)}" ${f[k] === v ? 'checked' : ''}> <span>${esc(l)}${h ? ` <small>${esc(h)}</small>` : ''}</span></label>`).join('')}</fieldset>`;
  const select = (k, label, list, hint = '') => !has(k) ? '' : `<label class="w-lbl" for="ws-${k}">${esc(label)}${hint ? `<small>${esc(hint)}</small>` : ''}</label>
    <select id="ws-${k}" class="w-in">${list.map(([v, l]) => `<option value="${esc(v)}" ${f[k] === v ? 'selected' : ''}>${esc(l)}</option>`).join('')}</select>`;
  const text = (k, label, hint = '', type = 'text') => !has(k) ? '' : `<label class="w-lbl" for="ws-${k}">${label}${hint ? `<small>${hint}</small>` : ''}</label>
    <input id="ws-${k}" class="w-in" type="${type}" value="${esc(f[k])}" autocomplete="off" ${k === 'timezone' ? 'list="ws-tzs"' : ''}>`;
  const area = (k, label, hint = '', placeholder = '') => !has(k) ? '' : `<label class="w-lbl" for="ws-${k}">${esc(label)}${hint ? `<small>${esc(hint)}</small>` : ''}</label><textarea id="ws-${k}" class="w-ta short" placeholder="${esc(placeholder)}">${esc(f[k])}</textarea>`;
  const number = (k, label, min, max, hint) => !has(k) ? '' : `<label class="w-lbl" for="ws-${k}">${esc(label)}<small>${esc(hint)}</small></label>
    <input id="ws-${k}" class="w-in" type="number" inputmode="numeric" min="${min}" max="${max}" step="1" value="${esc(f[k])}">`;
  const model = (k) => select(k, 'Model', ch.models[k], ch.modelsKnown ? '' : 'the blyg lists no models: the one it has is kept');
  const avatar = !has('avatarMediaId') ? '' : `<div class="w-avatar" id="ws-avatar">
      <span class="w-lbl">Avatar<small>PNG, JPEG, GIF, WebP or SVG. It's public: it's on your pages and in blyg.json.</small></span>
      <div class="w-row"><span id="ws-avatarNow" class="w-muted">${f.avatarMediaId ? 'An avatar is set' : 'None'}</span><span class="w-flex"></span>
      ${live() ? '<button type="button" data-x="avatar">Upload avatar</button>' : ''}<button type="button" data-x="noavatar" ${f.avatarMediaId ? '' : 'hidden'}>Clear avatar</button></div>
    </div>`;
  let avatarId = f.avatarMediaId;
  // The main menu's threads, in order (moved and removed here, saved with the rest).
  let menuThreads = has('linksThreads') ? [...f.linksThreads] : null;
  const threadTitle = (id) => ch.threads.find(([t]) => t === id)?.[1] || 'A thread that is no longer published';
  const hk = sheet.housekeeping; // --- web 0.80 --- null where quote refresh isn't served
  const tz = (() => { try { return Intl.supportedValuesOf('timeZone'); } catch { return []; } })();
  const threadsHtml = () => `${menuThreads.length ? `<ol class="w-threads">${menuThreads.map((id, i) => `<li><span>${esc(threadTitle(id))}</span>
      <button type="button" data-mt="up" data-i="${i}" aria-label="Move up: ${esc(threadTitle(id))}" ${i === 0 ? 'disabled' : ''}>↑</button>
      <button type="button" data-mt="down" data-i="${i}" aria-label="Move down: ${esc(threadTitle(id))}" ${i === menuThreads.length - 1 ? 'disabled' : ''}>↓</button>
      <button type="button" data-mt="remove" data-i="${i}" aria-label="Remove: ${esc(threadTitle(id))}">Remove</button></li>`).join('')}</ol>` : '<p class="w-muted">None yet.</p>'}
    <select id="ws-threadAdd" class="w-in" aria-label="Add a thread to the main menu"><option value="">Add a thread…</option>${ch.threads.filter(([id]) => !menuThreads.includes(id)).map(([id, t]) => `<option value="${esc(id)}">${esc(t)}</option>`).join('')}</select>`;
  // One drawer per card, by the id Burrow gives it (src/web_settings.rs
  // SECTIONS); the sheet draws the cards Burrow lists, in its order.
  const CARDS = {
    'profile': () => `${text('siteTitle', 'Site title')}
      ${text('authorName', 'Author name')}
      ${text('authorUrl', 'Author URL', 'blank = this blyg’s own address', 'url')}
      <label class="w-lbl" for="ws-authorBio">Bio</label><textarea id="ws-authorBio" class="w-ta short">${esc(f.authorBio)}</textarea>
      ${avatar}${opt('socialAvatar')}`,
    'site': () => `${text('siteUrl', 'Canonical site URL', 'blank = derive from each request', 'url')}
      ${text('timezone', 'Time zone for displayed dates', 'Your blyg’s server clock is UTC, so without this an evening post can show tomorrow’s date. Display only. Empty is UTC.')}
      <datalist id="ws-tzs">${tz.map((z) => `<option value="${esc(z)}">`).join('')}</datalist>`,
    'writing': () => radios('pickerTyping', 'When you type [[ or ![[, search by typing in'),
    'mode': () => `${radios('defaultVisibility', 'When you add a version of a post that has never been public, it is')}
      <p class="w-muted">Tools and agents follow this too: in Notebook mode they make a post public only by asking for it.</p>`,
    'dictionary': () => '<div id="ws-dict"><p class="w-muted">Loading…</p></div>',
    'updates': () => `${box('updateCheck', 'Tell me when a newer release of my blyg’s studio exists', 'Once a day your blyg fetches the studio’s public release feed and compares the newest version to the one it runs. Nothing about your blyg is sent.')}
      ${text('updateFeedUrl', 'Release feed (blank = the studio’s own)', 'Only change this if you have modified the studio and track your own versions.', 'url')}`,
    'video-clips': () => `<p class="w-muted">Short MP4 or WebM clips upload like images and play inline, stored beside your images.</p>
      ${number('videoClipMb', 'Largest clip (MB)', 1, ch.clipCeiling, `Default 7 MB: a few seconds straight off a phone. At most ${ch.clipCeiling} MB, the most one upload can carry. Use a video service for bigger videos.`)}
      ${number('videoClipsMax', 'Most clips', 0, ch.clipsMax, 'Default 100. Going higher can use up your storage’s free tier. 0 turns clip uploads off; clips already published keep playing.')}`,
    'home-page': () => `${radios('feedOrder', 'Order of your public home page')}
      ${has('feedOrder') ? '<p class="w-muted">Feeds and the archive stay newest first whichever you choose. An order a studio extension adds shows here once it’s on and saved.</p>' : ''}
      ${!has('frontPage') ? '' : `<label class="w-lbl" for="ws-frontPage">Front page<small>A published thread greets readers at your blyg’s address instead of your latest posts. It stays in your feed and archive.</small></label>
      <select id="ws-frontPage" class="w-in"><option value="">Your latest posts</option>${ch.threads.map(([id, t]) => `<option value="${esc(id)}" ${f.frontPage === id ? 'selected' : ''}>${esc(t)}</option>`).join('')}${f.frontPage && !ch.threads.some(([id]) => id === f.frontPage) ? `<option value="${esc(f.frontPage)}" selected>A thread that is no longer published</option>` : ''}</select>`}
      ${text('postsPath', 'Address of your latest posts', 'Your latest posts are always here, front page or not. Lowercase letters, digits and hyphens.')}`,
    'theme': () => `${select('theme', 'Public theme', ch.theme, 'your public pages; Burrow’s own look is in its settings')}
      <div id="ws-custom"></div>
      ${select('font', 'Typeface', ch.font, 'fonts already on the reader’s device, so nothing is downloaded')}
      ${box('highlightGeneratedDefault', 'Highlight generated portions by default', 'Text written by [TK] generation shows in a lightly tinted, outlined box. A post can override this.')}`,
    'masthead-menu': () => `<label class="w-lbl" for="ws-links">One per line: label | url<small>Links under your name at the top of every public page; also author.links in blyg.json.</small></label><textarea id="ws-links" class="w-ta short" spellcheck="false" placeholder="Elsewhere | https://example.org/">${esc(f.links)}</textarea>`,
    'main-menu': () => `<p class="w-muted">A short list on every public page: threads you choose, your public collections, your own links, and a line of standard links.</p>
      ${radios('linksPosition', 'Where it sits')}
      ${menuThreads ? `<span class="w-lbl">Threads to list</span><div id="ws-threads">${threadsHtml()}</div>` : ''}
      ${area('linksExternal', 'Your links, one per line: label | url', '', 'Résumé | https://example.com/resume.pdf')}
      ${box('linksCollections', 'Your public collections')}
      ${box('linksOpml', 'Your blogroll as an OPML file, when it lists anyone')}
      ${opt('linksBlogroll')}
      ${box('linksBlyggerOrg', 'Made with Blygger (blygger.org)')}
      ${box('linksBlyggerCom', 'Find more blygs (blygger.com)')}`,
    'ai-tk': () => `${model('aiModelTk')}${area('aiStylePrompt', 'House style (optional): added to every [TK] generation request')}`,
    'ai-changelog': () => `${model('aiModelChangelog')}${box('autoChangeNotes', 'Draft a note when I publish a new version without one', 'You see the draft and can edit it before anything is published.')}`,
    'ai-changelog-summary': () => `<p class="w-muted">Uses the change-notes model. For the summaries chosen in ⚙ Reading › Changelog, and a change note drafted from the full history.</p>
      ${area('changelogSummaryPrompt', 'Instructions for roll-up summaries (optional)')}`,
    'ai-classify': () => `<p class="w-muted">Off unless you choose a model. A decision model labels each new version typo, minor or major before you publish it. You see the label and can change it; readers see it only as the words of your change note.</p>
      ${model('aiModelClassify')}${opt('changeCategoryInNote')}`,
    'ai-helpers': () => `<p class="w-muted">Small writing jobs, such as Catch up’s summary. Blank uses the change-notes model.</p>${model('aiModelHelpers')}`,
    'ai-feed': () => `${model('aiModelFeed')}<p class="w-muted">Who writes it, how often and its prompt are in Blyg › Agentic feed.</p>`,
    'quote-refresh': () => !hk ? '' : `<p class="w-muted">When a post you quoted gets a new version, quote refresh republishes your thread with the new words, as an ordinary version with a generated note, and flags each change on Stale Refs for a second look. A thread with unpublished edits, or whose source was withdrawn, is left for you.</p>
      <label class="w-lbl" for="ws-quoteRefresh">How often</label>
      <select id="ws-quoteRefresh" class="w-in" ${section === 'housekeeping' ? 'autofocus' : ''}>${hk.options.map(([v, l]) => `<option value="${esc(v)}" ${hk.schedule === v ? 'selected' : ''}>${esc(l)}</option>`).join('')}${hk.schedule && !hk.options.some(([v]) => v === hk.schedule) ? `<option value="${esc(hk.schedule)}" selected>As set on the blyg</option>` : ''}</select>
      <label class="w-lbl" for="ws-quoteRefreshLimit">Re-bakes per run</label>
      <select id="ws-quoteRefreshLimit" class="w-in">${hk.limits.map((n) => `<option value="${n}" ${hk.limit === n ? 'selected' : ''}>${n} threads</option>`).join('')}${hk.limit != null && !hk.limits.includes(hk.limit) ? `<option value="${+hk.limit}" selected>${+hk.limit} threads</option>` : ''}</select>`,
    'responses': () => `<label class="w-check"><input type="checkbox" id="ws-showResponsesDefault" ${f.showResponsesDefault ? 'checked' : ''}> <span>Show verified responses on my posts’ public pages, by default<small>For posts that haven’t decided for themselves.</small></span></label>
      ${box('acceptMentions', 'Accept Webmentions: let other blygs tell yours when they quote, respond to or fork a post', 'Off removes the public Webmention endpoint. You still send mentions, and responses already collected stay.')}`,
    'collection-feeds': () => box('hopperFeeds', 'Give each public collection its own RSS feed', 'Each public collection gets a feed at h/<slug>/feed.xml, linked from its page. Off by default. Subscribing to someone else’s collection works either way.'),
    'extensions': () => `<p class="w-muted">Experiments compiled into your blyg’s studio. They change only what the studio shows, never your public pages or what other blygs read. Each starts off.</p>
      ${ch.extensions.map(([n, l, d]) => `<label class="w-check"><input type="checkbox" data-ext="${esc(n)}" ${f.extensions.includes(n) ? 'checked' : ''}> <span>${esc(l)}${d ? `<small>${esc(d)}</small>` : ''}</span></label>`).join('')}`,
  };
  const body = sheet.sections.map((sec) => `<section class="w-sec" id="ws-sec-${esc(sec.id)}"><h5>${esc(sec.title)}</h5>
    ${sec.cards.map((c) => (c.title === sec.title ? `<div class="w-card" id="ws-card-${esc(c.id)}" tabindex="-1">` : `<fieldset class="w-fs" id="ws-card-${esc(c.id)}" tabindex="-1"><legend>${esc(c.title)}</legend>`) + (CARDS[c.id]?.() ?? '') + (c.title === sec.title ? '</div>' : '</fieldset>')).join('')}
  </section>`).join('');
  const s = openSheet(`<h4>⚙ Your blyg</h4>
    <p class="w-muted">${live() ? 'Your blyg’s settings, as the studio has them. Saved to the blyg when you press Save; the dictionary saves as you change it.' : 'The demo’s pretend blyg: kept in this page only.'}</p>
    ${sheet.walk ? '<p class="w-muted"><button type="button" class="w-link" data-x="walk">Walk through setup again</button>, one step at a time, with each setting’s default beside it.</p>' : ''}
    <form class="w-form" id="ws-form">${body}</form>
    <p class="w-err" id="ws-err" role="alert" hidden></p>
    <div class="w-ask" id="ws-ask" role="alertdialog" aria-labelledby="ws-askq" hidden><p id="ws-askq">Discard your changes to these settings?</p>
      <div class="w-row"><span class="w-flex"></span><button type="button" data-x="keep">Keep editing</button><button type="button" class="danger" data-x="discard">Discard changes</button></div></div>
    <div class="w-row"><span class="w-flex"></span><button type="button" data-x="no">Cancel</button><button type="button" class="pri" data-x="save">Save</button></div>`, {
    label: 'Settings', close: then,
    // --- ut 0.38 --- opened on the dictionary, its card takes the focus.
    focus: section === 'dictionary' ? '#ws-card-dictionary' : null,
    // A scrim tap or Esc with unsaved edits asks first (Cancel is asked for).
    ask: () => S.B.w_settings_changed(JSON.stringify(formNow())) && askDiscard(),
  });
  /** Where the ask's Discard goes on to: the walk, or (null) nowhere. */
  let afterDiscard = null;
  const askDiscard = () => {
    const a = $('#ws-ask', s);
    if (!a) return false;
    if (!a.hidden) { keepEditing(); return true; } // Esc again: back to the form
    a.hidden = false;
    $('[data-x="keep"]', a).focus({ preventScroll: true });
    return true;
  };
  const keepEditing = () => { afterDiscard = null; const a = $('#ws-ask', s); if (a) a.hidden = true; $('#ws-form', s)?.querySelector('input, select, textarea')?.focus({ preventScroll: true }); };
  if (section === 'housekeeping') $('#ws-quoteRefresh', s)?.closest('fieldset')?.scrollIntoView({ block: 'start' });
  else if (section === 'dictionary') $('#ws-card-dictionary', s)?.scrollIntoView({ block: 'start' }); // --- web reading --- Blyg › Dictionary
  if ($('#ws-dict', s)) drawDictionary();
  const val = (id) => $(`#ws-${id}`)?.value;
  // --- custom theme --- Appearance › Theme › Custom: the look being made
  // (src/web_theme.rs), saved with the rest.
  const look = ch.theme?.some(([id]) => id === 'custom') ? { light: f.customTheme, dark: f.customThemeDark ?? null, name: f.customThemeName ?? '', editing: 'light', share: false } : null;
  let lastTheme = f.theme;
  // Custom with no palette yet (or none that passed): the editor starts from a preset.
  if (look && f.theme === 'custom' && !look.light) look.light = J(S.B.w_theme_preset('paper'));
  // That start, untouched, is no change of the owner's (an untouched sheet asks nothing).
  const lookSeed = f.customTheme ? null : look?.light;
  if (look) {
    const themeSel = $('#ws-theme', s);
    themeSel?.addEventListener('change', () => {
      // First time: start from whichever preset was showing.
      if (themeSel.value === 'custom' && !look.light) look.light = J(S.B.w_theme_preset(lastTheme || 'paper'));
      if (themeSel.value !== 'custom') lastTheme = themeSel.value;
      drawLook();
    });
    wireLook($('#ws-custom', s), look, () => drawLook());
    drawLook();
  }
  function drawLook() { if (look) drawCustom($('#ws-custom', s), look, $('#ws-theme', s)?.value === 'custom'); }
  /** What the sheet holds now, as Save sends it to Burrow. */
  const formNow = () => {
    const form = {
      siteTitle: val('siteTitle'), authorName: val('authorName'), authorBio: val('authorBio'),
      authorUrl: val('authorUrl'), siteUrl: val('siteUrl'), timezone: val('timezone'),
      links: val('links'), pickerTyping: $('input[name="ws-pickerTyping"]:checked', s)?.value ?? f.pickerTyping,
      showResponsesDefault: !!$('#ws-showResponsesDefault')?.checked, highlightGeneratedDefault: !!$('#ws-highlightGeneratedDefault')?.checked,
    };
    // --- web 0.78 --- only what the blyg reports goes back.
    for (const k of ['socialAvatar', 'linksBlogroll', 'changeCategoryInNote']) {
      const b = $(`#ws-${k}`);
      if (b) form[k] = b.checked;
    }
    if (avatarId !== null && avatarId !== undefined) form.avatarMediaId = avatarId;
    // --- web 0.80 --- only what changed is sent (src/parity/stale_refs.rs).
    if (hk) { form.quoteRefresh = val('quoteRefresh'); form.quoteRefreshLimit = +val('quoteRefreshLimit'); }
    // --- web settings --- each field drawn goes back; Burrow sends what changed.
    for (const k of ['defaultVisibility', 'feedOrder', 'linksPosition']) { const r = $(`input[name="ws-${k}"]:checked`, s); if (r) form[k] = r.value; }
    for (const k of ['updateCheck', 'linksCollections', 'linksOpml', 'linksBlyggerOrg', 'linksBlyggerCom', 'autoChangeNotes', 'acceptMentions', 'hopperFeeds']) { const b = $(`#ws-${k}`); if (b) form[k] = b.checked; }
    for (const k of ['updateFeedUrl', 'videoClipMb', 'videoClipsMax', 'frontPage', 'postsPath', 'theme', 'font', 'linksExternal', 'aiModelTk', 'aiStylePrompt', 'aiModelChangelog', 'changelogSummaryPrompt', 'aiModelClassify', 'aiModelHelpers', 'aiModelFeed']) { const v = val(k); if (v !== undefined) form[k] = v; }
    if (menuThreads) form.linksThreads = menuThreads;
    // --- custom theme --- a palette goes only for a custom look (one
    // started and left for a preset stays unsent) or one the blyg had.
    if (look?.light && ($('#ws-theme', s)?.value === 'custom' || f.customTheme) && (look.light !== lookSeed || look.dark || look.name)) {
      form.customTheme = look.light; form.customThemeDark = look.dark; form.customThemeName = look.name;
    }
    if ($('[data-ext]', s)) form.extensions = $$('[data-ext]', s).filter((b) => b.checked).map((b) => b.dataset.ext);
    return form;
  };
  const save = async () => {
    const r = J(S.B.w_settings_save(JSON.stringify(formNow())));
    const err = $('#ws-err');
    if (r.error) { err.textContent = r.error.text; err.hidden = false; return; }
    if (r.nothing) { closeSheet(); toast(esc(r.nothing)); return; }
    if (r.saved) { closeSheet(); toast(esc(r.saved)); return; }
    $$('button', s).forEach((b) => { b.disabled = true; });
    const a = await call(r.req.method, r.req.path, r.req.body);
    const res = J(S.B.w_settings_answer(a.status, a.body, SITE));
    if (res.error) { err.textContent = res.error.text; err.hidden = false; $$('button', s).forEach((b) => { b.disabled = false; }); return; }
    closeSheet();
    await persist({ quiet: true });
    S.render();
    toast(esc(res.saved));
  };
  $('#ws-form').addEventListener('submit', (e) => { e.preventDefault(); save(); });
  // --- web 0.78 --- the avatar: uploaded (resized as a post image is),
  // then saved with the rest.
  const setAvatar = (id, words) => {
    avatarId = id;
    $('#ws-avatarNow').textContent = words;
    $('[data-x="noavatar"]', s).hidden = !id;
  };
  const uploadAvatar = () => {
    const pick = Object.assign(document.createElement('input'), { type: 'file', accept: 'image/png,image/jpeg,image/gif,image/webp,image/svg+xml' });
    pick.addEventListener('change', async () => {
      const file = pick.files?.[0];
      if (!file) return;
      $('#ws-avatarNow').textContent = 'Uploading…';
      const fd = new FormData();
      const sized = await shrunk(file).catch(() => file);
      fd.append('file', sized, sized.name || file.name || 'avatar');
      const r = await call('POST', '/api/media', fd);
      const a = J(S.B.w_avatar_answer(r.status, r.body));
      if (a.error) { setAvatar(avatarId, 'Couldn’t upload it'); toast(`Upload failed: ${esc(a.error.text)}`, 4800); return; }
      setAvatar(a.id, 'New avatar: saved when you press Save');
    });
    pick.click();
  };
  const redrawThreads = () => { const h = $('#ws-threads', s); if (h) h.innerHTML = threadsHtml(); };
  s.addEventListener('change', (e) => {
    if (e.target.id === 'ws-threadAdd' && e.target.value) { menuThreads.push(e.target.value); redrawThreads(); }
  });
  s.onclick = (e) => {
    const mt = e.target.closest('[data-mt]');
    if (mt) {
      const i = +mt.dataset.i, to = mt.dataset.mt === 'up' ? i - 1 : i + 1;
      if (mt.dataset.mt === 'remove') menuThreads.splice(i, 1);
      else [menuThreads[i], menuThreads[to]] = [menuThreads[to], menuThreads[i]];
      redrawThreads();
      return;
    }
    if (e.target.closest('#ws-dict')) { dictionaryClick(e); return; }
    const x = e.target.closest('[data-x]');
    if (!x) return;
    if (x.dataset.x === 'save') save();
    else if (x.dataset.x === 'keep') keepEditing();
    else if (x.dataset.x === 'discard') {
      // --- ut 0.39 --- asked on the way to the walk: on to it.
      const walk = afterDiscard === 'walk';
      closeSheet({ refocus: !walk });
      if (walk) import('./setup-walk.js').then((m) => m.openWalk());
    }
    else if (x.dataset.x === 'avatar') uploadAvatar();
    else if (x.dataset.x === 'noavatar') setAvatar('', 'None: removed when you press Save');
    // --- web setup --- the walk takes the sheet; unsaved edits ask first.
    else if (x.dataset.x === 'walk') {
      if (S.B.w_settings_changed(JSON.stringify(formNow()))) { afterDiscard = 'walk'; askDiscard(); return; }
      closeSheet({ refocus: false });
      import('./setup-walk.js').then((m) => m.openWalk());
    }
    else closeSheet();
  };
}

// --- custom theme --- The studio's custom-theme editor (settings.tsx
// CustomThemeFields, theme-editor.tsx): a name, the pair switch, the light
// and dark palettes, a preset to start from, each colour, a preview, the
// contrast warnings and the share box. Every rule is Burrow's
// (src/web_theme.rs); this draws, and keeps the look being made in `look`.
let lookTable = null;
const lookPalette = (look) => (look.dark && look.editing === 'dark' ? look.dark : look.light);
/** --- ut 0.39 --- A colour for a `style=""`: `#rrggbb`, or nothing. `esc`
    stops HTML, not CSS (`red;background-image:url(…)` gets past it), so
    every value a style is built from comes through here
    (src/ut039_tests.rs scans for any other). */
const hex = (c) => (/^#[0-9a-f]{6}$/i.test(c ?? '') ? c : '');
function lookPreview(p) {
  return `<div class="ws-preview" role="group" aria-label="Preview" style="background:${hex(p.page)};color-scheme:${p.dark ? 'dark' : 'light'}">
    <div class="ws-preview-sheet" style="background:${hex(p.paper)};color:${hex(p.ink)};border-color:${hex(p.rule)}">
      <p class="ws-preview-title">A fragment, in your colours</p>
      <p class="ws-preview-meta" style="color:${hex(p.inkSoft)}">Oct 5, 2026 · v1</p>
      <p>Body text reads like this, with <span style="color:${hex(p.pencil)};text-decoration:underline">a link</span> and <span class="ws-preview-gen" style="background:${hex(p.genBg)};outline-color:${hex(p.genRule)}">a generated passage</span>.</p>
      <hr style="border-color:${hex(p.rule)}"><p class="ws-preview-meta" style="color:${hex(p.inkSoft)}">Permalink</p>
    </div></div>`;
}
function lookWarnings(p) {
  const c = J(S.B.w_theme_check(JSON.stringify(p)));
  if (c.error) return `<p class="w-err" role="alert">${esc(c.error)}</p>`;
  return c.warnings.length
    ? c.warnings.map((w) => `<p class="w-muted"><span aria-hidden="true">⚠</span> ${esc(w.text)}</p>`).join('')
    : `<p class="w-muted"><span aria-hidden="true">✓</span> ${esc(c.line)}</p>`;
}
const lookExport = (look) => S.B.w_theme_export(look.name, JSON.stringify(look.light), look.dark ? JSON.stringify(look.dark) : '');
const lookExportLabel = (look) => `${look.name ? `“${look.name}”` : look.dark ? 'This light/dark pair' : 'This palette'} as JSON`;
/** The editor, drawn whole (a structural change: the pair, a palette, a
    preset, an import). A colour typed only refreshes what shows it. */
function drawCustom(host, look, shown) {
  if (!host) return;
  if (!shown || !look.light) { host.innerHTML = ''; return; }
  lookTable ??= J(S.B.w_theme_editor());
  const paired = !!look.dark, p = lookPalette(look);
  const tab = (w, l) => `<button type="button" data-tp="${w}" aria-pressed="${look.editing === w}">${l}</button>`;
  host.innerHTML = `<div class="ws-custom">
    <label class="w-lbl" for="ws-themeName">Name this look (optional)<small>Shown on the tile, and carried with the look when you share it.</small></label>
    <input id="ws-themeName" class="w-in" maxlength="40" placeholder="e.g. Pink Quill" autocomplete="off" value="${esc(look.name)}">
    <label class="w-check"><input type="checkbox" id="ws-themePair" ${paired ? 'checked' : ''}> <span>Follow the reader’s light/dark setting<small>Adds a dark version. Readers whose device is in dark mode get it; everyone else gets the light one.</small></span></label>
    ${paired ? `<div class="w-row" role="group" aria-label="Palette">${tab('light', 'Light palette')}${tab('dark', 'Dark palette')}</div>` : ''}
    <label class="w-lbl" for="ws-themeStart">Start from a preset</label>
    <select id="ws-themeStart" class="w-in"><option value="">Choose…</option>${lookTable.presets.map(([id, l]) => `<option value="${esc(id)}">${esc(l)}</option>`).join('')}</select>
    ${paired ? '' : `<label class="w-check"><input type="checkbox" id="ws-themeDark" ${p.dark ? 'checked' : ''}> <span>This palette is dark<small>Tells browsers to draw scrollbars and form controls dark to match.</small></span></label>`}
    <div class="ws-colours">${lookTable.slots.map(([k, l, h]) => `<div class="ws-colour"><input type="color" data-col="${k}" aria-label="${esc(l)} colour" value="${esc(p[k])}">
      <div><label class="w-lbl" for="ws-col-${k}">${esc(l)} <small>${esc(h)}</small></label><input id="ws-col-${k}" class="w-in" data-coltext="${k}" spellcheck="false" autocomplete="off" value="${esc(p[k])}"></div></div>`).join('')}</div>
    <div id="ws-theme-prev">${lookPreview(p)}</div>
    <div id="ws-theme-warn" role="status">${lookWarnings(p)}</div>
    <details class="ws-share" ${look.share ? 'open' : ''}><summary>Share or import a look</summary>
      <label class="w-lbl" for="ws-themeExport" id="ws-themeExportL">${esc(lookExportLabel(look))}</label>
      <textarea id="ws-themeExport" class="w-ta short" readonly spellcheck="false">${esc(lookExport(look))}</textarea>
      <div class="w-row"><button type="button" data-th="copy">Copy</button></div>
      <label class="w-lbl" for="ws-themeImport">Paste a palette or a light/dark pair to use it</label>
      <textarea id="ws-themeImport" class="w-ta short" spellcheck="false" placeholder='{"dark": false, "page": "#…", …}  or  {"light": {…}, "dark": {…}}'></textarea>
      <div class="w-row"><button type="button" data-th="import">Import</button></div>
      <p class="w-err" id="ws-themeErr" role="alert" hidden></p>
    </details></div>`;
}
/** The editor's events, once per sheet: `redraw` draws it whole. */
function wireLook(host, look, redraw) {
  if (!host) return;
  const setPalette = (next) => { if (look.dark && look.editing === 'dark') look.dark = { ...next, dark: true }; else look.light = look.dark ? { ...next, dark: false } : next; };
  /** A colour changed: what shows it follows, the focus stays. */
  const refresh = () => {
    const p = lookPalette(look);
    for (const el of $$('[data-col]', host)) if (el !== document.activeElement) el.value = p[el.dataset.col];
    for (const el of $$('[data-coltext]', host)) if (el !== document.activeElement) el.value = p[el.dataset.coltext];
    $('#ws-theme-prev', host).innerHTML = lookPreview(p);
    $('#ws-theme-warn', host).innerHTML = lookWarnings(p);
    $('#ws-themeExport', host).value = lookExport(look);
    $('#ws-themeExportL', host).textContent = lookExportLabel(look);
  };
  host.addEventListener('input', (e) => {
    const t = e.target;
    if (t.id === 'ws-themeName') { look.name = t.value; refresh(); return; }
    if (t.id === 'ws-themeImport') { const er = $('#ws-themeErr', host); if (er) er.hidden = true; return; }
    const k = t.dataset.col || t.dataset.coltext;
    if (!k) return;
    const c = S.B.w_theme_colour(t.value);
    t.setAttribute('aria-invalid', String(!c));
    if (!c) return; // the field keeps the text; the palette its colour
    setPalette({ ...lookPalette(look), [k]: c });
    refresh();
  });
  host.addEventListener('change', (e) => {
    const t = e.target;
    if (t.dataset.coltext) { t.value = lookPalette(look)[t.dataset.coltext]; t.removeAttribute('aria-invalid'); return; }
    if (t.id === 'ws-themePair') {
      if (t.checked) { const pr = J(S.B.w_theme_pair(JSON.stringify(look.light))); look.light = pr.light; look.dark = pr.dark; look.editing = 'dark'; }
      else { look.dark = null; look.editing = 'light'; }
    } else if (t.id === 'ws-themeDark') look.light = { ...look.light, dark: t.checked };
    else if (t.id === 'ws-themeStart' && t.value) {
      const start = J(S.B.w_theme_preset(t.value));
      // In a pair, this palette keeps its role whichever preset it starts from.
      setPalette(look.dark ? { ...start, dark: look.editing === 'dark' } : start);
    } else return;
    const id = t.id;
    redraw();
    $(`#${id}`, host)?.focus({ preventScroll: true });
  });
  host.addEventListener('toggle', (e) => { if (e.target.matches?.('.ws-share')) look.share = e.target.open; }, true);
  host.addEventListener('click', async (e) => {
    const b = e.target.closest('[data-tp], [data-th]');
    if (!b) return;
    if (b.dataset.tp) { look.editing = b.dataset.tp; redraw(); $(`[data-tp="${b.dataset.tp}"]`, host)?.focus({ preventScroll: true }); return; }
    if (b.dataset.th === 'copy') {
      try { await navigator.clipboard.writeText(lookExport(look)); b.textContent = 'Copied'; } catch { $('#ws-themeExport', host)?.select(); }
      return;
    }
    if (b.dataset.th === 'import') {
      const r = J(S.B.w_theme_import($('#ws-themeImport', host).value));
      if (r.error) { const er = $('#ws-themeErr', host); er.textContent = r.error; er.hidden = false; return; }
      look.light = r.light; look.dark = r.dark; look.editing = 'light';
      if (r.name) look.name = r.name;
      redraw();
      $('[data-th="import"]', host)?.focus({ preventScroll: true });
    }
  });
}

// --- web settings --- General › Dictionary: the words this blyg's
// spellchecking accepts, saved at once, apart from Save (the studio's
// dictionary card, src/ui/dictionary.tsx). Changes go from the revision
// last read; another device's change first is read and made once more.
async function drawDictionary({ focus } = {}) {
  const host = $('#ws-dict');
  if (!host) return;
  let d = J(S.B.w_dictionary_card());
  if (!d.known) {
    const r = await call('GET', '/api/dictionary');
    const o = J(S.B.w_dictionary_set(r.status, r.body));
    if (o.error) { host.innerHTML = `<p class="w-err" role="alert">The dictionary didn’t load: ${esc(o.error.text || o.error.message || '')}</p>`; return; }
    d = J(S.B.w_dictionary_card());
  }
  if (!$('#ws-dict')) return;
  host.innerHTML = `<p class="w-muted">Words spellchecking accepts on every device: yours, and any set an extension installed. Your browser’s own spellcheck doesn’t read it.</p>
    ${d.writable ? `<div class="w-row"><input id="ws-dictWord" class="w-in" aria-label="Add words to the dictionary" placeholder="Add a word (or several)" autocomplete="off" spellcheck="false"><button type="button" data-dict="add">Add</button></div>` : ''}
    ${d.words.length ? `<ul class="w-dict">${d.words.map((w) => `<li>${esc(w)}${d.writable ? ` <button type="button" class="w-link" data-dict="remove" data-word="${esc(w)}" aria-label="Remove ${esc(w)}">Remove</button>` : ''}</li>`).join('')}</ul>` : '<p class="w-muted">You haven’t added any words yet.</p>'}
    ${d.sets.length ? `<ul class="w-dict">${d.sets.map((x) => `<li><strong>${esc(x.source)}</strong> <span class="w-muted">${x.count.toLocaleString()} words</span>
      <button type="button" class="w-link" data-dict="show" data-source="${esc(x.source)}" aria-expanded="false">Show</button>${d.writable ? ` <button type="button" class="w-link" data-dict="drop" data-source="${esc(x.source)}" data-count="${x.count}">Remove</button>` : ''}
      <p class="w-muted" data-list="${esc(x.source)}" hidden>${esc(x.words.join(', '))}</p></li>`).join('')}</ul>` : ''}`;
  $('#ws-dictWord')?.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); dictionaryEdit({ add: e.target.value }, { focus: '#ws-dictWord' }); } });
  // --- ut 0.38 --- the redraw dropped the focus: it goes back where it was
  // (the field after Add), or on (the next word's Remove), else the card.
  if (focus) ($(focus, host) || $('#ws-dictWord') || $('#ws-card-dictionary'))?.focus({ preventScroll: true });
}
/** A selector for the Remove after `b` (the one before it when `b` is the
    last), which the focus goes to once `b`'s word is gone. */
function nextRemove(b) {
  const all = $$(`[data-dict="${b.dataset.dict}"]`);
  const i = all.indexOf(b);
  const to = all[i + 1] || all[i - 1];
  if (!to) return '#ws-dictWord';
  const key = to.dataset.word !== undefined ? 'word' : 'source';
  return `[data-dict="${to.dataset.dict}"][data-${key}="${CSS.escape(to.dataset[key])}"]`;
}
async function dictionaryEdit(edit, { focus } = {}) {
  for (let attempt = 0; attempt < 2; attempt++) {
    const r = J(S.B.w_dictionary_edit(JSON.stringify(edit)));
    if (r.error) { toast(esc(r.error.text), 4200); return; }
    const a = await call(r.req.method, r.req.path, r.req.body);
    const o = J(S.B.w_dictionary_answer(a.status, a.body));
    if (o.conflict && attempt === 0) {
      const g = await call('GET', '/api/dictionary');
      S.B.w_dictionary_set(g.status, g.body);
      continue;
    }
    if (o.error) toast(esc(o.error.text || o.error.message || 'The blyg refused it'), 4200);
    break;
  }
  drawDictionary({ focus });
}
function dictionaryClick(e) {
  const b = e.target.closest('[data-dict]');
  if (!b) return;
  const what = b.dataset.dict;
  if (what === 'add') dictionaryEdit({ add: $('#ws-dictWord')?.value || '' }, { focus: '#ws-dictWord' });
  else if (what === 'remove') dictionaryEdit({ remove: b.dataset.word }, { focus: nextRemove(b) });
  else if (what === 'show') { const l = $(`[data-list="${CSS.escape(b.dataset.source)}"]`); if (l) { l.hidden = !l.hidden; b.textContent = l.hidden ? 'Show' : 'Hide'; b.setAttribute('aria-expanded', String(!l.hidden)); } }
  else if (what === 'drop' && window.confirm(`Remove the ${b.dataset.source} words? ${(+b.dataset.count).toLocaleString()} words leave the dictionary. Whatever installed them may add them again.`)) dictionaryEdit({ drop: b.dataset.source }, { focus: nextRemove(b) });
}

// ---------------------------------------------------------------- contacts and the @ list
/** Live, once the blyg answered: read the address book in the background
    (the preview's h-cards and the @ list use it). */
W.liveStarted = async () => {
  if (S.wSettings) { S.B.w_set_settings(S.wSettings); S.wSettings = null; }
  if (S.B.w_contacts_read() || S.B.is_offline()) return;
  const r = await call('GET', '/api/contacts');
  if (S.B.w_set_contacts(r.status, r.body) > 0) S.render();
};

let atBox = null, atRows = [], atSel = 0, atTa = null;
function atEls() {
  if (!atBox) {
    document.body.insertAdjacentHTML('beforeend', '<div class="w-at" id="w-at" role="listbox" aria-label="Mention" hidden></div>');
    atBox = $('#w-at');
    atBox.addEventListener('mousedown', (e) => e.preventDefault());
    atBox.addEventListener('click', (e) => { const b = e.target.closest('[data-i]'); if (b) pickAt(+b.dataset.i); });
  }
  return atBox;
}
function hideAt() {
  if (atBox) atBox.hidden = true;
  atRows = [];
}
function placeAt(ta) {
  const box = atEls();
  const r = ta.getBoundingClientRect();
  const vv = window.visualViewport;
  if (isPhone()) {
    const bar = $('#p-bar')?.getBoundingClientRect();
    const bottom = bar ? bar.top : (vv ? vv.offsetTop + vv.height : innerHeight);
    box.style.left = '8px'; box.style.right = '8px'; box.style.width = '';
    box.style.top = ''; box.style.bottom = `${Math.max(0, innerHeight - bottom + 6)}px`;
  } else {
    box.style.left = `${r.left + 12}px`; box.style.right = ''; box.style.width = `${Math.min(420, r.width - 24)}px`;
    box.style.bottom = ''; box.style.top = `${Math.min(r.bottom - 8, innerHeight - 260)}px`;
  }
}
function drawAt() {
  const box = atEls();
  box.innerHTML = atRows.length
    ? atRows.map((r) => `<button type="button" role="option" class="${r.i === atSel ? 'on' : ''}" aria-selected="${r.i === atSel}" data-i="${r.i}">${r.contact ? '@ ' : ''}${esc(r.label)}<small>${esc(r.sub)}</small></button>`).join('')
    : '<p class="w-muted">No one matches. Keep typing, or press esc.</p>';
}
function pickAt(i) {
  const ta = atTa; if (!ta) return;
  const p = J(S.B.w_mention_pick(ta.value, ta.selectionEnd, i));
  hideAt();
  if (!p) return;
  ta.focus({ preventScroll: true });
  ta.setSelectionRange(p.from, p.to);
  insertText(ta, p.insert + ' ');
}
/** Attach the writing tools to an editor textarea: the @ list, paste and
    drop of images. */
export function attachEditor(ta) {
  ta.addEventListener('input', () => {
    const old = ta._wPrev ?? ta.value;
    const cur = ta.value;
    ta._wPrev = cur;
    const c = ta.selectionEnd;
    // Only when an @ was just typed, or the list is open: typing costs
    // nothing otherwise.
    const typedAt = cur.length === old.length + 1 && cur[c - 1] === '@';
    if (!typedAt && !atRows.length && (!atBox || atBox.hidden)) return;
    const res = J(S.B.w_mention(old, cur, c, now()));
    if (!res) { hideAt(); return; }
    atTa = ta;
    atRows = res.rows;
    atSel = 0;
    placeAt(ta);
    drawAt();
    atEls().hidden = false;
  });
  ta.addEventListener('focus', () => { ta._wPrev = ta.value; });
  ta.addEventListener('blur', () => setTimeout(() => { if (document.activeElement !== ta) { hideAt(); S.B.w_mention_close(); } }, 150));
  ta.addEventListener('keydown', (e) => {
    if (!atBox || atBox.hidden) return;
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); hideAt(); S.B.w_mention_close(); return; }
    if (!atRows.length) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault(); e.stopPropagation();
      atSel = (atSel + (e.key === 'ArrowDown' ? 1 : atRows.length - 1)) % atRows.length;
      drawAt();
    } else if ((e.key === 'Enter' || e.key === 'Tab') && !e.metaKey && !e.ctrlKey && !e.altKey) {
      e.preventDefault(); e.stopPropagation();
      pickAt(atSel);
    }
  }, true);
  ta.addEventListener('paste', (e) => {
    const f = mediaFrom(e.clipboardData);
    if (!f) return;
    e.preventDefault();
    back = ta;
    attach(f);
  });
  ta.addEventListener('dragover', (e) => { if ([...(e.dataTransfer?.items || [])].some((i) => i.kind === 'file')) e.preventDefault(); });
  ta.addEventListener('drop', (e) => {
    const f = e.dataTransfer?.files?.[0];
    if (!f) return;
    e.preventDefault();
    ta.focus();
    back = ta;
    attach(f);
  });
}

export { W };
// --- end web-writing ---

// ---------------------------------------------------------------- web 0.78
/** --- web 0.78 --- The Aa formatting row under the editor `ta`, built
    into `host` (www/format-row.js, loaded on first use). */
export async function mountFormat(host, ta) {
  const m = await import('./format-row.js');
  let storage = null;
  try { storage = window.localStorage; } catch { /* private mode: the row starts closed */ }
  m.mountFormatRow(host, () => ta, {
    formatEdit: format_edit,
    toast: (t) => toast(esc(t), 3600),
    insert: (el, text) => insertText(el, text),
    esc,
    storage,
    menu: (choices, pick) => {
      const s = openSheet(`<h4>Size the image</h4>
        ${choices.map((c) => `<button type="button" class="w-opt" data-k="${esc(c.kind)}">${esc(c.label)}</button>`).join('')}
        <div class="w-row"><span class="w-flex"></span><button type="button" data-x="no">Cancel</button></div>`, { label: 'Image size' });
      s.onclick = (e) => {
        const b = e.target.closest('[data-k], [data-x]');
        if (!b) return;
        closeSheet();
        if (b.dataset.k) pick(b.dataset.k);
      };
    },
  });
}

/** --- web 0.78 --- The TK position warning over the editor (`host`), for
    the open post `c`: shown while this edit would move a generated
    scope's AI label (the desktop's words). It blocks nothing. */
export function tkWarning(host, c) {
  if (!host) return;
  const w = c?.tk_warning || '';
  host.hidden = !w;
  if (host.textContent !== w) host.textContent = w;
}
