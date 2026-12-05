//! --- agentic driver --- Studio 0.72-0.75's Agentic driver (contract
//! 7.3.0): who writes the default feed (`agenticDriver`), how often the
//! built-in digest is written (`agenticFrequency`), hiding the tab while the
//! feed is off (`agenticHidden`), "Regenerate now" (`regenerateAgentic`),
//! and the digest's two entry kinds from outside what the reader holds: a
//! verified mention (`mention`, drawn from its `receipt`) and an item on a
//! met blyg (`remote`, with its `site`). Shapes and rules, without a
//! server; e2e/agentic_driver.rs asks a real one.
//!
//! Studio sources quoted (blygger-studio v0.75.0, other repo: blygger-studio):
//! - `src/model.ts:163-165`: unknown or absent reads as external, off, daily.
//! - `src/api.ts:855-856`: a PATCH with another driver or frequency is refused.
//! - `src/ui/settings.tsx:1267-1276`: the choices' words, in that order.
//! - `src/ui/reading.tsx:1618`: the tab is hidden only when off and hidden.
//! - `src/api.ts:1059-1065`: regenerate is 409 unless the feed is the default
//!   one and the driver is resident.
//! - `src/ui/agentic.tsx:27,73,113`: a mention's and a remote card's words.

use blyg_core::access_ai::ServerAiSettings;
use blyg_core::agentic::{
    DEFAULT_FEED, Driver, Frequency, Regenerate, Target, parse_edition, regenerate_answer,
    serves_regenerate, tab_shown,
};
use blyg_core::{CoreError, RemoteId, SubId};
use serde_json::{Value, json};

#[test]
fn the_driver_frequency_and_hidden_read_from_settings() {
    let s = ServerAiSettings::from_json(&json!({
        "agenticDriver": "resident",
        "agenticFrequency": "weekly",
        "agenticHidden": true,
    }));
    assert_eq!(s.agentic_driver, Some(Driver::Resident));
    assert_eq!(s.agentic_frequency, Some(Frequency::Weekly));
    assert_eq!(s.agentic_hidden, Some(true));
    // An older studio has none of the keys: none is shown or sent.
    let old = ServerAiSettings::from_json(&json!({ "agenticTitle": "" }));
    assert_eq!(old.agentic_driver, None);
    assert_eq!(old.agentic_frequency, None);
    assert_eq!(old.agentic_hidden, None);
    // A value this contract doesn't name isn't guessed at.
    let newer = ServerAiSettings::from_json(&json!({
        "agenticDriver": "someone-new", "agenticFrequency": "fortnightly"
    }));
    assert_eq!(newer.agentic_driver, None);
    assert_eq!(newer.agentic_frequency, None);
}

/// Every value the contract allows, both ways (`updateSettings` and
/// `Settings` name the same three of each).
#[test]
fn every_driver_and_frequency_has_its_wire_name() {
    for (wire, d) in [
        ("off", Driver::Off),           // "agenticDriver": "off"
        ("external", Driver::External), // "agenticDriver": "external"
        ("resident", Driver::Resident), // "agenticDriver": "resident"
    ] {
        let v = json!({ "agenticDriver": wire });
        assert_eq!(ServerAiSettings::from_json(&v).agentic_driver, Some(d));
        assert_eq!(d.wire(), wire);
        assert_eq!(Driver::from_wire(wire), Some(d));
    }
    for (wire, f) in [
        ("hourly", Frequency::Hourly), // "agenticFrequency": "hourly"
        ("daily", Frequency::Daily),   // "agenticFrequency": "daily"
        ("weekly", Frequency::Weekly), // "agenticFrequency": "weekly"
    ] {
        let v = json!({ "agenticFrequency": wire });
        assert_eq!(ServerAiSettings::from_json(&v).agentic_frequency, Some(f));
        assert_eq!(f.wire(), wire);
        assert_eq!(Frequency::from_wire(wire), Some(f));
    }
}

