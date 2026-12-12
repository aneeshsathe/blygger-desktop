//! --- settings 0.78 --- Studio 0.78's `socialAvatar` and `linksBlogroll`
//! on `SiteConfig`: read when the blyg reports them, absent (`None`) when
//! it doesn't, and written only when changed (a settings write is partial,
//! skill `capability-gating`).
//!
//! # The law
//!
//! **A write names exactly what changed.** For every pair of settings as
//! last read (`base`) and as edited (`next`), over the two new keys and
//! two older ones beside them, `next.patch(&base)` holds a key iff its
//! value differs from `base`'s, with `next`'s value; a key the blyg never
//! reported and Burrow didn't set is never sent.
//!
//! It runs on fixed seeds and one fresh seed per run; a failure prints the
//! seed and the line that replays it. A mutant that sends every key is
//! shown failing it.

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestRng, TestRunner};
use serde_json::{Map, Value, json};

use super::{LINKS_BLOGROLL_LABEL, SOCIAL_AVATAR_HINT, SOCIAL_AVATAR_LABEL, SiteConfig};

#[test]
fn the_two_keys_are_read_from_studio_settings() {
    let c: SiteConfig = serde_json::from_value(json!({
        "socialAvatar": true,
        "linksBlogroll": false,
        "linksOpml": true,
    }))
    .unwrap();
    assert_eq!(c.social_avatar, Some(true));
    assert_eq!(c.links_blogroll, Some(false));
    // A studio before 0.78 doesn't report them: nothing to show or send.
    let old: SiteConfig = serde_json::from_value(json!({ "linksOpml": true })).unwrap();
    assert_eq!(old.social_avatar, None);
    assert_eq!(old.links_blogroll, None);
    assert!(old.patch(&old).is_empty());
}

#[test]
fn turning_one_off_sends_that_key_alone() {
    let base: SiteConfig = serde_json::from_value(json!({
        "socialAvatar": true, "linksBlogroll": false, "linksOpml": true, "hopperFeeds": false,
    }))
    .unwrap();
    let mut next = base.clone();
    next.social_avatar = Some(false);
    let p = next.patch(&base);
    assert_eq!(Value::Object(p), json!({ "socialAvatar": false }));
    let mut next = base.clone();
    next.links_blogroll = Some(true);
    assert_eq!(
        Value::Object(next.patch(&base)),
        json!({ "linksBlogroll": true })
    );
}

#[test]
fn the_labels_are_the_studios() {
    // studio 0.78.2 `src/ui/settings.tsx` (other repo: blygger-studio).
    assert_eq!(
        SOCIAL_AVATAR_LABEL,
        "Use the avatar in link previews of posts with no image"
    );
    assert_eq!(
        SOCIAL_AVATAR_HINT,
        "Off, a post with no image of its own shares as a text card. Either way the avatar \
         shows as a small thumbnail, never the large banner."
    );
    assert_eq!(
        LINKS_BLOGROLL_LABEL,
        "Each blog in your blogroll as its own link"
    );
}

// ------------------------------------------------------------ the law

const KEYS: [&str; 4] = ["socialAvatar", "linksBlogroll", "linksOpml", "hopperFeeds"];

fn config(v: [Option<bool>; 4]) -> SiteConfig {
    SiteConfig {
        social_avatar: v[0],
        links_blogroll: v[1],
        links_opml: v[2],
        hopper_feeds: v[3],
        ..SiteConfig::default()
    }
}

/// What the model says a write holds: each key whose value changed.
fn model(base: [Option<bool>; 4], next: [Option<bool>; 4]) -> Map<String, Value> {
    let mut out = Map::new();
    for (i, k) in KEYS.iter().enumerate() {
        if base[i] != next[i] {
            out.insert((*k).into(), next[i].map_or(Value::Null, Value::Bool));
        }
    }
    out
}

fn flags() -> impl Strategy<Value = [Option<bool>; 4]> + Clone {
    proptest::array::uniform4(proptest::option::of(any::<bool>()))
}

const FIXED_SEEDS: &[u64] = &[1, 2, 3, 0x0078_0002];

fn fresh_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(7)
}

fn runner(seed: u64) -> TestRunner {
    let mut bytes = [0u8; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    TestRunner::new_with_rng(
        Config {
            cases: 300,
            failure_persistence: None,
            ..Config::default()
        },
        TestRng::from_seed(RngAlgorithm::ChaCha, &bytes),
    )
}

type Patch = fn(&SiteConfig, &SiteConfig) -> Map<String, Value>;

fn law(patch: Patch, seed: u64) -> Result<(), String> {
    runner(seed)
        .run(&(flags(), flags()), |(b, n)| {
            let got = patch(&config(n), &config(b));
            let want = model(b, n);
            let ours: Map<String, Value> = got
                .into_iter()
                .filter(|(k, _)| KEYS.contains(&k.as_str()))
                .collect();
            if ours == want {
                Ok(())
            } else {
                Err(TestCaseError::fail(format!(
                    "base {b:?} next {n:?}: sent {ours:?}, the change is {want:?}"
                )))
            }
        })
        .map_err(|e| e.to_string())
}

#[test]
fn law_a_write_names_exactly_what_changed() {
    let fresh = fresh_seed();
    for &seed in FIXED_SEEDS.iter().chain([fresh].iter()) {
        if let Err(e) = law(|n, b| n.patch(b), seed) {
            panic!(
                "law “a write names exactly what changed” broke with seed {seed:#x}: {e}\n\
                 replay: add {seed:#x} to FIXED_SEEDS in crates/blyg-core/src/site_078_tests.rs"
            );
        }
    }
}

/// The law bites: a write of every key (a whole-document `PUT`) fails it.
#[test]
fn law_rejects_a_write_of_everything() {
    let whole: Patch = |n, _| match serde_json::to_value(n) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    assert!(
        FIXED_SEEDS.iter().any(|&s| law(whole, s).is_err()),
        "a whole-document write must break the law"
    );
}
