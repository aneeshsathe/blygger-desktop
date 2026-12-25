//! --- web settings --- The Settings sheet as the studio's Settings page
//! has it (blygger-studio 0.83 `src/ui/settings.tsx`, other repo:
//! blygger-studio): its sections in its order, and every setting read,
//! changed, sent and read back, driven as `www/writing.js` drives it, with
//! the blyg's answers written out by hand (contract 7.10's
//! `openapi.json` shapes; invented values).

use serde_json::{Value, json};

use crate::Burrow;
use crate::web_settings::SECTIONS;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";
const THREAD: &str = "cccccccccccccccccccccccccc";
const THREAD_2: &str = "dddddddddddddddddddddddddd";
const DRAFT_THREAD: &str = "eeeeeeeeeeeeeeeeeeeeeeeeee";

const WRITING_JS: &str = include_str!("../www/writing.js");

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

/// The studio's Settings page: each section and its cards, in order, with
/// where they are (`settings.tsx`, studio 0.83).
const STUDIO: &[(&str, &[&str])] = &[
    // :302-523
    (
        "General",
        &[
            "profile",     // :310
            "site",        // :379
            "writing",     // :408
            "mode",        // :436
            "dictionary",  // :457
            "updates",     // :461
            "video clips", // :495
        ],
    ),
    // :524-705
    (
        "Feed",
        &[
            "home page",    // :527
            "changelog",    // :555
            "reader order", // :590
            "Background",   // :616
        ],
    ),
    // :706-864
    ("Appearance", &["theme"]), // :709
    // :865-941
    ("Links", &["masthead menu", "main menu"]), // :868, :886
    // :942-1092
    (
        "AI",
        &[
            "TK generation",       // :947
            "change notes",        // :956
            "changelog summaries", // :970
            "change classifier",   // :984
            "text helpers",        // :1023
            "agentic feed",        // :1032
            "authoring",           // :1080
        ],
    ),
    ("Housekeeping", &["quote refresh"]), // :1093-1116
    (
        "Network",
        &["responses from other blygs", "collection feeds"], // :1120, :1142
    ),
    // :1157-1190: no cards, one list; the web's card is the section.
    ("Extensions", &["Extensions"]),
    ("Address book", &["Address book"]), // :1202
    ("Errors", &["Errors"]),             // :1206
];

/// What the web's sheet leaves out of the studio's page, and why.
const LEFT_OUT: &[(&str, &str)] = &[
    ("changelog", "⚙ Reading has it (web_changelog.rs)"),
    ("reader order", "⚙ Reading has it (web_feed.rs)"),
    ("Background", "⚙ Reading has it (web_background.rs)"),
    (
        "authoring",
        "the studio reserves it: a disabled field, nothing to set",
    ),
    (
        "Address book",
        "its own screen, not a setting: the @ list reads it",
    ),
    ("Errors", "the studio's own device error log"),
];

#[test]
fn the_sections_follow_the_studios_settings_page() {
    let left: Vec<&str> = LEFT_OUT.iter().map(|(c, _)| *c).collect();
    let studio: Vec<(&str, &str)> = STUDIO
        .iter()
        .flat_map(|(s, cards)| cards.iter().map(move |c| (*s, *c)))
        .filter(|(_, c)| !left.contains(c))
        .collect();
    let web: Vec<(&str, &str)> = SECTIONS
        .iter()
        .flat_map(|s| s.cards.iter().map(move |c| (s.title, c.title)))
        .collect();
    let lower = |l: &[(&str, &str)]| -> Vec<(String, String)> {
        l.iter()
            .map(|(s, c)| (s.to_lowercase(), c.to_lowercase()))
            .collect()
    };
    assert_eq!(
        lower(&web),
        lower(&studio),
        "the studio's sections and cards, in its order"
    );
    // A card left out is one the studio has.
    for (c, _) in LEFT_OUT {
        assert!(
            STUDIO.iter().any(|(_, cards)| cards.contains(c)),
            "{c} isn't on the studio's page"
        );
    }
}