/// A save sends only the keys changed, as the studio's PATCH wants them.
#[test]
fn a_save_sends_only_the_driver_keys_changed() {
    let loaded = ServerAiSettings::from_json(&json!({
        "agenticDriver": "external", "agenticFrequency": "daily", "agenticHidden": false,
        "agenticTitle": "Morning paper",
    }));
    let mut now = loaded.clone();
    now.agentic_driver = Some(Driver::Resident);
    now.agentic_frequency = Some(Frequency::Hourly);
    let body = now.changes_from(&loaded).to_json();
    assert_eq!(
        body,
        json!({ "agenticDriver": "resident", "agenticFrequency": "hourly" })
    );
    let mut off = loaded.clone();
    off.agentic_driver = Some(Driver::Off);
    off.agentic_hidden = Some(true);
    assert_eq!(
        off.changes_from(&loaded).to_json(),
        json!({ "agenticDriver": "off", "agenticHidden": true })
    );
    assert_eq!(loaded.changes_from(&loaded).to_json(), json!({}));
}

/// The studio's defaults (`src/model.ts:163-165`) and its words for each
/// choice, in its order (`src/ui/settings.tsx:1267-1276`).
#[test]
fn the_choices_read_as_the_studio_words_them() {
    assert_eq!(Driver::default(), Driver::External);
    assert_eq!(Frequency::default(), Frequency::Daily);
    assert_eq!(
        Driver::ALL,
        [Driver::Resident, Driver::External, Driver::Off]
    );
    assert_eq!(Driver::Resident.label(), "The built-in digest");
    assert_eq!(
        Driver::Resident.hint(),
        "highlights and happening conversations from what you follow, by rule"
    );
    assert_eq!(Driver::External.label(), "An external agent");
    assert_eq!(
        Driver::External.hint(),
        "a program of yours, or someone else’s, writes it with a token"
    );
    assert_eq!(Driver::Off.label(), "Off");
    assert_eq!(Driver::Off.hint(), "no Agentic feed");
    assert_eq!(
        Frequency::ALL,
        [Frequency::Hourly, Frequency::Daily, Frequency::Weekly]
    );
    assert_eq!(Frequency::Hourly.label(), "Every hour");
    assert_eq!(Frequency::Daily.label(), "Every day, at 7:00");
    assert_eq!(Frequency::Weekly.label(), "Every Monday, at 7:00");
}

/// `src/ui/reading.tsx:1618`: the tab goes only when the feed is off and
/// the owner chose to hide it; a studio without the keys keeps it.
#[test]
fn the_tab_hides_only_when_off_and_hidden() {
    assert!(!tab_shown(Some(Driver::Off), Some(true)));
    assert!(tab_shown(Some(Driver::Off), Some(false)));
    assert!(
        tab_shown(Some(Driver::External), Some(true)),
        "hidden only while off"
    );
    assert!(tab_shown(Some(Driver::Resident), Some(true)));
    assert!(tab_shown(None, None), "an older studio");
    assert!(tab_shown(Some(Driver::Off), None));
}

fn edition_with(entries: Vec<Value>) -> blyg_core::agentic::Edition {
    parse_edition(&json!({
        "revision": 4, "updatedAt": "2026-11-28T07:00:00.000Z", "mode": "sections",
        "layout": {
            "title": "Morning edition", "lede": null,
            "agent": { "name": "resident" }, "generatedAt": "2026-11-28T07:00:00.000Z",
            "sections": [{ "title": "From outside", "kind": "section", "note": null, "entries": entries }]
        },
        "draft": null
    }))
    .expect("an edition")
}

