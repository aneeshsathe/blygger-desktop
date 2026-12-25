//! --- background judging --- Judging other blygs' changes, under ⚙
//! Reading's Background card as the studio's Settings › Feed › Background
//! card has it (blygger-studio v0.83.0 `src/ui/settings.tsx:615-704`, other
//! repo: blygger-studio): `bgModelImported`, `bgInstruction` and
//! `bgFlagDisagreement`, each written alone. The blyg's settings are written
//! out by hand in contract 7.10's shape (invented values).

use serde_json::{Value, json};

use crate::Burrow;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";

const READING_JS: &str = include_str!("../www/web-reading.js");

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

fn caps(ops: &[&str]) -> String {
    json!({
        "contractVersion": "7.10.0",
        "endpoints": { "publicBase": BASE, "studio": "/studio", "api": "/api", "issuer": BASE, "mcp": "/mcp", "media": "/media" },
        "operations": ops,
        "extensions": [],
    })
    .to_string()
}

/// A studio 0.83 blyg's settings with the judging keys (contract 7.10).
fn settings(classifier: &str, judging: bool, instruction: &str) -> Value {
    json!({
        "siteTitle": "Field notes", "authorName": "Sam Example", "authorBio": "", "authorUrl": "",
        "siteUrl": "", "timezone": "", "authorLinks": [], "pickerTyping": "auto",
        "showResponsesDefault": false, "highlightGeneratedDefault": false,
        "aiModelClassify": classifier, "bgModelImported": judging,
        "bgInstruction": instruction, "bgFlagDisagreement": true,
        "backgroundRules": {},
    })
}

fn live(s: &Value) -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.wr_loaded("capabilities", &caps(&["setReadingPlacement"]));
    b.w_set_settings(&s.to_string());
    b.wr_loaded("settings", &s.to_string());
    b
}

#[test]
fn judging_waits_for_a_change_classifier() {
    let b = live(&settings("", false, ""));
    let j = v(b.wr_bg_judging());
    assert_eq!(j["offered"], true);
    assert_eq!(j["canJudge"], false);
    assert_eq!(j["label"], "Judge other blygs’ changes too");
    assert_eq!(
        j["hint"],
        "choose a change classifier model in Settings → AI first"
    );
    assert_eq!(j["instruction"], false);
    // It can't be turned on without one.
    assert!(v(b.wr_bg_judge("bgModelImported", "true"))["error"].is_string());
}

#[test]
fn with_a_classifier_it_can_be_turned_on_alone() {
    let b = live(&settings("acme/judge", false, ""));
    let j = v(b.wr_bg_judging());
    assert_eq!(j["canJudge"], true);
    assert!(
        j["hint"]
            .as_str()
            .unwrap()
            .starts_with("one classifier call per new version"),
        "{j}"
    );
    let r = v(b.wr_bg_judge("bgModelImported", "true"));
    assert_eq!(
        r["req"],
        json!({ "method": "PATCH", "path": "/api/settings", "body": { "bgModelImported": true } })
    );
}

#[test]
fn the_instruction_and_the_flag_show_as_the_studio_shows_them() {
    let b = live(&settings("acme/judge", true, ""));
    let j = v(b.wr_bg_judging());
    assert_eq!(j["instruction"], true);
    assert!(
        j["instructionLabel"]
            .as_str()
            .unwrap()
            .starts_with("Your instruction (optional)."),
        "{j}"
    );
    assert_eq!(j["flag"], false, "only while an instruction is written");
    let r = v(b.wr_bg_judge("bgInstruction", r#""  Typos are typos.  ""#));
    assert_eq!(
        r["req"]["body"],
        json!({ "bgInstruction": "Typos are typos." })
    );
    let b = live(&settings("acme/judge", true, "Typos are typos."));
    let j = v(b.wr_bg_judging());
    assert_eq!(j["flag"], true);
    assert_eq!(j["flagOn"], true);
    assert_eq!(
        j["flagLabel"],
        "Keep an entry in view when its note understates the change"
    );
    let r = v(b.wr_bg_judge("bgFlagDisagreement", "false"));
    assert_eq!(r["req"]["body"], json!({ "bgFlagDisagreement": false }));
    // Only these three keys.
    assert!(v(b.wr_bg_judge("aiModelClassify", r#""x""#))["error"].is_string());
}

#[test]
fn the_blyg_s_answer_is_what_the_card_shows_next() {
    let mut b = live(&settings("acme/judge", false, ""));
    let after = settings("acme/judge", true, "");
    assert!(b.wr_bg_judge_saved(200, &after.to_string()));
    assert_eq!(v(b.wr_bg_judging())["on"], true);
    // The settings sheet's copy follows too.
    assert_eq!(v(b.w_settings_form())["form"]["siteTitle"], "Field notes");
    assert!(!b.wr_bg_judge_saved(400, r#"{"error":"bad_request","message":"no"}"#));
}

#[test]
fn a_studio_without_judging_shows_none_of_it() {
    let mut s = settings("acme/judge", false, "");
    for k in ["bgModelImported", "bgInstruction", "bgFlagDisagreement"] {
        s.as_object_mut().unwrap().remove(k);
    }
    let b = live(&s);
    assert_eq!(v(b.wr_bg_judging())["offered"], false);
}

#[test]
fn reading_js_draws_judging_under_the_background_rules() {
    assert!(READING_JS.contains("wr_bg_judging()"));
    assert!(READING_JS.contains("wr_bg_judge("));
    assert!(READING_JS.contains("data-bg-judge"));
}
