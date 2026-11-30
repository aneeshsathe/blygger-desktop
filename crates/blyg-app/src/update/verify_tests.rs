//! The release key's encoding, and signatures made by another
//! implementation, checked against fixed committed bytes.
//!
//! Most of this file holds on both sides of the ed25519-dalek 2 -> 3 port by
//! design: it says the bytes Burrow ships keep their meaning. That is why
//! `the_updater_stays_off_the_vulnerable_curve25519_line` is here too — it is
//! the one test that is red before the port, and it keeps the updater's
//! signature check off the curve25519-dalek 4.x line for good.
//!
//! Why fixed bytes and not a key pair made inside the test: a key generated
//! here, signed here and verified here proves only that the library agrees
//! with itself. If `VerifyingKey::from_bytes` ever read its 32 bytes
//! differently, the embedded key would load as a *different, valid* key,
//! every test that generates its own material would still pass, and every
//! installed copy of Burrow would reject every real release. So the
//! fixtures below are fixed: the exact bytes the shipped app embeds, and a
//! signature produced by a *different* implementation over fixed content.

use std::path::{Path, PathBuf};

// `Engine`, so `B64.encode`/`B64.decode` resolve, comes with the glob.
use super::*;

const B64: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::STANDARD;

/// An invented key pair and a signature it made over fixed content. Produced
/// by **ed25519-dalek 2.2.0** (the version Burrow shipped up to 0.29.2) from
/// the fixed seed `[0x5a; 32]`, so this fixture crosses the version boundary:
/// it is the old library's output checked by the new one. Throwaway key
/// material, never a release key.
const FIXTURE_A_PUB: &str = "DXVQdU4IAKXSN+71gmA1dmubPloVhoqUCrKJlYeI47A=";
const FIXTURE_A_SIG: &str =
    "7PAx2pLR4YWYHnImaDDaLYA4QHePlstjegJqRdmRprBVSa5mh/prlYFXRm+99QcpEpOixJBGgeybICxNJuUxCg==";

/// A second invented key pair, from the seed `[0xa5; 32]`, and its signature
/// over the same content: the wrong-key case.
const FIXTURE_B_PUB: &str = "KeWDOpFaZCmk46eUhHXDOO9Dbrgr6JyS8FlwRAPbnVU=";
const FIXTURE_B_SIG: &str =
    "j2NcQMGRIeXLGKHN6nAeLw+ahG4MGQNVKiSmjf6E+rxgmueOwkh9Db1cURy9w4lEwH5vFf2ysvE8AXGdtGl3Ag==";

/// The exact bytes both fixtures were signed over: one `shasum -a 256` line,
/// as `SHA256SUMS` holds it.
const FIXTURE_SUMS: &[u8] =
    b"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  Burrow-9.9.9-macos-universal.zip\n";