#[test]
fn writing_js_draws_the_cards_in_the_order_it_is_given() {
    assert!(
        WRITING_JS.contains("sheet.sections"),
        "the sheet is drawn from the sections Burrow gives it"
    );
    for s in &SECTIONS {
        for c in s.cards {
            assert!(
                WRITING_JS.contains(&format!("'{}': ", c.id)),
                "writing.js has no card drawer for {}",
                c.id
            );
        }
    }
}

// ------------------------------------------------------------ the blyg

fn wire(id: &str, kind: &str, status: &str, md: &str) -> Value {
    json!({
        "id": id, "revision": 2, "kind": kind, "status": status,
        "created": "2026-11-01T10:00:00Z", "updated": "2026-11-05T10:00:00Z",
        "version": if status == "public" { 1 } else { 0 }, "contentMd": md, "dirty": false,
        "stubOf": null, "forkedFrom": null, "provenance": [], "responses": "default",
        "highlight": "default"
    })
}

/// A studio 0.83 blyg's settings, every key the sheet sets (invented).
fn settings() -> Value {
    let mut s = json!({
        "siteTitle": "Field notes", "authorName": "Sam Example", "authorBio": "", "authorUrl": "",
        "siteUrl": "", "timezone": "", "authorLinks": [{ "label": "Home", "url": "https://example.org/" }],
        "avatarMediaId": "", "socialAvatar": true, "pickerTyping": "auto",
        "showResponsesDefault": false, "highlightGeneratedDefault": false,
        "defaultVisibility": "public",
    });
    let more = json!({
        "updateCheck": true, "updateFeedUrl": "",
        "videoClipMb": 7, "videoClipsMax": 100, "videoClipMbCeiling": 95,
        "feedOrder": "pace-layered", "frontPage": "", "postsPath": "posts",
        "feedOrders": [
            { "id": "pace-layered", "title": "Pace-layered", "description": "What keeps mattering stays near the top." },
            { "id": "reverse-chronological", "title": "Newest first", "description": "Most recent at the top." },
            { "id": "feed-example/pinned-first", "title": "Pinned first", "description": "Pinned posts on top." }
        ],
        "theme": "auto", "customTheme": null, "customThemeDark": null, "customThemeName": "",
        "font": "book",
        "linksPosition": "left", "linksThreads": [], "linksExternal": [],
    });
    let more2 = json!({
        "linksCollections": true, "linksOpml": true, "linksBlogroll": false,
        "linksBlyggerOrg": true, "linksBlyggerCom": false,
        "aiModel": "", "aiModelTk": "", "aiStylePrompt": "", "aiModelChangelog": "",
        "autoChangeNotes": false, "changelogSummaryPrompt": "", "aiModelClassify": "",
        "changeCategoryInNote": true, "aiModelHelpers": "", "aiModelFeed": "",
        "quoteRefresh": "daily", "quoteRefreshLimit": 25,
        "acceptMentions": true, "hopperFeeds": false,
        "extensions": [],
    });
    for m in [more, more2] {
        if let Value::Object(m) = m {
            s.as_object_mut().unwrap().extend(m);
        }
    }
    s
}

fn caps(ops: &[&str]) -> String {
    json!({
        "contractVersion": "7.10.0",
        "endpoints": { "publicBase": BASE, "studio": "/studio", "api": "/api", "issuer": BASE, "mcp": "/mcp", "media": "/media" },
        "operations": ops,
        "extensions": [
            { "name": "reading-time", "compiled": true, "enabled": false },
            { "name": "inspect", "compiled": true, "enabled": false },
            { "name": "not-built", "compiled": false, "enabled": false }
        ],
    })
    .to_string()
}

