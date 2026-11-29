//! The notice for a blyg on a newer studio than this Burrow knows
//! (`CoreEvent::ServerNewer`), in both platforms' words.

use super::{NEWER_TOAST, newer_toast_sub};
use crate::platform_text::{Platform, spelled_as};

#[test]
fn the_newer_studio_notice_says_what_burrow_does_in_plain_words() {
    assert_eq!(NEWER_TOAST, "Your blyg runs a newer studio");
    let mac = spelled_as(Platform::Mac, newer_toast_sub);
    assert_eq!(
        mac,
        "Your blyg's studio is newer than this Burrow. Burrow keeps syncing what it \
         can, and removes nothing on this Mac. To get the newest Burrow: Check for \
         Updates… in the Burrow menu."
    );
    // User testing, 0.28: no contract numbers, and "update" once.
    assert!(!mac.contains("contract"), "{mac}");
    assert_eq!(mac.to_lowercase().matches("update").count(), 1, "{mac}");
}

/// Windows has no updater (`update::disabled_reason`): its last sentence
/// says where new builds come from instead.
#[test]
fn on_windows_it_names_this_pc_and_where_new_builds_are() {
    let win = spelled_as(Platform::Windows, newer_toast_sub);
    assert_eq!(
        win,
        "Your blyg's studio is newer than this Burrow. Burrow keeps syncing what it \
         can, and removes nothing on this PC. To get the newest Burrow, download it \
         from the Releases page on GitHub."
    );
    assert!(!win.contains("Check for Updates"), "{win}");
}

/// --- private items --- The notice for a blyg that records AI disclosure
/// itself (`CoreEvent::ProvenanceUnavailable`). It is shown while the
/// author is still writing, because the publish-time warning alone lets
/// someone write a whole post believing it is disclosed.
#[test]
fn the_no_disclosure_notice_says_what_is_lost_and_what_to_do_instead() {
    use super::{NO_DISCLOSURE_TOAST, NO_DISCLOSURE_TOAST_SUB};
    assert_eq!(
        NO_DISCLOSURE_TOAST,
        "This blyg records AI disclosure itself"
    );
    // What is lost: the model and the sources, so a blyg a scope drew on is
    // never told (spec §16.3's `source` mention can't be sent without them).
    assert!(NO_DISCLOSURE_TOAST_SUB.contains("no model and no sources"));
    assert!(NO_DISCLOSURE_TOAST_SUB.contains("never told"));
    // What to do instead, in the same breath.
    assert!(NO_DISCLOSURE_TOAST_SUB.contains("Generate on the blyg"));
    // Same rules as the newer-studio notice: no contract numbers, nothing
    // the author can't act on.
    assert!(!NO_DISCLOSURE_TOAST_SUB.contains("contract"));
    assert!(!NO_DISCLOSURE_TOAST_SUB.contains("provenance"));
    // No platform-only spelling to respell: it names no keys and no menus.
    for s in [NO_DISCLOSURE_TOAST, NO_DISCLOSURE_TOAST_SUB] {
        assert!(!s.contains('⌘') && !s.contains('⌥') && !s.contains('⇧') && !s.contains('⌃'));
    }
}
