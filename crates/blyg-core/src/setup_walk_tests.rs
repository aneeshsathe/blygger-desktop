//! --- parity WP11 --- The studio's setup and what's-new walk, as data
//! (blygger-studio v0.83.0, other repo: blygger-studio: `src/ui/setup.tsx`,
//! `src/ui/whats-new.ts`).

use std::cmp::Ordering;

use serde_json::json;

use crate::api::settings_body;
use crate::api::wire::WireSettings;
use crate::model::{AuthorLink, Settings, SetupState, Visibility};
use crate::setup_walk::{
    HORIZON, Offer, READ, STEPS, changed, compare, finished, label, offer, settable, steps_for,
    whats_new,
};

/// The studio's seven steps, in its order and words (`setup.tsx:84-92`).
#[test]
fn the_steps_are_the_studios_seven() {
    let titles: Vec<&str> = STEPS.iter().map(|s| s.title).collect();
    assert_eq!(
        titles,
        [
            "You",
            "Mode",
            "Look",
            "Home page",
            "Reading",
            "Writing and AI",
            "Others"
        ]
    );
    assert_eq!(STEPS[1].keys, ["defaultVisibility"]);
    for step in STEPS {
        for key in step.keys {
            assert!(!label(key).is_empty(), "{key} has the studio's label");
        }
    }
    assert_eq!(label("siteTitle"), "Title of your blyg");
    assert_eq!(label("quoteRefresh"), "Re-bake stale quotes");
}

/// `compareVersions`: numeric parts, a blank one older than any release.
#[test]
fn versions_compare_as_the_studio_compares_them() {
    assert_eq!(compare("0.72.0", "0.71.9"), Ordering::Greater);
    assert_eq!(compare("0.9.0", "0.10.0"), Ordering::Less);
    assert_eq!(compare("0.78.0", "0.78"), Ordering::Equal);
    assert_eq!(compare("", "0.1.0"), Ordering::Less);
    assert_eq!(compare("", ""), Ordering::Equal);
}

/// `whatsNew(seen, running)`: the settings tagged after `seen`; nothing for
/// a blank `seen` (that's the whole walk), and `latest` never goes
/// backwards nor past the studio's own version or the table's horizon.
#[test]
fn whats_new_is_the_settings_after_the_owners_last_look() {
    let n = whats_new("0.75.0", Some("0.83.0"));
    assert_eq!(n.keys, ["quoteRefresh"]);
    assert_eq!(n.latest, "0.83.0");

    let n = whats_new("0.71.0", Some("0.83.0"));
    assert!(n.keys.contains(&"defaultVisibility"));
    assert!(n.keys.contains(&READ));
    assert!(n.keys.contains(&"quoteRefresh"));

    assert!(whats_new("0.83.0", Some("0.83.0")).keys.is_empty());
    assert!(
        whats_new("", Some("0.83.0")).keys.is_empty(),
        "never set up"
    );

    // An older studio: seen moves to its version, not Burrow's horizon.
    assert_eq!(whats_new("0.71.0", Some("0.80.1")).latest, "0.80.1");
    // A newer one: no further than what Burrow's table knows.
    assert_eq!(whats_new("0.71.0", Some("0.90.0")).latest, HORIZON);
    // Never backwards.
    assert_eq!(whats_new("0.95.0", Some("0.95.0")).latest, "0.95.0");
}

fn settings(setup: Option<SetupState>, seen: Option<&str>) -> Settings {
    Settings {
        setup,
        setup_seen_version: seen.map(str::to_string),
        default_visibility: Some(Visibility::Public),
        accept_mentions: Some(true),
        ..Default::default()
    }
}