/// The AI models a blyg lists (invented ids).
fn models() -> Value {
    json!({
        "providers": [
            { "id": "acme", "label": "Acme AI", "keySecret": "ACME_API_KEY", "configured": true },
            { "id": "other", "label": "Other AI", "keySecret": "OTHER_API_KEY", "configured": false }
        ],
        "models": [
            { "id": "acme/writer-1", "provider": "acme", "label": "Writer 1" },
            { "id": "other/writer-2", "provider": "other", "label": "Writer 2" },
            { "id": "acme/judge", "provider": "acme", "label": "Judge", "kind": "decision" }
        ],
        "local": false
    })
}

fn live() -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let items = json!([
        wire(THREAD, "thread", "public", "# Start here\n\nA thread."),
        wire(THREAD_2, "thread", "public", "# Reading list\n\nAnother."),
        wire(
            DRAFT_THREAD,
            "thread",
            "draft",
            "# Not yet\n\nA draft thread."
        ),
    ]);
    b.live_items(&items.to_string());
    b.wr_loaded(
        "capabilities",
        &caps(&["getDictionary", "putDictionarySource", "listRefreshRuns"]),
    );
    b.w_ai_models_set(200, &models().to_string());
    b.w_set_settings(&settings().to_string());
    b
}

fn form(b: &Burrow) -> Value {
    v(b.w_settings_form())["form"].clone()
}

/// Change `key` to `to` in the sheet and save: the body sent.
fn save(b: &mut Burrow, key: &str, to: Value) -> Value {
    let mut f = form(b);
    f[key] = to;
    let r = v(b.w_settings_save(&f.to_string()));
    assert!(r["req"].is_object(), "{key}: {r}");
    assert_eq!(r["req"]["method"], "PATCH");
    assert_eq!(r["req"]["path"], "/api/settings");
    r["req"]["body"].clone()
}

fn refused(b: &mut Burrow, key: &str, to: Value) -> String {
    let mut f = form(b);
    f[key] = to;
    let r = v(b.w_settings_save(&f.to_string()));
    r["error"]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("{key} should be refused: {r}"))
        .to_string()
}

/// Every setting the sheet adds: read, changed, sent alone in the blyg's
/// shape, stored, and read back as changed.
#[test]
fn each_setting_round_trips() {
    let rows: Vec<(&str, Value, Value)> = vec![
        // General
        ("defaultVisibility", json!("private"), json!("private")),
        ("updateCheck", json!(false), json!(false)),
        (
            "updateFeedUrl",
            json!("https://code.example.org/releases.atom"),
            json!("https://code.example.org/releases.atom"),
        ),
        ("videoClipMb", json!(40), json!(40)),
        ("videoClipsMax", json!("0"), json!(0)),
        // Feed › Home page
        (
            "feedOrder",
            json!("reverse-chronological"),
            json!("reverse-chronological"),
        ),
        ("frontPage", json!(THREAD), json!(THREAD)),
        ("postsPath", json!(" Writing "), json!("writing")),
        // Appearance
        ("theme", json!("nord"), json!("nord")),
        ("font", json!("slab"), json!("slab")),
        // Links › Main menu
        ("linksPosition", json!("bottom"), json!("bottom")),
        (
            "linksThreads",
            json!([THREAD_2, THREAD]),
            json!([THREAD_2, THREAD]),
        ),
        (
            "linksExternal",
            json!("Résumé | https://example.org/resume.pdf"),
            json!([{ "label": "Résumé", "url": "https://example.org/resume.pdf" }]),
        ),
        ("linksCollections", json!(false), json!(false)),
        ("linksOpml", json!(false), json!(false)),
        ("linksBlyggerOrg", json!(false), json!(false)),
        ("linksBlyggerCom", json!(true), json!(true)),
        // AI
        ("aiModelTk", json!("acme/writer-1"), json!("acme/writer-1")),
        (
            "aiStylePrompt",
            json!(" Short sentences. "),
            json!("Short sentences."),
        ),
        (
            "aiModelChangelog",
            json!("other/writer-2"),
            json!("other/writer-2"),
        ),
        ("autoChangeNotes", json!(true), json!(true)),
        (
            "changelogSummaryPrompt",
            json!("One paragraph."),
            json!("One paragraph."),
        ),
        ("aiModelClassify", json!("acme/judge"), json!("acme/judge")),
        (
            "aiModelHelpers",
            json!("acme/writer-1"),
            json!("acme/writer-1"),
        ),
        (
            "aiModelFeed",
            json!("acme/writer-1"),
            json!("acme/writer-1"),
        ),
        // Network
        ("acceptMentions", json!(false), json!(false)),
        ("hopperFeeds", json!(true), json!(true)),
        // Extensions
        (
            "extensions",
            json!(["reading-time"]),
            json!(["reading-time"]),
        ),
    ];
    for (key, to, wire) in rows {
        let mut b = live();
        let before = form(&b)[key].clone();
        assert!(!before.is_null(), "{key} is read from the settings");
        let body = save(&mut b, key, to.clone());
        assert_eq!(body, json!({ key: wire }), "{key}: only it is sent");
        // The blyg stores it and answers with the settings.
        let mut stored = settings();
        stored[key] = wire.clone();
        let a = v(b.w_settings_answer(200, &stored.to_string(), BASE));
        assert_eq!(a["saved"], "Settings saved", "{key}");
        let after = form(&b)[key].clone();
        assert_ne!(after, before, "{key} reads back changed");
        let expect = match key {
            "linksExternal" => to.clone(),
            _ => wire.clone(),
        };
        assert_eq!(after, expect, "{key} reads back as stored");
        // And saving again sends nothing.
        let r = v(b.w_settings_save(&form(&b).to_string()));
        assert_eq!(r["nothing"], "Nothing changed", "{key}: {r}");
    }
}

