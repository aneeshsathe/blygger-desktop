//! A `.verify` bundle (`scripts/verify/burrow-verify.sh launch --bundle`)
//! is a debug build that LaunchServices can start by itself: a Services
//! pick, a Dock recent, reopen at login, a Finder double-click. The script's
//! environment is then gone, and the data dir, config and Keychain service
//! are the real app's constants. So such a bundle refuses to start unless
//! fake mode is on and the data dir and config are its own; the real app and a bare
//! binary are never refused.

use super::verify_bundle_refusal;

const VERIFY: &str = "org.blygger.desktop.verify";

#[test]
fn a_verify_bundle_without_fake_mode_is_refused() {
    let why = verify_bundle_refusal(Some(VERIFY), false, true, true).expect("refused");
    assert!(why.contains("BLYGGER_FAKE"), "{why}");
}

#[test]
fn a_verify_bundle_on_the_real_data_dir_is_refused() {
    let why = verify_bundle_refusal(Some(VERIFY), true, false, true).expect("refused");
    assert!(why.contains("BLYGGER_DATA_DIR"), "{why}");
}

#[test]
fn a_verify_bundle_on_the_real_config_is_refused() {
    let why = verify_bundle_refusal(Some(VERIFY), true, true, false).expect("refused");
    assert!(why.contains("BLYGGER_CONFIG"), "{why}");
}

#[test]
fn a_verify_bundle_in_fake_mode_on_its_own_data_starts() {
    assert_eq!(verify_bundle_refusal(Some(VERIFY), true, true, true), None);
}

#[test]
fn the_real_app_and_a_bare_binary_are_never_refused() {
    assert_eq!(
        verify_bundle_refusal(Some("org.blygger.desktop"), false, false, false),
        None
    );
    assert_eq!(verify_bundle_refusal(None, false, false, false), None);
    // Only the suffix counts, not a substring.
    assert_eq!(
        verify_bundle_refusal(Some("org.blygger.desktop.verifyx"), false, false, false),
        None
    );
}

/// `blygger +action` from a `.verify` bundle without fake mode reads the
/// real config and data too, so only the actions that read neither run:
/// the version, the help text, the scene list and `+ext`. The last is how
/// the app starts a bundled extension, with every `BLYGGER_*` scrubbed; an
/// extension opens only what the app hands it, and refusing it left a
/// `--bundle` run with none. An app start is refused as before, and in fake
/// mode on its own data dir and config everything runs.
#[test]
fn a_verify_bundle_without_fake_mode_runs_only_harmless_actions() {
    use super::verify_bundle_refusal_for as refusal;
    for ok in ["+version", "+help", "+scenes", "+ext"] {
        assert_eq!(
            refusal(Some(ok), Some(VERIFY), false, false, false),
            None,
            "{ok}"
        );
    }
    for no in ["+import-opml", "+toolbar", "+validate-config"] {
        let why = refusal(Some(no), Some(VERIFY), false, true, true).expect(no);
        assert!(why.contains(no) && why.contains("BLYGGER_FAKE"), "{why}");
    }
    assert!(refusal(None, Some(VERIFY), false, true, true).is_some());
    assert_eq!(
        refusal(Some("+import-opml"), Some(VERIFY), true, true, true),
        None
    );
    assert_eq!(refusal(None, Some(VERIFY), true, true, true), None);
    assert_eq!(
        refusal(
            Some("+import-opml"),
            Some("org.blygger.desktop"),
            false,
            false,
            false
        ),
        None
    );
    assert_eq!(refusal(None, None, false, false, false), None);
}