/// The walk a blyg is due (`SetupBanner`): setup never done, the whole walk;
/// done with newer settings, what's new; else nothing, and nothing on a
/// studio that doesn't report `setup`.
#[test]
fn the_offer_follows_setup_and_the_seen_version() {
    let running = Some("0.83.0");
    assert_eq!(
        offer(&settings(Some(SetupState::Pending), None), running),
        Some(Offer::Setup { fresh: true })
    );
    assert_eq!(
        offer(&settings(Some(SetupState::Notice), None), running),
        Some(Offer::Setup { fresh: false })
    );
    let Some(Offer::WhatsNew(n)) =
        offer(&settings(Some(SetupState::Done), Some("0.75.0")), running)
    else {
        panic!("done at 0.75.0: what's new")
    };
    assert_eq!(n.keys, ["quoteRefresh"]);
    assert_eq!(
        offer(&settings(Some(SetupState::Done), Some("0.83.0")), running),
        None
    );
    assert_eq!(offer(&settings(None, Some("0.70.0")), running), None);
}

/// What's new walks only the steps holding a new setting.
#[test]
fn whats_new_walks_only_the_steps_with_new_settings() {
    let n = whats_new("0.75.0", Some("0.83.0"));
    let ids: Vec<&str> = steps_for(Some(&n)).iter().map(|s| s.id).collect();
    assert_eq!(ids, ["network"]);
    let n = whats_new("0.71.0", Some("0.83.0"));
    let ids: Vec<&str> = steps_for(Some(&n)).iter().map(|s| s.id).collect();
    assert_eq!(ids, ["mode", "look", "reading", "writing", "network"]);
    assert_eq!(steps_for(None).len(), 7);
}

/// Burrow's walk sets what its `Settings` carries and the blyg reported.
#[test]
fn only_reported_settings_are_settable() {
    let s = settings(Some(SetupState::Pending), None);
    assert!(settable("siteTitle", &s));
    assert!(settable("defaultVisibility", &s));
    assert!(settable("acceptMentions", &s));
    assert!(!settable("timezone", &s), "not reported");
    assert!(!settable("pickerTyping", &s), "not reported");
    assert!(!settable("font", &s), "not Burrow's");
}

/// Finishing writes the changes, `setup: done` and the new seen version;
/// a skip writes the settings as they were, with the same two.
#[test]
fn finishing_marks_setup_done_and_seen() {
    let initial = settings(Some(SetupState::Pending), None);
    let mut draft = initial.clone();
    draft.site_title = Some("A notebook".into());
    draft.default_visibility = Some(Visibility::Private);
    draft.author_links = vec![AuthorLink {
        label: "Home".into(),
        url: "https://blyg.example.com".into(),
    }];
    assert_eq!(
        changed(&initial, &draft),
        ["siteTitle", "defaultVisibility", "authorLinks"]
    );

    let saved = finished(&initial, Some(&draft), "0.83.0");
    let body = settings_body(&saved);
    assert_eq!(body["setup"], json!("done"));
    assert_eq!(body["setupSeenVersion"], json!("0.83.0"));
    assert_eq!(body["siteTitle"], json!("A notebook"));
    assert_eq!(body["defaultVisibility"], json!("private"));

    let skipped = finished(&initial, None, "0.83.0");
    assert_eq!(skipped.site_title, None);
    assert_eq!(skipped.default_visibility, Some(Visibility::Public));
    assert_eq!(settings_body(&skipped)["setup"], json!("done"));

    // Never backwards.
    let ahead = settings(Some(SetupState::Done), Some("0.90.0"));
    assert_eq!(
        finished(&ahead, None, "0.83.0")
            .setup_seen_version
            .as_deref(),
        Some("0.90.0")
    );
}

/// `setup` is read from the blyg, and an unknown value reads as absent.
#[test]
fn setup_is_read_and_an_unknown_value_is_absent() {
    let s: Settings = serde_json::from_value::<WireSettings>(json!({ "setup": "notice" }))
        .expect("read")
        .into();
    assert_eq!(s.setup, Some(SetupState::Notice));
    let s: Settings = serde_json::from_value::<WireSettings>(json!({ "setup": "later" }))
        .expect("read")
        .into();
    assert_eq!(s.setup, None);
    assert_eq!(settings_body(&Settings::default()).get("setup"), None);
}
