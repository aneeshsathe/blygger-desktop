// The Blyg hub: one plain, labelled list of what isn't about the post in
// front of you, in both layouts. On a phone it's the fourth tab (Blyg); on
// a desk, the Blyg view beside Posts and Reading (⌃3). Each row opens the
// screen it names: the blyg's settings (writing.js), responses, hoppers,
// the address book, catch up, signals and count as read (--- web reading ---),
// subscriptions, peek and history (web-reading.js), the shelf (the
// layout's own). The theme is chosen right here; the demo's offline switch
// and reset sit at the end.
//
// It's drawn only while it's on screen, through `draw()` (a redraw that
// changes nothing costs a string compare), and never on a keystroke.

import { $, S, esc, draw, applyTheme } from './core.js';
import { go } from './web-reading.js';
import * as Wr from './writing.js';
import { KEYS } from './keys.js';
import { MOUNT } from './net.js';

const use = {}; // per layout: { shelf(), offline(), reset() }
/** --- web reading --- the screens whose module loads when first opened. */
const LAZY = { signals: './signals.js', contacts: './address-book.js', countread: './count-read.js' };
/** A layout hands over what is its own (the shelf sheet, the demo's switches). */
export function hubUse(layout, fns) { use[layout] = fns; }

const row = (act, icon, label, sub, key = '') =>
  `<button type="button" class="hub-row" data-hub="${act}"><span class="hub-ico" aria-hidden="true">${icon}</span>`
  + `<span class="hub-l"><b>${label}</b><small>${sub}</small></span>${key ? `<kbd class="hub-key">${key}</kbd>` : ''}<span class="hub-go" aria-hidden="true">›</span></button>`;

/** --- parity WP10 --- The studio's "download backup" (more.tsx:179-191):
    a plain download of {mount}/studio/backup, on this page's own origin, so
    the owner's studio session (all that route takes) goes with it. The
    same path as `api::backup_url`. With the studio's beta note
    (more.tsx:186-190), naming this page's blyg. */
const backupRow = () =>
  `<a class="hub-row" data-hub-link="backup" href="${esc(`${MOUNT}/studio/backup`)}" download><span class="hub-ico" aria-hidden="true">⤓</span>`
  + `<span class="hub-l"><b>Download backup</b><small>every post, version, setting and file, as one .tar</small>`
  + `<small class="hub-beta">Beta: may not work properly on large blygs due to read limits. Use <code>npm run backup -- --base ${esc(location.origin)}</code> from your deployment checkout instead: it makes the same archive through wrangler, one request per file, so the limit does not apply.</small></span><span class="hub-go" aria-hidden="true">›</span></a>`;

/** --- web setup --- The studio's banner (setup.tsx `SetupBanner`): the
    setup walk for a blyg that hasn't done it, or what's new since the
    owner last looked (src/web_setup.rs `w_setup_offer`). Its walk loads
    when it is opened. */
function setupBanner() {
  const o = JSON.parse(S.B.w_setup_offer());
  if (!o) return '';
  return `<section class="hub-setup" aria-label="${o.kind === 'new' ? 'What’s new' : 'Setup'}"><p>${esc(o.line)}</p>
    <div class="hub-acts"><button type="button" class="hub-btn pri" data-hub="setup-open" data-new="${o.kind === 'new'}">${esc(o.open)}</button>
    <button type="button" class="hub-btn" data-hub="setup-dismiss">${esc(o.dismiss)}</button></div></section>`;
}

