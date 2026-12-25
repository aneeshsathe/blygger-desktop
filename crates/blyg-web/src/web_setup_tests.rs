//! --- web setup --- The studio's setup walk-through and its what's-new
//! walk on the web (blygger-studio v0.83.0 `src/ui/setup.tsx:40-480`,
//! `src/ui/whats-new.ts`, other repo: blygger-studio), driven as
//! `www/setup-walk.js` drives it, with the blyg's settings written out by
//! hand in contract 7.10's shape (`Settings`, invented values).

use serde_json::{Value, json};

use crate::Burrow;
use blyg_core::setup_walk;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";

const WALK_JS: &str = include_str!("../www/setup-walk.js");
const HUB_JS: &str = include_str!("../www/hub.js");
const WRITING_JS: &str = include_str!("../www/writing.js");

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

/// A studio 0.83 blyg's settings (contract 7.10 `Settings`): every key the
/// walk shows, with `setup` and `setupSeenVersion` as given, and the
/// read-only `defaults`.
fn settings(setup: &str, seen: &str) -> Value {
    let mut s = json!({
        "siteTitle": "Field notes", "authorName": "Sam Example", "authorBio": "", "authorUrl": "",
        "siteUrl": "", "timezone": "Europe/Lisbon",
        "authorLinks": [{ "label": "Home", "url": "https://example.org/" }],
        "avatarMediaId": "", "socialAvatar": true, "pickerTyping": "auto",
        "showResponsesDefault": false, "highlightGeneratedDefault": false,
        "defaultVisibility": "public", "setup": setup, "setupSeenVersion": seen,
    });
    let more = json!({
        "theme": "auto", "customTheme": null, "customThemeDark": null,
        "customThemeName": "", "font": "book", "changelogDisplay": "latest",
        "feedOrder": "pace-layered", "frontPage": "", "postsPath": "posts",
        "readerOrder": "pace-layered", "readerMarkRead": "opened",
        "readerChangelogDisplay": "latest", "agenticTitle": "",
        "aiModel": "", "aiModelTk": "", "aiStylePrompt": "", "aiModelChangelog": "",
        "autoChangeNotes": false, "aiModelClassify": "", "changeCategoryInNote": true,
        "aiModelHelpers": "", "aiModelFeed": "",
        "acceptMentions": true, "updateCheck": true, "updateFeedUrl": "", "hopperFeeds": false,
        "quoteRefresh": "manual", "quoteRefreshLimit": 25,
        "defaults": {
            "siteTitle": "blyg.example.com", "timezone": "", "defaultVisibility": "public",
            "theme": "auto", "font": "book", "feedOrder": "pace-layered", "acceptMentions": true,
            "readerMarkRead": "seen", "quoteRefresh": "manual", "hopperFeeds": false,
        },
    });
    if let Value::Object(m) = more {
        s.as_object_mut().unwrap().extend(m);
    }
    s
}

fn caps() -> String {
    json!({
        "contractVersion": "7.10.0",
        "endpoints": { "publicBase": BASE, "studio": "/studio", "api": "/api", "issuer": BASE, "mcp": "/mcp", "media": "/media" },
        "operations": ["listRefreshRuns"],
        "extensions": [],
    })
    .to_string()
}

fn live(s: &Value) -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.wr_loaded("capabilities", &caps());
    b.w_set_settings(&s.to_string());
    b
}

/// Open the walk; its first draft.
fn open(b: &mut Burrow, only_new: bool) -> (Value, Value) {
    let view = v(b.w_setup_open(only_new, ""));
    assert!(view.get("error").is_none(), "{view}");
    let draft = view["draft"].clone();
    (view, draft)
}

fn finish(b: &mut Burrow, draft: &Value, save: bool) -> Value {
    let r = v(b.w_setup_finish(&draft.to_string(), save));
    assert!(r["req"].is_object(), "{r}");
    assert_eq!(r["req"]["method"], "PATCH");
    assert_eq!(r["req"]["path"], "/api/settings");
    r["req"]["body"].clone()
}

// ------------------------------------------------------------ the offer

#[test]
fn a_new_blyg_is_offered_the_whole_walk() {
    let b = live(&settings("pending", ""));
    let o = v(b.w_setup_offer());
    assert_eq!(o["kind"], "setup");
    assert_eq!(o["fresh"], true);
    assert_eq!(
        o["line"],
        setup_walk::Offer::Setup { fresh: true }.line(),
        "the studio's words"
    );
    assert_eq!(o["open"], "Start setup");
    assert_eq!(o["dismiss"], "Dismiss");
}

