//! --- web setup --- The studio's setup walk-through and its what's-new
//! walk on the web (blygger-studio v0.83.0 `src/ui/setup.tsx:40-480`,
//! `src/ui/whats-new.ts`, other repo: blygger-studio), drawn in the
//! Settings sheet by `www/setup-walk.js`. The steps, their words, the new
//! keys (`SINCE`), the offer and the closing write are
//! `blyg_core::setup_walk`'s, as the desktop's walk has them
//! (`crates/blyg-app/src/onboarding/blyg_setup.rs`).
//!
//! - **Offered** in the hub, as the studio's banner (`SetupBanner`,
//!   `setup.tsx:430-480`): `setup` pending (a new blyg) or notice (one that
//!   published before the walk), or settings newer than `setupSeenVersion`
//!   ([`setup_walk::offer`]). Its dismiss is the skip's write. The sheet
//!   offers the walk again (`settings.tsx:305`) wherever the blyg has it.
//! - **The walk** is the studio's steps, one at a time, then Review. Each
//!   setting shows "current", or "was …" with keep it, and its default
//!   (the blyg's read-only `defaults`) with reset. A setting the web can't
//!   set here (the studio's own palette) is named under its step. What's
//!   new walks only the steps with new settings, each marked new.
//! - **Finish or skip** writes once: `setup: done` and the new
//!   `setupSeenVersion` ([`setup_walk::finished`], fixed when the walk
//!   opened) and, on a finish, only the settings the walk changed from what
//!   it found, each checked as the Settings sheet checks it. The whole
//!   settings object is never sent back (the 0.38.0 data-loss fix), and a
//!   key the blyg doesn't report is never sent.
//! - **Read**, after the save, is the studio's last step: the web has no
//!   Discover, so it offers Subscribe.

use blyg_core::api::wire::WireSettings;
use blyg_core::changelog::ChangelogDisplay;
use blyg_core::mark_read::MarkRead;
use blyg_core::order::ReaderOrder;
use blyg_core::quote_refresh::Schedule;
use blyg_core::setup_walk::{self, Step, WhatsNew};
use blyg_core::{Settings, site};
use serde_json::{Map, Value, json};
use wasm_bindgen::prelude::*;

use crate::api::Request;
use crate::{Burrow, json};

/// The walk as it opened: what it found, and what's new since (fixed, so
/// the steps don't change under it once the save moves `setupSeenVersion`).
pub struct Walk {
    initial: Value,
    news: WhatsNew,
    /// The draft as the walk seeded it: an untouched walk has nothing to
    /// discard, though a finish writes its seeds.
    seeded: Value,
}

/// How a row is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Url,
    Area,
    /// The time zone: a list of the browser's zones.
    Zone,
    Check,
    /// A choice of one with its words, as radios.
    Radios,
    /// A choice of one, as a menu.
    Select,
    /// The links about you, `label | url` a line.
    Links,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Url => "url",
            Kind::Area => "area",
            Kind::Zone => "zone",
            Kind::Check => "check",
            Kind::Radios => "radios",
            Kind::Select => "select",
            Kind::Links => "area",
        }
    }
}

/// The links about you, the one row of the You step that isn't one of
/// the studio's keys (`setup.tsx:351-357`).
const LINKS: &str = "authorLinks";
const LINKS_LABEL: &str = "Links about you, one per line as label | url";

/// The settings the walk sets that the Settings sheet doesn't (⚙ Reading,
/// the Agentic feed and Housekeeping have them on the web): checked here
/// against their choices and sent alone.
const OWN: [&str; 6] = [
    "changelogDisplay",
    "readerOrder",
    "readerMarkRead",
    "readerChangelogDisplay",
    "agenticTitle",
    "quoteRefresh",
];

/// How each of the walk's settings is drawn here; `None`: not set here.
fn kind_of(key: &str) -> Option<Kind> {
    Some(match key {
        "siteTitle" | "authorName" | "agenticTitle" => Kind::Text,
        "authorUrl" | "siteUrl" => Kind::Url,
        "authorBio" | "aiStylePrompt" => Kind::Area,
        LINKS => Kind::Links,
        "timezone" => Kind::Zone,
        "highlightGeneratedDefault"
        | "autoChangeNotes"
        | "changeCategoryInNote"
        | "acceptMentions"
        | "showResponsesDefault"
        | "updateCheck"
        | "hopperFeeds" => Kind::Check,
        "defaultVisibility"
        | "changelogDisplay"
        | "feedOrder"
        | "readerOrder"
        | "readerMarkRead"
        | "readerChangelogDisplay"
        | "quoteRefresh" => Kind::Radios,
        "theme" | "font" | "pickerTyping" | "aiModelTk" | "aiModelChangelog" | "aiModelFeed"
        | "aiModelHelpers" | "aiModelClassify" => Kind::Select,
        _ => return None,
    })
}

