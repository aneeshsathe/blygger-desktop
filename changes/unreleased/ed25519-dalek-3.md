section: Security

- **The updater's signature check moves to `ed25519-dalek` 3, which clears
  RUSTSEC-2026-0620 at the root instead of recording it.** The advisory is an
  arithmetic bug in `curve25519-dalek`'s AVX-512 backend, where a scalar
  multiplication over an attacker-chosen point can give a wrong answer, so a
  valid signature under an attacker-chosen public key can read as invalid.
  Burrow was not exposed: 4.1.3 selects that backend only on a nightly
  compiler, `rust-toolchain.toml` pins stable, the macOS builds are ARM, and
  the updater checks against a public key built into the binary rather than
  one an attacker supplies. The fix (`curve25519-dalek >= 5.1.0`) is out of
  reach for `ed25519-dalek` 2, which requires `^4`, so
  `crates/blyg-app/src/update/verify.rs` now verifies through
  `ed25519-dalek` 3 and `curve25519-dalek` 5.1.0, and `deny.toml` no longer
  carries the advisory's id.
- **Nothing about a published release changes, and a check now says so.** The
  key format (a raw 32-byte Ed25519 public key, base64, in
  `RELEASE_PUBLIC_KEY_B64`) and the signature format (the raw 64 bytes of
  `SHA256SUMS.sig`, as OpenSSL 3 writes them) are unchanged, so every
  installed copy keeps verifying every release it could verify before.
  `update/verify_tests.rs` holds that to fixed committed bytes: the embedded
  key's 32 bytes come back out identical, a signature made by
  `ed25519-dalek` 2 over a fixed `SHA256SUMS` line still verifies, and a
  tampered `SHA256SUMS` or a signature from another key is still refused.