/// A verified mention receipt (`AgenticEntry.mention`), drawn from what the
/// receiver stored (`AgenticResolvedEntry.receipt`), and an item on a met
/// blyg (`AgenticEntry.remote`, `.origin` and `.id`) with its site
/// (`AgenticResolvedEntry.site`, `.listed`). Neither is a reading row: the
/// tab doesn't list them for j/k.
#[test]
fn mention_and_remote_entries_read_with_their_receipt_and_site() {
    let e = edition_with(vec![
        json!({ "sub": "sub-a", "remoteId": "r1", "entry": {} }),
        json!({
            "mention": "mr-1",
            "headline": "Ada answers the harbour post",
            "receipt": {
                "sourcePage": "https://ada.blyg.example.com/f/abc",
                "sourceOrigin": "https://ada.blyg.example.com",
                "sourceId": "abc", "sourceKind": "fragment", "relation": "transclusion",
                "author": "Ada", "verifiedAt": "2026-11-27T10:00:00.000Z",
                "targetItemId": "own-9"
            }
        }),
        // AgenticEntry.remote names the blyg ("origin") and the item ("id");
        // AgenticResolvedEntry.site says whether the directory "listed" it.
        json!({
            "remote": { "origin": "https://bea.blyg.example.com", "id": "x1" },
            "reason": "A blyg new this week.",
            "site": { "title": "Bea's notes", "listed": true }
        }),
    ]);
    let entries = &e.layout.as_ref().unwrap().sections[0].entries;
    assert_eq!(entries.len(), 3);
    assert_eq!(
        entries[0].target,
        Target::reading(SubId::from("sub-a"), RemoteId::from("r1"))
    );
    let Target::Mention(m) = &entries[1].target else {
        panic!("a mention: {:?}", entries[1].target)
    };
    assert_eq!(m.id, "mr-1");
    let r = &m.receipt;
    assert_eq!(
        r.source_page.as_deref(),
        Some("https://ada.blyg.example.com/f/abc")
    );
    assert_eq!(
        r.source_origin.as_deref(),
        Some("https://ada.blyg.example.com")
    );
    assert_eq!(r.relation.as_deref(), Some("transclusion"));
    assert_eq!(r.author.as_deref(), Some("Ada"));
    assert_eq!(r.verified_at.as_deref(), Some("2026-11-27T10:00:00.000Z"));
    assert_eq!(r.target_item_id.as_deref(), Some("own-9"));
    assert_eq!(
        entries[1].headline.as_deref(),
        Some("Ada answers the harbour post")
    );
    let Target::Remote(rm) = &entries[2].target else {
        panic!("a remote item: {:?}", entries[2].target)
    };
    assert_eq!(rm.origin, "https://bea.blyg.example.com");
    assert_eq!(rm.id, "x1");
    assert_eq!(rm.site.title.as_deref(), Some("Bea's notes"));
    assert!(rm.site.listed);
    assert_eq!(entries[2].reason.as_deref(), Some("A blyg new this week."));
    // Only the reading row is listed (and opened) as a post held here.
    let keys: Vec<_> = e.keys();
    assert_eq!(keys, vec![(SubId::from("sub-a"), RemoteId::from("r1"))]);
    assert_eq!(entries[1].key(), None);
    assert_eq!(entries[2].key(), None);
}

/// What a mention card says without the assistant's headline: who, how,
/// "your post" (`src/ui/agentic.tsx:27,73`); a remote card names its site
/// and whether the blygger.com directory lists it (`:113-122`).
#[test]
fn outside_entries_word_themselves_as_the_studio_does() {
    let e = edition_with(vec![
        json!({ "mention": "m1", "receipt": {
            "sourcePage": "https://ada.blyg.example.com/f/a", "sourceOrigin": "https://ada.blyg.example.com",
            "sourceId": "a", "sourceKind": "fragment", "relation": "stub", "author": null,
            "verifiedAt": null, "targetItemId": "own-1" } }),
        json!({ "mention": "m2", "receipt": {
            "sourcePage": null, "sourceOrigin": "https://cy.blyg.example.com", "sourceId": null,
            "sourceKind": null, "relation": "fork", "author": "Cy", "verifiedAt": null,
            "targetItemId": "own-1" } }),
        json!({ "mention": "m3", "receipt": {
            "sourcePage": null, "sourceOrigin": null, "sourceId": null, "sourceKind": null,
            "relation": "something-new", "author": "Di", "verifiedAt": null, "targetItemId": "own-1" } }),
        json!({ "remote": { "origin": "https://bea.blyg.example.com/", "id": "x1" },
                "site": { "title": null, "listed": false } }),
    ]);
    let entries = &e.layout.as_ref().unwrap().sections[0].entries;
    let said = |i: usize| match &entries[i].target {
        Target::Mention(m) => m.receipt.said(),
        Target::Remote(r) => r.said(),
        t => panic!("{t:?}"),
    };
    assert_eq!(said(0), "ada.blyg.example.com answered your post");
    assert_eq!(said(1), "Cy forked your post");
    assert_eq!(said(2), "Di mentioned your post");
    assert_eq!(said(3), "The latest from bea.blyg.example.com");
    let Target::Remote(r) = &entries[3].target else {
        panic!()
    };
    assert_eq!(r.name(), "bea.blyg.example.com");
    assert_eq!(r.where_met(), "met in your reading");
    let listed = blyg_core::agentic::Site {
        title: Some("Bea's notes".into()),
        listed: true,
    };
    let r = blyg_core::agentic::Remote {
        site: listed,
        ..r.clone()
    };
    assert_eq!(r.name(), "Bea's notes");
    assert_eq!(r.where_met(), "in the blygger.com directory");
}

