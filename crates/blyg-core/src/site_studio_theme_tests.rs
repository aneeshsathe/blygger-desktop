//! --- studio theme --- The studio's own palette (`studioTheme`, studio
//! 0.72; blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/settings.tsx:1925-1965`, `StudioThemeField`): "Same as public"
//! (empty, the default) wears the public theme; Auto, a preset or the
//! custom palette may be chosen instead. Public pages are unaffected.
//!
//! Read when the blyg reports it, never sent when it doesn't, and a write
//! names it only when it changed (`SiteConfig::patch`).

use serde_json::{Value, json};

use super::{STUDIO_THEME_LABEL, SiteConfig, studio_theme_choices};

#[test]
fn studio_theme_is_read_from_the_blygs_settings() {
    let c: SiteConfig =
        serde_json::from_value(json!({ "theme": "cream", "studioTheme": "" })).unwrap();
    assert_eq!(c.studio_theme.as_deref(), Some(""), "empty: same as public");
    let c: SiteConfig =
        serde_json::from_value(json!({ "theme": "cream", "studioTheme": "nord" })).unwrap();
    assert_eq!(c.studio_theme.as_deref(), Some("nord"));
    // A studio before 0.72 doesn't report it: nothing to show or send.
    let old: SiteConfig = serde_json::from_value(json!({ "theme": "cream" })).unwrap();
    assert_eq!(old.studio_theme, None);
    assert!(old.patch(&old).is_empty());
}

#[test]
fn choosing_a_studio_theme_sends_that_key_alone() {
    let base: SiteConfig = serde_json::from_value(json!({
        "theme": "cream", "studioTheme": "", "font": "book", "hopperFeeds": false,
    }))
    .unwrap();
    let mut next = base.clone();
    next.studio_theme = Some("nord".into());
    assert_eq!(
        Value::Object(next.patch(&base)),
        json!({ "studioTheme": "nord" })
    );
    // Back to "Same as public" is a write of the empty string.
    let mut back = next.clone();
    back.studio_theme = Some(String::new());
    assert_eq!(
        Value::Object(back.patch(&next)),
        json!({ "studioTheme": "" })
    );
    // A change to the public theme leaves the studio's alone.
    let mut public = base.clone();
    public.theme = Some("slate".into());
    assert_eq!(
        Value::Object(public.patch(&base)),
        json!({ "theme": "slate" })
    );
}

#[test]
fn the_choices_are_the_studios_in_its_order_and_words() {
    let c: SiteConfig =
        serde_json::from_value(json!({ "theme": "cream", "studioTheme": "" })).unwrap();
    let ids: Vec<_> = studio_theme_choices(&c)
        .into_iter()
        .map(|(id, label)| format!("{id}={label}"))
        .collect();
    assert_eq!(
        ids,
        [
            "=Same as public",
            "auto=Auto",
            "paper=Paper",
            "cream=Cream",
            "slate=Slate",
            "solarized-light=Solarized Light",
            "solarized-dark=Solarized Dark",
            "nord=Nord",
        ]
    );
    // The custom palette is a choice once the blyg has one, by its name.
    let c: SiteConfig = serde_json::from_value(json!({
        "theme": "cream", "studioTheme": "",
        "customTheme": { "dark": false, "page": "#ffffff", "paper": "#ffffff", "ink": "#000000",
            "inkSoft": "#333333", "rule": "#cccccc", "pencil": "#0000ff", "genBg": "#eeeeee",
            "genRule": "#dddddd" },
        "customThemeName": "Pink Quill",
    }))
    .unwrap();
    let last = studio_theme_choices(&c).pop().unwrap();
    assert_eq!(last, ("custom".to_string(), "Pink Quill".to_string()));
    // Unnamed, it's "Custom".
    let mut unnamed = c.clone();
    unnamed.custom_theme_name = Some(String::new());
    assert_eq!(
        studio_theme_choices(&unnamed).pop().unwrap().1,
        "Custom".to_string()
    );
    assert_eq!(
        STUDIO_THEME_LABEL,
        "Studio theme — this studio and its reader"
    );
}

/// The studio refuses `studioTheme: custom` with no custom palette
/// (`src/api.ts:1200`); Burrow says so before sending it.
#[test]
fn a_custom_studio_theme_needs_a_custom_palette() {
    let c: SiteConfig = serde_json::from_value(json!({
        "theme": "cream", "studioTheme": "custom", "customTheme": null,
    }))
    .unwrap();
    assert_eq!(
        c.error().as_deref(),
        Some("The studio theme is custom, but there is no custom theme yet")
    );
}

/// 0.39 user test: a blyg whose studio theme is custom with no palette
/// (the studio let it get that way) still saves an unrelated change: the
/// refusal is for a save that changes the studio theme or the palettes,
/// as the studio's own check is (`src/api.ts:1185-1200`).
#[test]
fn a_custom_studio_theme_without_a_palette_blocks_only_its_own_change() {
    let base: SiteConfig = serde_json::from_value(json!({
        "siteUrl": "https://blyg.example.com/old", "theme": "cream", "studioTheme": "custom", "customTheme": null,
    }))
    .unwrap();
    let mut retitled = base.clone();
    retitled.site_url = Some("https://blyg.example.com/new".into());
    assert_eq!(
        retitled.error_against(&base),
        None,
        "an unrelated save goes"
    );
    let plain: SiteConfig = serde_json::from_value(json!({
        "theme": "cream", "studioTheme": "", "customTheme": null,
    }))
    .unwrap();
    let mut chosen = plain.clone();
    chosen.studio_theme = Some("custom".into());
    assert_eq!(
        chosen.error_against(&plain).as_deref(),
        Some("The studio theme is custom, but there is no custom theme yet"),
        "choosing it is said before the write"
    );
}
