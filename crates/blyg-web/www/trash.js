// --- web 0.78 --- The Subscriptions screen's trash group (studio 0.78,
// contract 7.5.0), as the desktop draws it (reading/trash.rs): "Trash · N",
// "deleted after 30 days", each source with what it kept and the days
// left, Restore, and Delete now asked twice.
//
// `trashState` decides from the Rust's view (`wr_trash_view`, built from
// blyg-core's `trash`): hidden while the blyg keeps no trash or it is
// empty, and no buttons for a sign-in that can't restore and delete. The
// oracle (oracles/trash.oracle.mjs) judges it; `trashHtml` only draws it.

export const RESTORE = 'Restore';
export const PURGE = 'Delete now';

/** The group to draw for `view` (`{served, writes, entries, note,
    purge_confirm}`), with `confirming` the id whose Delete now was pressed
    once. */
export function trashState(view, { confirming = null } = {}) {
  const entries = view && view.served && Array.isArray(view.entries) ? view.entries : [];
  const hidden = entries.length === 0;
  return {
    hidden,
    title: `Trash · ${entries.length}`,
    note: view?.note ?? '',
    rows: entries.map((e) => ({
      id: e.id,
      name: e.name,
      line: e.line,
      buttons: view.writes
        ? [
            { act: 'trash_restore', label: RESTORE },
            { act: 'trash_purge', label: confirming === e.id ? view.purge_confirm : PURGE, confirm: confirming === e.id },
          ]
        : [],
    })),
  };
}

/** The group's HTML (`esc` escapes text). */
export function trashHtml(state, esc) {
  if (state.hidden) return '';
  const row = (r) => `<div class="wr-row wr-trash-row" data-trash="${esc(r.id)}">
      <div class="wr-grow"><b>${esc(r.name)}</b><small class="wr-muted">${esc(r.line)}</small></div>
      ${r.buttons.map((b) => `<button type="button" class="wr-mini${b.confirm ? ' wr-danger' : ''}" data-trash-act="${b.act}" data-id="${esc(r.id)}">${esc(b.label)}</button>`).join('')}
    </div>`;
  return `<section class="wr-trash" aria-label="Trash">
    <h4 class="wr-group">${esc(state.title)} <small class="wr-muted">${esc(state.note)}</small></h4>
    ${state.rows.map(row).join('')}
  </section>`;
}
