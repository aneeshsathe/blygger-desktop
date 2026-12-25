//! --- custom theme --- The rules of the studio's custom-theme editor that
//! `crate::site` didn't have yet, as pure functions (blygger-studio v0.83.0,
//! other repo: blygger-studio: `src/themes.ts` `validateCustomTheme`,
//! `themeNameError`, and `src/ui/theme-editor.tsx` `parseShared` and the
//! exported JSON; `src/ui/settings.tsx:1638-1661` for the pair's seeding).
//!
//! - [`validate`] reads an untrusted palette (a settings answer, pasted
//!   JSON) as the studio does: an object, no other keys, `dark` a boolean,
//!   every colour `#rrggbb`, lower-cased. Nothing but a colour reaches a
//!   stylesheet.
//! - [`export`] and [`parse_shared`] are the share box: a bare palette, or
//!   `{"name", "light", "dark"}` when it has a name or a dark half.
//! - [`paired`] is the "follow the reader's light/dark setting" switch
//!   turned on: a dark palette becomes the dark half of a Paper one, and a
//!   light one gets Nord's.
//!
//! The pair's own rule and the name's are `crate::site`'s ([`site::pair_error`],
//! [`site::theme_name_error`]), which the desktop's Site page uses too.

use serde::Serialize;
use serde_json::Value;

use crate::site::{self, CustomTheme, THEME_COLORS, THEME_NAME_MAX};

/// `validateCustomTheme`: the palette, or the studio's words for why not.
pub fn validate(v: &Value) -> Result<CustomTheme, String> {
    let Some(o) = v.as_object() else {
        return Err("a custom theme is an object".into());
    };
    let extra: Vec<&str> = o
        .keys()
        .map(String::as_str)
        .filter(|k| *k != "dark" && !THEME_COLORS.contains(k))
        .collect();
    if !extra.is_empty() {
        let s = if extra.len() > 1 { "s" } else { "" };
        return Err(format!("unknown key{s}: {}", extra.join(", ")));
    }
    let Some(dark) = o.get("dark").and_then(Value::as_bool) else {
        return Err("dark must be true or false".into());
    };
    let mut t = site::custom_from_preset("paper");
    t.dark = dark;
    for k in THEME_COLORS {
        let c = colour(o.get(k).and_then(Value::as_str).unwrap_or(""));
        if c.is_empty() {
            return Err(format!("{k} must be a #rrggbb colour"));
        }
        t.set(k, c);
    }
    Ok(t)
}

/// A colour as typed, as the studio keeps it: `#rrggbb`, lower-cased, or
/// empty when it isn't one.
pub fn colour(text: &str) -> String {
    let c = text.trim().to_ascii_lowercase();
    if site::is_hex(&c) { c } else { String::new() }
}

/// A look shared as JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedLook {
    /// Blank when it has none.
    pub name: String,
    pub light: CustomTheme,
    pub dark: Option<CustomTheme>,
}

/// `themeNameError`, as the share box says it (`name: …`).
fn name_error(name: &str) -> Option<String> {
    // `name.length`: UTF-16 units, as the studio counts.
    if name.encode_utf16().count() > THEME_NAME_MAX {
        return Some(format!("name: at most {THEME_NAME_MAX} characters"));
    }
    if name.chars().any(char::is_control) {
        return Some("name: one line of plain text".into());
    }
    None
}

/// `parseShared`: one palette, or a light/dark pair as `{"light", "dark"}`
/// with an optional `name`, every value (and the pair's roles) checked
/// before anything changes.
pub fn parse_shared(text: &str) -> Result<SharedLook, String> {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return Err("That is not valid JSON.".into());
    };
    let Some(o) = v.as_object().filter(|o| o.contains_key("light")) else {
        let light = validate(&v)?;
        return Ok(SharedLook {
            name: String::new(),
            light,
            dark: None,
        });
    };
    let extra: Vec<&str> = o
        .keys()
        .map(String::as_str)
        .filter(|k| !matches!(*k, "name" | "light" | "dark"))
        .collect();
    if !extra.is_empty() {
        return Err(format!("unknown key: {}", extra.join(", ")));
    }
    let light = validate(&o["light"]).map_err(|e| format!("light: {e}"))?;
    let dark = match o.get("dark") {
        None | Some(Value::Null) => None,
        Some(d) => Some(validate(d).map_err(|e| format!("dark: {e}"))?),
    };
    let name = match o.get("name") {
        None => String::new(),
        Some(Value::String(n)) => n.trim().to_string(),
        Some(_) => return Err("name must be text".into()),
    };
    if let Some(e) = name_error(&name) {
        return Err(e);
    }
    if let Some(e) = site::pair_error(Some(&light), dark.as_ref()) {
        return Err(e);
    }
    Ok(SharedLook { name, light, dark })
}

#[derive(Serialize)]
struct Wrapped<'a> {
    #[serde(skip_serializing_if = "str::is_empty")]
    name: &'a str,
    light: &'a CustomTheme,
    #[serde(skip_serializing_if = "Option::is_none")]
    dark: Option<&'a CustomTheme>,
}

/// The share box's JSON (`JSON.stringify(…, null, 2)`): a bare palette
/// stays bare; a name or a dark half needs the wrapper so both travel.
pub fn export(name: &str, light: &CustomTheme, dark: Option<&CustomTheme>) -> String {
    let name = name.trim();
    let out = if name.is_empty() && dark.is_none() {
        serde_json::to_string_pretty(light)
    } else {
        serde_json::to_string_pretty(&Wrapped { name, light, dark })
    };
    out.unwrap_or_default()
}

/// The pair switch turned on (`settings.tsx:1643-1648`): (light, dark).
/// A palette that is dark becomes the dark half and a Paper one is seeded;
/// otherwise a Nord one is seeded as the dark half.
pub fn paired(palette: &CustomTheme) -> (CustomTheme, CustomTheme) {
    if palette.dark {
        (site::custom_from_preset("paper"), palette.clone())
    } else {
        (palette.clone(), site::custom_from_preset("nord"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_preset_passes_its_own_check() {
        for p in site::PRESETS {
            let v = serde_json::to_value(p.palette()).unwrap();
            assert_eq!(validate(&v).unwrap(), p.palette(), "{}", p.id);
        }
    }

    #[test]
    fn two_unknown_keys_are_named_together() {
        let mut v = serde_json::to_value(site::custom_from_preset("paper")).unwrap();
        v["a"] = json!(1);
        v["b"] = json!(2);
        assert_eq!(validate(&v).unwrap_err(), "unknown keys: a, b");
    }

    #[test]
    fn a_name_on_two_lines_is_refused() {
        let light = serde_json::to_value(site::custom_from_preset("paper")).unwrap();
        let t = json!({ "name": "one\ntwo", "light": light }).to_string();
        assert_eq!(
            parse_shared(&t).unwrap_err(),
            "name: one line of plain text"
        );
    }
}