/// The note under a row, in the studio's words (`setup.tsx:350-425`).
fn hint(key: &str) -> &'static str {
    match key {
        "defaultVisibility" => {
            "Tools and agents follow this too: in Notebook mode they make a post public only by asking for it."
        }
        "theme" => "Make or share a custom theme in Settings.",
        "highlightGeneratedDefault" => {
            "Text written by [TK] generation shows in a tinted box on your public pages. A post can override it."
        }
        "changelogDisplay" => {
            "A summary reads only the notes, never the text, and is labelled as AI-written."
        }
        "readerOrder" => "Collections and the Shelf keep their own order.",
        "autoChangeNotes" => "Uses the change-notes model below, so it spends your key.",
        "aiModelClassify" => {
            "Off unless you choose a model: labels each new version typo, minor or major before you publish it."
        }
        "changeCategoryInNote" => {
            "An empty note becomes the label; a note becomes \"minor: your note\"."
        }
        "acceptMentions" => {
            "When another blyg quotes, stubs or forks your post, it tells yours. Verified mentions show as responses."
        }
        "showResponsesDefault" => "Each post can override this in its editor.",
        "updateCheck" => "Reads the release feed once a day; nothing about your blyg is sent.",
        "hopperFeeds" => {
            "Each public collection gets a feed at h/<slug>/feed.xml. Off by default; subscribing to someone else's collection works either way."
        }
        "quoteRefresh" => {
            "When a post you quoted changes, quote refresh republishes your thread with the new words and flags each change on the Stale Refs tab for a second look. A few threads a run, as ordinary new versions with a generated note."
        }
        _ => "",
    }
}

/// A step's own note under its rows (`setup.tsx:358`).
fn step_note(id: &str) -> &'static str {
    match id {
        "identity" => "Your picture is set in Settings, where it can be uploaded.",
        _ => "",
    }
}

/// The studio's offer words (`setup.tsx:455-480`): its open and dismiss.
fn offer_buttons(o: &setup_walk::Offer) -> (&'static str, &'static str, &'static str) {
    match o {
        setup_walk::Offer::Setup { fresh: true } => ("setup", "Start setup", "Dismiss"),
        setup_walk::Offer::Setup { fresh: false } => ("setup", "Open it", "Dismiss"),
        setup_walk::Offer::WhatsNew(_) => ("new", "Review the new settings", "Got it"),
    }
}

fn core(v: &Value) -> Settings {
    serde_json::from_value::<WireSettings>(v.clone())
        .map(Settings::from)
        .unwrap_or_default()
}

fn err(text: impl Into<String>) -> String {
    json(&json!({ "error": { "text": text.into() } }))
}

fn three(o: &[(&str, &str, &str)]) -> Vec<Value> {
    o.iter().map(|(v, l, h)| json!([v, l, h])).collect()
}

impl Burrow {
    /// The settings as the walk reads them, once they've been read.
    fn walk_settings(&self) -> Option<Value> {
        self.w_settings_read().then(|| self.w_settings())
    }

