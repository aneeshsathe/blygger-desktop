//! Blyg › Set Up Your Blyg… and Site Settings' Mode and picker typing write
//! the blyg's settings through `PATCH /api/settings`
//! (`Backend::save_settings`, `api::settings_body`), as the studio 0.83
//! setup walk does (other repo: blygger-studio, `setup.tsx`): `setup`,
//! `setupSeenVersion`, `defaultVisibility` and `pickerTyping`, each read
//! back as written.

use super::*;
use blyg_core::api::settings_body;
use blyg_core::setup_walk;
use blyg_core::{PickerTyping, Settings, SetupState, Visibility};

/// Puts Mode and picker typing back as they were, however the test ends.
struct Restore<'a> {
    me: &'a LiveBackend,
    was: Settings,
}

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        let back = Settings {
            default_visibility: self.was.default_visibility,
            picker_typing: self.was.picker_typing,
            author_bio: Some(self.was.author_bio.clone().unwrap_or_default()),
            ..Settings::default()
        };
        let _ = self.me.save_settings(&back);
    }
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_setup_walks_save_writes_setup_mode_and_picker_typing() {
    let dir = tempfile::tempdir().unwrap();
    let me = manual(dir.path());
    let before = me.settings().expect("GET /api/settings");
    // A studio 0.83 reports every one of them.
    assert!(before.setup.is_some(), "no setup: {before:?}");
    assert!(
        before.default_visibility.is_some(),
        "no defaultVisibility: {before:?}"
    );
    assert!(
        before.picker_typing.is_some(),
        "no pickerTyping: {before:?}"
    );
    let _restore = Restore {
        me: &me,
        was: before.clone(),
    };

    // What the walk's Review writes on Save and finish: the owner's
    // changes, setup done, and setupSeenVersion moved on.
    let mode = match before.default_visibility {
        Some(Visibility::Private) => Visibility::Public,
        _ => Visibility::Private,
    };
    let typing = match before.picker_typing {
        Some(PickerTyping::Panel) => PickerTyping::Editor,
        _ => PickerTyping::Panel,
    };
    let draft = Settings {
        default_visibility: Some(mode),
        picker_typing: Some(typing),
        ..before.clone()
    };
    let seen = before.setup_seen_version.as_deref().unwrap_or("");
    let latest = setup_walk::whats_new(seen, None).latest;
    let done = setup_walk::finished(&before, Some(&draft), &latest);
    me.save_settings(&done).expect("PATCH /api/settings");

    let after = me.settings().expect("GET /api/settings, again");
    assert_eq!(after.setup, Some(SetupState::Done), "{after:?}");
    assert_eq!(after.setup_seen_version.as_deref(), Some(latest.as_str()));
    assert_eq!(after.default_visibility, Some(mode));
    assert_eq!(after.picker_typing, Some(typing));
    // Done with nothing newer: the walk isn't offered again.
    assert_eq!(setup_walk::offer(&after, None), None, "{after:?}");
}

/// The walk's write names `setup`, `setupSeenVersion` and what the owner
/// changed, as the studio's `finish` does: a bio written elsewhere after the
/// walk read the settings is still there after its save. Red: the walk
/// wrote back every setting as it read them, the old bio with them.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_setup_walks_save_writes_only_what_it_changed() {
    let dir = tempfile::tempdir().unwrap();
    let me = manual(dir.path());
    let before = me.settings().expect("GET /api/settings");
    assert!(
        before.default_visibility.is_some(),
        "no defaultVisibility: {before:?}"
    );
    let _restore = Restore {
        me: &me,
        was: before.clone(),
    };

    // Elsewhere, while the walk is open: the bio.
    let elsewhere = format!("Written elsewhere, {}", std::process::id());
    me.save_settings(&Settings {
        author_bio: Some(elsewhere.clone()),
        ..Settings::default()
    })
    .expect("PATCH /api/settings (elsewhere)");

    // The walk, from what it read: Mode changed, nothing else.
    let mode = match before.default_visibility {
        Some(Visibility::Private) => Visibility::Public,
        _ => Visibility::Private,
    };
    let draft = Settings {
        default_visibility: Some(mode),
        ..before.clone()
    };
    let seen = before.setup_seen_version.as_deref().unwrap_or("");
    let latest = setup_walk::whats_new(seen, None).latest;
    let done = setup_walk::finished(&before, Some(&draft), &latest);
    let mut keys: Vec<String> = settings_body(&done)
        .as_object()
        .expect("an object body")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    assert_eq!(keys, ["defaultVisibility", "setup", "setupSeenVersion"]);
    me.save_settings(&done).expect("PATCH /api/settings");

    let after = me.settings().expect("GET /api/settings, again");
    assert_eq!(after.default_visibility, Some(mode));
    assert_eq!(after.author_bio.as_deref(), Some(elsewhere.as_str()));
    assert_eq!(after.author_links, before.author_links, "links untouched");
}
