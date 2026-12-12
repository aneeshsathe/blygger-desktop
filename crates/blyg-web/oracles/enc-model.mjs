// An independent model of the Rust `enc` (crates/blyg-web/src/api.rs and
// crates/blyg-core/src/api/mod.rs), written from the WHATWG URL Standard's
// application/x-www-form-urlencoded byte serializer
// (https://url.spec.whatwg.org/#concept-urlencoded-byte-serializer), which
// `url::form_urlencoded::byte_serialize` implements, plus the one change
// `enc` makes: the serializer's `+` for a space becomes `%20`.
//
// So: the id's UTF-8 bytes; `*`, `-`, `.`, `_`, ASCII digits and letters
// stay as they are; a space is `%20`; every other byte is `%` and two
// upper-case hex digits. It reads none of the Rust and none of net.js.
//
// Its match to the Rust is a premise, not a proof (ORC-014): the table in
// enc-vectors.json is checked against this model by the `enc-model` law in
// api-path.oracle.mjs, and against both Rust copies by
// crates/blyg-web/tests/enc_vectors.rs and
// crates/blyg-core/src/api/dot_id_tests.rs. A change to either side that
// the table sees fails one of the three.

const KEEP = /^[*\-._0-9A-Za-z]$/;

export function encModel(id) {
  let out = '';
  for (const b of new TextEncoder().encode(id)) {
    const c = String.fromCharCode(b);
    if (b < 0x80 && KEEP.test(c)) out += c;
    else if (b === 0x20) out += '%20';
    else out += '%' + b.toString(16).toUpperCase().padStart(2, '0');
  }
  return out;
}

/** An id made only of dots (`.`, `..`, `...`): `enc` leaves it as it is,
    so it would be a dot segment. The Rust refuses to build a request with
    one, and L3's domain leaves it out. */
export const dotOnly = (id) => /^\.+$/.test(id);