    /// Each choice row's choices, `[[value, label, hint], …]`, for the
    /// settings `s` (the sheet's own lists, and the reading ones).
    fn walk_choices(&self, key: &str, s: &Value) -> Vec<Value> {
        let sheet = || self.w_site_choices(s);
        match key {
            "defaultVisibility" => three(&crate::web_settings::MODES),
            "pickerTyping" => vec![
                json!([
                    "auto",
                    "Automatic: the editor with a mouse, the picker on touch",
                    ""
                ]),
                json!(["editor", "The editor", ""]),
                json!(["panel", "The picker", ""]),
            ],
            "changelogDisplay" | "readerChangelogDisplay" => ChangelogDisplay::ALL
                .iter()
                .map(|c| json!([c.as_str(), c.label(), c.hint()]))
                .collect(),
            "readerOrder" => ReaderOrder::ALL
                .iter()
                .map(|o| json!([o.as_str(), o.label(), o.hint()]))
                .collect(),
            "readerMarkRead" => MarkRead::ALL
                .iter()
                .map(|m| json!([m.as_str(), m.label(), ""]))
                .collect(),
            "quoteRefresh" => Schedule::ALL
                .iter()
                .filter(|o| **o != Schedule::Other)
                .map(|o| json!([o.as_str(), o.label(), ""]))
                .collect(),
            "theme" => {
                // The custom theme only once the blyg has its colours: the
                // walk doesn't make one (`setup.tsx:369-374`).
                let custom = s.get("customTheme").is_some_and(Value::is_object);
                sheet()["theme"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|o| custom || o[0] != site::CUSTOM_THEME_ID)
                    .map(|o| {
                        if o[0] == "auto" {
                            json!(["auto", "Automatic (light or dark with the device)", ""])
                        } else {
                            o
                        }
                    })
                    .collect()
            }
            "font" | "feedOrder" => sheet()[key].as_array().cloned().unwrap_or_default(),
            k if k.starts_with("aiModel") => {
                sheet()["models"][k].as_array().cloned().unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// A value as a person reads it (`shown`, `setup.tsx:96-108`).
    fn walk_shown(&self, key: &str, value: &Value, s: &Value) -> String {
        match value {
            Value::Bool(b) => return if *b { "on" } else { "off" }.into(),
            Value::Null => return "blank".into(),
            Value::String(t) if t.is_empty() => {
                return if key.starts_with("aiModel") {
                    "none".into()
                } else {
                    "blank".into()
                };
            }
            _ => {}
        }
        let text = value
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| value.to_string());
        if key == "theme" {
            if text == "auto" {
                return "Automatic".into();
            }
            if text == site::CUSTOM_THEME_ID {
                let n = s
                    .get("customThemeName")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                return if n.is_empty() { "Custom" } else { n }.into();
            }
        }
        if key == "feedOrder" {
            let orders: Vec<site::FeedOrder> = s
                .get("feedOrders")
                .and_then(|o| serde_json::from_value(o.clone()).ok())
                .unwrap_or_else(site::core_feed_orders);
            if let Some(o) = orders.iter().find(|o| o.id == text) {
                return o.title.clone();
            }
        }
        self.walk_choices(key, s)
            .iter()
            .find(|c| c[0] == text.as_str())
            .and_then(|c| c[1].as_str())
            .map_or(text, str::to_string)
    }

    /// The links about you as the sheet writes them, one a line.
    fn walk_links(&self, s: &Value) -> Value {
        self.w_settings_view(s)["form"]["links"].clone()
    }

    /// A row's value as the walk found it.
    fn walk_initial(&self, key: &str, s: &Value) -> Value {
        if key == LINKS {
            return self.walk_links(s);
        }
        s.get(key).cloned().unwrap_or(Value::Null)
    }

    /// Whether `key` is a row of this walk: drawn here, and the blyg
    /// reports it.
    fn walk_row(key: &str, s: &Value) -> bool {
        kind_of(key).is_some() && s.get(key).is_some()
    }

    /// The steps shown: every one, or for what's new those with a new
    /// setting (`setup.tsx:103-106`); whether it is the what's-new walk.
    /// A step with no row the blyg reports isn't shown.
    fn walk_steps(news: &WhatsNew, only_new: bool, s: &Value) -> (Vec<&'static Step>, bool) {
        let rows = |st: &&Step| st.keys.iter().any(|k| Self::walk_row(k, s));
        let fresh: Vec<&'static Step> = setup_walk::STEPS
            .iter()
            .filter(|st| st.keys.iter().any(|k| news.keys.contains(k)))
            .filter(rows)
            .collect();
        if only_new && !fresh.is_empty() {
            (fresh, true)
        } else {
            (setup_walk::STEPS.iter().filter(rows).collect(), false)
        }
    }

    /// Each row key of the walk, in its order, the links after the bio.
    fn walk_keys(s: &Value) -> Vec<&'static str> {
        let mut out = Vec::new();
        for step in &setup_walk::STEPS {
            for k in step.keys {
                if Self::walk_row(k, s) {
                    out.push(*k);
                }
                if *k == "authorBio" && s.get(LINKS).is_some() {
                    out.push(LINKS);
                }
            }
        }
        out
    }

    /// The write that ends the walk: `setup` and `setupSeenVersion` where
    /// the blyg reports them, and on a save what `draft` changed.
    fn walk_patch(&self, walk: &Walk, draft: Option<&Value>) -> Result<Map<String, Value>, String> {
        let initial = &walk.initial;
        let end = setup_walk::finished(&core(initial), None, &walk.news.latest);
        let mut out = Map::new();
        if let Value::Object(m) = blyg_core::api::settings_body(&end) {
            for (k, v) in m {
                if initial.get(&k).is_some() {
                    out.insert(k, v);
                }
            }
        }
        let Some(draft) = draft else {
            return Ok(out);
        };
        let keys = Self::walk_keys(initial);
        // The sheet's own keys, checked by the sheet's own rules against
        // what the walk found.
        let mut form = match self.w_settings_view(initial)["form"].clone() {
            Value::Object(f) => f,
            _ => Map::new(),
        };
        for k in &keys {
            if OWN.contains(k) {
                continue;
            }
            if let Some(v) = draft.get(*k) {
                form.insert(if *k == LINKS { "links" } else { *k }.into(), v.clone());
            }
        }
        let form = Value::Object(form);
        let mut sheet = crate::writing::settings_patch(initial, &form)?;
        sheet.extend(self.w_site_patch(initial, &form)?);
        sheet.retain(|k, _| keys.contains(&k.as_str()));
        // The rest, against their choices.
        for k in OWN {
            let (Some(was), Some(new)) = (initial.get(k), draft.get(k)) else {
                continue;
            };
            if !keys.contains(&k) || new == was {
                continue;
            }
            let next = match kind_of(k) {
                Some(Kind::Text) => json!(new.as_str().unwrap_or_default().trim()),
                _ => {
                    let v = new.as_str().unwrap_or_default();
                    if !self.walk_choices(k, initial).iter().any(|c| c[0] == v) {
                        return Err(format!(
                            "{}: “{v}” isn't one of the choices",
                            setup_walk::label(k)
                        ));
                    }
                    json!(v)
                }
            };
            if &next != was {
                sheet.insert(k.into(), next);
            }
        }
        // The derived title is stored as "" so it keeps following the
        // address (`setup.tsx:144`).
        let derived = initial
            .get("defaults")
            .and_then(|d| d.get("siteTitle"))
            .and_then(Value::as_str);
        if let (Some(t), Some(d)) = (sheet.get("siteTitle").and_then(Value::as_str), derived)
            && t == d
        {
            if initial.get("siteTitle").and_then(Value::as_str) == Some("") {
                sheet.remove("siteTitle");
            } else {
                sheet.insert("siteTitle".into(), json!(""));
            }
        }
        out.extend(sheet);
        Ok(out)
    }

    /// The write: `{req}` live, kept in the page in the demo.
    fn walk_send(&mut self, patch: Map<String, Value>) -> String {
        if patch.is_empty() {
            return json(&json!({ "nothing": "Nothing changed" }));
        }
        if !self.is_live() {
            let mut s = self.w_settings();
            for (k, v) in patch {
                s[k] = v;
            }
            self.w_site_saved(&s);
            self.writing.settings = Some(s);
            return json(&json!({ "saved": "Saved (the demo keeps it in this page only)" }));
        }
        if self.offline {
            return err("Saving settings needs a connection");
        }
        json(&json!({ "req": Request {
            method: "PATCH",
            path: "/api/settings".into(),
            body: Some(Value::Object(patch)),
        }}))
    }
}

#[wasm_bindgen]
impl Burrow {
    /// The hub's banner: `null`, or `{kind: "setup"|"new", fresh, line,
    /// open, dismiss}` in the studio's words.
    pub fn w_setup_offer(&self) -> String {
        let Some(s) = self.walk_settings() else {
            return "null".into();
        };
        match setup_walk::offer(&core(&s), self.studio_running()) {
            None => "null".into(),
            Some(o) => {
                let (kind, open, dismiss) = offer_buttons(&o);
                json(&json!({
                    "kind": kind,
                    "fresh": matches!(o, setup_walk::Offer::Setup { fresh: true }),
                    "line": o.line(),
                    "open": open,
                    "dismiss": dismiss,
                }))
            }
        }
    }

