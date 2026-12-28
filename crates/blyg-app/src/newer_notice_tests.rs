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

/// --- private items --- The notice for a blyg that takes no disclosure
/// from Burrow and doesn't read the sources its text names, a studio
/// before 0.83 (`CoreEvent::ProvenanceUnavailable`, sent only once a save
/// shows it). It is shown while the author is still writing, because the
/// publish-time warning alone lets someone write a whole post believing it
/// is disclosed. It says only what is true there: text generated from
/// other posts or pages loses its model and its sources, while text from
/// its instruction alone is disclosed with its model (its `impyrt` form,
/// which every such blyg reads). It used to say every generated word
/// published with no model and no sources, on every contract 7 blyg.
#[test]
fn the_no_disclosure_notice_says_what_is_lost_and_what_to_do_instead() {
    use super::{NO_DISCLOSURE_TOAST, NO_DISCLOSURE_TOAST_SUB};
    assert_eq!(
        NO_DISCLOSURE_TOAST,
        "This blyg doesn't record the sources of generated text"
    );
    // Which text: only what drew on other posts or pages.
    assert!(
        NO_DISCLOSURE_TOAST_SUB
            .starts_with("Text generated here from other posts or pages will publish with")
    );
    assert!(
        NO_DISCLOSURE_TOAST_SUB.contains("from its instruction alone is disclosed with its model")
    );
    // What is lost: the model and the sources, so the blygs the text drew on
    // get no credit in the post and no mention (spec §16.3's `source`
    // mention can't be sent without them).
    assert!(NO_DISCLOSURE_TOAST_SUB.contains("no model and no sources"));
    assert!(NO_DISCLOSURE_TOAST_SUB.contains("get no credit and no mention"));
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

/// --- private items --- The notice for a sign-in the blyg won't show its
/// private posts to (`CoreEvent::PrivateItemsHidden`). The mistake it
/// exists to end: Burrow read "prunes withheld" as "the studio is newer
/// than this Burrow" and told the owner to update Burrow, which does
/// nothing for a permission their sign-in was never given.
#[test]
fn the_private_posts_notice_names_the_permission_not_an_update() {
    use super::{PRIVATE_HIDDEN_TOAST, PRIVATE_HIDDEN_TOAST_SUB};
    assert_eq!(
        PRIVATE_HIDDEN_TOAST,
        "This sign-in can't see your private posts"
    );
    // The one thing that helps, for both ways in: a browser sign-in and a
    // token. Both name a real menu item.
    assert!(PRIVATE_HIDDEN_TOAST_SUB.contains("Connect… in the Burrow menu"));
    assert!(PRIVATE_HIDDEN_TOAST_SUB.contains("Blyg › Client Access…"));
    // Never the newer-studio advice, and nothing the owner can't act on.
    for s in [PRIVATE_HIDDEN_TOAST, PRIVATE_HIDDEN_TOAST_SUB] {
        assert!(!s.to_lowercase().contains("update"), "{s}");
        assert!(!s.contains("newer"), "{s}");
        assert!(!s.contains("contract") && !s.contains("owner:"), "{s}");
        // No platform-only spelling to respell: it names no keys.
        assert!(!s.contains('⌘') && !s.contains('⌥') && !s.contains('⇧') && !s.contains('⌃'));
    }
    // And the newer-studio notice still says its own thing, so one can't
    // be mistaken for the other.
    assert!(super::newer_toast_sub().contains("newer than this Burrow"));
}

/// --- private items --- Every word of the no-disclosure notice names
/// something the author can see. It is read mid-draft by someone who has
/// never opened the protocol: "a blyg a scope drew on" asked them to know
/// that a gap's instruction is called a scope and that a scope reads blygs
/// (user testing, 0.29.2). A mention they do know — it has its own screen.
#[test]
fn the_no_disclosure_notice_uses_no_gap_vocabulary() {
    let sub = super::NO_DISCLOSURE_TOAST_SUB;
    for word in ["scope", "provenance", "contract", "TK", "gap"] {
        assert!(!sub.contains(word), "{sub:?} says {word:?}");
    }
    // What the author can see instead: the blygs the text read, and that
    // they are neither credited in the post nor sent a mention.
    assert!(sub.contains("the blygs it read"), "{sub}");
    assert!(sub.contains("no mention"), "{sub}");
}

/// A sticky notice says how to get rid of it, and names a key as well as
/// the click: these three use the toast's second line for their own body,
/// so they never carried the old sticky toast's "Click to
/// dismiss", and nothing cleared them from the keyboard at all (user
/// testing, 0.29.2).
#[test]
fn a_sticky_notice_names_both_ways_out() {
    let line = crate::app::chrome::STICKY_DISMISS;
    assert_eq!(line, "Click or press esc to dismiss");
    // Spelled the same on both platforms: no glyph to respell.
    assert!(
        !line.contains('⌘') && !line.contains('⌥') && !line.contains('⇧') && !line.contains('⌃')
    );
}
