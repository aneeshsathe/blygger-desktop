//! --- custom theme --- The studio's custom-theme editor in the web's
//! Settings sheet (blygger-studio v0.83.0 `src/ui/settings.tsx:706-864,
//! 1602-1705`, `src/ui/theme-editor.tsx`, `src/themes.ts`, other repo:
//! blygger-studio): a palette started from a preset, its colours, a dark
//! companion, its name, contrast warnings, and sharing as JSON; saved as
//! `customTheme`, `customThemeDark` and `customThemeName`, each only when
//! it changed. The blyg's settings are written out by hand in contract
//! 7.10's shape (invented values).

use serde_json::{Value, json};

use crate::Burrow;
use blyg_core::custom_theme;

/// 2026-11-06T12:00:00Z
const NOW: f64 = 1_793_966_400_000.0;
const BASE: &str = "https://blyg.example.com";

const WRITING_JS: &str = include_str!("../www/writing.js");

fn v(s: String) -> Value {
    serde_json::from_str(&s).unwrap()
}

fn cream() -> Value {
    json!({
        "dark": false, "page": "#e9e2d2", "paper": "#f7f2e7", "ink": "#33312c", "inkSoft": "#6d675c",
        "rule": "#ddd5c4", "pencil": "#8a5a2b", "genBg": "#f0e7d4", "genRule": "#d8c39e"
    })
}

fn nord() -> Value {
    json!({
        "dark": true, "page": "#242933", "paper": "#2e3440", "ink": "#e5e9f0", "inkSoft": "#a5aec0",
        "rule": "#3e4757", "pencil": "#88c0d0", "genBg": "#3b4252", "genRule": "#4c566a"
    })
}

/// A studio 0.83 blyg's appearance settings (contract 7.10 `Settings`).
fn settings() -> Value {
    json!({
        "siteTitle": "Field notes", "authorName": "Sam Example", "authorBio": "", "authorUrl": "",
        "siteUrl": "", "timezone": "", "authorLinks": [],
        "pickerTyping": "auto", "showResponsesDefault": false, "highlightGeneratedDefault": false,
        "theme": "auto", "customTheme": null, "customThemeDark": null, "customThemeName": "",
        "font": "book",
    })
}

fn live(s: &Value) -> Burrow {
    let mut b = Burrow::new_live(NOW, None, None, BASE);
    b.w_set_settings(&s.to_string());
    b
}

fn form(b: &Burrow) -> Value {
    v(b.w_settings_form())["form"].clone()
}

fn save(b: &mut Burrow, f: &Value) -> Value {
    v(b.w_settings_save(&f.to_string()))
}

// ------------------------------------------------------------ blyg-core rules

#[test]
fn a_palette_is_checked_as_the_studio_checks_it() {
    // themes.ts validateCustomTheme: an object, no other keys, dark a
    // boolean, every colour #rrggbb (lower-cased).
    let mut p = cream();
    p["ink"] = json!("#33312C");
    let t = custom_theme::validate(&p).unwrap();
    assert_eq!(t.ink, "#33312c");
    assert_eq!(
        custom_theme::validate(&json!([])).unwrap_err(),
        "a custom theme is an object"
    );
    let mut extra = cream();
    extra["font"] = json!("serif");
    assert_eq!(
        custom_theme::validate(&extra).unwrap_err(),
        "unknown key: font"
    );
    let mut dark = cream();
    dark["dark"] = json!("no");
    assert_eq!(
        custom_theme::validate(&dark).unwrap_err(),
        "dark must be true or false"
    );
    let mut bad = cream();
    bad["pencil"] = json!("red");
    assert_eq!(
        custom_theme::validate(&bad).unwrap_err(),
        "pencil must be a #rrggbb colour"
    );
    // Nothing but a colour reaches a stylesheet.
    bad["pencil"] = json!("#fff;}body{x:y");
    assert!(custom_theme::validate(&bad).is_err());
}

#[test]
fn a_shared_look_round_trips_and_an_import_is_checked() {
    let light = custom_theme::validate(&cream()).unwrap();
    let dark = custom_theme::validate(&nord()).unwrap();
    // A bare palette stays bare; a name or a dark half needs the wrapper.
    let bare = custom_theme::export("", &light, None);
    assert!(bare.starts_with("{\n  \"dark\": false,"), "{bare}");
    let pair = custom_theme::export("Pink Quill", &light, Some(&dark));
    let back = custom_theme::parse_shared(&pair).unwrap();
    assert_eq!(back.name, "Pink Quill");
    assert_eq!(back.light, light);
    assert_eq!(back.dark, Some(dark.clone()));
    let one = custom_theme::parse_shared(&bare).unwrap();
    assert_eq!((one.name.as_str(), one.dark), ("", None));
    // The studio's refusals.
    assert_eq!(
        custom_theme::parse_shared("{").unwrap_err(),
        "That is not valid JSON."
    );
    let extra = json!({ "light": cream(), "font": "x" }).to_string();
    assert_eq!(
        custom_theme::parse_shared(&extra).unwrap_err(),
        "unknown key: font"
    );
    let swapped = json!({ "light": nord(), "dark": cream() }).to_string();
    assert!(custom_theme::parse_shared(&swapped).is_err());
    let long = json!({ "name": "x".repeat(41), "light": cream() }).to_string();
    assert!(
        custom_theme::parse_shared(&long)
            .unwrap_err()
            .starts_with("name: ")
    );
    let mut bad = cream();
    bad["ink"] = json!("ink");
    let wrapped = json!({ "light": bad }).to_string();
    assert_eq!(
        custom_theme::parse_shared(&wrapped).unwrap_err(),
        "light: ink must be a #rrggbb colour"
    );
}

