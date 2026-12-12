//! --- settings 0.78 --- "Start the change note with the label" no longer
//! waits for a classifier model (studio 0.78, ROADMAP row 87).
//!
//! Studio 0.78's `socialAvatar` and `linksBlogroll` are not here yet: they
//! need two fields on `blyg_core::site::SiteConfig`, outside this change's
//! scope (see the branch's report).

use blyg_core::access_ai::ServerAiSettings;

use crate::app::server_ai::{CATEGORY_HINT, CATEGORY_HINT_NO_MODEL, CATEGORY_LABEL, category_row};

/// "Start the change note with the label" shows, and can be switched,
/// with no classifier model; its note says what it does then.
#[test]
fn change_category_in_note_shows_without_a_classifier() {
    assert_eq!(CATEGORY_LABEL, "Start the change note with the label");
    let mut s = ServerAiSettings {
        change_category_in_note: Some(true),
        ..ServerAiSettings::default()
    };
    assert_eq!(category_row(&s), (true, CATEGORY_HINT_NO_MODEL));
    s.model_classify = Some("some-model".into());
    assert_eq!(category_row(&s), (true, CATEGORY_HINT));
    assert!(CATEGORY_HINT_NO_MODEL.contains("minor: what changed"));
    assert!(CATEGORY_HINT.contains("minor: your note"));
    // A blyg that doesn't report the key: shown greyed, as before.
    s.change_category_in_note = None;
    assert!(!category_row(&s).0);
}