#[test]
fn a_blyg_that_published_before_the_walk_is_told_once() {
    let b = live(&settings("notice", ""));
    let o = v(b.w_setup_offer());
    assert_eq!(o["kind"], "setup");
    assert_eq!(o["fresh"], false);
    assert_eq!(o["open"], "Open it");
}

#[test]
fn settings_newer_than_the_owners_last_look_are_offered_as_whats_new() {
    let b = live(&settings("done", "0.71.0"));
    let o = v(b.w_setup_offer());
    assert_eq!(o["kind"], "new");
    assert_eq!(o["open"], "Review the new settings");
    assert_eq!(o["dismiss"], "Got it");
    // Seen up to the newest: nothing.
    let b = live(&settings("done", setup_walk::HORIZON));
    assert_eq!(v(b.w_setup_offer()), Value::Null);
}

#[test]
fn a_studio_without_the_walk_is_offered_nothing() {
    let mut s = settings("pending", "");
    s.as_object_mut().unwrap().remove("setup");
    let b = live(&s);
    assert_eq!(v(b.w_setup_offer()), Value::Null);
    // Nor does the sheet offer to walk it again.
    assert_eq!(v(b.w_settings_form())["walk"], false);
    let b = live(&settings("done", setup_walk::HORIZON));
    assert_eq!(v(b.w_settings_form())["walk"], true);
}

#[test]
fn nothing_is_offered_before_the_settings_are_read() {
    let b = Burrow::new_live(NOW, None, None, BASE);
    assert_eq!(v(b.w_setup_offer()), Value::Null);
}

// ------------------------------------------------------------ the walk