#[test]
fn what_the_blyg_doesnt_report_is_neither_shown_nor_sent() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    let old = json!({
        "siteTitle": "Old", "authorName": "Sam", "authorBio": "", "authorUrl": "", "siteUrl": "",
        "timezone": "", "authorLinks": [], "pickerTyping": "auto",
        "showResponsesDefault": false, "highlightGeneratedDefault": false
    });
    b.w_set_settings(&old.to_string());
    let sheet = v(b.w_settings_form());
    let cards: Vec<&str> = sheet["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["cards"].as_array().unwrap())
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        cards,
        [
            "profile",
            "site",
            "writing",
            "theme",
            "masthead-menu",
            "responses"
        ],
        "only cards with something the blyg reports"
    );
    let mut f = sheet["form"].clone();
    assert!(f["theme"].is_null() && f["videoClipMb"].is_null());
    f["theme"] = json!("nord");
    f["videoClipMb"] = json!(9);
    f["hopperFeeds"] = json!(true);
    assert_eq!(
        v(b.w_settings_save(&f.to_string()))["nothing"],
        "Nothing changed"
    );
}

#[test]
fn the_sheet_shows_the_sections_in_the_studios_order() {
    let b = live();
    let sheet = v(b.w_settings_form());
    let got: Vec<(String, Vec<String>)> = sheet["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["title"].as_str().unwrap().to_string(),
                s["cards"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|c| c["title"].as_str().unwrap().to_string())
                    .collect(),
            )
        })
        .collect();
    let all: Vec<(String, Vec<String>)> = SECTIONS
        .iter()
        .map(|s| {
            (
                s.title.to_string(),
                s.cards.iter().map(|c| c.title.to_string()).collect(),
            )
        })
        .collect();
    assert_eq!(got, all, "a 0.83 blyg has every card");
}