    /// Open the walk (`only_new`: what's new only, where there is any):
    /// `{whatsNew, title, note, skip, steps: [{id, title, intro, note,
    /// rows: [{key, label, kind, choices, hint, isNew, default}],
    /// elsewhere: [names]}], draft, read, home}`, or `{error}`. `zone` is
    /// the device's time zone, which starts an unset one where it's shown.
    pub fn w_setup_open(&mut self, only_new: bool, zone: &str) -> String {
        let Some(initial) = self.walk_settings() else {
            return err("Your blyg’s settings haven’t been read yet. Try again when it’s back.");
        };
        let seen = initial
            .get("setupSeenVersion")
            .and_then(Value::as_str)
            .unwrap_or("");
        let news = setup_walk::whats_new(seen, self.studio_running());
        let (steps, whats_new) = Self::walk_steps(&news, only_new, &initial);
        let shown = |k: &str| steps.iter().any(|st| st.keys.contains(&k));
        let defaults = initial.get("defaults").cloned().unwrap_or(Value::Null);
        let mut draft = Map::new();
        for k in Self::walk_keys(&initial) {
            draft.insert(k.into(), self.walk_initial(k, &initial));
        }
        // A new blyg starts with quote refresh on (`setup.tsx:121-123`),
        // and an unset zone with the device's: each only where its step is
        // shown, so a what's-new walk never writes one it didn't show.
        if initial.get("setup").and_then(Value::as_str) != Some("done")
            && draft.get("quoteRefresh").and_then(Value::as_str) == Some("manual")
            && shown("quoteRefresh")
        {
            draft.insert("quoteRefresh".into(), json!("daily"));
        }
        if draft.get("timezone").and_then(Value::as_str) == Some("")
            && !zone.trim().is_empty()
            && shown("timezone")
        {
            draft.insert("timezone".into(), json!(zone.trim()));
        }
        let step_view = |st: &Step| -> Value {
            let mut rows = Vec::new();
            let mut elsewhere = Vec::new();
            let mut keys: Vec<&str> = st.keys.to_vec();
            if let Some(i) = keys.iter().position(|k| *k == "authorBio") {
                keys.insert(i + 1, LINKS);
            }
            for k in keys {
                let label = if k == LINKS {
                    LINKS_LABEL
                } else {
                    setup_walk::label(k)
                };
                let is_new = whats_new && news.keys.contains(&k);
                if !(Self::walk_row(k, &initial)) {
                    // Named only when the blyg has it and the web can't set
                    // it here; one the blyg doesn't report isn't its to set.
                    if k != LINKS && kind_of(k).is_none() {
                        let mut name = label.to_string();
                        if is_new {
                            name.push_str(" (new)");
                        }
                        elsewhere.push(name);
                    }
                    continue;
                }
                let kind = kind_of(k).unwrap_or(Kind::Text);
                let choices = match kind {
                    Kind::Radios | Kind::Select => self.walk_choices(k, &initial),
                    _ => Vec::new(),
                };
                rows.push(json!({
                    "key": k,
                    "label": label,
                    "kind": kind.as_str(),
                    "choices": choices,
                    "hint": hint(k),
                    "isNew": is_new,
                    "default": defaults.get(k).cloned().unwrap_or(Value::Null),
                }));
            }
            json!({
                "id": st.id, "title": st.title, "intro": st.intro, "note": step_note(st.id),
                "rows": rows, "elsewhere": elsewhere,
            })
        };
        let view = json!({
            "whatsNew": whats_new,
            "title": if whats_new {
                format!("What’s new in {}", news.latest)
            } else {
                "Set up your blyg".into()
            },
            "note": if whats_new {
                "Only the steps with new settings are here, each marked new."
            } else {
                ""
            },
            "skip": if whats_new {
                "Skip, and keep everything as it is"
            } else {
                "Skip setup and keep everything as it is"
            },
            "steps": steps.iter().map(|s| step_view(s)).collect::<Vec<_>>(),
            "draft": &draft,
            "read": {
                "title": "Read",
                "text": "Your settings are saved. Now find a few blygs to read: subscribe to the ones you like; you can unfollow any of them later.",
                "hint": "Every choice can be changed in Settings, and this walk-through can be run again from there.",
            },
            "home": self.is_live().then(|| self.store.live.base.clone()),
        });
        self.writing.walk = Some(Walk {
            initial,
            news,
            seeded: Value::Object(draft),
        });
        json(&view)
    }

