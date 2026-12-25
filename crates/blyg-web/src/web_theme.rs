//! --- custom theme --- The studio's custom-theme editor in the web's
//! Settings sheet, Appearance › Theme (blygger-studio v0.83.0, other repo:
//! blygger-studio: `src/ui/settings.tsx:706-864` and its
//! `CustomThemeFields` at `:1602-1705`, `src/ui/theme-editor.tsx`).
//!
//! The page (`www/writing.js`, the theme card) keeps the palette being
//! edited and asks here for every rule: a preset's colours, a colour as
//! typed, the contrast warnings, the pair switch, and the share box's JSON
//! both ways (`blyg_core::custom_theme`). What a save sends, and what it
//! refuses, is `web_settings.rs` (`customTheme`, `customThemeDark`,
//! `customThemeName`, each only when it changed).

use blyg_core::custom_theme;
use blyg_core::site::{self, CustomTheme};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::{Burrow, json};

fn palette(text: &str) -> Option<CustomTheme> {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| custom_theme::validate(&v).ok())
}

fn value(t: &CustomTheme) -> Value {
    serde_json::to_value(t).unwrap_or(Value::Null)
}

/// The colours' names and notes, in the studio's words and order
/// (`theme-editor.tsx:23-32`; `site::THEME_COLORS`).
pub const SLOTS: [(&str, &str, &str); 8] = [
    ("page", "Page", "the margins behind everything"),
    ("paper", "Paper", "the block the writing sits in"),
    ("ink", "Text", "body text and headings"),
    ("inkSoft", "Secondary text", "dates, bylines, hints"),
    ("rule", "Lines", "rules and borders"),
    ("pencil", "Accent", "links and buttons"),
    (
        "genBg",
        "Generated tint",
        "behind highlighted generated text",
    ),
    (
        "genRule",
        "Generated outline",
        "around highlighted generated text",
    ),
];

/// What the editor says when nothing falls short (the studio's words).
pub const CONTRAST_OK: &str = "Text, secondary text and links meet WCAG AA contrast on paper.";

#[wasm_bindgen]
impl Burrow {
    /// What the editor draws from: `{slots: [[key, label, hint]], presets:
    /// [[id, label]]}`.
    pub fn w_theme_editor(&self) -> String {
        json(&json!({
            "slots": SLOTS.iter().map(|(k, l, h)| json!([k, l, h])).collect::<Vec<_>>(),
            "presets": site::PRESETS.iter().map(|p| json!([p.id, p.label])).collect::<Vec<_>>(),
        }))
    }

    /// A preset's palette, where a custom theme starts (Paper for an id
    /// that isn't one, as the studio's `customFromPreset`).
    pub fn w_theme_preset(&self, id: &str) -> String {
        json(&value(&site::custom_from_preset(id)))
    }

    /// A colour as typed: `#rrggbb` lower-cased, or empty when it isn't one
    /// (the field then keeps the text and the palette its colour).
    pub fn w_theme_colour(&self, text: &str) -> String {
        custom_theme::colour(text)
    }

    /// The palette's contrast: `{warnings: [{label, text}], line}` (the
    /// studio warns, it doesn't refuse), or `{error}` when it isn't one.
    pub fn w_theme_check(&self, palette_json: &str) -> String {
        let Ok(v) = serde_json::from_str::<Value>(palette_json) else {
            return json(&json!({ "error": "That palette doesn't read" }));
        };
        let t = match custom_theme::validate(&v) {
            Ok(t) => t,
            Err(e) => return json(&json!({ "error": e })),
        };
        let warnings: Vec<Value> = site::contrast_warnings(&t)
            .into_iter()
            .map(|(label, ratio)| {
                json!({
                    "label": label,
                    "text": format!("{label}: contrast {ratio:.1}:1, below 4.5:1 (WCAG AA)."),
                })
            })
            .collect();
        json(&json!({ "warnings": warnings, "line": CONTRAST_OK }))
    }

    /// "Follow the reader's light/dark setting" turned on: `{light, dark}`.
    pub fn w_theme_pair(&self, palette_json: &str) -> String {
        match palette(palette_json) {
            Some(t) => {
                let (light, dark) = custom_theme::paired(&t);
                json(&json!({ "light": value(&light), "dark": value(&dark) }))
            }
            None => json(&json!({ "error": "That palette doesn't read" })),
        }
    }

    /// The share box's JSON for this look (`dark_json` empty: no dark half).
    pub fn w_theme_export(&self, name: &str, light_json: &str, dark_json: &str) -> String {
        let Some(light) = palette(light_json) else {
            return String::new();
        };
        let dark = palette(dark_json);
        custom_theme::export(name, &light, dark.as_ref())
    }

    /// A pasted look: `{name, light, dark}` (`dark` null when it has none),
    /// or `{error}` in the studio's words. Nothing changes until it reads.
    pub fn w_theme_import(&self, text: &str) -> String {
        match custom_theme::parse_shared(text) {
            Ok(l) => json(&json!({
                "name": l.name,
                "light": value(&l.light),
                "dark": l.dark.as_ref().map(value),
            })),
            Err(e) => json(&json!({ "error": e })),
        }
    }
}
