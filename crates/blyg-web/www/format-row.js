// --- web 0.78 --- The Aa formatting row (studio 0.78, `more-tools.tsx`):
// bold, italic, link, strike, superscript, subscript, highlight, a task
// list, a table, a blockquote and a code block (studio 0.80's tool row has
// those two) and an image's size, in studio's order, with its labels
// and tooltips (without the key hints, as the desktop's row has them).
//
// Each button's edit is the desktop's own transform, compiled into the
// wasm (`format_edit`, crates/blyg-web/src/web_format.rs over
// crates/blyg-app/src/app/format_text.rs): this file only applies the one
// replacement it answers, as one undoable edit (the browser's insertText,
// so ⌘Z takes it back whole), then selects what it says. A button that
// can't act says why in studio's words (a toast) and changes nothing.
// Whether the row is open is kept in this browser (`OPEN_KEY`).
//
// The oracle (oracles/format-row.oracle.mjs) judges `press` against the
// wasm's answer on a model textarea.

export const OPEN_KEY = 'burrow-web.formatRowOpen';

/** The row, in studio's order: [kind, glyph, tooltip, name for a screen
    reader]. */
export const TOOLS = [
  ['bold', '<b>B</b>', 'Bold', 'bold'],
  ['italic', '<i>I</i>', 'Italic', 'italic'],
  ['link', '<u>a</u>', 'Link the selection', 'link'],
  ['strike', '<s>S</s>', 'Strike through: ~~text~~', 'strikethrough'],
  ['sup', 'x<sup>2</sup>', 'Superscript: x^2^ (no spaces inside)', 'superscript'],
  ['sub', 'x<sub>2</sub>', 'Subscript: H~2~O (no spaces inside)', 'subscript'],
  ['mark', '<mark>H</mark>', 'Highlight: ==text==', 'highlight'],
  ['task', '☐', 'Make the lines a task list; press again to tick, again to clear', 'task list'],
  ['table', '▦', 'Insert a table, or turn selected tab-separated lines (a spreadsheet paste) into one', 'table'],
  ['quote', '❝', 'Blockquote the selected lines with > : an ordinary quote, not a verified quote of an item. Press again to take it off', 'blockquote'],
  ['code', '{ }', 'Put the selected lines in a code block, or start an empty one', 'code block'],
  ['image-size', '⤢', 'Size the image under the cursor', 'image size'],
];

/** The image size's choices: [kind, label, what it means]. */
export const SIZES = [
  ['image-small', '▫ 33%', 'small, a third of the width'],
  ['image-medium', '◻ 66%', 'medium, two thirds'],
  ['image-full', '⬜ full', 'full width'],
];

export const TOGGLE_TIP = { closed: 'More formatting: bold, italic, strike, sup, sub, highlight, tasks, tables, quotes, code blocks, image size', open: 'Fewer formatting buttons' };

/** Whether the row is open in this browser (closed until opened once). */
export function rowOpen(storage) {
  try { return storage?.getItem(OPEN_KEY) === '1'; } catch { return false; }
}
export function setRowOpen(storage, open) {
  try { storage?.setItem(OPEN_KEY, open ? '1' : '0'); } catch { /* private mode */ }
}

/** Put `edit` (`{from, to, insert, start, end}`, UTF-16) into `ta` as one
    undoable edit: select from..to, insert (`insert(ta, text)`, the
    browser's insertText), then select start..end. */
export function applyEdit(ta, edit, insert) {
  ta.setSelectionRange(edit.from, edit.to);
  insert(ta, edit.insert);
  ta.setSelectionRange(edit.start, edit.end);
}

/** Press `kind` on `ta`: `formatEdit(kind, text, from, to)` is the wasm's
    answer (a JSON string). Returns what happened: `{edit}` or
    `{refused}`. */
export function press(kind, ta, { formatEdit, toast, insert }) {
  const a = Math.min(ta.selectionStart, ta.selectionEnd);
  const b = Math.max(ta.selectionStart, ta.selectionEnd);
  const out = JSON.parse(formatEdit(kind, ta.value, a, b));
  if (out.refused !== undefined) {
    if (out.refused) toast(out.refused);
    return { refused: out.refused };
  }
  applyEdit(ta, out, insert);
  return { edit: out };
}

/** The toggle and (when open) the row, as HTML. */
export function rowHtml(open, esc) {
  const toggle = `<button type="button" class="fmt-toggle" data-fmt-toggle aria-expanded="${open}" title="${esc(open ? TOGGLE_TIP.open : TOGGLE_TIP.closed)}">Aa ${open ? '▴' : '▾'}</button>`;
  if (!open) return toggle;
  return `${toggle}<div class="fmt-row" role="toolbar" aria-label="Formatting">${TOOLS.map(([k, glyph, tip, name]) =>
    `<button type="button" data-fmt="${k}" title="${esc(tip)}" aria-label="${esc(name)}">${glyph}</button>`).join('')}</div>`;
}

/** Build the row into `host` for the textarea `ta()`. `deps`: `formatEdit`
    (the wasm export), `toast`, `insert` (core.js `insertText`), `esc`,
    `menu(choices, pick)` (a sheet of choices), `storage`. */
export function mountFormatRow(host, ta, deps) {
  const draw = () => { host.innerHTML = rowHtml(rowOpen(deps.storage), deps.esc); };
  draw();
  // A press must not take the caret (or the phone's keyboard) away.
  host.addEventListener('mousedown', (e) => { if (e.target.closest('button')) e.preventDefault(); });
  host.addEventListener('click', (e) => {
    if (e.target.closest('[data-fmt-toggle]')) { setRowOpen(deps.storage, !rowOpen(deps.storage)); draw(); return; }
    const b = e.target.closest('[data-fmt]');
    if (!b) return;
    const el = ta();
    if (!el) return;
    if (b.dataset.fmt === 'image-size') {
      deps.menu(SIZES.map(([k, label, what]) => ({ kind: k, label: `${label}: ${what}` })), (k) => { el.focus(); press(k, el, deps); });
      return;
    }
    el.focus();
    press(b.dataset.fmt, el, deps);
  });
  return { draw };
}