#[test]
fn pairing_seeds_the_missing_half_as_the_studio_does() {
    let light = custom_theme::validate(&cream()).unwrap();
    let (l, d) = custom_theme::paired(&light);
    assert_eq!(l, light);
    assert!(d.dark, "a dark one seeded from Nord");
    assert_eq!(d.page, "#242933");
    let dark = custom_theme::validate(&nord()).unwrap();
    let (l, d) = custom_theme::paired(&dark);
    assert_eq!(d, dark, "a dark palette becomes the dark half");
    assert!(!l.dark);
    assert_eq!(l.page, "#fafbfb", "a light one seeded from Paper");
}

// ------------------------------------------------------------ the sheet

#[test]
fn custom_is_offered_where_the_blyg_keeps_a_custom_theme() {
    let b = live(&settings());
    let c = v(b.w_settings_form())["choices"].clone();
    assert!(
        c["theme"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o == &json!(["custom", "Custom"])),
        "{c}"
    );
    // A blyg without the key: no custom theme.
    let mut s = settings();
    for k in ["customTheme", "customThemeDark", "customThemeName"] {
        s.as_object_mut().unwrap().remove(k);
    }
    let b = live(&s);
    let c = v(b.w_settings_form())["choices"].clone();
    assert!(
        !c["theme"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o[0] == "custom"),
        "{c}"
    );
}

#[test]
fn the_editor_starts_from_a_preset_and_checks_contrast() {
    let b = live(&settings());
    let p = v(b.w_theme_preset("cream"));
    assert_eq!(p, cream());
    let ok = v(b.w_theme_check(&cream().to_string()));
    assert_eq!(ok["warnings"], json!([]));
    assert_eq!(
        ok["line"],
        "Text, secondary text and links meet WCAG AA contrast on paper."
    );
    let mut low = cream();
    low["ink"] = json!("#e0e0e0");
    let w = v(b.w_theme_check(&low.to_string()));
    let first = &w["warnings"][0];
    assert_eq!(first["label"], "Text on paper");
    assert!(
        first["text"]
            .as_str()
            .unwrap()
            .contains(":1, below 4.5:1 (WCAG AA)"),
        "{w}"
    );
    // A colour typed is read as the studio reads it.
    assert_eq!(b.w_theme_colour(" #A0B0C0 "), "#a0b0c0");
    assert_eq!(b.w_theme_colour("blue"), "");
}

#[test]
fn a_new_custom_theme_is_saved_with_its_name_and_only_those_keys() {
    let mut b = live(&settings());
    let mut f = form(&b);
    f["theme"] = json!("custom");
    f["customTheme"] = cream();
    f["customThemeDark"] = nord();
    f["customThemeName"] = json!("Pink Quill");
    let r = save(&mut b, &f);
    assert_eq!(
        r["req"]["body"],
        json!({
            "theme": "custom", "customTheme": cream(), "customThemeDark": nord(),
            "customThemeName": "Pink Quill",
        }),
        "{r}"
    );
}

#[test]
fn turning_the_pair_off_clears_the_dark_half_and_nothing_else() {
    let mut s = settings();
    s["theme"] = json!("custom");
    s["customTheme"] = cream();
    s["customThemeDark"] = nord();
    let mut b = live(&s);
    let mut f = form(&b);
    assert_eq!(f["customTheme"], cream());
    f["customThemeDark"] = Value::Null;
    let r = save(&mut b, &f);
    assert_eq!(r["req"]["body"], json!({ "customThemeDark": null }), "{r}");
    // Unchanged, nothing is sent.
    let f = form(&b);
    assert!(save(&mut b, &f)["nothing"].is_string());
}

#[test]
fn a_custom_theme_that_wont_do_is_refused_before_it_is_sent() {
    let mut b = live(&settings());
    let mut f = form(&b);
    f["theme"] = json!("custom");
    let r = save(&mut b, &f);
    assert!(r["error"]["text"].is_string(), "no colours yet: {r}");
    f["customTheme"] = nord();
    f["customThemeDark"] = nord();
    let r = save(&mut b, &f);
    assert!(r["error"]["text"].is_string(), "a dark light half: {r}");
    let mut bad = cream();
    bad["page"] = json!("url(x)");
    f["customTheme"] = bad;
    f["customThemeDark"] = Value::Null;
    let r = save(&mut b, &f);
    assert!(r["error"]["text"].is_string(), "{r}");
    f["customTheme"] = cream();
    f["customThemeName"] = json!("x".repeat(41));
    let r = save(&mut b, &f);
    assert!(r["error"]["text"].is_string(), "{r}");
}

#[test]
fn sharing_goes_through_burrows_rules() {
    let b = live(&settings());
    let text = b.w_theme_export("Garden", &cream().to_string(), "");
    assert!(text.contains("\"name\": \"Garden\""), "{text}");
    let back = v(b.w_theme_import(&text));
    assert_eq!(back["light"], cream());
    assert_eq!(back["name"], "Garden");
    assert_eq!(back["dark"], Value::Null);
    let bad = v(b.w_theme_import("not json"));
    assert_eq!(bad["error"], "That is not valid JSON.");
}

#[test]
fn writing_js_draws_the_editor_in_the_studios_words() {
    for words in [
        "Name this look (optional)",
        "Follow the reader’s light/dark setting",
        "Start from a preset",
        "This palette is dark",
        "Share or import a look",
        "Paste a palette or a light/dark pair to use it",
        "w_theme_check(",
        "w_theme_import(",
    ] {
        assert!(WRITING_JS.contains(words), "writing.js lacks {words}");
    }
    // The warnings are said as they change.
    assert!(WRITING_JS.contains(r#"id="ws-theme-warn" role="status""#));
}