fn sig_bytes(b64: &str) -> Vec<u8> {
    B64.decode(b64).expect("the fixture signature is base64")
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    let p = repo_root().join(path);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// Every version a `Cargo.lock` holds for one package name.
fn locked_versions(lock: &str, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for block in lock.split("[[package]]") {
        let mut n = None;
        let mut v = None;
        for line in block.lines() {
            if let Some(rest) = line.strip_prefix("name = \"") {
                n = rest.strip_suffix('"');
            } else if let Some(rest) = line.strip_prefix("version = \"") {
                v = rest.strip_suffix('"');
            }
        }
        if n == Some(name) {
            out.push(v.unwrap_or("?").to_string());
        }
    }
    out
}

/// RUSTSEC-2026-0620 is an arithmetic bug in curve25519-dalek's AVX-512
/// backend: on it, a scalar multiplication over an attacker-chosen point can
/// give a wrong answer, so a valid signature under an attacker-chosen key can
/// read as invalid. It is fixed in curve25519-dalek >= 5.1.0, and
/// `ed25519-dalek` 2 cannot take that — it requires `curve25519-dalek ^4`.
/// So the crate that checks a release's signature stays on `ed25519-dalek` 3
/// and the 5.x curve: this test, not only the `deny` job, says so, because
/// CI runs `cargo deny check advisories` on a lockfile change, weekly and on
/// main, while this runs on every PR.
#[test]
fn the_updater_stays_off_the_vulnerable_curve25519_line() {
    let manifest = read("crates/blyg-app/Cargo.toml");
    let dep = manifest
        .lines()
        .find(|l| l.starts_with("ed25519-dalek = "))
        .expect("blyg-app depends on ed25519-dalek");
    assert!(
        dep.contains("version = \"3\""),
        "the updater's Ed25519 crate must stay at 3.x (curve25519-dalek ^5), not: {dep}"
    );
    assert!(
        !dep.contains("\"std\""),
        "ed25519-dalek 3 has no `std` feature; `alloc` is what 2.x's `std` pulled in: {dep}"
    );

    let lock = read("Cargo.lock");
    let curve = locked_versions(&lock, "curve25519-dalek");
    assert!(
        !curve.is_empty(),
        "curve25519-dalek should be in Cargo.lock (the updater verifies signatures with it)"
    );
    for v in &curve {
        let major = v.split('.').next().unwrap_or("");
        assert_eq!(
            major, "5",
            "curve25519-dalek {v} is locked, but only 5.x is clear of RUSTSEC-2026-0620 \
             (4.x cannot be patched: 4.2.0 is yanked). Locked: {curve:?}"
        );
    }
    let dalek = locked_versions(&lock, "ed25519-dalek");
    for v in &dalek {
        assert!(
            v.starts_with("3."),
            "ed25519-dalek {v} is locked; 2.x pins curve25519-dalek ^4. Locked: {dalek:?}"
        );
    }
}

/// The key the shipped app embeds must load *and come back out* as the same
/// 32 bytes. A library that read those bytes differently would still give a
/// valid key, and only this re-serialisation catches it.
#[test]
fn the_embedded_release_key_round_trips_to_the_same_bytes() {
    let raw = B64
        .decode(RELEASE_PUBLIC_KEY_B64)
        .expect("RELEASE_PUBLIC_KEY_B64 is base64");
    assert_eq!(raw.len(), 32, "a raw Ed25519 public key is 32 bytes");

    let key = release_key();
    assert_eq!(
        key.to_bytes().as_slice(),
        raw.as_slice(),
        "the parsed key's bytes are the embedded bytes, in the same order"
    );
    assert_eq!(
        B64.encode(key.to_bytes()),
        RELEASE_PUBLIC_KEY_B64,
        "re-encoding the embedded key gives the constant back"
    );
    // And the same key, taken the long way round, is the same key.
    let again = parse_public_key(&B64.encode(key.to_bytes())).expect("re-encoded key parses");
    assert_eq!(again.to_bytes(), key.to_bytes());
}

/// A fixture signature made by ed25519-dalek 2 verifies here. Both the key
/// and the signature are fixed bytes, so this fails if either encoding moved.
#[test]
fn a_signature_made_by_the_old_library_still_verifies() {
    let a = parse_public_key(FIXTURE_A_PUB).expect("fixture A's key parses");
    assert_eq!(
        B64.encode(a.to_bytes()),
        FIXTURE_A_PUB,
        "fixture A's key round-trips"
    );
    verify_sums_signature(&a, FIXTURE_SUMS, &sig_bytes(FIXTURE_A_SIG))
        .expect("the fixture signature verifies");

    let b = parse_public_key(FIXTURE_B_PUB).expect("fixture B's key parses");
    verify_sums_signature(&b, FIXTURE_SUMS, &sig_bytes(FIXTURE_B_SIG))
        .expect("fixture B's signature verifies under fixture B's key");
}

/// The test that tells a working check from a no-op: a changed `SHA256SUMS`
/// is refused. Neuter `verify_sums_signature` and this is what fails.
#[test]
fn a_tampered_sums_is_refused() {
    let a = parse_public_key(FIXTURE_A_PUB).unwrap();
    let sig = sig_bytes(FIXTURE_A_SIG);

    // One flipped bit anywhere in the signed bytes.
    for i in [0usize, 31, FIXTURE_SUMS.len() - 1] {
        let mut bad = FIXTURE_SUMS.to_vec();
        bad[i] ^= 1;
        assert!(
            verify_sums_signature(&a, &bad, &sig).is_err(),
            "a flipped bit at {i} must be refused"
        );
    }
    // A line added, a byte dropped, nothing at all.
    let mut extra = FIXTURE_SUMS.to_vec();
    extra.extend_from_slice(
        b"0000000000000000000000000000000000000000000000000000000000000000  evil.zip\n",
    );
    assert!(verify_sums_signature(&a, &extra, &sig).is_err(), "appended");
    assert!(
        verify_sums_signature(&a, &FIXTURE_SUMS[..FIXTURE_SUMS.len() - 1], &sig).is_err(),
        "truncated"
    );
    assert!(verify_sums_signature(&a, b"", &sig).is_err(), "empty");

    // A changed signature, and a signature of the wrong shape.
    let mut bad_sig = sig.clone();
    bad_sig[0] ^= 1;
    assert!(verify_sums_signature(&a, FIXTURE_SUMS, &bad_sig).is_err());
    assert!(
        verify_sums_signature(&a, FIXTURE_SUMS, &sig[..63]).is_err(),
        "63 bytes"
    );
    assert!(
        verify_sums_signature(&a, FIXTURE_SUMS, FIXTURE_A_SIG.as_bytes()).is_err(),
        "base64 text"
    );
}

/// A signature from another key is refused, including by the embedded
/// release key. This is the other half of "not a no-op".
#[test]
fn a_signature_from_another_key_is_refused() {
    let a = parse_public_key(FIXTURE_A_PUB).unwrap();
    let b = parse_public_key(FIXTURE_B_PUB).unwrap();

    assert!(
        verify_sums_signature(&a, FIXTURE_SUMS, &sig_bytes(FIXTURE_B_SIG)).is_err(),
        "key A must not accept key B's signature"
    );
    assert!(
        verify_sums_signature(&b, FIXTURE_SUMS, &sig_bytes(FIXTURE_A_SIG)).is_err(),
        "key B must not accept key A's signature"
    );
    assert!(
        verify_sums_signature(&release_key(), FIXTURE_SUMS, &sig_bytes(FIXTURE_A_SIG)).is_err(),
        "the release key must not accept a throwaway key's signature"
    );
}
