// --- web 0.80 --- Stub on a selected passage, made by the blyg (studio
// 0.80.0): select text in a post, then Reply, and the blyg makes a stub
// quoting just that passage (`createItem {mode: "response", source,
// selection}`), checked against the snapshot publish will check. A passage
// it can't match (a selection across a formula, or wider than the post's
// text) falls back to the stub on the whole post, with studio's note to
// choose the passage in the stub editor. With nothing selected, in the
// demo, offline or on your own post, the stub is made here as before
// (src/read_api.rs `reply_to`).
//
// The requests and the answers are Burrow's Rust (src/read_api.rs
// `rd_stub_request`, `rd_stub_whole_request`, `rd_stub_answer`); this
// sequences them. Pure: what it needs comes in `deps`, so
// oracles/stub.oracle.mjs runs it against a model blyg.

/**
 * Stub on reading post `key`, quoting `passage`.
 * `deps`: `{ B, call, note }` — the Burrow, live.js `call` (same-origin
 * /api/ only), and a function that shows a note (plain text).
 * Resolves to `{ id, whole }` (the blyg's draft, now in the store;
 * `whole`: it fell back to the whole post, and said so), `{ local: true }`
 * (make it here), `{ signIn: true }` or `{ error }` (its words).
 */
export async function stubOnBlyg(key, passage, { B, call, note }) {
  const o = JSON.parse(B.rd_stub_request(key, passage ?? ''));
  if (!o.req) return { local: true };
  let r = await call(o.req.method, o.req.path, o.req.body);
  if (r.status === 401) return { signIn: true };
  let whole = false;
  if (r.status < 200 || r.status >= 300) {
    // Not matched (or refused): the whole post, once, saying why.
    const w = JSON.parse(B.rd_stub_whole_request(key));
    if (!w.req) return { local: true };
    note(w.toast);
    whole = true;
    r = await call(w.req.method, w.req.path, w.req.body);
    if (r.status === 401) return { signIn: true };
  }
  const a = JSON.parse(B.rd_stub_answer(r.status, r.body));
  if (a.error) return { error: a.error.text || 'The blyg refused it' };
  return { id: a.id, whole };
}

/**
 * What to show once the stub `o` (from `stubOnBlyg`) is made: null when
 * there's nothing to add, as after a fallback, whose note (that the stub
 * quotes the whole post) must stay the last thing shown, as studio's does
 * (the 0.34.0 web pass, I2).
 */
export function stubSaid(o) {
  if (!o.id || o.whole) return null;
  return 'A stub quoting that passage';
}
