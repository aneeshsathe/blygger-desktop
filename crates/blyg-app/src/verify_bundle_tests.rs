//! A `.verify` bundle (`scripts/verify/burrow-verify.sh launch --bundle`)
//! is a debug build that LaunchServices can start by itself: a Services
//! pick, a Dock recent, reopen at login, a Finder double-click. The script's
//! environment is then gone, and the data dir, config and Keychain service
//! are the real app's constants. So such a bundle refuses to start unless
//! fake mode is on and the data dir is its own; the real app and a bare
//! binary are never refused.

use super::verify_bundle_refusal;

const VERIFY: &str = "org.blygger.desktop.verify";

#[test]
fn a_verify_bundle_without_fake_mode_is_refused() {
    let why = verify_bundle_refusal(Some(VERIFY), false, true).expect("refused");
    assert!(why.contains("BLYGGER_FAKE"), "{why}");
}

#[test]
fn a_verify_bundle_on_the_real_data_dir_is_refused() {
    let why = verify_bundle_refusal(Some(VERIFY), true, false).expect("refused");
    assert!(why.contains("BLYGGER_DATA_DIR"), "{why}");
}

#[test]
fn a_verify_bundle_in_fake_mode_on_its_own_data_starts() {
    assert_eq!(verify_bundle_refusal(Some(VERIFY), true, true), None);
}

#[test]
fn the_real_app_and_a_bare_binary_are_never_refused() {
    assert_eq!(
        verify_bundle_refusal(Some("org.blygger.desktop"), false, false),
        None
    );
    assert_eq!(verify_bundle_refusal(None, false, false), None);
    // Only the suffix counts, not a substring.
    assert_eq!(
        verify_bundle_refusal(Some("org.blygger.desktop.verifyx"), false, false),
        None
    );
}