#[test]
fn the_walk_is_the_studios_seven_steps_in_its_words() {
    let mut b = live(&settings("pending", ""));
    let (view, _) = open(&mut b, false);
    assert_eq!(view["whatsNew"], false);
    assert_eq!(view["title"], "Set up your blyg");
    assert_eq!(view["skip"], "Skip setup and keep everything as it is");
    let steps = view["steps"].as_array().unwrap();
    assert_eq!(steps.len(), setup_walk::STEPS.len());
    for (got, want) in steps.iter().zip(setup_walk::STEPS.iter()) {
        assert_eq!(got["id"], want.id);
        assert_eq!(got["title"], want.title);
        assert_eq!(got["intro"], want.intro);
        // Every key of the step is a row here or named as set elsewhere.
        let rows: Vec<&str> = got["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["key"].as_str().unwrap())
            .collect();
        let elsewhere = got["elsewhere"].as_array().unwrap();
        for k in want.keys {
            let named = elsewhere
                .iter()
                .any(|e| e.as_str().unwrap().contains(setup_walk::label(k)));
            assert!(
                rows.contains(k) || named,
                "{}: {k} is neither a row nor named",
                want.id
            );
        }
        // In the studio's words (the links' row is the studio's own field,
        // `setup.tsx:351-357`, with how to write them).
        for r in got["rows"].as_array().unwrap() {
            let k = r["key"].as_str().unwrap();
            if k == "authorLinks" {
                assert_eq!(r["label"], "Links about you, one per line as label | url");
            } else {
                assert_eq!(r["label"], setup_walk::label(k));
            }
        }
    }
    // The You step carries the links about you, as the studio's does.
    let you: Vec<&str> = steps[0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap())
        .collect();
    assert!(you.contains(&"authorLinks"), "{you:?}");
    // The studio's own palette styles the studio, which this isn't.
    let look = &steps[2];
    assert!(
        look["elsewhere"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e.as_str().unwrap().contains("Studio theme")),
        "{look}"
    );
}

#[test]
fn choices_are_the_settings_sheets_own() {
    let mut b = live(&settings("pending", ""));
    let (view, _) = open(&mut b, false);
    let row = |key: &str| -> Value {
        view["steps"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["rows"].as_array().unwrap().iter())
            .find(|r| r["key"] == key)
            .unwrap_or_else(|| panic!("no row for {key}"))
            .clone()
    };
    let ids = |r: &Value| -> Vec<String> {
        r["choices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c[0].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(row("defaultVisibility")["kind"], "radios");
    assert_eq!(ids(&row("defaultVisibility")), ["public", "private"]);
    assert_eq!(ids(&row("readerMarkRead")), ["seen", "opened", "never"]);
    assert_eq!(ids(&row("readerOrder")), ["pace-layered", "newest"]);
    assert_eq!(
        ids(&row("changelogDisplay")),
        ["latest", "history", "summary"]
    );
    assert!(ids(&row("quoteRefresh")).contains(&"daily".to_string()));
    assert!(ids(&row("theme")).contains(&"nord".to_string()));
    assert_eq!(row("acceptMentions")["kind"], "check");
    assert_eq!(row("authorBio")["kind"], "area");
    assert_eq!(row("timezone")["kind"], "zone");
    // A default the blyg reports is offered to reset to.
    assert_eq!(row("readerMarkRead")["default"], "seen");
}

#[test]
fn a_new_blyg_starts_with_quote_refresh_on_as_the_studio_does() {
    let mut b = live(&settings("pending", ""));
    let (_, draft) = open(&mut b, false);
    assert_eq!(draft["quoteRefresh"], "daily");
    // An upgraded one keeps it off until the owner chooses.
    let mut b = live(&settings("done", "0.71.0"));
    let (_, draft) = open(&mut b, false);
    assert_eq!(draft["quoteRefresh"], "manual");
}

#[test]
fn the_whats_new_walk_shows_only_the_steps_with_new_settings_each_marked() {
    let mut b = live(&settings("done", "0.72.0"));
    let (view, _) = open(&mut b, true);
    assert_eq!(view["whatsNew"], true);
    // Only quoteRefresh (0.78.0) is newer than 0.72.0: the Others step.
    let steps = view["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 1, "{view}");
    assert_eq!(steps[0]["id"], "network");
    let new: Vec<&str> = steps[0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["isNew"] == true)
        .map(|r| r["key"].as_str().unwrap())
        .collect();
    assert_eq!(new, ["quoteRefresh"]);
    assert!(
        view["title"]
            .as_str()
            .unwrap()
            .starts_with("What’s new in ")
    );
    assert_eq!(view["skip"], "Skip, and keep everything as it is");
    // Asked for everything, it is the whole walk.
    let (all, _) = open(&mut b, false);
    assert_eq!(all["steps"].as_array().unwrap().len(), 7);
}

// ------------------------------------------------------------ review

#[test]
fn review_lists_what_changed_from_and_to_in_words() {
    let mut b = live(&settings("done", "0.71.0"));
    let (_, mut draft) = open(&mut b, false);
    let st = v(b.w_setup_state(&draft.to_string()));
    assert_eq!(st["any"], false, "{st}");
    assert_eq!(st["meta"]["acceptMentions"]["changed"], false);
    draft["acceptMentions"] = json!(false);
    draft["defaultVisibility"] = json!("private");
    draft["authorLinks"] = json!("Home | https://example.org/\nElsewhere | https://example.net/");
    let st = v(b.w_setup_state(&draft.to_string()));
    assert_eq!(st["any"], true);
    assert_eq!(st["links"], true);
    let m = &st["meta"]["acceptMentions"];
    assert_eq!(m["changed"], true);
    assert_eq!(m["was"], "on");
    // The default is on: off can be reset to it.
    assert_eq!(m["atDefault"], false);
    assert_eq!(m["reset"], "on");
    let changes = st["changes"].as_array().unwrap();
    let vis = changes
        .iter()
        .find(|c| c["key"] == "defaultVisibility")
        .unwrap();
    assert_eq!(vis["label"], setup_walk::label("defaultVisibility"));
    assert_eq!(vis["from"], "Publish mode");
    assert_eq!(vis["to"], "Notebook mode");
}

// ------------------------------------------------------------ finishing

/// The 0.38.0 data-loss bug: a save sent the whole settings object back.
/// A finish sends `setup`, `setupSeenVersion` and what the walk changed.
#[test]
fn a_finish_writes_setup_seen_and_only_what_changed() {
    let mut b = live(&settings("done", "0.71.0"));
    let (_, mut draft) = open(&mut b, false);
    draft["acceptMentions"] = json!(false);
    draft["readerMarkRead"] = json!("never");
    let body = finish(&mut b, &draft, true);
    assert_eq!(
        body,
        json!({
            "setup": "done", "setupSeenVersion": setup_walk::HORIZON,
            "acceptMentions": false, "readerMarkRead": "never",
        })
    );
}

#[test]
fn a_skip_writes_setup_and_seen_and_nothing_else() {
    let mut b = live(&settings("pending", ""));
    let (_, mut draft) = open(&mut b, false);
    draft["siteTitle"] = json!("Other notes");
    let body = finish(&mut b, &draft, false);
    assert_eq!(
        body,
        json!({ "setup": "done", "setupSeenVersion": setup_walk::HORIZON })
    );
    // The banner's dismiss is the same write.
    let r = v(b.w_setup_dismiss());
    assert_eq!(r["req"]["body"], body);
}

#[test]
fn a_finish_checks_what_it_sends_as_the_sheet_does() {
    let mut b = live(&settings("pending", ""));
    let (_, mut draft) = open(&mut b, false);
    draft["siteUrl"] = json!("not an address");
    let r = v(b.w_setup_finish(&draft.to_string(), true));
    assert!(
        r["error"]["text"].as_str().unwrap().contains("https://"),
        "{r}"
    );
    draft["siteUrl"] = json!("");
    draft["readerOrder"] = json!("sideways");
    let r = v(b.w_setup_finish(&draft.to_string(), true));
    assert!(r["error"]["text"].is_string(), "{r}");
    draft["readerOrder"] = json!("pace-layered");
    draft["authorLinks"] = json!("just words");
    let r = v(b.w_setup_finish(&draft.to_string(), true));
    assert!(r["error"]["text"].is_string(), "{r}");
}

/// The derived title is stored as "" so it keeps following the address
/// (`setup.tsx` `finish`).
#[test]
fn a_title_reset_to_its_default_is_stored_blank() {
    let mut s = settings("pending", "");
    s["siteTitle"] = json!("");
    let mut b = live(&s);
    let (_, mut draft) = open(&mut b, false);
    draft["siteTitle"] = json!("blyg.example.com");
    draft["quoteRefresh"] = json!("manual");
    let body = finish(&mut b, &draft, true);
    assert!(body.get("siteTitle").is_none(), "{body}");
}

#[test]
fn a_studio_that_doesnt_report_setup_seen_is_never_sent_it() {
    let mut s = settings("pending", "");
    s.as_object_mut().unwrap().remove("setupSeenVersion");
    let mut b = live(&s);
    let (_, draft) = open(&mut b, false);
    let body = finish(&mut b, &draft, false);
    assert_eq!(body, json!({ "setup": "done" }));
}

#[test]
fn the_answer_is_kept_and_the_offer_ends() {
    let mut b = live(&settings("pending", ""));
    let (_, draft) = open(&mut b, false);
    let body = finish(&mut b, &draft, false);
    let mut after = settings("pending", "");
    for (k, val) in body.as_object().unwrap() {
        after[k] = val.clone();
    }
    let r = v(b.w_setup_answer(200, &after.to_string(), BASE));
    assert!(r["saved"].is_string(), "{r}");
    assert_eq!(v(b.w_setup_offer()), Value::Null);
    // A refusal is said.
    let r = v(b.w_setup_answer(
        400,
        r#"{"error":"bad_request","message":"setup must be one of pending, notice, done"}"#,
        BASE,
    ));
    assert!(r["error"]["text"].is_string(), "{r}");
}

#[test]
fn the_demo_keeps_a_finish_in_the_page() {
    let mut b = Burrow::new(NOW, None);
    let (_, mut draft) = open(&mut b, false);
    draft["authorName"] = json!("Demo Person");
    let r = v(b.w_setup_finish(&draft.to_string(), true));
    assert!(r["saved"].is_string(), "{r}");
    assert_eq!(v(b.w_settings_form())["form"]["authorName"], "Demo Person");
}

// ------------------------------------------------------------ the page

#[test]
fn the_hub_shows_the_offer_and_the_walk_loads_when_asked() {
    assert!(HUB_JS.contains("w_setup_offer()"), "the hub's banner");
    assert!(
        HUB_JS.contains("import('./setup-walk.js')"),
        "the walk loads when first opened, not at start"
    );
    assert!(
        WRITING_JS.contains("Walk through setup again"),
        "the sheet offers the walk again (settings.tsx:305)"
    );
    assert!(WALK_JS.contains("w_setup_finish("));
    // Web conventions: errors are live, a changed walk asks before closing.
    assert!(WALK_JS.contains(r#"role="alert""#));
    assert!(WALK_JS.contains("ask:"));
}