function html(V) {
  const live = V.mode === 'live';
  const off = S.B.is_offline();
  const desk = S.layout === 'desk';
  const themes = S.themes.map((t) => {
    const on = t.id === S.theme?.id;
    return `<button type="button" class="hub-theme${on ? ' on' : ''}" data-theme="${esc(t.id)}" aria-pressed="${on}">${on ? '<span aria-hidden="true">✓</span> ' : ''}${esc(t.name)}<small>${esc(t.family)} · ${t.dark ? 'dark' : 'light'}</small></button>`;
  }).join('');
  return `<div class="hub">
    ${setupBanner()}
    <p class="hub-mode"><span class="modebadge ${V.mode}">${live ? 'Live' : 'Demo'}</span> ${esc(V.mode_label)} · <span class="hub-sync">${esc(V.sync)}</span></p>
    <section aria-labelledby="hub-h1"><h3 class="hub-h" id="hub-h1">Your blyg</h3>
      ${row('settings', '⚙', 'Settings', 'Profile, mode, look, menus, AI and more, as the studio sets them')}
      ${row('mentions', '↩', 'Responses', 'Inbound and outbound responses, accepting Webmentions')}
      ${row('hoppers', '⊕', 'Hoppers', 'Create, rename, describe, make public, delete')}
      ${live && !(S.B.wr_ops_known() && !S.B.wr_can('listStaleThreads')) ? row('updates', '↻', 'Stale Refs', 'Quotes whose sources changed: refresh them, quote refresh, the editorial queue') : ''}
      ${live ? row('access', '🔑', 'Client access', 'Tools that act as you: create a manual token, revoke one or all') : ''}
      ${row('contacts', '@', 'Address book', 'The people you mention as @handle: add one, remove one')}
      ${S.B.w_dictionary_served() ? row('dictionary', '✓', 'Dictionary', 'The words spellchecking accepts: yours, and the sets installed') : ''}
      ${live && MOUNT !== null ? backupRow() : ''}
    </section>
    <section aria-labelledby="hub-h2"><h3 class="hub-h" id="hub-h2">Reading</h3>
      ${row('subscribe', '＋', 'Subscribe', 'Follow a blyg or a feed, after a preview')}
      ${row('subs', '☷', 'Subscriptions', 'Pause, rename, blogroll, resync, OPML import and export')}
      ${row('peek-url', '⌕', 'Peek at a post', 'Read a post from a blyg you don’t follow')}
      ${row('history', '⟲', 'History', 'The posts you peeked at')}
      ${row('catchup', '⇡', 'Catch up', 'The conversation the post you opened carries, oldest first')}
      ${row('signals', '⇅', 'Signals', 'What you marked more or less like this, collected and responded to')}
      ${row('countread', '◉', 'Count as read', 'When a post counts as read: seen, opened, or only when you mark it')}
      ${row('agentic-settings', '✦', 'Agentic feed', 'Who writes it, how often, its prompt, hiding the tab')}
    </section>
    <section aria-labelledby="hub-h3"><h3 class="hub-h" id="hub-h3">Writing</h3>
      ${row('shelf', '📚', 'Saved', 'Posts you keep at hand, in your order', desk ? KEYS.saved : '')}
    </section>
    <section aria-labelledby="hub-h4"><h3 class="hub-h" id="hub-h4">Theme</h3>
      <div class="hub-themes" role="group" aria-label="Theme">${themes}</div>
    </section>
    ${live ? '' : `<section aria-labelledby="hub-h5"><h3 class="hub-h" id="hub-h5">The demo</h3>
      <div class="hub-acts"><button type="button" class="hub-btn" data-hub="offline" aria-pressed="${off}"><span aria-hidden="true">⇅</span> ${off ? 'Go online' : 'Go offline'}</button>
      <button type="button" class="hub-btn" data-hub="reset"><span aria-hidden="true">↺</span> Reset sample data</button></div>
      <p class="hub-note">Invented sample posts, kept in this browser. Nothing is sent anywhere.</p>
    </section>`}
  </div>`;
}

/** Draw the hub into `host` from the layout's view `V` (only while it's
    on screen). */
export function drawHub(host, V) {
  if (!host || !S.B || !V) return;
  draw(host, html(V));
  if (!host._hub) {
    host._hub = true;
    host.addEventListener('click', (e) => {
      const t = e.target.closest('[data-theme]');
      if (t) { applyTheme(t.dataset.theme, [document.documentElement]); for (const f of ['#pv', '#p-pv']) { const el = $(f); if (el) el._shown = null; } S.render(); return; }
      const b = e.target.closest('[data-hub]');
      if (!b) return;
      const act = b.dataset.hub;
      const mine = use[S.layout] || {};
      if (act === 'settings') Wr.openSettings();
      else if (act === 'setup-open') import('./setup-walk.js').then((m) => m.openWalk({ onlyNew: b.dataset.new === 'true' }));
      else if (act === 'setup-dismiss') import('./setup-walk.js').then((m) => m.dismissWalk());
      else if (act === 'dictionary') Wr.openSettings({ section: 'dictionary' }); // --- web reading --- its card
      // --- web reading --- the studio's reading screens, each its own
      // module, loaded when first asked for (not at start).
      else if (act === 'catchup') import('./catch-up.js').then((m) => m.catchUpOpen());
      else if (LAZY[act]) import(LAZY[act]).then(() => go(act));
      else if (act === 'shelf') mine.shelf?.();
      else if (act === 'offline') mine.offline?.();
      else if (act === 'reset') mine.reset?.();
      else go(act);
    });
  }
}
