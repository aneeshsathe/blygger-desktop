//! --- agentic driver --- Studio 0.75's Agentic driver against a real
//! studio (contract 7.3.0): `agenticDriver`, `agenticFrequency` and
//! `agenticHidden` written alone, and "Regenerate now"
//! (`POST /api/agentic/default/regenerate`): the built-in digest's edition
//! while it is the writer, refused (409) while it isn't. Skips, saying so,
//! on a studio whose settings or capabilities don't have them.
//!
//! Regenerating runs the studio's daily discovery too (blygger-studio
//! `src/api.ts:1062-1063`, other repo: blygger-studio): a read of the public
//! directory, nothing written anywhere but the local Worker.

use super::*;
use blyg_core::access_ai::ServerAiSettings;
use blyg_core::agentic::{DEFAULT_FEED, Driver, Frequency, Regenerate};

/// The blyg's AI settings, put back when the test ends (tests share a Worker).
struct RestoreAi<'a>(&'a LiveBackend, ServerAiSettings);

impl Drop for RestoreAi<'_> {
    fn drop(&mut self) {
        let _ = self.0.save_server_ai_settings(&self.1);
    }
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_driver_is_written_alone_and_regenerate_follows_it() {
    let e = e2e();
    let dir = tempfile::tempdir().unwrap();
    let me = manual(dir.path());
    let ai = me.server_ai_settings().expect("AI settings");
    if ai.agentic_driver.is_none() {
        eprintln!("skipped: this studio has no agenticDriver setting");
        return;
    }
    let _restore = RestoreAi(&me, ai.clone());
    let before = owner("GET", &e.url, "/api/settings", None).1;

    // The built-in digest, weekly: those two keys alone.
    me.save_server_ai_settings(&ServerAiSettings {
        agentic_driver: Some(Driver::Resident),
        agentic_frequency: Some(Frequency::Weekly),
        ..Default::default()
    })
    .unwrap();
    let raw = owner("GET", &e.url, "/api/settings", None).1;
    assert_eq!(raw["agenticDriver"], "resident");
    assert_eq!(raw["agenticFrequency"], "weekly");
    for k in ["siteTitle", "agenticTitle", "agenticHidden", "aiModelTk"] {
        assert_eq!(raw[k], before[k], "{k} moved");
    }
    let read = me.server_ai_settings().unwrap();
    assert_eq!(read.agentic_driver, Some(Driver::Resident));
    assert_eq!(read.agentic_frequency, Some(Frequency::Weekly));

    match me.regenerate_agentic(DEFAULT_FEED).expect("regenerate") {
        Regenerate::NotOffered => {
            eprintln!("skipped: this studio doesn't advertise regenerateAgentic");
            return;
        }
        Regenerate::Written(ed) => {
            let served = me.agentic_edition(DEFAULT_FEED).unwrap().unwrap();
            assert_eq!(served.revision, ed.revision, "the edition just written");
            if let Some(l) = &ed.layout {
                assert_eq!(l.agent.name, "resident", "the built-in digest wrote it");
            }
        }
        Regenerate::NotResident => panic!("the digest is the writer now"),
    }

    // An outside agent writes it: regenerate is refused, and nothing moves.
    me.save_server_ai_settings(&ServerAiSettings {
        agentic_driver: Some(Driver::External),
        ..Default::default()
    })
    .unwrap();
    let rev = me.agentic_edition(DEFAULT_FEED).unwrap().unwrap().revision;
    assert_eq!(
        me.regenerate_agentic(DEFAULT_FEED).unwrap(),
        Regenerate::NotResident
    );
    assert_eq!(
        me.agentic_edition(DEFAULT_FEED).unwrap().unwrap().revision,
        rev,
        "nothing written"
    );

    // Off, and the tab hidden: two keys, read back.
    me.save_server_ai_settings(&ServerAiSettings {
        agentic_driver: Some(Driver::Off),
        agentic_hidden: Some(true),
        ..Default::default()
    })
    .unwrap();
    let read = me.server_ai_settings().unwrap();
    assert_eq!(read.agentic_driver, Some(Driver::Off));
    assert_eq!(read.agentic_hidden, Some(true));
    assert!(!blyg_core::agentic::tab_shown(
        read.agentic_driver,
        read.agentic_hidden
    ));
}