/// An outside entry is remote input: a page that isn't http(s) is never
/// linked to, and an origin that isn't is left out. One with nothing to
/// draw (a mention without its receipt) is left out too. A remote entry
/// without its `site` is drawn as the studio draws it (`site` is optional
/// in `AgenticResolvedEntry`; `src/ui/agentic.tsx:110-116` falls back to
/// the origin's host and "met in your reading"): the studio decides what
/// resolves, and Burrow doesn't filter further.
#[test]
fn outside_entries_are_bounded_as_remote_input() {
    let e = edition_with(vec![
        json!({ "mention": "m1", "receipt": {
            "sourcePage": "javascript:alert(1)", "sourceOrigin": "https://ada.blyg.example.com",
            "sourceId": null, "sourceKind": null, "relation": null, "author": "Ada",
            "verifiedAt": null, "targetItemId": "own-1" } }),
        json!({ "mention": "m-unresolved" }),
        json!({ "remote": { "origin": "file:///etc/passwd", "id": "x" },
                "site": { "title": "x", "listed": true } }),
        json!({ "remote": { "origin": "https://cy.blyg.example.com", "id": "y" } }),
    ]);
    let entries = &e.layout.as_ref().unwrap().sections[0].entries;
    assert_eq!(entries.len(), 2, "{entries:?}");
    let Target::Mention(m) = &entries[0].target else {
        panic!()
    };
    assert_eq!(m.receipt.source_page, None, "never a javascript: link");
    let Target::Remote(r) = &entries[1].target else {
        panic!("{:?}", entries[1].target)
    };
    assert_eq!(r.name(), "cy.blyg.example.com");
    assert_eq!(r.where_met(), "met in your reading");
}

/// `regenerateAgentic` follows its own operation (owner:manage and
/// owner:private), never the version.
#[test]
fn regenerate_follows_regenerate_agentic() {
    assert!(serves_regenerate(
        &json!({ "operations": ["getAgentic", "regenerateAgentic"] })
    ));
    assert!(!serves_regenerate(
        &json!({ "operations": ["getAgentic", "putAgentic"] })
    ));
    assert!(!serves_regenerate(&json!({ "contractVersion": "7.3.0" })));
}

/// `src/api.ts:1059-1065`: 200 is the edition the digest just wrote; 409
/// is "the built-in digest does not write this feed"; 404 is a studio
/// without the route. Anything else is an error as any other.
#[test]
fn regenerate_answers_map_to_what_the_tab_says() {
    let written = json!({
        "revision": 5, "updatedAt": "2026-11-28T07:00:00.000Z", "mode": "sections",
        "layout": { "title": "Morning edition", "agent": { "name": "resident" }, "sections": [] },
        "draft": null
    });
    match regenerate_answer(Ok(written)).unwrap() {
        Regenerate::Written(e) => assert_eq!(e.revision, 5),
        other => panic!("written: {other:?}"),
    }
    let refused = Err(CoreError::Rejected {
        status: 409,
        message: "the built-in digest does not write this feed; choose it in Settings → AI → agentic feed".into(),
        details: vec![],
    });
    assert_eq!(regenerate_answer(refused).unwrap(), Regenerate::NotResident);
    assert_eq!(
        regenerate_answer(Err(CoreError::NotFound)).unwrap(),
        Regenerate::NotOffered
    );
    assert!(matches!(
        regenerate_answer(Err(CoreError::Offline)),
        Err(CoreError::Offline)
    ));
    assert!(regenerate_answer(Ok(json!({ "error": "x" }))).is_err());
    assert_eq!(DEFAULT_FEED, "default");
}