    /// Where the walk's draft stands: `{meta: {key: {changed, was,
    /// atDefault, reset}}, changes: [{key, label, from, to}], links, any}`.
    pub fn w_setup_state(&self, draft_json: &str) -> String {
        let Some(walk) = &self.writing.walk else {
            return "null".into();
        };
        let draft: Value = serde_json::from_str(draft_json).unwrap_or(Value::Null);
        let s = &walk.initial;
        let defaults = s.get("defaults").cloned().unwrap_or(Value::Null);
        let mut meta = Map::new();
        let mut changes = Vec::new();
        let mut links = false;
        for k in Self::walk_keys(s) {
            let was = self.walk_initial(k, s);
            let now = draft.get(k).cloned().unwrap_or_else(|| was.clone());
            let changed = if k == LINKS {
                now.as_str().unwrap_or_default().trim() != was.as_str().unwrap_or_default().trim()
            } else {
                now != was
            };
            if k == LINKS {
                links = changed;
                meta.insert(k.into(), json!({ "changed": changed, "atDefault": true }));
                continue;
            }
            let default = defaults.get(k);
            let at_default = default.is_none_or(|d| *d == now);
            meta.insert(
                k.into(),
                json!({
                    "changed": changed,
                    "was": self.walk_shown(k, &was, s),
                    "atDefault": at_default,
                    "reset": default.filter(|_| !at_default).map(|d| self.walk_shown(k, d, s)),
                }),
            );
            if changed {
                changes.push(json!({
                    "key": k,
                    "label": setup_walk::label(k),
                    "from": self.walk_shown(k, &was, s),
                    "to": self.walk_shown(k, &now, s),
                }));
            }
        }
        let any = links || !changes.is_empty();
        // Touched since it opened: what a close asks about.
        let edited = Self::walk_keys(s).iter().any(|k| {
            let seeded = walk.seeded.get(*k);
            let now = draft.get(*k).or(seeded);
            if *k == LINKS {
                let t = |v: Option<&Value>| {
                    v.and_then(Value::as_str)
                        .unwrap_or_default()
                        .trim()
                        .to_string()
                };
                t(now) != t(seeded)
            } else {
                now != seeded
            }
        });
        json(
            &json!({ "meta": meta, "changes": changes, "links": links, "any": any, "edited": edited }),
        )
    }