#[test]
fn choices_are_the_studios_and_a_save_keeps_to_them() {
    let mut b = live();
    let c = v(b.w_settings_form())["choices"].clone();
    // Writing and Mode, in the studio's words ("post" for "item").
    assert_eq!(c["pickerTyping"][0][1], "Automatic");
    assert_eq!(c["pickerTyping"][2][1], "The picker");
    assert_eq!(c["defaultVisibility"][1][1], "Notebook mode");
    assert!(
        c["defaultVisibility"][0][2]
            .as_str()
            .unwrap()
            .contains("puts a post on your pages")
    );
    // Themes: Auto, the presets, and Custom (the editor makes one where the
    // blyg keeps a custom theme: web_theme_tests.rs).
    let themes: Vec<&str> = c["theme"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t[0].as_str().unwrap())
        .collect();
    assert_eq!(
        themes,
        [
            "auto",
            "paper",
            "cream",
            "slate",
            "solarized-light",
            "solarized-dark",
            "nord",
            "custom"
        ]
    );
    assert!(refused(&mut b, "theme", json!("custom")).contains("no colours yet"));
    assert_eq!(c["font"].as_array().unwrap().len(), 8);
    // The blyg's home-page orders, the default marked as the studio marks it.
    assert_eq!(c["feedOrder"][0][1], "Pace-layered (recommended)");
    assert_eq!(c["feedOrder"][2][0], "feed-example/pinned-first");
    // Published threads only.
    let threads: Vec<&str> = c["threads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t[0].as_str().unwrap())
        .collect();
    assert_eq!(threads.len(), 2);
    assert!(threads.contains(&THREAD) && !threads.contains(&DRAFT_THREAD));
    assert!(refused(&mut b, "frontPage", json!(DRAFT_THREAD)).contains("published threads"));
    assert!(refused(&mut b, "linksThreads", json!([DRAFT_THREAD])).contains("published threads"));
    // The clip ceiling is the blyg's.
    assert_eq!(c["clipCeiling"], 95);
    assert!(refused(&mut b, "videoClipMb", json!(96)).contains("1 to 95"));
    assert!(refused(&mut b, "videoClipMb", json!(0)).contains("1 to 95"));
    assert!(refused(&mut b, "videoClipsMax", json!(100_001)).contains("Most clips"));
    // The studio's path rules.
    assert!(refused(&mut b, "postsPath", json!("api")).contains("latest posts"));
    assert!(refused(&mut b, "postsPath", json!("two words")).contains("latest posts"));
    assert!(refused(&mut b, "updateFeedUrl", json!("ftp://x")).contains("https://"));
    assert!(refused(&mut b, "linksExternal", json!("just words")).contains("Label | https://"));
    assert!(refused(&mut b, "defaultVisibility", json!("unlisted")).contains("choices"));
}

#[test]
fn a_custom_palette_the_blyg_has_can_be_chosen() {
    let mut b = live();
    let mut s = settings();
    s["customTheme"] = json!({
        "dark": false, "page": "#e9e2d2", "paper": "#f7f2e7", "ink": "#33312c", "inkSoft": "#6d675c",
        "rule": "#ddd5c4", "pencil": "#8a5a2b", "genBg": "#f0e7d4", "genRule": "#d8c39e"
    });
    s["customThemeName"] = json!("Garden");
    b.w_set_settings(&s.to_string());
    let c = v(b.w_settings_form())["choices"].clone();
    assert_eq!(
        c["theme"].as_array().unwrap().last().unwrap(),
        &json!(["custom", "Garden"])
    );
    assert_eq!(
        save(&mut b, "theme", json!("custom")),
        json!({ "theme": "custom" })
    );
}

/// A newer studio's theme (or any choice Burrow doesn't list) is kept: it
/// stays offered as it is, and a save of something else doesn't touch it.
#[test]
fn a_value_burrow_doesnt_list_is_kept() {
    let mut b = live();
    let mut s = settings();
    s["theme"] = json!("default");
    s["font"] = json!("handwriting");
    b.w_set_settings(&s.to_string());
    let c = v(b.w_settings_form())["choices"].clone();
    assert_eq!(c["theme"].as_array().unwrap().last().unwrap()[0], "default");
    assert_eq!(
        c["font"].as_array().unwrap().last().unwrap()[0],
        "handwriting"
    );
    assert_eq!(
        save(&mut b, "siteTitle", json!("Other notes")),
        json!({ "siteTitle": "Other notes" })
    );
}

#[test]
fn models_are_offered_by_function_with_their_providers_state() {
    let mut b = live();
    let c = v(b.w_settings_form())["choices"].clone();
    let ids = |k: &str| -> Vec<String> {
        c["models"][k]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m[0].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(ids("aiModelTk"), ["", "acme/writer-1", "other/writer-2"]);
    assert_eq!(
        ids("aiModelClassify"),
        ["", "acme/judge"],
        "decision models only"
    );
    assert_eq!(c["models"]["aiModelTk"][0][1], "— none —");
    assert_eq!(c["models"]["aiModelTk"][1][1], "Writer 1 · Acme AI");
    assert_eq!(
        c["models"]["aiModelTk"][2][1],
        "Writer 2 · Other AI (no key)"
    );
    assert!(
        refused(&mut b, "aiModelClassify", json!("acme/writer-1")).contains("Change classifier")
    );
    // A model set elsewhere that the list doesn't have stays offered.
    let mut s = settings();
    s["aiModelTk"] = json!("local/own-model");
    b.w_set_settings(&s.to_string());
    let c = v(b.w_settings_form())["choices"].clone();
    assert_eq!(
        c["models"]["aiModelTk"].as_array().unwrap().last().unwrap()[0],
        "local/own-model"
    );
    // A blyg without the list (404): any model, typed as the blyg has it.
    let mut b = live();
    b.w_ai_models_set(404, r#"{"code":"not-found"}"#);
    assert!(
        !v(b.w_settings_form())["choices"]["modelsKnown"]
            .as_bool()
            .unwrap()
    );
    assert_eq!(
        save(&mut b, "aiModelTk", json!("acme/anything")),
        json!({ "aiModelTk": "acme/anything" })
    );
}

#[test]
fn only_compiled_extensions_can_be_turned_on() {
    let mut b = live();
    let c = v(b.w_settings_form())["choices"].clone();
    let names: Vec<&str> = c["extensions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e[0].as_str().unwrap())
        .collect();
    assert_eq!(names, ["reading-time", "inspect"]);
    assert_eq!(c["extensions"][0][1], "Reading time");
    assert!(refused(&mut b, "extensions", json!(["not-built"])).contains("not-built"));
    // Sorted, as the studio sends them.
    assert_eq!(
        save(&mut b, "extensions", json!(["reading-time", "inspect"])),
        json!({ "extensions": ["inspect", "reading-time"] })
    );
}

#[test]
fn turning_webmentions_off_here_is_what_reading_shows() {
    let mut b = live();
    b.wr_loaded("settings", &settings().to_string());
    assert_eq!(b.wr.accept_mentions, Some(true));
    save(&mut b, "acceptMentions", json!(false));
    let mut stored = settings();
    stored["acceptMentions"] = json!(false);
    b.w_settings_answer(200, &stored.to_string(), BASE);
    assert_eq!(b.wr.accept_mentions, Some(false));
}

#[test]
fn the_demo_keeps_every_setting_in_the_page() {
    let mut b = Burrow::new(NOW, None);
    let mut f = form(&b);
    assert!(!f["theme"].is_null() && !f["videoClipMb"].is_null());
    f["theme"] = json!("cream");
    f["defaultVisibility"] = json!("private");
    f["videoClipsMax"] = json!(5);
    assert!(v(b.w_settings_save(&f.to_string()))["saved"].is_string());
    let f = form(&b);
    assert_eq!(f["theme"], "cream");
    assert_eq!(f["defaultVisibility"], "private");
    assert_eq!(f["videoClipsMax"], 5);
    let cards: Vec<String> = v(b.w_settings_form())["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["cards"].as_array().unwrap().clone())
        .map(|c| c["id"].as_str().unwrap().to_string())
        .collect();
    assert!(
        !cards.contains(&"dictionary".to_string()),
        "no blyg, no dictionary"
    );
}

// ------------------------------------------------------------ dictionary

fn dict(rev: u64, own: &[&str]) -> String {
    json!({
        "sources": [
            { "source": "owner", "words": own },
            { "source": "medical-terms", "words": ["anastomosis", "lumen"] }
        ],
        "revision": rev
    })
    .to_string()
}

#[test]
fn the_dictionary_adds_removes_and_drops_from_the_revision_read() {
    let mut b = live();
    let card = v(b.w_dictionary_card());
    assert_eq!(card["served"], true);
    assert_eq!(card["known"], false);
    assert_eq!(v(b.w_dictionary_set(200, &dict(4, &["blyg"])))["n"], 1);
    let card = v(b.w_dictionary_card());
    assert_eq!(card["words"], json!(["blyg"]));
    assert_eq!(card["sets"][0]["source"], "medical-terms");
    assert_eq!(card["sets"][0]["count"], 2);
    assert_eq!(card["writable"], true);

    // Several words at once, kept once, in the studio's order.
    let r = v(b.w_dictionary_edit(r#"{"add":"zettel, Burrow blyg"}"#));
    assert_eq!(r["req"]["method"], "PUT");
    assert_eq!(r["req"]["path"], "/api/dictionary/owner");
    assert_eq!(
        r["req"]["body"],
        json!({ "words": ["blyg", "Burrow", "zettel"], "expectedRevision": 4 })
    );
    assert!(
        v(b.w_dictionary_edit(r#"{"add":"1234"}"#))["error"]["text"]
            .as_str()
            .unwrap()
            .contains("holds no letter")
    );
    let r = v(b.w_dictionary_edit(r#"{"remove":"blyg"}"#));
    assert_eq!(r["req"]["body"]["words"], json!([]));
    let r = v(b.w_dictionary_edit(r#"{"drop":"medical-terms"}"#));
    assert_eq!(r["req"]["path"], "/api/dictionary/medical-terms");
    assert_eq!(
        r["req"]["body"],
        json!({ "words": [], "expectedRevision": 4 })
    );
    assert!(v(b.w_dictionary_edit(r#"{"drop":"owner"}"#))["error"].is_object());

    // Another device changed it first: read again, then once more.
    let a = v(b.w_dictionary_answer(409, r#"{"code":"revision-conflict","message":"stale"}"#));
    assert_eq!(a["conflict"], true);
    b.w_dictionary_set(200, &dict(5, &["blyg", "tilth"]));
    let r = v(b.w_dictionary_edit(r#"{"add":"zettel"}"#));
    assert_eq!(
        r["req"]["body"],
        json!({ "words": ["blyg", "tilth", "zettel"], "expectedRevision": 5 })
    );
    let a = v(b.w_dictionary_answer(200, &dict(6, &["blyg", "tilth", "zettel"])));
    assert_eq!(a["done"], true);
    assert_eq!(
        v(b.w_dictionary_card())["words"],
        json!(["blyg", "tilth", "zettel"])
    );
}

#[test]
fn the_dictionary_follows_the_capabilities() {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.wr_loaded("capabilities", &caps(&["getDictionary"]));
    b.w_set_settings(&settings().to_string());
    let card = v(b.w_dictionary_card());
    assert_eq!(card["served"], true);
    assert_eq!(card["writable"], false, "read only");
    b.w_dictionary_set(200, &dict(1, &[]));
    assert!(v(b.w_dictionary_edit(r#"{"add":"blyg"}"#))["error"].is_object());

    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.wr_loaded("capabilities", &caps(&[]));
    b.w_set_settings(&settings().to_string());
    assert_eq!(v(b.w_dictionary_card())["served"], false);
    let ids: Vec<String> = v(b.w_settings_form())["sections"][0]["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap().to_string())
        .collect();
    assert!(!ids.contains(&"dictionary".to_string()));
}
