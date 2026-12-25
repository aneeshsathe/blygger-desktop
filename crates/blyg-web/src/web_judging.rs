//! --- background judging --- Judging other blygs' changes, as the studio's
//! Settings › Feed › Background card ends (blygger-studio v0.83.0
//! `src/ui/settings.tsx:664-703`, other repo: blygger-studio). The web has
//! that card in ⚙ Reading, under its rules (`web_background.rs`), so these
//! three switches are there too, in the studio's words:
//!
//! - `bgModelImported`: judge other blygs' new versions with the change
//!   classifier. It needs one (`aiModelClassify`): without it the switch is
//!   shown off and can't be turned on, as the studio's is disabled.
//! - `bgInstruction`: the owner's instruction, shown while judging is on.
//! - `bgFlagDisagreement`: keep an entry in view when its note understates
//!   the change, shown while an instruction is written.
//!
//! What shows is `ServerAiSettings::judging` (blyg-core), the desktop's own
//! rule. Each is written alone (`PATCH /api/settings` with that key), and
//! the blyg's answer becomes the settings the sheet and the card read.

use blyg_core::access_ai::ServerAiSettings;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::{Burrow, json};

/// The switch, its two notes, and the rows under it (`settings.tsx:664-703`).
pub const JUDGE_LABEL: &str = "Judge other blygs’ changes too";
pub const JUDGE_HINT: &str = "one classifier call per new version the rules above leave open, ten every quarter hour, under your daily AI budget; over it, the rules above decide. Only the two texts are sent, unless you write an instruction below.";
pub const JUDGE_HINT_NO_MODEL: &str = "choose a change classifier model in Settings → AI first";
pub const INSTRUCTION_LABEL: &str = "Your instruction (optional). While written, each version’s note is read too, and a note calling a big change minor keeps the entry in view, marked.";
pub const INSTRUCTION_PLACEHOLDER: &str =
    "e.g. Treat a note that says it fixes typos as a typo, unless whole sentences changed.";
pub const FLAG_LABEL: &str = "Keep an entry in view when its note understates the change";
pub const FLAG_HINT: &str = "a note that says “typo” or “minor” while much of the text changed; off, the classifier’s label decides";

const KEYS: [&str; 3] = ["bgModelImported", "bgInstruction", "bgFlagDisagreement"];

/// --- ut 0.39 --- The longest instruction the studio keeps, in UTF-16
/// units of the trimmed text (blygger-studio `src/background-model.ts:43`
/// `INSTRUCTION_MAX_CHARS`, checked at `src/api.ts:1092`, other repo:
/// blygger-studio).
pub const INSTRUCTION_MAX: usize = 500;

fn err(text: &str) -> String {
    json(&json!({ "error": text }))
}

impl Burrow {
    fn judging_settings(&self) -> ServerAiSettings {
        ServerAiSettings::from_json(&self.w_settings())
    }
}

#[wasm_bindgen]
impl Burrow {
    /// The judging rows of ⚙ Reading's Background card: `{offered, on,
    /// canJudge, enabled, label, hint, instruction, instructionLabel,
    /// placeholder, text, max, flagOffered, flag, flagOn, flagLabel,
    /// flagHint}`. `enabled`: the switch can be used (one that is on can
    /// always be turned off). `flagOffered`: the flag row may show (the
    /// blyg reports it, under an open instruction); `flag`: it shows now,
    /// with an instruction written (the page shows it as one is typed). `offered` is false where
    /// the blyg doesn't report `bgModelImported` (or doesn't serve
    /// Background): none of it shows.
    pub fn wr_bg_judging(&self) -> String {
        let s = self.judging_settings();
        let j = s.judging();
        let on = s.bg_model_imported == Some(true);
        let flag_offered = j.instruction && s.bg_flag_disagreement.is_some();
        json(&json!({
            "offered": j.offered && self.bg_served(),
            "on": on,
            "canJudge": j.can_judge,
            "enabled": j.can_judge || on,
            "label": JUDGE_LABEL,
            "hint": if j.can_judge { JUDGE_HINT } else { JUDGE_HINT_NO_MODEL },
            "instruction": j.instruction,
            "instructionLabel": INSTRUCTION_LABEL,
            "placeholder": INSTRUCTION_PLACEHOLDER,
            "text": s.bg_instruction.clone().unwrap_or_default(),
            "max": INSTRUCTION_MAX,
            "flagOffered": flag_offered,
            "flag": j.flag && flag_offered,
            "flagOn": j.flag_on,
            "flagLabel": FLAG_LABEL,
            "flagHint": FLAG_HINT,
        }))
    }

    /// One of the three changed: `{req}` (that key alone), `{nothing}` (an
    /// instruction as it is), or `{error}`.
    /// `value_json` is the switch's `true`/`false`, or the instruction as a
    /// JSON string.
    pub fn wr_bg_judge(&self, key: &str, value_json: &str) -> String {
        if !KEYS.contains(&key) {
            return err("Not one of Background's judging settings");
        }
        if self.offline {
            return err("Saving settings needs a connection");
        }
        let s = self.judging_settings();
        let j = s.judging();
        if !j.offered || !self.bg_served() {
            return err("Your blyg's studio doesn't judge other blygs' changes");
        }
        if key == "bgFlagDisagreement" && s.bg_flag_disagreement.is_none() {
            return err("Your blyg's studio doesn't keep entries in view by their notes");
        }
        let Ok(v) = serde_json::from_str::<Value>(value_json) else {
            return err("That value doesn't read");
        };
        let value = match (key, &v) {
            ("bgInstruction", Value::String(t)) => json!(t.trim()),
            ("bgModelImported" | "bgFlagDisagreement", Value::Bool(b)) => json!(b),
            _ => return err("That value doesn't read"),
        };
        if let Some(t) = value.as_str() {
            if t.encode_utf16().count() > INSTRUCTION_MAX {
                return err(&format!(
                    "The instruction is at most {INSTRUCTION_MAX} characters"
                ));
            }
            if Some(t) == s.bg_instruction.as_deref().map(str::trim) {
                return json(&json!({ "nothing": "Nothing changed" }));
            }
        }
        if key == "bgModelImported" && value == json!(true) && !j.can_judge {
            return err("Choose a change classifier model in Settings › AI first");
        }
        let mut body = serde_json::Map::new();
        body.insert(key.into(), value);
        json(&json!({ "req": {
            "method": "PATCH", "path": "/api/settings", "body": body,
        }}))
    }

    /// The blyg's answer to one of them: its settings, kept (the sheet's
    /// copy and the card's). False when it refused.
    pub fn wr_bg_judge_saved(&mut self, status: u16, body: &str) -> bool {
        if !(200..300).contains(&status) {
            return false;
        }
        match serde_json::from_str::<Value>(body) {
            Ok(v) if v.is_object() => {
                self.w_settings_follow(&v);
                true
            }
            _ => false,
        }
    }
}