    /// Finish (`save`: with what the draft changed) or skip: `{req}` (live),
    /// `{saved}` (the demo), `{nothing}`, or `{error}`.
    pub fn w_setup_finish(&mut self, draft_json: &str, save: bool) -> String {
        let Some(walk) = self.writing.walk.take() else {
            return err("The walk isn't open");
        };
        let draft: Value = match serde_json::from_str(draft_json) {
            Ok(d) => d,
            Err(_) if !save => Value::Null,
            Err(_) => {
                self.writing.walk = Some(walk);
                return err("That walk doesn't read");
            }
        };
        let patch = self.walk_patch(&walk, save.then_some(&draft));
        self.writing.walk = Some(walk);
        match patch {
            Ok(p) => self.walk_send(p),
            Err(e) => err(e),
        }
    }

    /// The banner's dismiss: the skip's write, with no walk open.
    pub fn w_setup_dismiss(&mut self) -> String {
        let Some(initial) = self.walk_settings() else {
            return err("Your blyg’s settings haven’t been read yet. Try again when it’s back.");
        };
        let seen = initial
            .get("setupSeenVersion")
            .and_then(Value::as_str)
            .unwrap_or("");
        let walk = Walk {
            news: setup_walk::whats_new(seen, self.studio_running()),
            initial,
            seeded: Value::Null,
        };
        match self.walk_patch(&walk, None) {
            Ok(p) => self.walk_send(p),
            Err(e) => err(e),
        }
    }

    /// The blyg's answer to the walk's write: `{saved}` or `{error}`; what
    /// every screen holds of the settings follows it.
    pub fn w_setup_answer(&mut self, status: u16, body: &str, origin: &str) -> String {
        self.w_settings_answer_all(status, body, origin)
    }

    /// The walk was closed.
    pub fn w_setup_close(&mut self) {
        self.writing.walk = None;
    }
}
